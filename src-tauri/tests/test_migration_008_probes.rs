//! Probes del verificador para la migración 008 (categorías, S2-S5): base 7
//! real (DDL exacto del baseline 7d4535c) con movimientos de los tres tipos y
//! tablas hijas, base 3 (pre-004), idempotencia, migración a medias, módulos
//! que insertan movimientos y probes de dominio/edición.

use chrono::{Local, NaiveDate};
use kite::app::{editar_movimiento, registrar_movimiento};
use kite::compromisos::port::CompromisosPort;
use kite::compromisos::sqlite_impl::SqliteCompromisosStorage;
use kite::config::{ConfigPort, SqliteConfigStorage};
use kite::gastos_programados::port::GastosProgramadosPort;
use kite::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage;
use kite::metas::port::MetasPort;
use kite::metas::sqlite_impl::SqliteMetasStorage;
use kite::models::{
    CategoriaMovimiento, Compromiso, ConsumoTarjeta, Duracion, Frecuencia, GastoProgramado,
    Movement, MovementOrigin, MovementType, Tarjeta,
};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use rusqlite::Connection;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

const MOV_INGRESO: &str = "a1111111-1111-4111-8111-111111111111";
const MOV_GASTO: &str = "a2222222-2222-4222-8222-222222222222";
const MOV_APORTE: &str = "a3333333-3333-4333-8333-333333333333";
const MOV_PAGO_COMP: &str = "a4444444-4444-4444-8444-444444444444";
const MOV_PAGO_TARJ: &str = "a5555555-5555-4555-8555-555555555555";
const MOV_GASTO_PROG: &str = "a6666666-6666-4666-8666-666666666666";
const META: &str = "b1111111-1111-4111-8111-111111111111";

/// DDL exacto que deja el arranque completo en el baseline 7d4535c (v7).
const DDL_V7: &str = r#"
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

const DATOS_V7: &str = r#"
INSERT INTO metas VALUES ('b1111111-1111-4111-8111-111111111111','Viaje',1000000,NULL,'activa','2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00');
INSERT INTO movements VALUES
 ('a1111111-1111-4111-8111-111111111111','ingreso',3200000,'Nómina','2026-11-15','mensaje',NULL,'2026-11-15T09:00:00-05:00','2026-11-15T09:00:00-05:00'),
 ('a2222222-2222-4222-8222-222222222222','gasto',45000,'Mercado','2026-11-10','formulario',NULL,'2026-11-10T10:00:00-05:00','2026-11-10T10:00:00-05:00'),
 ('a3333333-3333-4333-8333-333333333333','aporte',100000,'Apartado Viaje','2026-11-11','formulario','b1111111-1111-4111-8111-111111111111','2026-11-11T10:00:00-05:00','2026-11-11T10:00:00-05:00'),
 ('a4444444-4444-4444-8444-444444444444','gasto',500000,'Arriendo','2026-11-05','formulario',NULL,'2026-11-05T10:00:00-05:00','2026-11-05T10:00:00-05:00'),
 ('a5555555-5555-4555-8555-555555555555','gasto',150000,'Pago tarjeta Visa 2026-10','2026-10-28','formulario',NULL,'2026-10-28T09:00:00-05:00','2026-10-28T09:00:00-05:00'),
 ('a6666666-6666-4666-8666-666666666666','gasto',80000,'Auriculares','2026-11-02','formulario',NULL,'2026-11-02T09:00:00-05:00','2026-11-02T09:00:00-05:00');
INSERT INTO compromisos (id,concepto,monto_centavos,frecuencia,dia_mes,quincena,duracion_tipo,fecha_fin,cuotas_total,cuotas_confirmadas,estado,creado_en,actualizado_en)
 VALUES ('c1111111-1111-4111-8111-111111111111','Arriendo',500000,'mensual',5,NULL,'indefinido',NULL,NULL,0,'activo','2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00');
