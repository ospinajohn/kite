//! Probes del verificador independiente para la migración 010 (deseos, S1-S3,
//! S5, S6): arranque completo sobre una base 9 con datos en todas las tablas,
//! re-arranques, estados a medias, versiones mayores, CHECK, orden y cierres.

use chrono::{Local, NaiveDate, TimeZone};
use kite::compromisos::sqlite_impl::SqliteCompromisosStorage;
use kite::compromisos::CompromisosPort;
use kite::config::{ConfigPort, SqliteConfigStorage};
use kite::deseos::{
    alta_deseo, cerrar_deseo, editar_deseo, eliminar_deseo, listar_deseos, mover_deseo,
    DeseosError, DeseosPort, Direccion, SalidaDeseo, SqliteDeseosStorage,
};
use kite::gastos_programados::{GastosProgramadosPort, SqliteGastosProgramadosStorage};
use kite::metas::{MetasPort, SqliteMetasStorage};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

const TARJETA: &str = "11111111-1111-4111-8111-111111111111";

fn uv(db: &Path) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

/// Cadena de arranque hasta 009, en el orden de `AppState::new`.
fn arranque_009(db: &Path) {
    SqliteStorage::new(db).unwrap().migrate().unwrap();
    SqliteCompromisosStorage::new(db)
        .unwrap()
        .migrate()
        .unwrap();
    SqliteConfigStorage::new(db).unwrap().migrate().unwrap();
    SqliteMetasStorage::new(db).unwrap().migrate().unwrap();
    SqliteGastosProgramadosStorage::new(db)
        .unwrap()
        .migrate()
        .unwrap();
    SqliteTarjetasStorage::new(db).unwrap().migrate().unwrap();
}

/// Arranque completo (incluye 010), como `AppState::new`.
fn arranque_completo(db: &Path) -> SqliteDeseosStorage {
    arranque_009(db);
    let d = SqliteDeseosStorage::new(db).unwrap();
    d.migrate().unwrap();
    d
}

/// Base 9 realista: filas en todas las tablas de la plata.
fn base_009_completa(db: &Path) {
    arranque_009(db);
    assert_eq!(uv(db), 11);
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute_batch(&format!(
        r#"
        PRAGMA foreign_keys = ON;
        INSERT INTO metas VALUES ('meta1', 'Viaje', 500000000, '2027-06-30', 'activa',
            '2026-10-01T10:00:00-05:00', '2026-10-01T10:00:00-05:00');
        INSERT INTO movements (id, tipo, monto_centavos, concepto, fecha, origen, meta_id, creado_en, actualizado_en, categoria) VALUES
            ('m1', 'ingreso', 300000000, 'Sueldo', '2026-11-15', 'formulario', NULL, '2026-11-15T09:00:00-05:00', '2026-11-15T09:00:00-05:00', 'ingreso'),
            ('m2', 'gasto', 330000, 'Almuerzo', '2026-11-28', 'mensaje', NULL, '2026-11-28T10:00:00-05:00', '2026-11-28T10:00:00-05:00', 'alimentacion'),
            ('m3', 'aporte', 20000000, 'Ahorro viaje', '2026-11-29', 'formulario', 'meta1', '2026-11-29T10:00:00-05:00', '2026-11-29T10:00:00-05:00', NULL),
            ('m4', 'gasto', 8000000, 'Arriendo', '2026-11-30', 'formulario', NULL, '2026-11-30T10:00:00-05:00', '2026-11-30T10:00:00-05:00', 'vivienda'),
            ('m5', 'gasto', 25000000, 'Pago tarjeta', '2026-11-22', 'formulario', NULL, '2026-11-22T10:00:00-05:00', '2026-11-22T10:00:00-05:00', 'otro');
        INSERT INTO compromisos (id, concepto, monto_centavos, frecuencia, dia_mes, quincena, duracion_tipo,
            fecha_fin, cuotas_total, cuotas_confirmadas, estado, creado_en, actualizado_en) VALUES
            ('k1', 'Arriendo', 8000000, 'mensual', 30, NULL, 'indefinido', NULL, NULL, 0, 'activo',
             '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00');
        INSERT INTO compromisos_pagos VALUES ('kp1', 'k1', '2026-11', 'm4', 8000000, '2026-11-30');
        INSERT INTO configuracion VALUES ('dia_pago', '15');
        INSERT INTO gastos_programados VALUES ('g1', 'SOAT', 50000000, '2027-01-10', 'pendiente', NULL,
            '2026-11-01T10:00:00-05:00', '2026-11-01T10:00:00-05:00');
        INSERT INTO tarjetas (id, nombre, dia_corte, dia_vencimiento, cupo_centavos, cargo_fijo_mensual_centavos,
            activa, creado_en, actualizado_en, ultimos4, color, tono)
            VALUES ('{TARJETA}', 'Nu', 2, 22, 100000000, 0, 1,
            '2026-09-01T10:00:00-05:00', '2026-09-01T10:00:00-05:00', '1234', 'grafito', 'morado');
        INSERT INTO tarjeta_consumos VALUES ('c1', '{TARJETA}', 'Tenis',
            420000, '2026-11-10', 3, 140000, '2026-11-10T10:00:00-05:00', '2026-11-10T10:00:00-05:00');
        INSERT INTO tarjeta_pagos VALUES ('tp1', '{TARJETA}', '2026-11', 25000000, 25000000, 0, '2026-11-22', 'm5',
            '2026-11-22T10:00:00-05:00');
        "#
    ))
    .unwrap();
}

