//! Servicio de gastos programados (feature 008, T4/T5 — S9/S10/S11):
//! agrupación atrasados/hoy/próximos, badge, orden por fecha, total informativo
//! y la regla de recordatorio (hoy sí, 3 días sí, 4 días no, atrasado no).

use chrono::{Local, NaiveDate};
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::gastos_programados::{
    clave_gasto_vigente, clave_notificada_vigente, confirmar_gasto, formatear_monto_centavos,
    listar_gastos, recordatorios_del_dia, TipoRecordatorio,
};
use kite::models::{EstadoGasto, EstadoVisualGasto, GastoProgramado, MovementType};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::tempdir;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn gasto(concepto: &str, monto: i64, fecha: NaiveDate) -> GastoProgramado {
    GastoProgramado::new(concepto.into(), monto, fecha).unwrap()
}

/// Migra movements (001-004) antes que gastos_programados (005): la tabla nueva
/// referencia movements(id) y los INSERT requieren el padre con FKs activas,
/// igual que en AppState::new.
fn gastos_con_movimientos(db: &std::path::Path) -> (SqliteStorage, SqliteGastosProgramadosStorage) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let gastos = SqliteGastosProgramadosStorage::new(db).unwrap();
    gastos.migrate().unwrap();
    (movements, gastos)
}

#[test]
fn agrupa_atrasados_hoy_proximos_y_badge() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, gastos) = gastos_con_movimientos(&db);
    let hoy = d(2026, 11, 27);

    gastos
        .save(gasto("Atrasado", 10_000, hoy - chrono::Days::new(5)))
        .unwrap();
    gastos.save(gasto("Hoy", 20_000, hoy)).unwrap();
    gastos
        .save(gasto("Proximo", 30_000, hoy + chrono::Days::new(3)))
        .unwrap();
    gastos
        .save(gasto("Lejos", 40_000, hoy + chrono::Days::new(10)))
        .unwrap();

    let response = listar_gastos(&gastos, hoy).unwrap();
    assert_eq!(response.pendientes.len(), 4);
    assert_eq!(response.atrasados, 1);
    assert_eq!(response.hoy, 1);
    assert_eq!(response.proximos, 1);
    // FR-G05: badge = atrasados + hoy.
    assert_eq!(response.badge, 2);
    // FR-G07: total informativo = suma de pendientes.
    assert_eq!(response.total_pendiente_centavos, 100_000);

    // Estados visuales derivados por vista, en orden de fecha.
    assert_eq!(
        response.pendientes[0].estado_visual,
        EstadoVisualGasto::Atrasado
    );
    assert_eq!(response.pendientes[1].estado_visual, EstadoVisualGasto::Hoy);
    assert_eq!(
        response.pendientes[2].estado_visual,
        EstadoVisualGasto::Proximo
    );
    assert_eq!(
        response.pendientes[3].estado_visual,
        EstadoVisualGasto::Pendiente
    );
    assert_eq!(response.pendientes[0].concepto, "Atrasado");
}

#[test]
fn pendientes_ordenadas_por_fecha_asc() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, gastos) = gastos_con_movimientos(&db);
    let hoy = d(2026, 11, 27);

    // Guardadas desordenadas.
    gastos
        .save(gasto("Tarde", 1_000, hoy + chrono::Days::new(20)))
        .unwrap();
    gastos
        .save(gasto("Temprano", 2_000, hoy - chrono::Days::new(1)))
        .unwrap();
    gastos
        .save(gasto("Medio", 3_000, hoy + chrono::Days::new(5)))
        .unwrap();

    let response = listar_gastos(&gastos, hoy).unwrap();
    let fechas: Vec<NaiveDate> = response.pendientes.iter().map(|v| v.fecha).collect();
    assert_eq!(
        fechas,
        vec![
            hoy - chrono::Days::new(1),
            hoy + chrono::Days::new(5),
            hoy + chrono::Days::new(20)
        ]
    );
    let conceptos: Vec<&str> = response
        .pendientes
        .iter()
        .map(|v| v.concepto.as_str())
        .collect();
    assert_eq!(conceptos, vec!["Temprano", "Medio", "Tarde"]);
}

