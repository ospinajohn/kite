//! Probes del verificador para la migración 007 (S9) y la apariencia de la
//! tarjeta: base 006 real con consumos y pagos, idempotencia, base ya en 7,
//! migración a medias y arranque completo en el orden de AppState::new.

use kite::compromisos::port::CompromisosPort;
use kite::compromisos::sqlite_impl::SqliteCompromisosStorage;
use kite::config::{ConfigPort, SqliteConfigStorage};
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::metas::port::MetasPort;
use kite::metas::sqlite_impl::SqliteMetasStorage;
use kite::models::{ColorTarjeta, Tarjeta};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use kite::tarjetas::{alta_tarjeta, editar_tarjeta, listar_tarjetas};
use rusqlite::Connection;
use std::path::Path;
use tempfile::tempdir;

const T1: &str = "11111111-1111-4111-8111-111111111111";
const T2: &str = "22222222-2222-4222-8222-222222222222";

fn uv(db: &Path) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn columnas(db: &Path) -> Vec<String> {
    let c = Connection::open(db).unwrap();
    let mut s = c
        .prepare("SELECT name FROM pragma_table_info('tarjetas')")
        .unwrap();
    let v = s
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    v
}

/// Volcado estable de las tablas hijas para comparar antes/después.
fn volcado(db: &Path) -> (Vec<String>, Vec<String>, Vec<String>) {
    let c = Connection::open(db).unwrap();
    let q = |sql: &str| -> Vec<String> {
        let mut s = c.prepare(sql).unwrap();
        let v = s
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        v
    };
    (
        q("SELECT id||'|'||nombre||'|'||dia_corte||'|'||dia_vencimiento||'|'||IFNULL(cupo_centavos,'N')||'|'||cargo_fijo_mensual_centavos||'|'||activa||'|'||creado_en||'|'||actualizado_en FROM tarjetas ORDER BY id"),
        q("SELECT id||'|'||tarjeta_id||'|'||concepto||'|'||monto_centavos||'|'||fecha||'|'||cuotas||'|'||cuota_centavos FROM tarjeta_consumos ORDER BY id"),
        q("SELECT id||'|'||tarjeta_id||'|'||periodo||'|'||total_resumen_centavos||'|'||monto_centavos||'|'||saldo_impago_centavos||'|'||fecha||'|'||movimiento_id FROM tarjeta_pagos ORDER BY id"),
    )
}

/// Base 006 con el DDL exacto del baseline (5a15712) y datos en las tres tablas.
fn base_006_completa(db: &Path) {
    let m = SqliteStorage::new(db).unwrap();
    m.migrate().unwrap();
    drop(m);
    let c = Connection::open(db).unwrap();
    c.execute_batch(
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
        INSERT INTO tarjetas VALUES
          ('11111111-1111-4111-8111-111111111111','Visa',13,28,6000000,40000,1,'2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00'),
          ('22222222-2222-4222-8222-222222222222','Master',25,10,NULL,0,0,'2026-09-02T10:00:00-05:00','2026-09-03T10:00:00-05:00');
        INSERT INTO movements (id,tipo,monto_centavos,concepto,fecha,origen,meta_id,creado_en,actualizado_en)
          VALUES ('33333333-3333-4333-8333-333333333333','gasto',150000,'Pago resumen Visa','2026-10-28','formulario',NULL,'2026-10-28T09:00:00-05:00','2026-10-28T09:00:00-05:00');
        INSERT INTO tarjeta_consumos VALUES
          ('44444444-4444-4444-8444-444444444444','11111111-1111-4111-8111-111111111111','Nevera',300000,'2026-09-20',3,100000,'2026-09-20T10:00:00-05:00','2026-09-20T10:00:00-05:00'),
          ('55555555-5555-4555-8555-555555555555','22222222-2222-4222-8222-222222222222','Zapatos',50000,'2026-09-21',1,50000,'2026-09-21T10:00:00-05:00','2026-09-21T10:00:00-05:00');
        INSERT INTO tarjeta_pagos VALUES
          ('66666666-6666-4666-8666-666666666666','11111111-1111-4111-8111-111111111111','2026-10',140000,150000,0,'2026-10-28','33333333-3333-4333-8333-333333333333','2026-10-28T09:00:00-05:00');
        PRAGMA user_version = 6;
        "#,
    )
    .unwrap();
}

/// Arranque completo en el orden de AppState::new (app.rs:129-141).
fn arrancar(db: &Path) {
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

#[test]
fn probe_a_base_006_con_consumos_y_pagos_no_pierde_datos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_completa(&db);
    let antes = volcado(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(
        volcado(&db),
        antes,
        "tarjetas/consumos/pagos deben quedar idénticos"
    );
    let c = Connection::open(&db).unwrap();
    let defaults: Vec<(Option<String>, String)> = c
        .prepare("SELECT ultimos4, color FROM tarjetas ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        defaults,
        vec![(None, "grafito".into()), (None, "grafito".into())]
    );
    let fk: i64 = c
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk, 0);
    let t = SqliteTarjetasStorage::new(&db).unwrap();
    assert_eq!(t.list_tarjetas().unwrap().len(), 2);
    assert_eq!(t.list_consumos(T1.parse().unwrap()).unwrap().len(), 1);
    assert_eq!(t.pagos_de_tarjeta(T1.parse().unwrap()).unwrap().len(), 1);
    assert!(listar_tarjetas(&t, chrono::NaiveDate::from_ymd_opt(2026, 11, 18).unwrap()).is_ok());
}