/// Esquema completo (sqlite_master) sin lo de deseos.
fn esquema_sin_deseos(db: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    let mut st = conn
        .prepare(
            "SELECT type || '|' || name || '|' || tbl_name || '|' || IFNULL(sql, '') FROM sqlite_master
             WHERE tbl_name <> 'deseos' ORDER BY type, name",
        )
        .unwrap();
    st.query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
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

/// Todas las tablas que no son deseos, con sus filas.
fn datos_sin_deseos(db: &Path) -> Vec<(String, Vec<String>)> {
    tablas(db)
        .into_iter()
        .filter(|t| t != "deseos")
        .map(|t| {
            let v = volcado(db, &t);
            (t, v)
        })
        .collect()
}

fn chequeos_ok(db: &Path) {
    let conn = rusqlite::Connection::open(db).unwrap();
    let ok: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ok, "ok");
    let fk: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk, 0, "sin claves foráneas rotas");
}

// --- S6: migración ---

#[test]
fn arranque_completo_sobre_base_9_con_datos_solo_agrega_deseos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    let esquema = esquema_sin_deseos(&db);
    let datos = datos_sin_deseos(&db);
    assert!(datos.iter().all(|(t, _)| t != "deseos"));
    assert!(
        datos.iter().filter(|(_, f)| !f.is_empty()).count() >= 9,
        "base con datos reales"
    );

    arranque_completo(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(
        esquema_sin_deseos(&db),
        esquema,
        "ningún esquema previo cambia"
    );
    assert_eq!(datos_sin_deseos(&db), datos, "ninguna fila previa cambia");
    assert!(tablas(&db).contains(&"deseos".to_string()));
    chequeos_ok(&db);
}

#[test]
fn segundo_y_tercer_arranque_en_version_10_no_cambian_nada() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    let d = arranque_completo(&db);
    alta_deseo(
        &d,
        "Bici".into(),
        Some(150_000_000),
        Some("https://x".into()),
    )
    .unwrap();
    alta_deseo(&d, "Libro".into(), None, None).unwrap();
    drop(d);
    let esquema = esquema_sin_deseos(&db);
    let datos = datos_sin_deseos(&db);
    let deseos = volcado(&db, "deseos");

    arranque_completo(&db);
    arranque_completo(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(esquema_sin_deseos(&db), esquema);
    assert_eq!(datos_sin_deseos(&db), datos);
    assert_eq!(volcado(&db, "deseos"), deseos);
    chequeos_ok(&db);
}

