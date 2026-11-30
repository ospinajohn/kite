//! Verifier probes for linea_quincena (S2 invariants).
use chrono::NaiveDate;
use kite::planificacion::service::ResumenPendienteQuincena;
use kite::planificacion::{
    calcular_plan, linea_quincena, quincena_de_fecha, PendienteCompromiso, PlanQuincena,
    ProgramadoPendiente, RangoQuincena, TipoEventoLinea,
};
use uuid::Uuid;

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
fn pend(c: &str, monto: i64, fecha: NaiveDate) -> PendienteCompromiso {
    PendienteCompromiso {
        compromiso_id: Uuid::new_v4(),
        concepto: c.into(),
        monto_centavos: monto,
        fecha,
        periodo_key: "p".into(),
    }
}
fn prog(c: &str, monto: i64, fecha: NaiveDate) -> ProgramadoPendiente {
    ProgramadoPendiente {
        concepto: c.into(),
        monto_centavos: monto,
        fecha,
    }
}
fn resumen(n: &str, total: i64, vence: NaiveDate, atrasado: bool) -> ResumenPendienteQuincena {
    ResumenPendienteQuincena {
        tarjeta_id: Uuid::new_v4(),
        tarjeta_nombre: n.into(),
        periodo: "p".into(),
        total_centavos: total,
        fecha_vencimiento: vence,
        atrasado,
    }
}
fn plan(
    rango: RangoQuincena,
    ingresos: i64,
    gastos: i64,
    aparta: i64,
    pend_: Vec<PendienteCompromiso>,
    atr: Vec<PendienteCompromiso>,
    res: Vec<ResumenPendienteQuincena>,
) -> PlanQuincena {
    let tp: i64 = pend_.iter().map(|p| p.monto_centavos).sum();
    let ta: i64 = atr.iter().map(|p| p.monto_centavos).sum();
    let rd: i64 = res
        .iter()
        .filter(|r| !r.atrasado)
        .map(|r| r.total_centavos)
        .sum();
    let ra: i64 = res
        .iter()
        .filter(|r| r.atrasado)
        .map(|r| r.total_centavos)
        .sum();
    let lq = ingresos - gastos - aparta - tp - rd;
    PlanQuincena {
        rango,
        ingresos_centavos: ingresos,
        gastos_centavos: gastos,
        pendientes_periodo: pend_,
        atrasados: atr,
        apartados_periodo_centavos: aparta,
        resumenes_tarjeta: res,
        libre_quincena_centavos: lq,
        libre_real_centavos: lq - ta - ra,
    }
}

fn check_invariants(p: &PlanQuincena, progs: &[ProgramadoPendiente], hoy: NaiveDate) {
    let l = linea_quincena(p, progs, hoy);
    let primer = hoy.clamp(p.rango.desde, p.rango.hasta);
    assert_eq!(
        l.fin_centavos, p.libre_real_centavos,
        "fin == libre real (hoy {hoy})"
    );
    assert_eq!(l.dias.last().unwrap().saldo_centavos, l.fin_centavos);
    assert_eq!(l.dias.first().unwrap().fecha, primer);
    assert_eq!(l.dias.last().unwrap().fecha, p.rango.hasta);
    assert_eq!(l.dias.len() as i64, (p.rango.hasta - primer).num_days() + 1);
    for w in l.dias.windows(2) {
        assert_eq!(
            w[1].fecha,
            w[0].fecha.succ_opt().unwrap(),
            "contiguous days"
        );
    }
    assert_eq!(
        l.fin_con_programados_centavos,
        l.fin_centavos - l.programados_centavos
    );
    assert_eq!(
        l.inicio_centavos - l.compromisos_centavos - l.tarjetas_centavos,
        l.fin_centavos
    );
    let n_eventos: usize = l.dias.iter().map(|d| d.eventos.len()).sum();
    let n_prog = progs.iter().filter(|g| g.fecha <= p.rango.hasta).count();
    assert_eq!(
        n_eventos,
        p.atrasados.len() + p.pendientes_periodo.len() + p.resumenes_tarjeta.len() + n_prog,
        "every event appears once"
    );
    for d in &l.dias {
        for e in &d.eventos {
            if e.tipo != TipoEventoLinea::Tarjeta {
                assert_eq!(e.atrasado, e.fecha < primer);
            }
            assert!(e.fecha.max(primer) == d.fecha);
        }
    }
}