#[test]
fn probe_b_migrar_dos_veces_y_con_otra_conexion() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_completa(&db);
    let antes = volcado(&db);
    let a = SqliteTarjetasStorage::new(&db).unwrap();
    let b = SqliteTarjetasStorage::new(&db).unwrap(); // segunda conexión abierta a la vez
    a.migrate().unwrap();
    b.migrate().unwrap();
    a.migrate().unwrap();
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db), antes);
    let cols = columnas(&db);
    assert_eq!(cols.iter().filter(|c| *c == "ultimos4").count(), 1);
    assert_eq!(cols.iter().filter(|c| *c == "color").count(), 1);
}

#[test]
fn probe_c_base_ya_en_7_es_no_op() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_completa(&db);
    arrancar(&db);
    let t = SqliteTarjetasStorage::new(&db).unwrap();
    let x = t.get_tarjeta(T2.parse().unwrap()).unwrap().unwrap();
    t.update_tarjeta(x.con_apariencia(Some("0000"), Some("porcelana")).unwrap())
        .unwrap();
    drop(t);
    let schema = |db: &Path| -> String {
        Connection::open(db)
            .unwrap()
            .query_row(
                "SELECT group_concat(sql, ';') FROM sqlite_master",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    let (s0, d0) = (schema(&db), volcado(&db));
    arrancar(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(schema(&db), s0);
    assert_eq!(volcado(&db), d0);
    let t = SqliteTarjetasStorage::new(&db).unwrap();
    let x = t.get_tarjeta(T2.parse().unwrap()).unwrap().unwrap();
    assert_eq!(x.ultimos4.as_deref(), Some("0000"));
    assert_eq!(x.color, ColorTarjeta::Porcelana);
}

#[test]
fn probe_d_migracion_a_medias_se_completa() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_006_completa(&db);
    Connection::open(&db)
        .unwrap()
        .execute_batch(
            "ALTER TABLE tarjetas ADD COLUMN ultimos4 TEXT \
             CHECK(ultimos4 IS NULL OR (length(ultimos4) = 4 AND ultimos4 GLOB '[0-9][0-9][0-9][0-9]'));",
        )
        .unwrap();
    assert_eq!(uv(&db), 6);
    let antes = volcado(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db), antes);
    let cols = columnas(&db);
    assert!(cols.contains(&"color".to_string()));
    let t = SqliteTarjetasStorage::new(&db).unwrap();
    assert!(t
        .list_tarjetas()
        .unwrap()
        .iter()
        .all(|x| x.color == ColorTarjeta::Grafito && x.ultimos4.is_none()));
}

#[test]
fn probe_dominio_bordes_de_ultimos4_y_color() {
    let t = || Tarjeta::new("Visa".into(), 13, 28, None, None).unwrap();
    for malo in [
        "٤٣٢٩",
        "４３２９",
        "43 29",
        "4 329",
        "12345",
        "abcd",
        "-123",
        "+123",
    ] {
        assert!(
            t().con_apariencia(Some(malo), None).is_err(),
            "{malo:?} debía rechazarse"
        );
    }
    assert_eq!(
        t().con_apariencia(Some("0000"), None)
            .unwrap()
            .ultimos4
            .as_deref(),
        Some("0000")
    );
    assert_eq!(
        t().con_apariencia(Some("  0042 "), None)
            .unwrap()
            .ultimos4
            .as_deref(),
        Some("0042")
    );
    assert_eq!(
        t().con_apariencia(Some("   "), None).unwrap().ultimos4,
        None
    );
    for ok in [" AZUL ", "Azul", "aZuL"] {
        assert_eq!(
            t().con_apariencia(None, Some(ok)).unwrap().color,
            ColorTarjeta::Azul
        );
    }
    for malo in ["az ul", "", "azul kite", "gris"] {
        assert!(
            t().con_apariencia(None, Some(malo)).is_err(),
            "color {malo:?} debía rechazarse"
        );
    }
    let base = t().con_apariencia(Some("4329"), Some("porcelana")).unwrap();
    let igual = base.clone().con_apariencia(None, None).unwrap();
    assert_eq!(igual.ultimos4.as_deref(), Some("4329"));
    assert_eq!(igual.color, ColorTarjeta::Porcelana);
}

#[test]
fn probe_servicio_none_conserva_y_json_en_minusculas() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    arrancar(&db);
    let p = SqliteTarjetasStorage::new(&db).unwrap();
    let hoy = chrono::NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
    let v = alta_tarjeta(
        &p,
        hoy,
        "Visa".into(),
        13,
        28,
        None,
        None,
        Some("0007".into()),
        Some("PORCELANA".into()),
    )
    .unwrap();
    let e = editar_tarjeta(
        &p,
        hoy,
        v.id,
        "Visa Oro".into(),
        13,
        28,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(e.ultimos4.as_deref(), Some("0007"));
    assert_eq!(e.color, ColorTarjeta::Porcelana);
    let j = serde_json::to_value(&e).unwrap();
    assert_eq!(j["ultimos4"], "0007");
    assert_eq!(j["color"], "porcelana");
    // Edición inválida no toca lo guardado.
    assert!(editar_tarjeta(
        &p,
        hoy,
        v.id,
        "Visa Oro".into(),
        13,
        28,
        None,
        None,
        Some("12".into()),
        None
    )
    .is_err());
    let g = p.get_tarjeta(v.id).unwrap().unwrap();
    assert_eq!(g.ultimos4.as_deref(), Some("0007"));
    let lista = serde_json::to_value(listar_tarjetas(&p, hoy).unwrap()).unwrap();
    assert_eq!(lista["tarjetas"][0]["color"], "porcelana");
}