#[test]
fn estado_a_medias_tabla_creada_y_version_9_termina_en_10_sin_perder_filas() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    let d = SqliteDeseosStorage::new(&db).unwrap();
    d.migrate().unwrap();
    alta_deseo(&d, "Bici".into(), Some(100), None).unwrap();
    drop(d);
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("PRAGMA user_version = 9; DROP INDEX idx_deseos_estado_orden;")
        .unwrap();
    let deseos = volcado(&db, "deseos");

    arranque_completo(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db, "deseos"), deseos);
    let indice: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_deseos_estado_orden'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(indice, 1, "el índice faltante se recrea");
}

#[test]
fn varias_conexiones_migrando_a_la_vez_quedan_en_10() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    let a = SqliteDeseosStorage::new(&db).unwrap();
    let b = SqliteDeseosStorage::new(&db).unwrap();
    a.migrate().unwrap();
    b.migrate().unwrap();
    alta_deseo(&a, "Uno".into(), None, None).unwrap();
    alta_deseo(&b, "Dos".into(), None, None).unwrap();
    assert_eq!(uv(&db), 11);
    let lista = listar_deseos(&a, Local::now().date_naive()).unwrap();
    let ordenes: Vec<i64> = lista.deseos.iter().map(|v| v.deseo.orden).collect();
    assert_eq!(ordenes, vec![1, 2]);
}

#[test]
fn version_mayor_no_baja_en_el_arranque_completo() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("PRAGMA user_version = 12;")
        .unwrap();
    let datos = datos_sin_deseos(&db);
    arranque_completo(&db);
    assert_eq!(uv(&db), 12);
    assert_eq!(datos_sin_deseos(&db), datos);
}

#[test]
fn check_de_la_tabla_rechaza_cada_valor_invalido_y_no_escribe() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    arranque_completo(&db);
    let conn = rusqlite::Connection::open(&db).unwrap();
    let ins = |id: &str,
               nombre: Option<&str>,
               precio: Option<i64>,
               estado: Option<&str>,
               orden: Option<i64>| {
        conn.execute(
            "INSERT INTO deseos (id, nombre, precio_centavos, nota, orden, estado, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, '2026-12-06T10:00:00-05:00', '2026-12-06T10:00:00-05:00')",
            rusqlite::params![id, nombre, precio, orden, estado],
        )
    };
    assert!(ins("a", Some(""), None, Some("activo"), Some(1)).is_err());
    assert!(ins("b", Some("   "), None, Some("activo"), Some(1)).is_err());
    assert!(ins("c", None, None, Some("activo"), Some(1)).is_err());
    assert!(ins("d", Some("X"), Some(0), Some("activo"), Some(1)).is_err());
    assert!(ins("e", Some("X"), Some(-5), Some("activo"), Some(1)).is_err());
    assert!(ins("f", Some("X"), None, Some("ACTIVO"), Some(1)).is_err());
    assert!(ins("g", Some("X"), None, None, Some(1)).is_err());
    assert!(ins("h", Some("X"), None, Some("activo"), None).is_err());
    assert_eq!(volcado(&db, "deseos").len(), 0);
    for estado in ["activo", "meta", "programado", "descartado"] {
        assert!(ins(estado, Some("X"), Some(1), Some(estado), Some(1)).is_ok());
    }
}

// --- S1: alta y edición ---

#[test]
fn alta_valida_nombre_y_precio_y_no_escribe_si_falla() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let d = arranque_completo(&db);
    assert!(alta_deseo(&d, "  ".into(), None, None).is_err());
    assert!(alta_deseo(&d, "Bici".into(), Some(0), None).is_err());
    assert!(alta_deseo(&d, "Bici".into(), Some(-1), None).is_err());
    assert_eq!(volcado(&db, "deseos").len(), 0);
    let x = alta_deseo(&d, "  Bici  ".into(), None, Some("   ".into())).unwrap();
    assert_eq!(x.nombre, "Bici");
    assert_eq!(x.precio_centavos, None);
    assert_eq!(x.nota, None);
    let antes = volcado(&db, "deseos");
    assert!(editar_deseo(&d, x.id, "".into(), None, None).is_err());
    assert!(editar_deseo(&d, Uuid::new_v4(), "Y".into(), None, None).is_err());
    assert_eq!(
        volcado(&db, "deseos"),
        antes,
        "edición rechazada no escribe"
    );
}

