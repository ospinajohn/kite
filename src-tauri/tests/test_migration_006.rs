//! Migración 006 (feature 009, T3 — S14): tablas `tarjetas`,
//! `tarjeta_consumos` y `tarjeta_pagos`. Idempotente, `user_version = 6`,
//! compatible con bases 001–005 sin pérdida de datos (FR-T11). También valida
//! los CHECKs del esquema y el `ON DELETE CASCADE` hacia los consumos.

use chrono::{Local, NaiveDate};
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::models::{GastoProgramado, Movement, MovementOrigin, MovementType, Tarjeta};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

fn user_version(db: &Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

/// Base con 001–005 aplicadas (movimientos + gastos programados), igual que en
/// AppState::new antes de llegar a la migración 006.
fn base_005(db: &Path) -> (SqliteStorage, SqliteGastosProgramadosStorage) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let gastos = SqliteGastosProgramadosStorage::new(db).unwrap();
    gastos.migrate().unwrap();
    (movements, gastos)
}

fn fecha(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn instalacion_nueva_queda_en_version_6_y_es_idempotente() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, _gastos) = base_005(&db);
    assert_eq!(user_version(&db), 8);

    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    assert_eq!(
        user_version(&db),
        8,
        "storage.migrate deja la 008 y tarjetas.migrate no baja la versión: user_version=8"
    );

    // Segunda llamada idempotente y las tablas quedan operativas.
    tarjetas.migrate().unwrap();
    assert_eq!(user_version(&db), 8);
    let t = tarjetas
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, Some(500_000_000), None).unwrap())
        .unwrap();
    assert!(tarjetas.get_tarjeta(t.id).unwrap().is_some());

    // Tras cerrar y reabrir sigue en 6 con los datos intactos.
    drop(tarjetas);
    let tarjetas2 = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas2.migrate().unwrap();
    assert_eq!(user_version(&db), 8);
    assert_eq!(tarjetas2.list_tarjetas().unwrap().len(), 1);
}

#[test]
fn migracion_sobre_base_001_005_conserva_datos_y_sube_a_6() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");

    // Base existente en versión 5 con datos reales de 001 y 008.
    let movimiento_id;
    {
        let (movements, gastos) = base_005(&db);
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
        gastos
            .save(
                GastoProgramado::new("Auriculares".into(), 8_000_000, Local::now().date_naive())
                    .unwrap(),
            )
            .unwrap();
    }
    assert_eq!(user_version(&db), 8);

    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    assert_eq!(user_version(&db), 8);

    // FR-T11: sin pérdida de datos existentes.
    let movements = SqliteStorage::new(&db).unwrap();
    let todos = movements.query(None, None).unwrap();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].id, movimiento_id);
    assert_eq!(todos[0].concepto, "Almuerzo");
    let gastos = SqliteGastosProgramadosStorage::new(&db).unwrap();
    assert_eq!(gastos.list_pendientes().unwrap().len(), 1);

    // Idempotente sobre la base migrada.
    tarjetas.migrate().unwrap();
    assert_eq!(user_version(&db), 8);
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}

