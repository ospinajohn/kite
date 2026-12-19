//! Independent probes for migration 009 (colores-tarjeta, T1, S2-S4).
//! The v8 schema below is the exact `sqlite_master` SQL produced by the
//! baseline startup (6dae8e3, AppState::new order), so the upgrade runs on a
//! faithful v8 database, not on one created by the new code.

use kite::compromisos::port::CompromisosPort;
use kite::config::ConfigPort;
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::metas::port::MetasPort;
use kite::models::{ColorTarjeta, Tarjeta};
use kite::storage::port::StoragePort;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

const T_GRAFITO: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const T_AZUL: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const T_PORCELANA: &str = "aaaaaaaa-0000-4000-8000-000000000003";
const T_INACTIVA: &str = "aaaaaaaa-0000-4000-8000-000000000004";

const TODOS: [ColorTarjeta; 12] = [
    ColorTarjeta::Grafito,
    ColorTarjeta::Azul,
    ColorTarjeta::Porcelana,
    ColorTarjeta::Morado,
    ColorTarjeta::Rojo,
    ColorTarjeta::Verde,
    ColorTarjeta::Marino,
    ColorTarjeta::Negro,
    ColorTarjeta::Dorado,
    ColorTarjeta::Plateado,
    ColorTarjeta::Naranja,
    ColorTarjeta::Fucsia,
];