#[test]
fn total_y_badge_ignoran_descartados_y_confirmados() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, gastos) = gastos_con_movimientos(&db);
    let hoy = d(2026, 11, 27);

    gastos
        .save(gasto("Pend", 10_000, hoy + chrono::Days::new(2)))
        .unwrap();
    gastos
        .save(gasto("Atr", 20_000, hoy - chrono::Days::new(1)))
        .unwrap();
    let desc = gastos
        .save(gasto("Desc", 40_000, hoy - chrono::Days::new(2)))
        .unwrap();
    gastos.descartar(desc.id).unwrap();

    let response = listar_gastos(&gastos, hoy).unwrap();
    assert_eq!(response.pendientes.len(), 2);
    assert_eq!(response.atrasados, 1);
    assert_eq!(response.proximos, 1);
    assert_eq!(response.badge, 1);
    // FR-G06: el descartado no suma al total informativo.
    assert_eq!(response.total_pendiente_centavos, 30_000);
}

#[test]
fn confirmar_crea_movimiento_y_vista_confirmada() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, gastos) = gastos_con_movimientos(&db);

    let hoy_visual = d(2026, 11, 27);
    let saved = gastos
        .save(gasto("Auriculares", 8_000_000, hoy_visual))
        .unwrap();

    // C3: el monto y la fecha llegan editables; la fecha del movimiento no
    // puede ser futura (regla de Movement).
    let hoy = Local::now().date_naive();
    let res = confirmar_gasto(&gastos, saved.id, 9_200_000, hoy, hoy_visual).unwrap();
    assert_eq!(res.gasto.estado, EstadoGasto::Confirmado);
    assert_eq!(res.gasto.estado_visual, EstadoVisualGasto::Confirmado);
    assert_eq!(res.gasto.movimiento_id, Some(res.movimiento.id));
    assert_eq!(res.movimiento.tipo, MovementType::Gasto);
    assert_eq!(res.movimiento.concepto, "Auriculares");
    assert_eq!(res.movimiento.monto_centavos, 9_200_000);
    assert_eq!(res.movimiento.fecha, hoy);

    // El gasto real quedó en el historial y salió de pendientes/badge/total.
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
    let response = listar_gastos(&gastos, hoy_visual).unwrap();
    assert!(response.pendientes.is_empty());
    assert_eq!(response.badge, 0);
    assert_eq!(response.total_pendiente_centavos, 0);

    // FR-G03: segunda confirmación rechazada sin duplicar el movimiento.
    let err = confirmar_gasto(&gastos, saved.id, 9_200_000, hoy, hoy_visual).unwrap_err();
    assert!(err.to_string().contains("ya fue confirmado"));
    assert_eq!(movements.query(None, None).unwrap().len(), 1);

    // Confirmar un descartado también se rechaza.
    let otro = gastos.save(gasto("Otro", 1_000, hoy_visual)).unwrap();
    gastos.descartar(otro.id).unwrap();
    let err = confirmar_gasto(&gastos, otro.id, 1_000, hoy, hoy_visual).unwrap_err();
    assert!(err.to_string().contains("ya fue descartado"));
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}

#[test]
fn regla_de_notificacion_hoy_y_exactamente_3_dias() {
    let hoy = d(2026, 11, 27);
    let de_hoy = gasto("Hoy", 1_000, hoy);
    let en3 = gasto("En3", 2_000, hoy + chrono::Days::new(3));
    let en4 = gasto("En4", 3_000, hoy + chrono::Days::new(4));
    let atrasado = gasto("Atr", 4_000, hoy - chrono::Days::new(1));
    let lejos = gasto("Lejos", 5_000, hoy + chrono::Days::new(10));
    let mut descartado = gasto("Desc", 6_000, hoy);
    descartado.estado = EstadoGasto::Descartado;

    // FR-G04: hoy sí, exactamente 3 días sí; atrasado, 4 días y descartado no.
    let recordatorios = recordatorios_del_dia(
        &[
            de_hoy.clone(),
            en3.clone(),
            en4,
            atrasado,
            lejos,
            descartado,
        ],
        hoy,
    );
    assert_eq!(recordatorios.len(), 2);
    assert_eq!(recordatorios[0].tipo, TipoRecordatorio::Hoy);
    assert_eq!(recordatorios[0].concepto, "Hoy");
    assert_eq!(
        recordatorios[0].clave(),
        format!("gasto:{}:{}:hoy", de_hoy.id, hoy.format("%Y-%m-%d"))
    );
    assert_eq!(recordatorios[1].tipo, TipoRecordatorio::Anticipado);
    assert_eq!(recordatorios[1].concepto, "En3");
    assert_eq!(
        recordatorios[1].clave(),
        format!(
            "gasto:{}:{}:anticipado",
            en3.id,
            (hoy + chrono::Days::new(3)).format("%Y-%m-%d")
        )
    );
}

