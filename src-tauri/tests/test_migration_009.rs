//! Migración 009 (colores reales de tarjeta, S2-S4): columna `tono` con la
//! lista ampliada, sin reconstruir `tarjetas` (eso borraría en cascada sus
//! compras y pagos). Copia el color actual una sola vez, `user_version = 9`,
//! idempotente y sin pérdida de datos.

use kite::models::ColorTarjeta;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

const AZUL: &str = "11111111-1111-4111-8111-111111111111";
const PORCELANA: &str = "22222222-2222-4222-8222-222222222222";

fn uv(db: &Path) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn contar(db: &Path, tabla: &str) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row(&format!("SELECT COUNT(*) FROM {tabla}"), [], |r| r.get(0))
        .unwrap()
}

fn columna(db: &Path, sql: &str) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn.prepare(sql).unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Base 008 tal como la deja la 007: `tarjetas` con `color` restringido a la
/// paleta vieja, dos tarjetas, una compra y un pago colgando de ellas.
fn base_008(db: &Path) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    drop(movements);
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(&format!(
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
            actualizado_en TEXT NOT NULL,
            ultimos4 TEXT CHECK(ultimos4 IS NULL OR (length(ultimos4) = 4 AND ultimos4 GLOB '[0-9][0-9][0-9][0-9]')),
            color TEXT NOT NULL DEFAULT 'grafito' CHECK(color IN ('grafito', 'azul', 'porcelana'))
        );
        CREATE TABLE tarjeta_consumos (
            id TEXT PRIMARY KEY,
            tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
            concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
            monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
            fecha TEXT NOT NULL,
            cuotas INTEGER NOT NULL CHECK(cuotas >= 1),
            cuota_centavos INTEGER NOT NULL CHECK(cuota_centavos > 0),
            creado_en TEXT NOT NULL,
            actualizado_en TEXT NOT NULL
        );
        CREATE TABLE tarjeta_pagos (
            id TEXT PRIMARY KEY,
            tarjeta_id TEXT NOT NULL REFERENCES tarjetas(id) ON DELETE CASCADE,
            periodo TEXT NOT NULL,
            total_resumen_centavos INTEGER NOT NULL CHECK(total_resumen_centavos >= 0),
            monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
            saldo_impago_centavos INTEGER NOT NULL DEFAULT 0 CHECK(saldo_impago_centavos >= 0),
            fecha TEXT NOT NULL,
            movimiento_id TEXT NOT NULL REFERENCES movements(id),
            creado_en TEXT NOT NULL,
            UNIQUE(tarjeta_id, periodo)
        );
        INSERT INTO tarjetas VALUES ('{AZUL}', 'Visa Bancolombia', 13, 28, 6000000, 0, 1,
            '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00', '4329', 'azul');
        INSERT INTO tarjetas VALUES ('{PORCELANA}', 'Nu', 5, 20, NULL, 0, 1,
            '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00', NULL, 'porcelana');
        INSERT INTO tarjeta_consumos VALUES ('c1', '{AZUL}', 'Tenis', 420000, '2026-11-10', 3, 150000,
            '2026-11-10T10:00:00-05:00', '2026-11-10T10:00:00-05:00');
        INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, creado_en, actualizado_en)
            VALUES ('m1', 'gasto', 330000, 'Pago resumen', '2026-11-28', 'formulario',
            '2026-11-28T10:00:00-05:00', '2026-11-28T10:00:00-05:00');
        INSERT INTO tarjeta_pagos VALUES ('p1', '{AZUL}', '2026-10', 330000, 330000, 0, '2026-11-28', 'm1',
            '2026-11-28T10:00:00-05:00');
        PRAGMA user_version = 8;
        "#
    ))
    .unwrap();
}

fn migrar(db: &Path) -> SqliteTarjetasStorage {
    let t = SqliteTarjetasStorage::new(db).unwrap();
    t.migrate().unwrap();
    t
}

#[test]
fn base_008_sube_a_9_copia_el_color_y_no_pierde_compras_ni_pagos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_008(&db);

    let t = migrar(&db);
    assert_eq!(uv(&db), 9);
    assert_eq!(
        columna(&db, "SELECT tono FROM tarjetas ORDER BY id"),
        vec!["azul", "porcelana"]
    );
    assert_eq!(contar(&db, "tarjetas"), 2);
    assert_eq!(contar(&db, "tarjeta_consumos"), 1);
    assert_eq!(contar(&db, "tarjeta_pagos"), 1);
    let conn = rusqlite::Connection::open(&db).unwrap();
    let fk: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk, 0);
    let ok: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ok, "ok");

    let visa = t
        .get_tarjeta(Uuid::parse_str(AZUL).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(visa.color, ColorTarjeta::Azul);
    assert_eq!(visa.ultimos4.as_deref(), Some("4329"));
}

#[test]
fn un_color_nuevo_se_guarda_y_la_migracion_repetida_no_lo_pisa() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_008(&db);
    let t = migrar(&db);

    let id = Uuid::parse_str(PORCELANA).unwrap();
    let mut nu = t.get_tarjeta(id).unwrap().unwrap();
    nu.color = ColorTarjeta::Morado;
    t.update_tarjeta(nu).unwrap();
    drop(t);

    // Dos arranques más: `tono` no vuelve a copiarse desde `color`.
    let t = migrar(&db);
    drop(t);
    let t = migrar(&db);
    assert_eq!(uv(&db), 9);
    assert_eq!(
        t.get_tarjeta(id).unwrap().unwrap().color,
        ColorTarjeta::Morado
    );
    // La columna vieja sigue cumpliendo su regla.
    assert_eq!(
        columna(
            &db,
            &format!("SELECT color FROM tarjetas WHERE id = '{PORCELANA}'")
        ),
        vec!["grafito"]
    );
    let cols = columna(
        &db,
        "SELECT name FROM pragma_table_info('tarjetas') WHERE name = 'tono'",
    );
    assert_eq!(cols.len(), 1);
}

#[test]
fn una_instalacion_nueva_nace_con_tono_y_en_9() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movements = SqliteStorage::new(&db).unwrap();
    movements.migrate().unwrap();
    let t = migrar(&db);
    assert_eq!(uv(&db), 11);

    let mut nueva = kite::models::Tarjeta::new("Visa".into(), 13, 28, None, None).unwrap();
    nueva.color = ColorTarjeta::Dorado;
    t.save_tarjeta(nueva.clone()).unwrap();
    assert_eq!(
        t.get_tarjeta(nueva.id).unwrap().unwrap().color,
        ColorTarjeta::Dorado
    );
    let mut azul = kite::models::Tarjeta::new("Otra".into(), 13, 28, None, None).unwrap();
    azul.color = ColorTarjeta::Azul;
    t.save_tarjeta(azul.clone()).unwrap();
    // Un color de la paleta vieja también queda en la columna vieja.
    assert_eq!(
        columna(
            &db,
            &format!("SELECT color FROM tarjetas WHERE id = '{}'", azul.id)
        ),
        vec!["azul"]
    );
}
