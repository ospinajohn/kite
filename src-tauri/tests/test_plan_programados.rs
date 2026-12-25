//! Planificación con gastos programados (opción B del canvas): los programados
//! pendientes de la quincena se muestran aparte y NO restan del libre (008/C2
//! sigue vigente); se agrega un segundo número, «si pagas también los
//! programados».

use chrono::NaiveDate;
use kite::planificacion::service::{con_programados, ProgramadoQuincena};
use kite::planificacion::{calcular_plan, PendienteCompromiso, RangoQuincena};
use uuid::Uuid;

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, m, day).unwrap()
}

fn rango_enero_1() -> RangoQuincena {
    RangoQuincena {
        desde: d(1, 1),
        hasta: d(1, 15),
    }
}

fn prog(concepto: &str, monto: i64, fecha: NaiveDate) -> ProgramadoQuincena {
    ProgramadoQuincena {
        id: Uuid::new_v4(),
        concepto: concepto.into(),
        monto_centavos: monto,
        fecha,
        atrasado: false,
    }
}

/// Plan de la captura del usuario: 1–15 ene sin movimientos, Open code y
/// Claude atrasados (111.000) → libre real −111.000.
fn plan_enero() -> kite::planificacion::PlanQuincena {
    let atrasado = |c: &str, m: i64, f: NaiveDate| PendienteCompromiso {
        compromiso_id: Uuid::new_v4(),
        concepto: c.into(),
        monto_centavos: m,
        fecha: f,
        periodo_key: "2026-12".into(),
    };
    let dic = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
    calcular_plan(
        rango_enero_1(),
        &[],
        &[],
        &[
            atrasado("Open code", 36_000, dic(19)),
            atrasado("Claude", 75_000, dic(23)),
        ],
    )
}

#[test]
fn los_programados_de_la_quincena_aparecen_y_no_restan_del_libre() {
    let plan = plan_enero();
    let antes = plan.clone();
    let vista = con_programados(
        plan,
        vec![
            prog("Revisión moto", 120_000, d(1, 12)),
            prog("Regalo mamá", 80_000, d(1, 5)),
        ],
    );

    // El libre no cambia (C2): el plan queda idéntico.
    assert_eq!(vista.plan, antes);
    assert_eq!(vista.plan.libre_real_centavos, -111_000);
    // Se listan por fecha y se suman aparte.
    let conceptos: Vec<&str> = vista
        .programados
        .iter()
        .map(|p| p.concepto.as_str())
        .collect();
    assert_eq!(conceptos, vec!["Regalo mamá", "Revisión moto"]);
    assert_eq!(vista.programados_centavos, 200_000);
    assert_eq!(vista.libre_con_programados_centavos, -311_000);
}

#[test]
fn los_programados_de_otra_quincena_futura_no_aparecen() {
    let vista = con_programados(plan_enero(), vec![prog("Viaje", 500_000, d(1, 16))]);
    assert!(vista.programados.is_empty());
    assert_eq!(vista.programados_centavos, 0);
    assert_eq!(vista.libre_con_programados_centavos, -111_000);
}

#[test]
fn un_programado_pendiente_de_antes_aparece_como_atrasado() {
    let dic_28 = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
    let vista = con_programados(plan_enero(), vec![prog("SOAT", 50_000, dic_28)]);
    assert_eq!(vista.programados.len(), 1);
    assert!(vista.programados[0].atrasado);
    assert_eq!(vista.libre_con_programados_centavos, -161_000);
}

#[test]
fn la_vista_serializa_el_plan_plano_mas_los_programados() {
    let vista = con_programados(plan_enero(), vec![prog("Regalo mamá", 80_000, d(1, 5))]);
    let json = serde_json::to_value(&vista).unwrap();
    // Los campos del plan siguen en la raíz (la UI no cambia cómo los lee).
    assert_eq!(json["libre_real_centavos"], -111_000);
    assert_eq!(json["rango"]["desde"], "2027-01-01");
    assert_eq!(json["programados_centavos"], 80_000);
    assert_eq!(json["libre_con_programados_centavos"], -191_000);
    assert_eq!(json["programados"][0]["concepto"], "Regalo mamá");
    assert_eq!(json["programados"][0]["monto_centavos"], 80_000);
    assert_eq!(json["programados"][0]["fecha"], "2027-01-05");
    assert_eq!(json["programados"][0]["atrasado"], false);
}
