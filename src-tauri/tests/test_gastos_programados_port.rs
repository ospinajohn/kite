//! Puerto/adaptador de gastos programados (feature 008, T3 — S8/S9/S12):
//! roundtrip CRUD, descarte sin movimientos, confirmación atómica y rechazos
//! de estado (segunda confirmación / descartar un no-pendiente).

use chrono::{Local, NaiveDate};
use kite::gastos_programados::port::{GastosProgramadosError, GastosProgramadosPort};
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::models::{EstadoGasto, GastoProgramado, Movement, MovementOrigin, MovementType};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

/// Migra movements (001–004) y gastos_programados (005): la tabla nueva
/// referencia movements(id), así que esta va primero.
fn storages(db: &Path) -> (SqliteStorage, SqliteGastosProgramadosStorage) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let gastos = SqliteGastosProgramadosStorage::new(db).unwrap();
    gastos.migrate().unwrap();
    (movements, gastos)
}

fn gasto(concepto: &str, monto: i64, fecha: NaiveDate) -> GastoProgramado {
    GastoProgramado::new(concepto.into(), monto, fecha).unwrap()
}

fn movimiento_gasto(monto: i64) -> Movement {
    Movement::new(
        MovementType::Gasto,
        monto,
        "Auriculares".into(),
        Local::now().date_naive(),
        MovementOrigin::Formulario,
    )
    .unwrap()
}