#[test]
fn checks_de_base_rechazan_datos_invalidos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, _gastos) = base_005(&db);
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();

    let conn = rusqlite::Connection::open(&db).unwrap();
    let ts = "2026-11-21T10:00:00-05:00";
    let id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO tarjetas (id, nombre, dia_corte, dia_vencimiento, cupo_centavos, cargo_fijo_mensual_centavos, activa, creado_en, actualizado_en)
         VALUES (?1, 'Visa', 15, 5, 500, 0, 1, ?2, ?2)",
        rusqlite::params![id, ts],
    )
    .unwrap();

    // FR-T01: nombre no vacío, días 1–28, cupo NULL o > 0, cargo fijo >= 0.
    let insertar_tarjeta = |nombre: &str, corte: i64, venc: i64, cupo: Option<i64>, cargo: i64| {
        conn.execute(
            "INSERT INTO tarjetas (id, nombre, dia_corte, dia_vencimiento, cupo_centavos, cargo_fijo_mensual_centavos, activa, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                nombre,
                corte,
                venc,
                cupo,
                cargo,
                ts
            ],
        )
    };
    for nombre in ["", "   "] {
        assert!(
            insertar_tarjeta(nombre, 15, 5, None, 0).is_err(),
            "CHECK de nombre: '{nombre}'"
        );
    }
    for corte in [0i64, 29, 100] {
        assert!(
            insertar_tarjeta("Válida", corte, 5, None, 0).is_err(),
            "CHECK de corte: {corte}"
        );
    }
    for venc in [0i64, 29, -1] {
        assert!(
            insertar_tarjeta("Válida", 15, venc, None, 0).is_err(),
            "CHECK de vencimiento: {venc}"
        );
    }
    for cupo in [0i64, -500] {
        assert!(
            insertar_tarjeta("Válida", 15, 5, Some(cupo), 0).is_err(),
            "CHECK de cupo: {cupo}"
        );
    }
    assert!(
        insertar_tarjeta("Válida", 15, 5, None, -1).is_err(),
        "CHECK de cargo fijo"
    );

    // FR-T04: consumo con concepto no vacío, monto > 0, cuotas >= 1, cuota > 0.
    let insertar_consumo = |concepto: &str, monto: i64, cuotas: i64, cuota: i64| {
        conn.execute(
            "INSERT INTO tarjeta_consumos (id, tarjeta_id, concepto, monto_centavos, fecha, cuotas, cuota_centavos, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, '2026-11-10', ?5, ?6, ?7, ?7)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                id,
                concepto,
                monto,
                cuotas,
                cuota,
                ts
            ],
        )
    };
    assert!(insertar_consumo("  ", 1_000, 1, 1_000).is_err());
    assert!(insertar_consumo("Válido", 0, 1, 1_000).is_err());
    assert!(insertar_consumo("Válido", -5, 1, 1_000).is_err());
    assert!(insertar_consumo("Válido", 1_000, 0, 1_000).is_err());
    assert!(insertar_consumo("Válido", 1_000, 1, 0).is_err());
    // FK: consumo de una tarjeta inexistente.
    conn.execute(
        "INSERT INTO tarjeta_consumos (id, tarjeta_id, concepto, monto_centavos, fecha, cuotas, cuota_centavos, creado_en, actualizado_en)
         VALUES (?1, ?2, 'X', 1, '2026-11-10', 1, 1, ?3, ?3)",
        rusqlite::params![Uuid::new_v4().to_string(), Uuid::new_v4().to_string(), ts],
    )
    .unwrap_err();

    // FR-T06: pago con monto > 0, saldo impago >= 0, total >= 0 y UNIQUE por período.
    let mov_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, creado_en, actualizado_en)
         VALUES (?1, 'gasto', 300, 'Pago', '2026-11-20', 'formulario', ?2, ?2)",
        rusqlite::params![mov_id, ts],
    )
    .unwrap();
    let insertar_pago = |monto: i64, saldo: i64, periodo: &str| {
        conn.execute(
            "INSERT INTO tarjeta_pagos (id, tarjeta_id, periodo, total_resumen_centavos, monto_centavos, saldo_impago_centavos, fecha, movimiento_id, creado_en)
             VALUES (?1, ?2, ?3, 300, ?4, ?5, '2026-11-20', ?6, ?7)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                id,
                periodo,
                monto,
                saldo,
                mov_id,
                ts
            ],
        )
    };
    assert!(
        insertar_pago(0, 0, "2026-11").is_err(),
        "CHECK de monto de pago"
    );
    assert!(
        insertar_pago(300, -1, "2026-11").is_err(),
        "CHECK de saldo impago"
    );
    assert!(insertar_pago(300, 0, "2026-11").is_ok());
    // UNIQUE(tarjeta_id, periodo): el segundo pago del período se rechaza.
    assert!(
        insertar_pago(100, 200, "2026-11").is_err(),
        "UNIQUE de (tarjeta, período)"
    );
    assert!(insertar_pago(300, 0, "2026-12").is_ok());
}

#[test]
fn borrar_tarjeta_elimina_sus_consumos_por_cascade() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, _gastos) = base_005(&db);
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();

    let t = tarjetas
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    let consumo = kite::models::ConsumoTarjeta::new(
        t.id,
        "Celular".into(),
        1_200_000,
        fecha(2026, 11, 10),
        6,
        230_000,
    )
    .unwrap();
    tarjetas.save_consumo(consumo).unwrap();
    assert_eq!(tarjetas.list_consumos(t.id).unwrap().len(), 1);

    // ON DELETE CASCADE: la tarjeta arrastra sus consumos (esquema 006).
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute("PRAGMA foreign_keys = ON", []).unwrap();
    conn.execute(
        "DELETE FROM tarjetas WHERE id = ?1",
        rusqlite::params![t.id.to_string()],
    )
    .unwrap();
    assert!(tarjetas.get_tarjeta(t.id).unwrap().is_none());
    assert!(tarjetas.list_consumos(t.id).unwrap().is_empty());
}
