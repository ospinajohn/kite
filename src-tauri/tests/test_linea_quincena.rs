//! Línea de la quincena (rediseño B, etapa 1 — S2): saldo proyectado día por
//! día desde hoy hasta el fin de la quincena. Cálculo puro sobre el plan ya
//! calculado: la línea termina exactamente en el «Libre real».

use chrono::NaiveDate;
use kite::planificacion::service::ResumenPendienteQuincena;
use kite::planificacion::{
    linea_quincena, PendienteCompromiso, PlanQuincena, ProgramadoPendiente, RangoQuincena,
};
use uuid::Uuid;

fn d(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, day).unwrap()
}

fn pend(concepto: &str, monto: i64, fecha: NaiveDate) -> PendienteCompromiso {
    PendienteCompromiso {
        compromiso_id: Uuid::new_v4(),
        concepto: concepto.into(),
        monto_centavos: monto,
        fecha,
        periodo_key: "2026-11".into(),
    }
}

fn resumen(nombre: &str, total: i64, vence: NaiveDate, atrasado: bool) -> ResumenPendienteQuincena {
    ResumenPendienteQuincena {
        tarjeta_id: Uuid::new_v4(),
        tarjeta_nombre: nombre.into(),
        periodo: "2026-11".into(),
        total_centavos: total,
        fecha_vencimiento: vence,
        atrasado,
    }
}

/// Plan del canvas: ingresos 3.200.000, gastos 980.000, apartados 200.000;
/// Celular atrasado 120.000; Internet hoy 75.000; Gimnasio el 20 (89.000);
/// Seguro moto el 22 (156.000); resumen Visa el 28 (330.000).
/// Libre real = 3.200.000 − 980.000 − 200.000 − 770.000 = 1.250.000.
fn plan_canvas() -> PlanQuincena {
    PlanQuincena {
        rango: RangoQuincena {
            desde: d(16),
            hasta: d(30),
        },
        ingresos_centavos: 3_200_000,
        gastos_centavos: 980_000,
        pendientes_periodo: vec![
            pend("Internet hogar", 75_000, d(18)),
            pend("Gimnasio", 89_000, d(20)),
            pend("Seguro moto", 156_000, d(22)),
        ],
        atrasados: vec![pend("Cuota celular", 120_000, d(5))],
        apartados_periodo_centavos: 200_000,
        resumenes_tarjeta: vec![resumen("Visa", 330_000, d(28), false)],
        libre_quincena_centavos: 1_370_000,
        libre_real_centavos: 1_250_000,
    }
}

fn saldo(l: &kite::planificacion::LineaQuincena, dia: NaiveDate) -> i64 {
    l.dias
        .iter()
        .find(|x| x.fecha == dia)
        .unwrap()
        .saldo_centavos
}

#[test]
fn arranca_en_lo_disponible_y_termina_en_el_libre_real() {
    let plan = plan_canvas();
    let l = linea_quincena(&plan, &[], d(18));
    assert_eq!(l.inicio_centavos, 2_020_000);
    assert_eq!(l.fin_centavos, plan.libre_real_centavos);
    assert_eq!(l.dias.last().unwrap().saldo_centavos, 1_250_000);
    assert_eq!(l.dias.first().unwrap().fecha, d(18));
    assert_eq!(l.dias.last().unwrap().fecha, d(30));
    assert_eq!(l.dias.len(), 13);
}

#[test]
fn cada_pago_baja_el_saldo_en_su_fecha() {
    let l = linea_quincena(&plan_canvas(), &[], d(18));
    // Hoy: atrasado (120.000) + Internet (75.000).
    assert_eq!(saldo(&l, d(18)), 1_825_000);
    assert_eq!(saldo(&l, d(19)), 1_825_000);
    assert_eq!(saldo(&l, d(20)), 1_736_000);
    assert_eq!(saldo(&l, d(22)), 1_580_000);
    assert_eq!(saldo(&l, d(27)), 1_580_000);
    assert_eq!(saldo(&l, d(28)), 1_250_000);
}

#[test]
fn lo_atrasado_y_lo_vencido_en_la_quincena_baja_el_primer_dia() {
    let mut plan = plan_canvas();
    // Pendiente de la quincena con fecha anterior a hoy y resumen atrasado.
    plan.pendientes_periodo
        .push(pend("Streaming", 38_900, d(17)));
    plan.resumenes_tarjeta
        .push(resumen("Master", 50_000, d(10), true));
    plan.libre_real_centavos -= 38_900 + 50_000;
    let l = linea_quincena(&plan, &[], d(18));
    let hoy = &l.dias[0];
    assert_eq!(hoy.fecha, d(18));
    assert_eq!(
        hoy.saldo_centavos,
        2_020_000 - 120_000 - 75_000 - 38_900 - 50_000
    );
    let atrasados: Vec<_> = hoy
        .eventos
        .iter()
        .filter(|e| e.atrasado)
        .map(|e| e.concepto.as_str())
        .collect();
    assert!(atrasados.contains(&"Cuota celular"));
    assert!(atrasados.contains(&"Streaming"));
    assert!(atrasados.contains(&"Master"));
    assert_eq!(l.fin_centavos, plan.libre_real_centavos);
}