INSERT INTO compromisos_pagos VALUES ('c2222222-2222-4222-8222-222222222222','c1111111-1111-4111-8111-111111111111','2026-11','a4444444-4444-4444-8444-444444444444',500000,'2026-11-05');
INSERT INTO configuracion VALUES ('ingreso_mensual','3200000');
INSERT INTO gastos_programados VALUES ('d1111111-1111-4111-8111-111111111111','Auriculares',80000,'2026-11-02','confirmado','a6666666-6666-4666-8666-666666666666','2026-10-01T10:00:00-05:00','2026-11-02T09:00:00-05:00');
INSERT INTO tarjetas VALUES ('e1111111-1111-4111-8111-111111111111','Visa',13,28,6000000,40000,1,'2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00','1234','azul');
INSERT INTO tarjeta_consumos VALUES ('e2222222-2222-4222-8222-222222222222','e1111111-1111-4111-8111-111111111111','Nevera',300000,'2026-09-20',3,100000,'2026-09-20T10:00:00-05:00','2026-09-20T10:00:00-05:00');
INSERT INTO tarjeta_pagos VALUES ('e3333333-3333-4333-8333-333333333333','e1111111-1111-4111-8111-111111111111','2026-10',140000,150000,0,'2026-10-28','a5555555-5555-4555-8555-555555555555','2026-10-28T09:00:00-05:00');
PRAGMA user_version = 7;
"#;

fn base_7(db: &Path) {
    let c = Connection::open(db).unwrap();
    c.execute_batch(DDL_V7).unwrap();
    c.execute_batch(DATOS_V7).unwrap();
}

/// Arranque completo en el orden de AppState::new.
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