#[test]
fn invariantes_para_todo_hoy_dentro_y_fuera_del_rango() {
    let r = RangoQuincena {
        desde: ymd(2026, 11, 16),
        hasta: ymd(2026, 11, 30),
    };
    let p = plan(
        r,
        3_000_000,
        500_000,
        100_000,
        vec![
            pend("A", 10_000, ymd(2026, 11, 16)),
            pend("B", 20_000, ymd(2026, 11, 20)),
            pend("C", 30_000, ymd(2026, 11, 20)),
            pend("D", 40_000, ymd(2026, 11, 30)),
        ],
        vec![pend("Old", 50_000, ymd(2026, 11, 3))],
        vec![
            resumen("Visa", 60_000, ymd(2026, 11, 25), false),
            resumen("Master", 70_000, ymd(2026, 10, 28), true),
        ],
    );
    let progs = vec![
        prog("Antes", 1_000, ymd(2026, 11, 1)),
        prog("Dentro", 2_000, ymd(2026, 11, 22)),
        prog("Despues", 3_000, ymd(2026, 12, 5)),
    ];
    let mut hoy = ymd(2026, 11, 10);
    while hoy <= ymd(2026, 12, 3) {
        check_invariants(&p, &progs, hoy);
        hoy = hoy.succ_opt().unwrap();
    }
}

#[test]
fn programado_anterior_al_rango_baja_el_primer_dia_y_el_posterior_no_cuenta() {
    let r = RangoQuincena {
        desde: ymd(2026, 11, 16),
        hasta: ymd(2026, 11, 30),
    };
    let p = plan(r, 100_000, 0, 0, vec![], vec![], vec![]);
    let l = linea_quincena(
        &p,
        &[
            prog("Antes", 1_000, ymd(2026, 11, 1)),
            prog("Despues", 3_000, ymd(2026, 12, 1)),
        ],
        ymd(2026, 11, 18),
    );
    assert_eq!(l.programados_centavos, 1_000);
    assert_eq!(l.dias[0].saldo_con_programados_centavos, 99_000);
    assert_eq!(l.dias[0].saldo_centavos, 100_000);
    assert!(l.dias[0].eventos[0].atrasado);
    assert_eq!(l.fin_centavos, 100_000);
}

#[test]
fn libre_negativo_se_conserva() {
    let r = RangoQuincena {
        desde: ymd(2026, 11, 1),
        hasta: ymd(2026, 11, 15),
    };
    let p = plan(
        r,
        100_000,
        150_000,
        0,
        vec![pend("X", 50_000, ymd(2026, 11, 10))],
        vec![],
        vec![],
    );
    let l = linea_quincena(&p, &[], ymd(2026, 11, 5));
    assert_eq!(l.inicio_centavos, -50_000);
    assert_eq!(l.fin_centavos, -100_000);
    assert_eq!(l.fin_centavos, p.libre_real_centavos);
}

#[test]
fn plan_vacio_es_plano_en_cero() {
    let r = quincena_de_fecha(ymd(2026, 11, 20), 15);
    let p = calcular_plan(r, &[], &[], &[]);
    let l = linea_quincena(&p, &[], ymd(2026, 11, 20));
    assert!(l.dias.iter().all(|d| d.saldo_centavos == 0
        && d.saldo_con_programados_centavos == 0
        && d.eventos.is_empty()));
    assert_eq!(l.dias.len(), 11);
}

#[test]
fn fin_de_mes_febrero_y_diciembre() {
    for (hoy, esperado_hasta, dias) in [
        (ymd(2027, 2, 20), ymd(2027, 2, 28), 9),
        (ymd(2028, 2, 16), ymd(2028, 2, 29), 14),
        (ymd(2026, 12, 31), ymd(2026, 12, 31), 1),
    ] {
        let r = quincena_de_fecha(hoy, 15);
        assert_eq!(r.hasta, esperado_hasta);
        let p = plan(
            r,
            10_000,
            0,
            0,
            vec![pend("Fin", 1_000, esperado_hasta)],
            vec![],
            vec![],
        );
        let l = linea_quincena(
            &p,
            &[prog("Despues", 500, esperado_hasta.succ_opt().unwrap())],
            hoy,
        );
        assert_eq!(l.dias.len(), dias);
        assert_eq!(l.fin_centavos, 9_000);
        assert_eq!(l.programados_centavos, 0, "programado after hasta excluded");
    }
}

#[test]
fn un_solo_dia_contiene_todos_los_pagos() {
    let r = RangoQuincena {
        desde: ymd(2026, 11, 16),
        hasta: ymd(2026, 11, 30),
    };
    let p = plan(
        r,
        100_000,
        0,
        0,
        vec![
            pend("A", 10_000, ymd(2026, 11, 20)),
            pend("B", 5_000, ymd(2026, 11, 30)),
        ],
        vec![pend("Z", 1_000, ymd(2026, 11, 1))],
        vec![],
    );
    let l = linea_quincena(&p, &[], ymd(2026, 11, 30));
    assert_eq!(l.dias.len(), 1);
    assert_eq!(l.dias[0].eventos.len(), 3);
    assert_eq!(l.fin_centavos, 84_000);
}