/// Exact v8 DDL as left by the baseline startup (captured from 6dae8e3).
const V8_SCHEMA: &str = r#"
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
CREATE TABLE compromisos (
    id TEXT PRIMARY KEY,
    concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    frecuencia TEXT NOT NULL CHECK(frecuencia IN ('mensual','quincenal')),
    dia_mes INTEGER CHECK(dia_mes IS NULL OR (dia_mes BETWEEN 1 AND 31)),
    quincena TEXT CHECK(quincena IS NULL OR quincena IN ('primera','segunda')),
    duracion_tipo TEXT NOT NULL CHECK(duracion_tipo IN ('indefinido','fecha_fin','cuotas')),
    fecha_fin TEXT,
    cuotas_total INTEGER CHECK(cuotas_total IS NULL OR cuotas_total >= 1),
    cuotas_confirmadas INTEGER NOT NULL DEFAULT 0 CHECK(cuotas_confirmadas >= 0),
    estado TEXT NOT NULL DEFAULT 'activo' CHECK(estado IN ('activo','pausado')),
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL,
    CHECK(
        (duracion_tipo = 'indefinido' AND fecha_fin IS NULL AND cuotas_total IS NULL)
        OR (duracion_tipo = 'fecha_fin' AND fecha_fin IS NOT NULL AND cuotas_total IS NULL)
        OR (duracion_tipo = 'cuotas' AND fecha_fin IS NULL AND cuotas_total IS NOT NULL)
    ),
    CHECK(
        (frecuencia = 'mensual' AND dia_mes IS NOT NULL AND quincena IS NULL)
        OR (frecuencia = 'quincenal' AND dia_mes IS NULL AND quincena IS NOT NULL)
    )
);
CREATE INDEX idx_compromisos_estado ON compromisos(estado, concepto);
CREATE TABLE compromisos_pagos (
    id TEXT PRIMARY KEY,
    compromiso_id TEXT NOT NULL REFERENCES compromisos(id) ON DELETE CASCADE,
    periodo_key TEXT NOT NULL,
    movimiento_id TEXT NOT NULL REFERENCES movements(id),
    monto_pagado INTEGER NOT NULL CHECK(monto_pagado > 0),
    fecha_pago TEXT NOT NULL,
    UNIQUE(compromiso_id, periodo_key)
);
CREATE INDEX idx_pagos_compromiso ON compromisos_pagos(compromiso_id, fecha_pago);
CREATE TABLE configuracion (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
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
CREATE TABLE gastos_programados (
    id TEXT PRIMARY KEY,
    concepto TEXT NOT NULL CHECK(length(trim(concepto)) > 0),
    monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
    fecha TEXT NOT NULL,
    estado TEXT NOT NULL CHECK(estado IN ('pendiente','confirmado','descartado')),
    movimiento_id TEXT NULL REFERENCES movements(id) ON DELETE SET NULL,
    creado_en TEXT NOT NULL,
    actualizado_en TEXT NOT NULL
);
CREATE INDEX idx_gastos_programados_estado_fecha ON gastos_programados(estado, fecha);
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
CREATE INDEX idx_consumos_tarjeta ON tarjeta_consumos(tarjeta_id, fecha);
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
"#;

fn seed_sql() -> String {
    format!(
        r#"
    INSERT INTO tarjetas VALUES ('{T_GRAFITO}','Grafito',13,28,500000,1200,1,'2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00','1111','grafito');
    INSERT INTO tarjetas VALUES ('{T_AZUL}','Azul',13,28,NULL,0,1,'2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00',NULL,'azul');
    INSERT INTO tarjetas VALUES ('{T_PORCELANA}','Porcelana',5,20,900000,0,1,'2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00','9999','porcelana');
    INSERT INTO tarjetas VALUES ('{T_INACTIVA}','Vieja',1,15,NULL,0,0,'2025-01-01T10:00:00-05:00','2025-01-01T10:00:00-05:00',NULL,'azul');
    INSERT INTO metas VALUES ('bbbbbbbb-0000-4000-8000-000000000017','Viaje',1000000,'2027-06-01','activa','2026-01-01T00:00:00-05:00','2026-01-01T00:00:00-05:00');
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000007','ingreso',5000000,'Sueldo','2026-11-01','formulario',NULL,'2026-11-01T08:00:00-05:00','2026-11-01T08:00:00-05:00','ingreso');
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000008','aporte',100000,'Ahorro viaje','2026-11-02','mensaje','bbbbbbbb-0000-4000-8000-000000000017','2026-11-02T08:00:00-05:00','2026-11-02T08:00:00-05:00',NULL);
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000009','gasto',330000,'Pago resumen','2026-11-28','formulario',NULL,'2026-11-28T10:00:00-05:00','2026-11-28T10:00:00-05:00','otro');
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000010','gasto',50000,'Pago resumen','2026-11-20','formulario',NULL,'2026-11-20T10:00:00-05:00','2026-11-20T10:00:00-05:00',NULL);
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000011','gasto',80000,'Arriendo','2026-11-05','formulario',NULL,'2026-11-05T10:00:00-05:00','2026-11-05T10:00:00-05:00','vivienda');
    INSERT INTO movements VALUES ('bbbbbbbb-0000-4000-8000-000000000012','gasto',20000,'Netflix','2026-11-07','formulario',NULL,'2026-11-07T10:00:00-05:00','2026-11-07T10:00:00-05:00','ocio');
    INSERT INTO tarjeta_consumos VALUES ('bbbbbbbb-0000-4000-8000-000000000001','{T_GRAFITO}','Tenis',420000,'2026-11-10',3,140000,'2026-11-10T10:00:00-05:00','2026-11-10T10:00:00-05:00');
    INSERT INTO tarjeta_consumos VALUES ('bbbbbbbb-0000-4000-8000-000000000002','{T_AZUL}','Mercado',90000,'2026-11-11',1,90000,'2026-11-11T10:00:00-05:00','2026-11-11T10:00:00-05:00');
    INSERT INTO tarjeta_consumos VALUES ('bbbbbbbb-0000-4000-8000-000000000003','{T_PORCELANA}','Ropa',300000,'2026-10-11',6,50000,'2026-10-11T10:00:00-05:00','2026-10-11T10:00:00-05:00');
    INSERT INTO tarjeta_consumos VALUES ('bbbbbbbb-0000-4000-8000-000000000004','{T_INACTIVA}','Viejo',10000,'2025-10-11',1,10000,'2025-10-11T10:00:00-05:00','2025-10-11T10:00:00-05:00');
    INSERT INTO tarjeta_pagos VALUES ('bbbbbbbb-0000-4000-8000-000000000005','{T_GRAFITO}','2026-10',330000,330000,0,'2026-11-28','bbbbbbbb-0000-4000-8000-000000000009','2026-11-28T10:00:00-05:00');
    INSERT INTO tarjeta_pagos VALUES ('bbbbbbbb-0000-4000-8000-000000000006','{T_PORCELANA}','2026-10',100000,50000,50000,'2026-11-20','bbbbbbbb-0000-4000-8000-000000000010','2026-11-20T10:00:00-05:00');
    INSERT INTO compromisos (id,concepto,monto_centavos,frecuencia,dia_mes,quincena,duracion_tipo,fecha_fin,cuotas_total,cuotas_confirmadas,estado,creado_en,actualizado_en)
        VALUES ('bbbbbbbb-0000-4000-8000-000000000013','Arriendo',80000,'mensual',5,NULL,'indefinido',NULL,NULL,1,'activo','2026-01-01T00:00:00-05:00','2026-01-01T00:00:00-05:00');
    INSERT INTO compromisos_pagos VALUES ('bbbbbbbb-0000-4000-8000-000000000014','bbbbbbbb-0000-4000-8000-000000000013','2026-11','bbbbbbbb-0000-4000-8000-000000000011',80000,'2026-11-05');
    INSERT INTO gastos_programados VALUES ('bbbbbbbb-0000-4000-8000-000000000015','Netflix',20000,'2026-11-07','confirmado','bbbbbbbb-0000-4000-8000-000000000012','2026-11-01T00:00:00-05:00','2026-11-07T00:00:00-05:00');
    INSERT INTO gastos_programados VALUES ('bbbbbbbb-0000-4000-8000-000000000016','Gym',90000,'2026-12-20','pendiente',NULL,'2026-11-01T00:00:00-05:00','2026-11-01T00:00:00-05:00');
    INSERT INTO configuracion VALUES ('probe_clave','probe_valor');
    "#
    )
}

fn base_v8(db: &Path) {
    let conn = Connection::open(db).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    conn.execute_batch(V8_SCHEMA).unwrap();
    conn.execute_batch(&seed_sql()).unwrap();
    conn.execute_batch("PRAGMA user_version = 8;").unwrap();
}

/// Full startup in AppState::new order (storage, compromisos, config, metas,
/// gastos_programados, tarjetas).
fn arrancar(db: &Path) -> SqliteTarjetasStorage {
    let s = kite::storage::sqlite_impl::SqliteStorage::new(db).unwrap();
    s.migrate().unwrap();
    let c = kite::compromisos::sqlite_impl::SqliteCompromisosStorage::new(db).unwrap();
    c.migrate().unwrap();
    let cf = kite::config::SqliteConfigStorage::new(db).unwrap();
    cf.migrate().unwrap();
    let m = kite::metas::sqlite_impl::SqliteMetasStorage::new(db).unwrap();
    m.migrate().unwrap();
    let g = kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage::new(db).unwrap();
    g.migrate().unwrap();
    let t = SqliteTarjetasStorage::new(db).unwrap();
    t.migrate().unwrap();
    t
}

fn uv(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn columnas(conn: &Connection, tabla: &str) -> Vec<String> {
    let mut st = conn
        .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
        .unwrap();
    st.query_map([tabla], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Every table -> every row as quoted values of the given columns, by rowid.
fn volcado(
    conn: &Connection,
    solo_cols: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for (tabla, cols) in solo_cols {
        let expr = cols
            .iter()
            .map(|c| format!("quote(\"{c}\")"))
            .collect::<Vec<_>>()
            .join(" || '|' || ");
        let mut st = conn
            .prepare(&format!("SELECT {expr} FROM \"{tabla}\" ORDER BY rowid"))
            .unwrap();
        let filas: Vec<String> = st
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        out.insert(tabla.clone(), filas);
    }
    out
}

fn esquema(conn: &Connection) -> BTreeMap<String, Vec<String>> {
    let mut st = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap();
    let tablas: Vec<String> = st
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    tablas
        .into_iter()
        .map(|t| {
            let c = columnas(conn, &t);
            (t, c)
        })
        .collect()
}

fn ddl(conn: &Connection) -> BTreeMap<String, Option<String>> {
    let mut st = conn.prepare("SELECT name, sql FROM sqlite_master").unwrap();
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn tono(conn: &Connection, id: &str) -> (String, String) {
    conn.query_row(
        "SELECT color, tono FROM tarjetas WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn salud(conn: &Connection) {
    let fk: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk, 0, "foreign_key_check not empty");
    let ok: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ok, "ok");
}

/// Upgrades `db` (a v8 file) and checks every pre-existing table/column is
/// byte-identical, `tono` mirrors the old color, and nothing cascaded away.
fn verificar_subida(db: &Path) {
    let antes = Connection::open(db).unwrap();
    assert_eq!(uv(&antes), 8);
    let cols_antes = esquema(&antes);
    let datos_antes = volcado(&antes, &cols_antes);
    let ddl_antes = ddl(&antes);
    let colores_antes: Vec<(String, String)> = {
        let mut st = antes
            .prepare("SELECT id, color FROM tarjetas ORDER BY id")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    drop(antes);

    let t = arrancar(db);
    let conn = Connection::open(db).unwrap();
    assert_eq!(uv(&conn), 11);
    // Same pre-existing data, column by column, row by row.
    assert_eq!(volcado(&conn, &cols_antes), datos_antes);
    // Same set of tables; tarjetas only gained `tono` at the end.
    let cols_despues = esquema(&conn);
    assert_eq!(
        cols_despues.keys().collect::<Vec<_>>(),
        cols_antes.keys().collect::<Vec<_>>()
    );
    for (tabla, cols) in &cols_antes {
        let mut esperado = cols.clone();
        if tabla == "tarjetas" {
            esperado.push("tono".into());
        }
        assert_eq!(&cols_despues[tabla], &esperado, "columns of {tabla}");
    }
    // DDL of every other object untouched.
    let ddl_despues = ddl(&conn);
    for (nombre, sql) in &ddl_antes {
        if nombre != "tarjetas" {
            assert_eq!(ddl_despues.get(nombre), Some(sql), "ddl of {nombre}");
        }
    }
    for (id, color) in &colores_antes {
        assert_eq!(&tono(&conn, id).1, color, "tono of {id}");
        let leida = t
            .get_tarjeta(Uuid::parse_str(id).unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(leida.color.as_str(), color);
    }
    salud(&conn);
}

#[test]
fn v8_real_sube_a_9_sin_tocar_nada_mas() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_v8(&db);
    verificar_subida(&db);
}

/// Same check on a v8 file built by the baseline binary itself, when the
/// verifier provides one (`PROBE_V8_DB`). Copied first; the original stays.
#[test]
fn v8_externa_de_la_base_anterior() {
    let Ok(origen) = std::env::var("PROBE_V8_DB") else {
        return;
    };
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    std::fs::copy(origen, &db).unwrap();
    verificar_subida(&db);
}

#[test]
fn arranques_repetidos_y_segunda_conexion_no_pisan_tono() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_v8(&db);
    let t = arrancar(&db);
    let id = Uuid::parse_str(T_AZUL).unwrap();
    let mut x = t.get_tarjeta(id).unwrap().unwrap();
    x.color = ColorTarjeta::Morado;
    t.update_tarjeta(x).unwrap();
    // Second connection open while the first is alive.
    let t2 = arrancar(&db);
    drop(t);
    for _ in 0..3 {
        drop(arrancar(&db));
    }
    let conn = Connection::open(&db).unwrap();
    assert_eq!(uv(&conn), 11);
    assert_eq!(tono(&conn, T_AZUL), ("grafito".into(), "morado".into()));
    assert_eq!(
        t2.get_tarjeta(id).unwrap().unwrap().color,
        ColorTarjeta::Morado
    );
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('tarjetas') WHERE name = 'tono'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
    salud(&conn);
}

#[test]
fn tono_presente_con_version_8_sube_a_9_sin_cambiar_datos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_v8(&db);
    {
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "ALTER TABLE tarjetas ADD COLUMN tono TEXT NOT NULL DEFAULT 'grafito' \
             CHECK(tono IN ('grafito', 'azul', 'porcelana', 'morado', 'rojo', 'verde', 'marino', 'negro', 'dorado', 'plateado', 'naranja', 'fucsia'));",
        )
        .unwrap();
        // A tono already diverging from color must survive.
        conn.execute(
            "UPDATE tarjetas SET tono = 'fucsia' WHERE id = ?1",
            [T_GRAFITO],
        )
        .unwrap();
        assert_eq!(uv(&conn), 8);
    }
    let antes = {
        let conn = Connection::open(&db).unwrap();
        let cols = esquema(&conn);
        (volcado(&conn, &cols), cols)
    };
    drop(arrancar(&db));
    let conn = Connection::open(&db).unwrap();
    assert_eq!(uv(&conn), 11);
    assert_eq!(volcado(&conn, &antes.1), antes.0);
    assert_eq!(tono(&conn, T_GRAFITO).1, "fucsia");
    salud(&conn);
}

fn legado(c: ColorTarjeta) -> &'static str {
    match c {
        ColorTarjeta::Azul => "azul",
        ColorTarjeta::Porcelana => "porcelana",
        _ => "grafito",
    }
}

#[test]
fn todos_los_colores_se_escriben_y_leen_por_alta_y_edicion() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_v8(&db);
    let t = arrancar(&db);
    let conn = Connection::open(&db).unwrap();
    for c in TODOS {
        // Insert path.
        let mut x = Tarjeta::new(format!("T {}", c.as_str()), 10, 25, None, None).unwrap();
        x.color = c;
        let id = t.save_tarjeta(x).unwrap().id;
        assert_eq!(
            tono(&conn, &id.to_string()),
            (legado(c).to_string(), c.as_str().to_string())
        );
        assert_eq!(t.get_tarjeta(id).unwrap().unwrap().color, c);
        // Update path on a migrated row with consumos and pagos: every color.
        let pid = Uuid::parse_str(T_PORCELANA).unwrap();
        let mut y = t.get_tarjeta(pid).unwrap().unwrap();
        y.color = c;
        t.update_tarjeta(y).unwrap();
        assert_eq!(
            tono(&conn, T_PORCELANA),
            (legado(c).to_string(), c.as_str().to_string())
        );
        assert_eq!(t.get_tarjeta(pid).unwrap().unwrap().color, c);
    }
    // Every row lists, and the consumos/pagos of the edited card survived.
    assert_eq!(t.list_tarjetas().unwrap().len(), 4 + TODOS.len());
    let pid = Uuid::parse_str(T_PORCELANA).unwrap();
    assert_eq!(t.list_consumos(pid).unwrap().len(), 1);
    assert_eq!(t.pagos_de_tarjeta(pid).unwrap().len(), 1);
    salud(&conn);
}