fn uv(db: &Path) -> i64 {
    Connection::open(db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn filas(c: &Connection, sql: &str) -> Vec<String> {
    let mut s = c.prepare(sql).unwrap();
    let n = s.column_count();
    s.query_map([], |r| {
        let mut v = Vec::new();
        for i in 0..n {
            let x: rusqlite::types::Value = r.get(i)?;
            v.push(format!("{x:?}"));
        }
        Ok(v.join("|"))
    })
    .unwrap()
    .collect::<Result<Vec<_>, _>>()
    .unwrap()
}

/// Volcado de todos los datos; movements sin la columna nueva.
fn volcado(db: &Path) -> Vec<Vec<String>> {
    let c = Connection::open(db).unwrap();
    [
        "SELECT id,tipo,monto_centavos,concepto,fecha,origen,meta_id,creado_en,actualizado_en FROM movements ORDER BY id",
        "SELECT * FROM metas ORDER BY id",
        "SELECT * FROM compromisos ORDER BY id",
        "SELECT * FROM compromisos_pagos ORDER BY id",
        "SELECT * FROM configuracion ORDER BY clave",
        "SELECT * FROM gastos_programados ORDER BY id",
        // Columnas de antes de la 009 (`tono` la cubre test_migration_009).
        "SELECT id,nombre,dia_corte,dia_vencimiento,cupo_centavos,cargo_fijo_mensual_centavos,activa,creado_en,actualizado_en,ultimos4,color FROM tarjetas ORDER BY id",
        "SELECT * FROM tarjeta_consumos ORDER BY id",
        "SELECT * FROM tarjeta_pagos ORDER BY id",
    ]
    .iter()
    .map(|q| filas(&c, q))
    .collect()
}

fn fk_rotas(db: &Path) -> usize {
    filas(&Connection::open(db).unwrap(), "PRAGMA foreign_key_check").len()
}

fn categorias(db: &Path) -> Vec<String> {
    filas(
        &Connection::open(db).unwrap(),
        "SELECT categoria FROM movements ORDER BY id",
    )
}

fn columnas_categoria(db: &Path) -> usize {
    filas(
        &Connection::open(db).unwrap(),
        "SELECT name FROM pragma_table_info('movements') WHERE name='categoria'",
    )
    .len()
}

fn schema(db: &Path) -> String {
    Connection::open(db)
        .unwrap()
        .query_row(
            "SELECT group_concat(sql, ';') FROM sqlite_master",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn probe_a_base_7_completa_arranca_sin_cambiar_datos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7(&db);
    let antes = volcado(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db), antes, "ningún dato cambia");
    assert_eq!(fk_rotas(&db), 0);
    assert_eq!(columnas_categoria(&db), 1);
    assert!(
        categorias(&db).iter().all(|c| c == "Null"),
        "{:?}",
        categorias(&db)
    );

    // Lectura por los tres mapeadores (storage x2, metas).
    let s = SqliteStorage::new(&db).unwrap();
    let todos = s.query(None, None).unwrap();
    assert_eq!(todos.len(), 6);
    assert!(todos.iter().all(|m| m.categoria.is_none()));
    let g = s.get_by_id(MOV_GASTO.parse().unwrap()).unwrap().unwrap();
    assert_eq!(g.concepto, "Mercado");
    let metas = SqliteMetasStorage::new(&db).unwrap();
    let ap = metas.apartados_de_meta(META.parse().unwrap()).unwrap();
    assert_eq!(ap.len(), 1);
    assert_eq!(ap[0].id.to_string(), MOV_APORTE);
    assert!(ap[0].categoria.is_none());
    let _ = (MOV_INGRESO, MOV_PAGO_COMP, MOV_PAGO_TARJ, MOV_GASTO_PROG);
}

#[test]
fn probe_b_base_3_aplica_004_y_008() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    {
        let c = Connection::open(&db).unwrap();
        c.execute_batch(
            r#"
            CREATE TABLE movements (
                id TEXT PRIMARY KEY,
                tipo TEXT NOT NULL CHECK(tipo IN ('ingreso','gasto')),
                monto_centavos INTEGER NOT NULL CHECK(monto_centavos > 0),
                concepto TEXT NOT NULL CHECK(trim(concepto) != ''),
                fecha TEXT NOT NULL,
                origen TEXT NOT NULL CHECK(origen IN ('formulario','mensaje')) DEFAULT 'formulario',
                creado_en TEXT NOT NULL,
                actualizado_en TEXT NOT NULL
            );
            CREATE TABLE compromisos (
                id TEXT PRIMARY KEY, concepto TEXT NOT NULL, monto_centavos INTEGER NOT NULL,
                frecuencia TEXT NOT NULL, dia_mes INTEGER, quincena TEXT,
                duracion_tipo TEXT NOT NULL, fecha_fin TEXT, cuotas_total INTEGER,
                cuotas_confirmadas INTEGER NOT NULL DEFAULT 0, estado TEXT NOT NULL DEFAULT 'activo',
                creado_en TEXT NOT NULL, actualizado_en TEXT NOT NULL
            );
            CREATE TABLE compromisos_pagos (
                id TEXT PRIMARY KEY,
                compromiso_id TEXT NOT NULL REFERENCES compromisos(id) ON DELETE CASCADE,
                periodo_key TEXT NOT NULL,
                movimiento_id TEXT NOT NULL REFERENCES movements(id),
                monto_pagado INTEGER NOT NULL CHECK(monto_pagado > 0),
                fecha_pago TEXT NOT NULL,
                UNIQUE(compromiso_id, periodo_key)
            );
            CREATE TABLE configuracion (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);
            INSERT INTO movements VALUES
             ('a1111111-1111-4111-8111-111111111111','ingreso',3200000,'Nómina','2026-11-15','mensaje','2026-11-15T09:00:00-05:00','2026-11-15T09:00:00-05:00'),
             ('a4444444-4444-4444-8444-444444444444','gasto',500000,'Arriendo','2026-11-05','formulario','2026-11-05T10:00:00-05:00','2026-11-05T10:00:00-05:00');
            INSERT INTO compromisos VALUES ('c1111111-1111-4111-8111-111111111111','Arriendo',500000,'mensual',5,NULL,'indefinido',NULL,NULL,0,'activo','2026-09-01T10:00:00-05:00','2026-09-01T10:00:00-05:00');
            INSERT INTO compromisos_pagos VALUES ('c2222222-2222-4222-8222-222222222222','c1111111-1111-4111-8111-111111111111','2026-11','a4444444-4444-4444-8444-444444444444',500000,'2026-11-05');
            PRAGMA user_version = 3;
            "#,
        )
        .unwrap();
    }
    let movs_antes = filas(
        &Connection::open(&db).unwrap(),
        "SELECT id,tipo,monto_centavos,concepto,fecha,origen,creado_en,actualizado_en FROM movements ORDER BY id",
    );
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    let c = Connection::open(&db).unwrap();
    assert_eq!(
        filas(&c, "SELECT id,tipo,monto_centavos,concepto,fecha,origen,creado_en,actualizado_en FROM movements ORDER BY id"),
        movs_antes
    );
    assert_eq!(filas(&c, "SELECT * FROM compromisos_pagos").len(), 1);
    assert_eq!(columnas_categoria(&db), 1);
    assert_eq!(fk_rotas(&db), 0);
    // 004 aplicada: acepta aporte con meta_id; 008 aplicada: categoría.
    let s = SqliteStorage::new(&db).unwrap();
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        1_000,
        "Pan".into(),
        hoy(),
        Some("alimentacion".into()),
    )
    .unwrap();
    assert_eq!(
        s.get_by_id(m.id).unwrap().unwrap().categoria,
        Some(CategoriaMovimiento::Alimentacion)
    );
}

