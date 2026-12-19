//! Migración 007 (rediseño B, etapa 2 — S9): columnas `ultimos4` y `color`
//! en `tarjetas`. Idempotente, `user_version = 7`, sin pérdida de datos sobre
//! una base 006 real; las tarjetas existentes quedan en «grafito» y sin dígitos.

use kite::models::{ColorTarjeta, Tarjeta};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;

fn user_version(db: &Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

/// Base 006 tal como la dejó la feature 009: tabla `tarjetas` sin las columnas
/// nuevas y una tarjeta guardada a mano.
fn base_006_con_una_tarjeta(db: &Path) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    drop(movements);
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(
        r#"
        CREATE TABLE tarjetas (
            id TEXT PRIMARY KEY,
            nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
            dia_corte INTEGER NOT NULL CHECK(dia_corte BETWEEN 1 AND 28),
            dia_vencimiento INTEGER NOT NULL CHECK(dia_vencimiento BETWEEN 1 AND 28),
            cupo_centavos INTEGER CHECK(cupo_centavos IS NULL OR cupo_centavos > 0),
            cargo_fijo_mensual_centavos INTEGER NOT NULL DEFAULT 0 CHECK(cargo_fijo_mensual_centavos >= 0),
            activa INTEGER NOT NULL DEFAULT 1,
            creado_en TEXT NOT NULL,
            actualizado_en TEXT NOT NULL
        );
        INSERT INTO tarjetas VALUES (
            '11111111-1111-4111-8111-111111111111', 'Visa Bancolombia', 13, 28,
            6000000, 40000, 1, '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00'
        );
        PRAGMA user_version = 6;
        "#,
    )
    .unwrap();
}

#[test]
fn base_006_sube_a_7_y_conserva_la_tarjeta_con_valores_por_defecto() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_con_una_tarjeta(&db);
    assert_eq!(user_version(&db), 6);

    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    assert_eq!(
        user_version(&db),
        9,
        "tarjetas.migrate aplica la 007 y la 009: user_version=9"
    );

    let todas = tarjetas.list_tarjetas().unwrap();
    assert_eq!(todas.len(), 1);
    let t = &todas[0];
    assert_eq!(t.nombre, "Visa Bancolombia");
    assert_eq!(t.dia_corte, 13);
    assert_eq!(t.dia_vencimiento, 28);
    assert_eq!(t.cupo_centavos, Some(6_000_000));
    assert_eq!(t.cargo_fijo_mensual_centavos, 40_000);
    assert_eq!(t.ultimos4, None);
    assert_eq!(t.color, ColorTarjeta::Grafito);

    // Idempotente: otra pasada (y otra conexión) no rompe ni duplica.
    tarjetas.migrate().unwrap();
    drop(tarjetas);
    let otra = SqliteTarjetasStorage::new(&db).unwrap();
    otra.migrate().unwrap();
    assert_eq!(user_version(&db), 9);
    assert_eq!(otra.list_tarjetas().unwrap().len(), 1);
}

#[test]
fn instalacion_nueva_llega_a_7_y_guarda_la_apariencia() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movements = SqliteStorage::new(&db).unwrap();
    movements.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    tarjetas.migrate().unwrap();
    assert_eq!(user_version(&db), 11);

    let nueva = Tarjeta::new("Master".into(), 25, 10, Some(2_000_000), None)
        .unwrap()
        .con_apariencia(Some("6720"), Some("azul"))
        .unwrap();
    let guardada = tarjetas.save_tarjeta(nueva.clone()).unwrap();
    let leida = tarjetas.get_tarjeta(guardada.id).unwrap().unwrap();
    assert_eq!(leida, nueva);
    assert_eq!(leida.ultimos4.as_deref(), Some("6720"));
    assert_eq!(leida.color, ColorTarjeta::Azul);

    // Editar la apariencia se persiste igual (vacío borra los dígitos).
    let editada = leida.con_apariencia(Some(""), Some("porcelana")).unwrap();
    tarjetas.update_tarjeta(editada.clone()).unwrap();
    let releida = tarjetas.get_tarjeta(guardada.id).unwrap().unwrap();
    assert_eq!(releida.ultimos4, None);
    assert_eq!(releida.color, ColorTarjeta::Porcelana);
}

#[test]
fn checks_de_base_rechazan_apariencia_invalida() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_con_una_tarjeta(&db);
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    drop(tarjetas);

    let conn = rusqlite::Connection::open(&db).unwrap();
    let id = "11111111-1111-4111-8111-111111111111";
    for malo in ["12a4", "123", "43290", ""] {
        let r = conn.execute(
            "UPDATE tarjetas SET ultimos4 = ?1 WHERE id = ?2",
            [malo, id],
        );
        assert!(r.is_err(), "ultimos4 = {malo:?} debía rechazarse");
    }
    let r = conn.execute("UPDATE tarjetas SET color = 'rojo' WHERE id = ?1", [id]);
    assert!(r.is_err(), "color fuera de la lista debía rechazarse");
    let r = conn.execute("UPDATE tarjetas SET color = NULL WHERE id = ?1", [id]);
    assert!(r.is_err(), "color no puede ser NULL");
    // Los valores válidos pasan.
    conn.execute(
        "UPDATE tarjetas SET ultimos4 = '4329', color = 'porcelana' WHERE id = ?1",
        [id],
    )
    .unwrap();
}
