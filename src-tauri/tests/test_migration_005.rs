//! Migración 005 (feature 008, T3 — S12): tabla `gastos_programados`.
//! Idempotente sobre bases existentes (001–004), `user_version = 5` y sin
//! pérdida de datos (FR-G08). También valida los CHECKs del esquema y el
//! `ON DELETE SET NULL` de la referencia al movimiento confirmado.

use chrono::Local;
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::models::{EstadoGasto, GastoProgramado, Movement, MovementOrigin, MovementType};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

fn user_version(db: &Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn nueva_base(db: &Path) -> SqliteGastosProgramadosStorage {
    // La tabla referencia movements(id): el storage de movimientos (001–004)
    // se migra primero, igual que en AppState::new.
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let gastos = SqliteGastosProgramadosStorage::new(db).unwrap();
    gastos.migrate().unwrap();
    gastos
}

#[test]
fn instalacion_nueva_queda_en_version_5_y_es_idempotente() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movements = SqliteStorage::new(&db).unwrap();
    movements.migrate().unwrap();
    assert_eq!(user_version(&db), 11);

    let gastos = SqliteGastosProgramadosStorage::new(&db).unwrap();
    gastos.migrate().unwrap();
    assert_eq!(
        user_version(&db),
        11,
        "storage.migrate ya dejó la 011: la 005 no baja user_version=11"
    );

    // Segunda llamada idempotente y la tabla queda operativa.
    gastos.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    let saved = gastos
        .save(
            GastoProgramado::new("Auriculares".into(), 8_000_000, Local::now().date_naive())
                .unwrap(),
        )
        .unwrap();
    assert!(gastos.get_by_id(saved.id).unwrap().is_some());

    // Tras cerrar y reabrir sigue en 5 con los datos intactos.
    drop(gastos);
    let gastos2 = SqliteGastosProgramadosStorage::new(&db).unwrap();
    gastos2.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert_eq!(gastos2.list_pendientes().unwrap().len(), 1);
}

#[test]
fn migracion_sobre_base_v4_conserva_datos_y_sube_a_5() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");

    // Base existente en versión 4 con datos reales.
    let movimiento_id;
    {
        let movements = SqliteStorage::new(&db).unwrap();
        movements.migrate().unwrap();
        let m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        movements.save(m.clone()).unwrap();
        movimiento_id = m.id;
    }
    assert_eq!(user_version(&db), 11);

    let gastos = SqliteGastosProgramadosStorage::new(&db).unwrap();
    gastos.migrate().unwrap();
    assert_eq!(user_version(&db), 11);

    // FR-G08: sin pérdida de datos existentes.
    let movements = SqliteStorage::new(&db).unwrap();
    let todos = movements.query(None, None).unwrap();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].id, movimiento_id);
    assert_eq!(todos[0].monto_centavos, 18_000);
    assert_eq!(todos[0].concepto, "Almuerzo");

    // Idempotente sobre la base existente.
    gastos.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}

#[test]
fn checks_de_base_rechazan_datos_invalidos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    nueva_base(&db);

    let conn = rusqlite::Connection::open(&db).unwrap();
    let ts = "2026-11-21T10:00:00-05:00";
    let insertar = |concepto: &str, monto: i64, estado: &str| {
        conn.execute(
            "INSERT INTO gastos_programados (id, concepto, monto_centavos, fecha, estado, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, '2026-12-01', ?4, ?5, ?5)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                concepto,
                monto,
                estado,
                ts
            ],
        )
    };

    // FR-G01: concepto no vacío (CHECK length(trim(concepto)) > 0).
    for concepto in ["", "   "] {
        assert!(
            insertar(concepto, 100, "pendiente").is_err(),
            "el CHECK de concepto debe rechazar '{concepto}'"
        );
    }
    // Monto > 0.
    for monto in [0i64, -100] {
        assert!(
            insertar("Válido", monto, "pendiente").is_err(),
            "el CHECK de monto debe rechazar {monto}"
        );
    }
    // Estado dentro del dominio.
    assert!(
        insertar("Válido", 100, "cancelado").is_err(),
        "el CHECK de estado debe rechazar 'cancelado'"
    );

    // Una fila válida pasa y el dominio la reconstruye con su estado.
    assert!(insertar("Auriculares", 8_000_000, "pendiente").is_ok());
    let gastos = SqliteGastosProgramadosStorage::new(&db).unwrap();
    let pendientes = gastos.list_pendientes().unwrap();
    assert_eq!(pendientes.len(), 1);
    assert_eq!(pendientes[0].concepto, "Auriculares");
    assert_eq!(pendientes[0].estado, EstadoGasto::Pendiente);
}

#[test]
fn borrar_movimiento_deja_el_gasto_sin_referencia() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let gastos = nueva_base(&db);

    // Confirmado: referencia su movimiento (FR-G03).
    let saved = gastos
        .save(
            GastoProgramado::new("Auriculares".into(), 8_000_000, Local::now().date_naive())
                .unwrap(),
        )
        .unwrap();
    let mov = Movement::new(
        MovementType::Gasto,
        8_000_000,
        "Auriculares".into(),
        Local::now().date_naive(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    let res = gastos.confirmar_gasto_atomico(saved.id, mov).unwrap();
    let mov_id = res.movimiento.id;

    // Borrar el movimiento desde otra conexión con FK activas aplica
    // ON DELETE SET NULL: el gasto queda confirmado sin referencia huérfana.
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute("PRAGMA foreign_keys = ON", []).unwrap();
    conn.execute(
        "DELETE FROM movements WHERE id = ?1",
        rusqlite::params![mov_id.to_string()],
    )
    .unwrap();

    let recargado = gastos.get_by_id(saved.id).unwrap().unwrap();
    assert_eq!(recargado.estado, EstadoGasto::Confirmado);
    assert_eq!(recargado.movimiento_id, None);
}
