//! Migración 011 (categorías ampliadas, S3-S5): `movements.categoria` acepta
//! la lista nueva. Reconstruye `movements` sin perder movimientos ni las
//! referencias de pagos y gastos programados, deja una copia previa de la
//! base, sube `user_version` a 11 y es idempotente.

use kite::models::{CategoriaMovimiento, Movement, MovementOrigin, MovementType};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use std::path::Path;
use tempfile::tempdir;

const NUEVAS: [&str; 6] = [
    "restaurantes",
    "suscripciones",
    "ropa",
    "cuidado",
    "educacion",
    "hogar",
];
const VIEJAS: [&str; 7] = [
    "alimentacion",
    "transporte",
    "vivienda",
    "ocio",
    "salud",
    "ingreso",
    "otro",
];

fn user_version(db: &Path) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

/// Volcado ordenado de una tabla, para comparar antes y después.
fn volcado(db: &Path, tabla: &str) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn
        .prepare(&format!("SELECT * FROM {tabla} ORDER BY 1"))
        .unwrap();
    let n = st.column_count();
    st.query_map([], |r| {
        Ok((0..n)
            .map(|i| format!("{:?}", r.get_ref(i).unwrap()))
            .collect::<Vec<_>>()
            .join("|"))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn indices_de_movements(db: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'movements' \
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Base 10 real: `movements` con el CHECK de la 008 y tablas que la
/// referencian (pagos de compromisos y gastos programados con
/// `ON DELETE SET NULL`, que se vaciaría si la tabla se borrara con las
/// llaves foráneas encendidas).
fn base_10(db: &Path) {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(
        r#"
        CREATE TABLE movements (
            id TEXT PRIMARY KEY,
            tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto','aporte')),
            monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
            concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
            fecha TEXT NOT NULL,
            origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
            meta_id TEXT,
            creado_en TEXT NOT NULL,
            actualizado_en TEXT NOT NULL
        , categoria TEXT CHECK(categoria IS NULL OR categoria IN ('alimentacion','transporte','vivienda','ocio','salud','ingreso','otro')));
        CREATE INDEX idx_movements_fecha ON movements(fecha DESC, creado_en DESC);
        CREATE INDEX idx_movements_tipo_fecha ON movements(tipo, fecha DESC);
        CREATE TABLE metas (
            id TEXT PRIMARY KEY,
            nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
            monto_objetivo_centavos INTEGER NOT NULL CHECK(monto_objetivo_centavos > 0),
            fecha_objetivo TEXT,
            estado TEXT NOT NULL CHECK(estado IN ('activa','completada','cancelada')),
            creado_en TEXT NOT NULL,
            actualizado_en TEXT NOT NULL
        );
        CREATE TABLE compromisos_pagos (
            id TEXT PRIMARY KEY,
            movimiento_id TEXT NOT NULL REFERENCES movements(id)
        );
        CREATE TABLE gastos_programados (
            id TEXT PRIMARY KEY,
            movimiento_id TEXT NULL REFERENCES movements(id) ON DELETE SET NULL
        );
        INSERT INTO movements VALUES ('11111111-1111-4111-8111-111111111111', 'gasto', 45000,
            'Mercado', '2026-11-10', 'formulario', NULL, '2026-11-10T10:00:00-05:00',
            '2026-11-10T10:00:00-05:00', 'alimentacion');
        INSERT INTO movements VALUES ('22222222-2222-4222-8222-222222222222', 'ingreso', 3200000,
            'Nómina', '2026-11-15', 'mensaje', NULL, '2026-11-15T09:00:00-05:00',
            '2026-11-15T09:00:00-05:00', 'ingreso');
        INSERT INTO movements VALUES ('33333333-3333-4333-8333-333333333333', 'gasto', 80000,
            'Gimnasio', '2026-11-20', 'formulario', NULL, '2026-11-20T08:00:00-05:00',
            '2026-11-20T08:00:00-05:00', NULL);
        INSERT INTO compromisos_pagos VALUES ('p1', '11111111-1111-4111-8111-111111111111');
        INSERT INTO gastos_programados VALUES ('g1', '33333333-3333-4333-8333-333333333333');
        PRAGMA user_version = 10;
        "#,
    )
    .unwrap();
}

fn acepta(db: &Path, clave: &str) -> bool {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute(
        "UPDATE movements SET categoria = ?1 WHERE id = '33333333-3333-4333-8333-333333333333'",
        [clave],
    )
    .is_ok()
}

#[test]
fn base_10_sube_a_11_sin_perder_movimientos_ni_referencias() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_10(&db);
    let antes = volcado(&db, "movements");
    let pagos_antes = volcado(&db, "compromisos_pagos");
    let programados_antes = volcado(&db, "gastos_programados");
    assert_eq!(antes.len(), 3);
    assert_eq!(programados_antes.len(), 1);

    let s = SqliteStorage::new(&db).unwrap();
    s.migrate().unwrap();
    drop(s);

    assert_eq!(user_version(&db), 11);
    assert_eq!(volcado(&db, "movements"), antes);
    assert_eq!(volcado(&db, "compromisos_pagos"), pagos_antes);
    // Con las llaves foráneas encendidas, el DROP habría dejado este movimiento_id en NULL.
    assert_eq!(volcado(&db, "gastos_programados"), programados_antes);
    let conn = rusqlite::Connection::open(&db).unwrap();
    let ligado: Option<String> = conn
        .query_row(
            "SELECT movimiento_id FROM gastos_programados WHERE id = 'g1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        ligado.as_deref(),
        Some("33333333-3333-4333-8333-333333333333")
    );
    drop(conn);
    assert_eq!(
        indices_de_movements(&db),
        vec!["idx_movements_fecha", "idx_movements_tipo_fecha"]
    );
    let conn = rusqlite::Connection::open(&db).unwrap();
    let rotas: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(rotas, 0);
    let integridad: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integridad, "ok");
}

#[test]
fn base_10_acepta_las_claves_nuevas_y_sigue_rechazando_las_malas() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_10(&db);
    SqliteStorage::new(&db).unwrap().migrate().unwrap();
    for clave in NUEVAS.iter().chain(VIEJAS.iter()) {
        assert!(acepta(&db, clave), "{clave} debía aceptarse");
    }
    for mala in ["comida", "Ropa", "ropa y calzado", ""] {
        assert!(!acepta(&db, mala), "{mala:?} debía rechazarse");
    }
}

