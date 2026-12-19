//! Migración 010 (lista de deseos, S6): tabla nueva `deseos` sin tocar las
//! existentes, `user_version = 10`, idempotente.

use kite::deseos::SqliteDeseosStorage;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;

fn uv(db: &Path) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn tablas(db: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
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

/// Base 9 con datos: movimientos, una tarjeta con una compra.
fn base_009(db: &Path) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(db).unwrap();
    tarjetas.migrate().unwrap();
    drop((movements, tarjetas));
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(
        r#"
        INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, creado_en, actualizado_en)
            VALUES ('m1', 'gasto', 330000, 'Almuerzo', '2026-11-28', 'formulario',
            '2026-11-28T10:00:00-05:00', '2026-11-28T10:00:00-05:00');
        INSERT INTO tarjetas (id, nombre, dia_corte, dia_vencimiento, cupo_centavos, cargo_fijo_mensual_centavos,
            activa, creado_en, actualizado_en, ultimos4, color, tono)
            VALUES ('11111111-1111-4111-8111-111111111111', 'Nu', 2, 22, 100000000, 0, 1,
            '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00', NULL, 'grafito', 'morado');
        INSERT INTO tarjeta_consumos VALUES ('c1', '11111111-1111-4111-8111-111111111111', 'Tenis',
            420000, '2026-11-10', 3, 150000, '2026-11-10T10:00:00-05:00', '2026-11-10T10:00:00-05:00');
        "#,
    )
    .unwrap();
}

fn migrar(db: &Path) -> SqliteDeseosStorage {
    let d = SqliteDeseosStorage::new(db).unwrap();
    d.migrate().unwrap();
    d
}

#[test]
fn base_009_sube_a_10_con_la_tabla_nueva_y_sin_tocar_el_resto() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009(&db);
    assert_eq!(uv(&db), 11);
    let antes: Vec<_> = tablas(&db);
    assert!(!antes.contains(&"deseos".to_string()));
    let datos_antes: Vec<_> = antes.iter().map(|t| volcado(&db, t)).collect();

    migrar(&db);
    assert_eq!(uv(&db), 11);
    let despues = tablas(&db);
    let mut esperado = antes.clone();
    esperado.push("deseos".into());
    esperado.sort();
    assert_eq!(despues, esperado, "solo se agrega la tabla deseos");
    for (t, datos) in antes.iter().zip(datos_antes) {
        assert_eq!(volcado(&db, t), datos, "la tabla {t} no cambia");
    }
    let conn = rusqlite::Connection::open(&db).unwrap();
    let ok: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ok, "ok");
}

#[test]
fn migrar_dos_veces_no_cambia_nada_ni_pierde_deseos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009(&db);
    let d = migrar(&db);
    kite::deseos::alta_deseo(&d, "Bici".into(), Some(100), None).unwrap();
    drop(d);
    migrar(&db);
    migrar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db, "deseos").len(), 1);
}

#[test]
fn una_base_ya_en_una_version_mayor_no_baja() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009(&db);
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("PRAGMA user_version = 11;")
        .unwrap();
    migrar(&db);
    assert_eq!(uv(&db), 11);
}

#[test]
fn la_tabla_rechaza_datos_invalidos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009(&db);
    migrar(&db);
    let conn = rusqlite::Connection::open(&db).unwrap();
    let insertar = |nombre: &str, precio: Option<i64>, estado: &str| {
        conn.execute(
            "INSERT INTO deseos (id, nombre, precio_centavos, nota, orden, estado, creado_en, actualizado_en)
             VALUES (lower(hex(randomblob(16))), ?1, ?2, NULL, 1, ?3, '2026-12-06T10:00:00-05:00', '2026-12-06T10:00:00-05:00')",
            rusqlite::params![nombre, precio, estado],
        )
    };
    assert!(insertar("  ", None, "activo").is_err(), "nombre vacío");
    assert!(insertar("Bici", Some(0), "activo").is_err(), "precio cero");
    assert!(
        insertar("Bici", None, "urgente").is_err(),
        "estado desconocido"
    );
    assert!(insertar("Bici", None, "activo").is_ok());
}
