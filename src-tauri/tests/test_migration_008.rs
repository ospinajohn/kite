//! Migración 008 (categorías, S3): columna `movements.categoria` opcional
//! con CHECK de la lista. Idempotente, `user_version = 8`, sin pérdida de
//! datos: los movimientos de una base 7 quedan sin categoría.

use kite::models::CategoriaMovimiento;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use std::path::Path;
use tempfile::tempdir;

fn user_version(db: &Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn columnas(db: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn
        .prepare("SELECT name FROM pragma_table_info('movements')")
        .unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|x| x.unwrap())
        .collect()
}

/// Base 7 real: la tabla `movements` tal como la dejó la migración 004, con
/// dos movimientos guardados a mano.
fn base_7_con_movimientos(db: &Path) {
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
        );
        CREATE TABLE metas (
            id TEXT PRIMARY KEY,
            nombre TEXT NOT NULL CHECK(trim(nombre) != ''),
            monto_objetivo_centavos INTEGER NOT NULL CHECK(monto_objetivo_centavos > 0),
            fecha_objetivo TEXT,
            estado TEXT NOT NULL CHECK(estado IN ('activa','completada','cancelada')),
            creado_en TEXT NOT NULL,
            actualizado_en TEXT NOT NULL
        );
        INSERT INTO movements VALUES ('11111111-1111-4111-8111-111111111111', 'gasto', 45000,
            'Mercado', '2026-11-10', 'formulario', NULL, '2026-11-10T10:00:00-05:00', '2026-11-10T10:00:00-05:00');
        INSERT INTO movements VALUES ('22222222-2222-4222-8222-222222222222', 'ingreso', 3200000,
            'Nómina', '2026-11-15', 'mensaje', NULL, '2026-11-15T09:00:00-05:00', '2026-11-15T09:00:00-05:00');
        PRAGMA user_version = 7;
        "#,
    )
    .unwrap();
}

#[test]
fn base_7_sube_a_8_y_conserva_los_movimientos_sin_categoria() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7_con_movimientos(&db);
    let s = SqliteStorage::new(&db).unwrap();
    s.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert!(columnas(&db).contains(&"categoria".to_string()));

    let todos = s.query(None, None).unwrap();
    assert_eq!(todos.len(), 2);
    let mercado = todos.iter().find(|m| m.concepto == "Mercado").unwrap();
    assert_eq!(mercado.monto_centavos, 45_000);
    assert_eq!(mercado.categoria, None);
    let nomina = todos.iter().find(|m| m.concepto == "Nómina").unwrap();
    assert_eq!(nomina.monto_centavos, 3_200_000);
    assert_eq!(nomina.categoria, None);

    // Idempotente con otra conexión.
    s.migrate().unwrap();
    drop(s);
    let otra = SqliteStorage::new(&db).unwrap();
    otra.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert_eq!(
        columnas(&db).iter().filter(|c| *c == "categoria").count(),
        1
    );
    assert_eq!(otra.query(None, None).unwrap().len(), 2);
}

#[test]
fn instalacion_nueva_llega_a_8_con_la_columna() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let s = SqliteStorage::new(&db).unwrap();
    s.migrate().unwrap();
    s.migrate().unwrap();
    assert_eq!(user_version(&db), 11);
    assert!(columnas(&db).contains(&"categoria".to_string()));
}

#[test]
fn checks_de_base_rechazan_categorias_fuera_de_la_lista() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7_con_movimientos(&db);
    SqliteStorage::new(&db).unwrap().migrate().unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    let id = "11111111-1111-4111-8111-111111111111";
    for mala in ["comida", "Alimentación", ""] {
        let r = conn.execute(
            "UPDATE movements SET categoria = ?1 WHERE id = ?2",
            [mala, id],
        );
        assert!(r.is_err(), "categoria {mala:?} debía rechazarse");
    }
    for buena in [
        "alimentacion",
        "transporte",
        "vivienda",
        "ocio",
        "salud",
        "ingreso",
        "otro",
    ] {
        conn.execute(
            "UPDATE movements SET categoria = ?1 WHERE id = ?2",
            [buena, id],
        )
        .unwrap();
    }
    conn.execute("UPDATE movements SET categoria = NULL WHERE id = ?1", [id])
        .unwrap();
    let _ = CategoriaMovimiento::Otro;
}