/// Probe del verificador (p4): filas que siguen en el WAL, sin volcar al
/// archivo y con otra conexión abierta, sobreviven a la reconstrucción y
/// quedan también en la copia previa.
#[test]
fn las_filas_aun_en_el_wal_se_conservan_y_llegan_a_la_copia() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_10(&db);
    let abierta = rusqlite::Connection::open(&db).unwrap();
    abierta
        .execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             INSERT INTO movements VALUES ('44444444-4444-4444-8444-444444444444', 'gasto', 12000,
                 'Pasaje', '2026-11-25', 'formulario', NULL, '2026-11-25T07:00:00-05:00',
                 '2026-11-25T07:00:00-05:00', 'transporte');",
        )
        .unwrap();
    assert!(
        dir.path().join("kite.db-wal").exists(),
        "la fila debía quedar en el WAL"
    );
    let antes = volcado(&db, "movements");
    assert_eq!(antes.len(), 4);

    SqliteStorage::new(&db).unwrap().migrate().unwrap();

    assert_eq!(volcado(&db, "movements"), antes);
    let copia = dir.path().join("kite-antes-de-011.db");
    assert_eq!(volcado(&copia, "movements"), antes);
    // La conexión que ya estaba abierta sigue funcionando.
    let n: i64 = abierta
        .query_row("SELECT COUNT(*) FROM movements", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 4);
}

#[test]
fn deja_una_copia_previa_de_la_base_una_sola_vez() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_10(&db);
    let antes = volcado(&db, "movements");
    SqliteStorage::new(&db).unwrap().migrate().unwrap();

    let copia = dir.path().join("kite-antes-de-011.db");
    assert!(copia.exists(), "falta la copia previa");
    assert_eq!(user_version(&copia), 10);
    assert_eq!(volcado(&copia, "movements"), antes);

    // Ya migrada: otra corrida no la reconstruye ni vuelve a copiar.
    std::fs::remove_file(&copia).unwrap();
    let otra = SqliteStorage::new(&db).unwrap();
    otra.migrate().unwrap();
    otra.migrate().unwrap();
    assert!(!copia.exists());
    assert_eq!(user_version(&db), 11);
    assert_eq!(volcado(&db, "movements"), antes);
}

#[test]
fn instalacion_nueva_llega_a_11_con_la_lista_nueva_y_sin_copia() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let s = SqliteStorage::new(&db).unwrap();
    s.migrate().unwrap();
    s.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert!(!dir.path().join("kite-antes-de-011.db").exists());

    let hoy = chrono::Local::now().date_naive();
    let tenis = Movement::new(
        MovementType::Gasto,
        250_000,
        "Tenis".into(),
        hoy,
        MovementOrigin::Formulario,
    )
    .unwrap()
    .con_categoria(Some(CategoriaMovimiento::Ropa))
    .unwrap();
    s.save(tenis).unwrap();
    let guardado = s.query(None, None).unwrap();
    assert_eq!(guardado[0].categoria, Some(CategoriaMovimiento::Ropa));
}

#[test]
fn las_claves_nuevas_van_y_vuelven_por_el_dominio() {
    for clave in NUEVAS.iter().chain(VIEJAS.iter()) {
        let c = CategoriaMovimiento::parse(clave).unwrap();
        assert_eq!(c.as_str(), *clave);
    }
    assert!(CategoriaMovimiento::parse("zapatos").is_err());
}