#[test]
fn probe_c_dos_arranques_y_otra_conexion_son_idempotentes() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7(&db);
    let a = SqliteStorage::new(&db).unwrap();
    let b = SqliteStorage::new(&db).unwrap();
    a.migrate().unwrap();
    b.migrate().unwrap();
    a.migrate().unwrap();
    arrancar(&db);
    let (s0, d0) = (schema(&db), volcado(&db));
    arrancar(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(schema(&db), s0);
    assert_eq!(volcado(&db), d0);
    assert_eq!(columnas_categoria(&db), 1);
}

#[test]
fn probe_d_columna_presente_y_version_7_se_completa() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7(&db);
    Connection::open(&db)
        .unwrap()
        .execute_batch(
            "ALTER TABLE movements ADD COLUMN categoria TEXT CHECK(categoria IS NULL OR \
             categoria IN ('alimentacion','transporte','vivienda','ocio','salud','ingreso','otro'));",
        )
        .unwrap();
    assert_eq!(uv(&db), 7);
    let antes = volcado(&db);
    arrancar(&db);
    assert_eq!(uv(&db), 11);
    assert_eq!(volcado(&db), antes);
    assert_eq!(columnas_categoria(&db), 1);
}

#[test]
fn probe_e_modulos_que_insertan_movimientos_siguen_funcionando() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7(&db);
    arrancar(&db);
    let s = SqliteStorage::new(&db).unwrap();

    // Pago de compromiso.
    let comps = SqliteCompromisosStorage::new(&db).unwrap();
    let c = comps
        .save(
            Compromiso::new(
                "Internet".into(),
                90_000,
                Frecuencia::Mensual(10),
                Duracion::Indefinido,
            )
            .unwrap(),
        )
        .unwrap();
    let mov = Movement::new(
        MovementType::Gasto,
        90_000,
        "Internet".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    let m1 = comps
        .confirmar_pago_atomico(c.id, "2026-12".into(), mov)
        .unwrap();

    // Gasto programado confirmado.
    let gp = SqliteGastosProgramadosStorage::new(&db).unwrap();
    let g = gp
        .save(GastoProgramado::new("Libro".into(), 30_000, hoy()).unwrap())
        .unwrap();
    let mov = Movement::new(
        MovementType::Gasto,
        30_000,
        "Libro".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    let m2 = gp.confirmar_gasto_atomico(g.id, mov).unwrap().movimiento;

    // Pago de resumen de tarjeta.
    let t = SqliteTarjetasStorage::new(&db).unwrap();
    let tj = t
        .save_tarjeta(Tarjeta::new("Master".into(), 15, 5, None, None).unwrap())
        .unwrap();
    let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
    t.save_consumo(
        ConsumoTarjeta::new(tj.id, "Silla".into(), 300_000, d(2026, 11, 10), 1, 300_000).unwrap(),
    )
    .unwrap();
    let m3 = t
        .pagar_resumen_atomico(tj.id, "2026-11", 300_000, hoy(), d(2026, 11, 20))
        .unwrap()
        .movimiento;

    for id in [m1.id, m2.id, m3.id] {
        let leido = s.get_by_id(id).unwrap().unwrap();
        assert!(leido.categoria.is_none());
    }
    assert_eq!(s.query(None, None).unwrap().len(), 9);
    assert_eq!(fk_rotas(&db), 0);
}

fn hoy() -> NaiveDate {
    Local::now().date_naive()
}

#[test]
fn probe_f_parse_y_tipo() {
    use CategoriaMovimiento as C;
    assert_eq!(C::parse("  SALUD ").unwrap(), C::Salud);
    assert_eq!(C::parse("Ocio").unwrap(), C::Ocio);
    // Las claves son sin tilde; el nombre con tilde no es una clave (S2).
    assert!(C::parse("Alimentación").is_err());
    assert!(C::parse("").is_err());
    assert!(C::parse("comida").is_err());
    assert_eq!(C::parse_opcional(Some("   ")).unwrap(), None);
    assert_eq!(C::parse_opcional(None).unwrap(), None);

    let nuevo = |t| Movement::new(t, 1_000, "x".into(), hoy(), MovementOrigin::Formulario).unwrap();
    for c in [
        C::Alimentacion,
        C::Transporte,
        C::Vivienda,
        C::Ocio,
        C::Salud,
        C::Otro,
    ] {
        assert_eq!(
            nuevo(MovementType::Gasto)
                .con_categoria(Some(c))
                .unwrap()
                .categoria,
            Some(c)
        );
        assert!(nuevo(MovementType::Ingreso).con_categoria(Some(c)).is_err());
        assert!(nuevo(MovementType::Aporte).con_categoria(Some(c)).is_err());
    }
    assert!(nuevo(MovementType::Gasto)
        .con_categoria(Some(C::Ingreso))
        .is_err());
    assert_eq!(
        nuevo(MovementType::Ingreso)
            .con_categoria(Some(C::Ingreso))
            .unwrap()
            .categoria,
        Some(C::Ingreso)
    );
    assert!(nuevo(MovementType::Aporte).con_categoria(None).is_ok());
}

#[test]
fn probe_g_json_de_movement() {
    let m = Movement::new(
        MovementType::Gasto,
        1_000,
        "Bus".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap()
    .con_categoria(Some(CategoriaMovimiento::Transporte))
    .unwrap();
    let v = serde_json::to_value(&m).unwrap();
    assert_eq!(v["categoria"], "transporte");
    for (c, k) in [
        (CategoriaMovimiento::Alimentacion, "alimentacion"),
        (CategoriaMovimiento::Ingreso, "ingreso"),
        (CategoriaMovimiento::Otro, "otro"),
    ] {
        assert_eq!(serde_json::to_value(c).unwrap(), k);
    }
    let sin = Movement::new(
        MovementType::Gasto,
        1_000,
        "Bus".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    assert!(serde_json::to_value(&sin).unwrap()["categoria"].is_null());

    // La UI devuelve propuestas sin `categoria`: sigue deserializando.
    let mut sin_campo = serde_json::to_value(&m).unwrap();
    sin_campo.as_object_mut().unwrap().remove("categoria");
    let back: Movement = serde_json::from_value(sin_campo).unwrap();
    assert!(back.categoria.is_none());
    assert_eq!(back.id, m.id);
}

#[test]
fn probe_h_edicion_none_vacio_invalido() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    base_7(&db);
    arrancar(&db);
    let s = SqliteStorage::new(&db).unwrap();
    let id: Uuid = MOV_GASTO.parse().unwrap();
    let fila = |db: &Path| {
        filas(
            &Connection::open(db).unwrap(),
            &format!("SELECT * FROM movements WHERE id='{MOV_GASTO}'"),
        )
    };

    let e = editar_movimiento(
        &s,
        id,
        46_000,
        "Mercado".into(),
        hoy(),
        Some("Vivienda".into()),
    )
    .unwrap();
    assert_eq!(e.categoria, Some(CategoriaMovimiento::Vivienda));
    let e = editar_movimiento(&s, id, 47_000, "Mercado".into(), hoy(), None).unwrap();
    assert_eq!(
        e.categoria,
        Some(CategoriaMovimiento::Vivienda),
        "None conserva"
    );
    assert_eq!(
        s.get_by_id(id).unwrap().unwrap().categoria,
        Some(CategoriaMovimiento::Vivienda)
    );

    let antes = fila(&db);
    for mala in ["ingreso", "comida"] {
        assert!(editar_movimiento(&s, id, 1, "Otro".into(), hoy(), Some(mala.into())).is_err());
        assert_eq!(fila(&db), antes, "una edición inválida no toca la fila");
    }
    assert!(editar_movimiento(&s, id, 0, "x".into(), hoy(), None).is_err());
    assert_eq!(fila(&db), antes);
    assert!(editar_movimiento(&s, Uuid::new_v4(), 1, "x".into(), hoy(), None).is_err());

    let e = editar_movimiento(&s, id, 47_000, "Mercado".into(), hoy(), Some("".into())).unwrap();
    assert!(e.categoria.is_none(), "vacío borra");
    assert!(s.get_by_id(id).unwrap().unwrap().categoria.is_none());

    // Editar un apartado (sin categoría) sigue funcionando.
    let ap: Uuid = MOV_APORTE.parse().unwrap();
    editar_movimiento(&s, ap, 120_000, "Apartado Viaje".into(), hoy(), None).unwrap();
    assert!(editar_movimiento(
        &s,
        ap,
        120_000,
        "Apartado Viaje".into(),
        hoy(),
        Some("otro".into())
    )
    .is_err());
}