#[test]
fn claves_de_gastos_se_conservan_hasta_que_su_fecha_pasa() {
    let hoy = d(2026, 11, 27);
    let id = uuid::Uuid::new_v4();

    // La clave de hoy y la anticipada siguen vigentes (el saneamiento las retiene).
    let clave_hoy = format!("gasto:{id}:{}:hoy", hoy.format("%Y-%m-%d"));
    assert!(clave_gasto_vigente(&clave_hoy, hoy));
    let clave_anticipada = format!(
        "gasto:{id}:{}:anticipado",
        (hoy + chrono::Days::new(3)).format("%Y-%m-%d")
    );
    assert!(clave_gasto_vigente(&clave_anticipada, hoy));

    // La clave de un día pasado se descarta (limpieza de claves viejas).
    let clave_vieja = format!(
        "gasto:{id}:{}:hoy",
        (hoy - chrono::Days::new(1)).format("%Y-%m-%d")
    );
    assert!(!clave_gasto_vigente(&clave_vieja, hoy));

    // Las claves de compromisos ({id}:{fecha}) y cualquier otra cosa no son
    // claves de gasto: el saneamiento de compromisos las maneja aparte.
    let clave_compromiso = format!("{id}:{}", hoy.format("%Y-%m-%d"));
    assert!(!clave_gasto_vigente(&clave_compromiso, hoy));
    assert!(!clave_gasto_vigente("basura", hoy));
}

#[test]
fn formatea_montos_con_punto_de_miles() {
    assert_eq!(formatear_monto_centavos(500), "$ 500");
    assert_eq!(formatear_monto_centavos(8_000_000), "$ 8.000.000");
    assert_eq!(formatear_monto_centavos(1_500_000_000), "$ 1.500.000.000");
}

/// Riesgo item 3: fija la regla de saneamiento del set de notificados del loop
/// compartido (002 + 008) tal como la usa `main.rs` — un compromiso de hoy no
/// puede descartarse antes de tiempo y un gasto anticipado no puede reprimir
/// la notificación del día de su fecha.
#[test]
fn saneamiento_del_loop_conserva_compromisos_y_gastos_vigentes() {
    use chrono::Days;
    use std::collections::HashSet;

    let hoy = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
    let fecha_hoy = hoy.format("%Y-%m-%d").to_string();
    let compromiso = uuid::Uuid::new_v4();
    let gasto = uuid::Uuid::new_v4();

    let clave_compromiso = format!("{compromiso}:{fecha_hoy}");
    let clave_gasto_hoy = format!("gasto:{gasto}:{fecha_hoy}:hoy");
    let clave_anticipada = format!(
        "gasto:{gasto}:{}:anticipado",
        (hoy + Days::new(3)).format("%Y-%m-%d")
    );
    let clave_vencida = format!(
        "gasto:{gasto}:{}:hoy",
        (hoy - Days::new(1)).format("%Y-%m-%d")
    );

    let mut set: HashSet<String> = HashSet::new();
    for clave in [
        &clave_compromiso,
        &clave_gasto_hoy,
        &clave_anticipada,
        &clave_vencida,
    ] {
        set.insert(clave.clone());
    }
    set.insert("sin-formato".into());

    set.retain(|k| clave_notificada_vigente(k, hoy));

    assert!(
        set.contains(&clave_compromiso),
        "compromiso de hoy se conserva"
    );
    assert!(set.contains(&clave_gasto_hoy), "gasto de hoy se conserva");
    assert!(
        set.contains(&clave_anticipada),
        "anticipada vive hasta su fecha"
    );
    assert!(!set.contains(&clave_vencida), "clave vencida se descarta");
    assert!(!set.contains("sin-formato"), "clave ajena se descarta");
    assert_ne!(
        clave_anticipada,
        format!(
            "gasto:{gasto}:{}:hoy",
            (hoy + Days::new(3)).format("%Y-%m-%d")
        ),
        "la anticipada no puede suprimir la notificación del día"
    );

    // Transición de día: caen las de ayer y sobrevive la anticipada.
    let manana = hoy + Days::new(1);
    let mut siguiente = set.clone();
    siguiente.retain(|k| clave_notificada_vigente(k, manana));
    assert!(!siguiente.contains(&clave_compromiso));
    assert!(!siguiente.contains(&clave_gasto_hoy));
    assert!(siguiente.contains(&clave_anticipada));
}