#[test]
fn los_programados_solo_bajan_la_linea_alternativa() {
    let programados = vec![
        ProgramadoPendiente {
            concepto: "Silla".into(),
            monto_centavos: 450_000,
            fecha: d(21),
        },
        ProgramadoPendiente {
            concepto: "Regalo".into(),
            monto_centavos: 150_000,
            fecha: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        },
        ProgramadoPendiente {
            concepto: "Lámpara".into(),
            monto_centavos: 40_000,
            fecha: d(10),
        },
    ];
    let l = linea_quincena(&plan_canvas(), &programados, d(18));
    // La línea principal no cambia.
    assert_eq!(l.fin_centavos, 1_250_000);
    assert_eq!(saldo(&l, d(21)), 1_736_000);
    // La alternativa: Lámpara (atrasada) hoy, Silla el 21; el Regalo cae fuera del rango.
    assert_eq!(l.dias[0].saldo_con_programados_centavos, 1_825_000 - 40_000);
    let dia21 = l.dias.iter().find(|x| x.fecha == d(21)).unwrap();
    assert_eq!(
        dia21.saldo_con_programados_centavos,
        1_736_000 - 40_000 - 450_000
    );
    assert_eq!(l.programados_centavos, 490_000);
    assert_eq!(l.fin_con_programados_centavos, 1_250_000 - 490_000);
    assert!(dia21.eventos.iter().any(
        |e| e.concepto == "Silla" && e.tipo == kite::planificacion::TipoEventoLinea::Programado
    ));
}

#[test]
fn totales_para_la_barra_del_reparto() {
    let l = linea_quincena(&plan_canvas(), &[], d(18));
    assert_eq!(l.ingresos_centavos, 3_200_000);
    assert_eq!(l.gastos_centavos, 980_000);
    assert_eq!(l.apartados_centavos, 200_000);
    assert_eq!(l.compromisos_centavos, 440_000);
    assert_eq!(l.tarjetas_centavos, 330_000);
    assert_eq!(
        l.ingresos_centavos
            - l.gastos_centavos
            - l.apartados_centavos
            - l.compromisos_centavos
            - l.tarjetas_centavos,
        l.fin_centavos
    );
}

#[test]
fn sin_pagos_la_linea_es_plana() {
    let mut plan = plan_canvas();
    plan.pendientes_periodo.clear();
    plan.atrasados.clear();
    plan.resumenes_tarjeta.clear();
    plan.libre_quincena_centavos = 2_020_000;
    plan.libre_real_centavos = 2_020_000;
    let l = linea_quincena(&plan, &[], d(18));
    assert!(l
        .dias
        .iter()
        .all(|x| x.saldo_centavos == 2_020_000 && x.eventos.is_empty()));
}

#[test]
fn hoy_fuera_del_rango_usa_sus_bordes() {
    // Antes de la quincena: arranca en «desde». Después: solo el último día.
    let antes = linea_quincena(&plan_canvas(), &[], d(10));
    assert_eq!(antes.dias.first().unwrap().fecha, d(16));
    assert_eq!(antes.dias.len(), 15);
    assert_eq!(antes.fin_centavos, 1_250_000);
    let despues = linea_quincena(
        &plan_canvas(),
        &[],
        NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
    );
    assert_eq!(despues.dias.len(), 1);
    assert_eq!(despues.dias[0].fecha, d(30));
    assert_eq!(despues.fin_centavos, 1_250_000);
}

#[test]
fn serializa_en_camel_case_para_la_ui() {
    let l = linea_quincena(&plan_canvas(), &[], d(18));
    let v = serde_json::to_value(&l).unwrap();
    for k in [
        "inicioCentavos",
        "finCentavos",
        "finConProgramadosCentavos",
        "programadosCentavos",
        "compromisosCentavos",
        "tarjetasCentavos",
        "ingresosCentavos",
        "gastosCentavos",
        "apartadosCentavos",
        "dias",
        "rango",
    ] {
        assert!(v.get(k).is_some(), "falta {k}");
    }
    let dia = &v["dias"][0];
    assert_eq!(dia["fecha"], "2026-11-18");
    assert!(dia.get("saldoCentavos").is_some());
    assert!(dia.get("saldoConProgramadosCentavos").is_some());
    let ev = &dia["eventos"][0];
    for k in ["concepto", "montoCentavos", "tipo", "atrasado", "fecha"] {
        assert!(ev.get(k).is_some(), "evento sin {k}");
    }
}