#[test]
fn el_servicio_acepta_las_doce_claves_y_el_json_sigue_en_color() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_v8(&db);
    let t = arrancar(&db);
    let hoy = chrono::NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
    for c in TODOS {
        let clave = c.as_str();
        let vista = kite::tarjetas::service::alta_tarjeta(
            &t,
            hoy,
            format!("S {clave}"),
            10,
            25,
            None,
            None,
            None,
            Some(clave.to_uppercase()),
        )
        .unwrap();
        let json = serde_json::to_value(&vista).unwrap();
        assert_eq!(json["color"], serde_json::json!(clave));
        assert!(json.get("tono").is_none());
        let modelo = serde_json::to_value(t.get_tarjeta(vista.id).unwrap().unwrap()).unwrap();
        assert_eq!(modelo["color"], serde_json::json!(clave));
        let editada = kite::tarjetas::service::editar_tarjeta(
            &t,
            hoy,
            vista.id,
            format!("S {clave}"),
            10,
            25,
            None,
            None,
            None,
            Some("negro".into()),
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&editada).unwrap()["color"], "negro");
        // `None` keeps the stored color.
        let igual = kite::tarjetas::service::editar_tarjeta(
            &t,
            hoy,
            vista.id,
            format!("S {clave}"),
            10,
            25,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(igual.color, ColorTarjeta::Negro);
    }
    let parsed: ColorTarjeta = serde_json::from_str("\"fucsia\"").unwrap();
    assert_eq!(parsed, ColorTarjeta::Fucsia);
    assert!(serde_json::from_str::<ColorTarjeta>("\"Fucsia\"").is_err());
    assert!(kite::tarjetas::service::alta_tarjeta(
        &t,
        hoy,
        "X".into(),
        10,
        25,
        None,
        None,
        None,
        Some("violeta".into())
    )
    .is_err());
}