// --- S2: días en la lista ---

#[test]
fn dias_en_lista_cuenta_desde_el_alta() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let d = arranque_completo(&db);
    let x = alta_deseo(&d, "Bici".into(), None, None).unwrap();
    let hoy = x.creado_en.date_naive();
    let lista = listar_deseos(&d, hoy + chrono::Duration::days(23)).unwrap();
    assert_eq!(lista.deseos[0].dias_en_lista, 23);
    let lista = listar_deseos(&d, hoy).unwrap();
    assert_eq!(lista.deseos[0].dias_en_lista, 0);
}

// --- S5: orden manual ---

fn ids_en_orden(d: &SqliteDeseosStorage) -> Vec<Uuid> {
    d.listar_activos()
        .unwrap()
        .into_iter()
        .map(|x| x.id)
        .collect()
}

#[test]
fn mover_es_una_permutacion_sin_perder_ni_duplicar_y_salta_los_cerrados() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let d = arranque_completo(&db);
    let ids: Vec<Uuid> = (0..5)
        .map(|i| alta_deseo(&d, format!("D{i}"), None, None).unwrap().id)
        .collect();
    // Cerrar el del medio: mover salta por encima del cerrado.
    cerrar_deseo(&d, ids[2], SalidaDeseo::Meta, Local::now()).unwrap();
    mover_deseo(&d, ids[3], Direccion::Arriba).unwrap();
    assert_eq!(ids_en_orden(&d), vec![ids[0], ids[3], ids[1], ids[4]]);
    // Bordes: subir el primero y bajar el último no cambian nada.
    let antes = volcado(&db, "deseos");
    mover_deseo(&d, ids[0], Direccion::Arriba).unwrap();
    mover_deseo(&d, ids[4], Direccion::Abajo).unwrap();
    assert_eq!(volcado(&db, "deseos"), antes);
    // Mover un cerrado o uno inexistente falla sin escribir.
    assert!(matches!(
        mover_deseo(&d, ids[2], Direccion::Arriba),
        Err(DeseosError::Cerrado(_))
    ));
    assert!(matches!(
        mover_deseo(&d, Uuid::new_v4(), Direccion::Abajo),
        Err(DeseosError::NotFound(_))
    ));
    assert_eq!(volcado(&db, "deseos"), antes);
    // Muchos movimientos: siempre la misma colección, órdenes distintos.
    let pasos = [
        (1, Direccion::Abajo),
        (4, Direccion::Arriba),
        (0, Direccion::Abajo),
        (3, Direccion::Arriba),
        (4, Direccion::Arriba),
        (1, Direccion::Abajo),
        (0, Direccion::Abajo),
    ];
    for (i, dir_) in pasos {
        mover_deseo(&d, ids[i], dir_).unwrap();
        let activos = d.listar_activos().unwrap();
        let mut vistos: Vec<Uuid> = activos.iter().map(|x| x.id).collect();
        vistos.sort();
        let mut esperado = vec![ids[0], ids[1], ids[3], ids[4]];
        esperado.sort();
        assert_eq!(vistos, esperado);
        let conn = rusqlite::Connection::open(&db).unwrap();
        let distintos: i64 = conn
            .query_row("SELECT COUNT(DISTINCT orden) FROM deseos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(distintos, 5, "órdenes únicos entre todas las filas");
    }
    // Alta nueva va al final aunque haya cerrados con orden alto.
    let nuevo = alta_deseo(&d, "Nuevo".into(), None, None).unwrap();
    assert_eq!(*ids_en_orden(&d).last().unwrap(), nuevo.id);
}