#[test]
fn crud_roundtrip_y_orden_por_fecha() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);
    let hoy = Local::now().date_naive();

    let saved = storage
        .save(gasto(
            "  Auriculares  ",
            8_000_000,
            hoy + chrono::Days::new(3),
        ))
        .unwrap();
    assert!(!saved.id.is_nil());
    assert_eq!(saved.concepto, "Auriculares"); // el dominio trimea (FR-G01)

    let loaded = storage.get_by_id(saved.id).unwrap().unwrap();
    assert_eq!(loaded.concepto, "Auriculares");
    assert_eq!(loaded.monto_centavos, 8_000_000);
    assert_eq!(loaded.fecha, hoy + chrono::Days::new(3));
    assert_eq!(loaded.estado, EstadoGasto::Pendiente);
    assert_eq!(loaded.movimiento_id, None);
    assert_eq!(loaded.creado_en, saved.creado_en);

    // Update: edita concepto/monto/fecha sin cambiar el estado.
    let upd = loaded
        .update("Auriculares BT".into(), 9_500_000, hoy)
        .unwrap();
    let saved_upd = storage.update(upd).unwrap();
    let reloaded = storage.get_by_id(saved_upd.id).unwrap().unwrap();
    assert_eq!(reloaded.concepto, "Auriculares BT");
    assert_eq!(reloaded.monto_centavos, 9_500_000);
    assert_eq!(reloaded.fecha, hoy);
    assert_eq!(reloaded.estado, EstadoGasto::Pendiente);

    // Update inexistente → NotFound.
    let mut fantasma = reloaded.clone();
    fantasma.id = Uuid::new_v4();
    match storage.update(fantasma) {
        Err(GastosProgramadosError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
    // get_by_id inexistente → None.
    assert!(storage.get_by_id(Uuid::new_v4()).unwrap().is_none());

    // Pendientes ordenados por fecha ASC (FR-G07).
    storage
        .save(gasto("Silla", 300_000, hoy + chrono::Days::new(10)))
        .unwrap();
    storage
        .save(gasto("Mouse", 150_000, hoy + chrono::Days::new(1)))
        .unwrap();
    let fechas: Vec<NaiveDate> = storage
        .list_pendientes()
        .unwrap()
        .iter()
        .map(|g| g.fecha)
        .collect();
    assert_eq!(
        fechas,
        vec![hoy, hoy + chrono::Days::new(1), hoy + chrono::Days::new(10)]
    );
    assert_eq!(
        storage
            .list_por_estado(EstadoGasto::Pendiente)
            .unwrap()
            .len(),
        3
    );
    assert!(storage
        .list_por_estado(EstadoGasto::Descartado)
        .unwrap()
        .is_empty());
}

#[test]
fn descartar_saca_de_pendientes_y_no_crea_movimientos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let hoy = Local::now().date_naive();

    let saved = storage.save(gasto("Auriculares", 8_000_000, hoy)).unwrap();
    let descartado = storage.descartar(saved.id).unwrap();
    assert_eq!(descartado.estado, EstadoGasto::Descartado);
    assert!(storage.list_pendientes().unwrap().is_empty());

    // FR-G06: el descarte no crea movimientos y el registro sigue accesible.
    assert!(movements.query(None, None).unwrap().is_empty());
    assert_eq!(
        storage.get_by_id(saved.id).unwrap().unwrap().estado,
        EstadoGasto::Descartado
    );
    assert_eq!(
        storage
            .list_por_estado(EstadoGasto::Descartado)
            .unwrap()
            .len(),
        1
    );

    // Descartar inexistente → NotFound.
    match storage.descartar(Uuid::new_v4()) {
        Err(GastosProgramadosError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
}

#[test]
fn confirmar_atomico_crea_movimiento_y_marca_confirmado() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let hoy = Local::now().date_naive();

    let saved = storage.save(gasto("Auriculares", 8_000_000, hoy)).unwrap();

    // C3/FR-G03: el monto confirmado puede diferir del programado.
    let mov = movimiento_gasto(9_200_000);
    let res = storage
        .confirmar_gasto_atomico(saved.id, mov.clone())
        .unwrap();
    assert_eq!(res.movimiento.id, mov.id);
    assert_eq!(res.movimiento.monto_centavos, 9_200_000);
    assert_eq!(res.gasto.estado, EstadoGasto::Confirmado);
    assert_eq!(res.gasto.movimiento_id, Some(mov.id));
    assert!(res.gasto.actualizado_en >= res.gasto.creado_en);

    // El movimiento quedó como gasto real en el historial (001).
    let historial = movements.query(None, None).unwrap();
    assert_eq!(historial.len(), 1);
    assert_eq!(historial[0].id, mov.id);
    assert_eq!(historial[0].tipo, MovementType::Gasto);
    assert_eq!(historial[0].monto_centavos, 9_200_000);

    // El confirmado sale de pendientes.
    assert!(storage.list_pendientes().unwrap().is_empty());
    assert_eq!(
        storage
            .list_por_estado(EstadoGasto::Confirmado)
            .unwrap()
            .len(),
        1
    );

    // Confirmar inexistente → NotFound, sin insertar el movimiento.
    match storage.confirmar_gasto_atomico(Uuid::new_v4(), movimiento_gasto(1_000)) {
        Err(GastosProgramadosError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}

#[test]
fn doble_confirmacion_rechazada_sin_duplicar_movimientos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let hoy = Local::now().date_naive();

    let saved = storage.save(gasto("Auriculares", 8_000_000, hoy)).unwrap();
    let primera = storage
        .confirmar_gasto_atomico(saved.id, movimiento_gasto(8_000_000))
        .unwrap();
    let mov_id = primera.movimiento.id;

    // FR-G03: segunda confirmación → error, sin efectos.
    match storage.confirmar_gasto_atomico(saved.id, movimiento_gasto(8_000_000)) {
        Err(GastosProgramadosError::Integrity(msg)) => {
            assert!(msg.contains("ya fue confirmado"), "mensaje: {msg}");
        }
        other => panic!("esperaba Integrity, obtuve: {other:?}"),
    }
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
    let recargado = storage.get_by_id(saved.id).unwrap().unwrap();
    assert_eq!(recargado.estado, EstadoGasto::Confirmado);
    assert_eq!(recargado.movimiento_id, Some(mov_id));
}

#[test]
fn descartar_un_confirmado_o_descartado_rechazado() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let hoy = Local::now().date_naive();

    let a = storage.save(gasto("A", 1_000, hoy)).unwrap();
    let b = storage.save(gasto("B", 2_000, hoy)).unwrap();
    storage
        .confirmar_gasto_atomico(a.id, movimiento_gasto(1_000))
        .unwrap();
    storage.descartar(b.id).unwrap();

    // FR-G06: solo desde pendiente.
    for id in [a.id, b.id] {
        match storage.descartar(id) {
            Err(GastosProgramadosError::Integrity(msg)) => {
                assert!(msg.contains("pendiente"), "mensaje: {msg}");
            }
            other => panic!("esperaba Integrity, obtuve: {other:?}"),
        }
    }
    // Confirmar un descartado también se rechaza.
    match storage.confirmar_gasto_atomico(b.id, movimiento_gasto(2_000)) {
        Err(GastosProgramadosError::Integrity(msg)) => {
            assert!(msg.contains("ya fue descartado"), "mensaje: {msg}");
        }
        other => panic!("esperaba Integrity, obtuve: {other:?}"),
    }

    // Estados intactos y sin movimientos extra.
    assert_eq!(
        storage.get_by_id(a.id).unwrap().unwrap().estado,
        EstadoGasto::Confirmado
    );
    assert_eq!(
        storage.get_by_id(b.id).unwrap().unwrap().estado,
        EstadoGasto::Descartado
    );
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}