// --- S3: salidas, eliminar, descartado del año ---

#[test]
fn cerrar_y_eliminar_solo_tocan_la_fila_indicada() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_009_completa(&db);
    let d = arranque_completo(&db);
    let a = alta_deseo(&d, "A".into(), Some(100), None).unwrap();
    let b = alta_deseo(&d, "B".into(), Some(200), None).unwrap();
    let c = alta_deseo(&d, "C".into(), Some(300), None).unwrap();
    let plata = datos_sin_deseos(&db);
    let fila = |id: Uuid| {
        rusqlite::Connection::open(&db)
            .unwrap()
            .query_row(
                "SELECT nombre || '|' || IFNULL(precio_centavos, '') || '|' || orden || '|' || estado
                 || '|' || creado_en || '|' || actualizado_en || '|' || IFNULL(cerrado_en, '')
                 FROM deseos WHERE id = ?1",
                [id.to_string()],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
    };
    let (fa, fc) = (fila(a.id), fila(c.id));
    cerrar_deseo(&d, b.id, SalidaDeseo::Descartado, Local::now()).unwrap();
    assert_eq!((fila(a.id), fila(c.id)), (fa.clone(), fc.clone()));
    // Cerrar de nuevo falla y no escribe.
    let antes = volcado(&db, "deseos");
    assert!(matches!(
        cerrar_deseo(&d, b.id, SalidaDeseo::Meta, Local::now()),
        Err(DeseosError::Cerrado(_))
    ));
    assert!(editar_deseo(&d, b.id, "Z".into(), None, None).is_err());
    assert_eq!(volcado(&db, "deseos"), antes);
    eliminar_deseo(&d, a.id).unwrap();
    assert_eq!(volcado(&db, "deseos").len(), 2);
    assert_eq!(fila(c.id), fc);
    let antes = volcado(&db, "deseos");
    assert!(matches!(
        eliminar_deseo(&d, a.id),
        Err(DeseosError::NotFound(_))
    ));
    assert_eq!(volcado(&db, "deseos"), antes);
    assert_eq!(ids_en_orden(&d), vec![c.id]);
    // S4: nada de esto toca las tablas de la plata.
    assert_eq!(datos_sin_deseos(&db), plata);
}

#[test]
fn descartado_del_anio_suma_solo_descartados_de_ese_anio() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let d = arranque_completo(&db);
    let mk = |n: &str, p: Option<i64>| alta_deseo(&d, n.into(), p, None).unwrap().id;
    let dic = Local.with_ymd_and_hms(2026, 12, 31, 23, 30, 0).unwrap();
    let ene = Local.with_ymd_and_hms(2027, 1, 1, 0, 30, 0).unwrap();
    cerrar_deseo(&d, mk("a", Some(40_000_000)), SalidaDeseo::Descartado, dic).unwrap();
    cerrar_deseo(&d, mk("b", Some(28_000_000)), SalidaDeseo::Descartado, dic).unwrap();
    cerrar_deseo(&d, mk("c", None), SalidaDeseo::Descartado, dic).unwrap();
    cerrar_deseo(&d, mk("d", Some(999)), SalidaDeseo::Meta, dic).unwrap();
    cerrar_deseo(&d, mk("e", Some(999)), SalidaDeseo::Programado, dic).unwrap();
    cerrar_deseo(&d, mk("f", Some(5)), SalidaDeseo::Descartado, ene).unwrap();
    let g = mk("g", Some(777));
    eliminar_deseo(&d, g).unwrap();
    mk("h", Some(123)); // activo: no suma
    let r26 = listar_deseos(&d, NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()).unwrap();
    assert_eq!(r26.descartado_este_anio_centavos, 68_000_000);
    assert_eq!(
        r26.deseos.len(),
        1,
        "convertidos y descartados salen de la lista"
    );
    let r27 = listar_deseos(&d, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()).unwrap();
    assert_eq!(r27.descartado_este_anio_centavos, 5);
}
