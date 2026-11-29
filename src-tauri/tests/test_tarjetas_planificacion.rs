//! Integración tarjetas ↔ planificación (feature 009, T6 — S2/S13): el
//! resumen cerrado impago resta del libre en la quincena de su vencimiento
//! (FR-T08, C1) como línea aditiva propia, sin alterar el cálculo de 003
//! (regresión exigida), y el predicado de recordatorio del loop (FR-T09).
//!
//! `plan_de_estado` inyecta `Local::now()`, así que los vencimientos se
//! construyen relativos al día real: la quincena en curso con corte 15 se
//! divide en día ≤ 15 (primera) y día > 15 (segunda), y la tarjeta se
//! configura para que su resumen cierre antes de hoy y venza donde el test
//! necesita (día de corte/vencimiento viven en 1..=28, existen en todo mes).

use chrono::{Datelike, Days, Local, NaiveDate};
use kite::compromisos::port::CompromisosPort;
use kite::compromisos::sqlite_impl::SqliteCompromisosStorage;
use kite::models::{
    Compromiso, ConsumoTarjeta, Duracion, EstadoResumen, Frecuencia, Movement, MovementOrigin,
    MovementType, PagoResumen, Resumen, Tarjeta,
};
use kite::planificacion::service::plan_de_estado_con_tarjetas;
use kite::planificacion::{plan_de_estado, quincena_de_fecha};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use kite::tarjetas::{clave_resumen_vigente, resumenes_de_tarjeta, resumenes_por_vencer};
use tempfile::tempdir;
use uuid::Uuid;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn mes_previo(anio: i32, mes: u32) -> (i32, u32) {
    if mes == 1 {
        (anio - 1, 12)
    } else {
        (anio, mes - 1)
    }
}

fn mes_siguiente(anio: i32, mes: u32) -> (i32, u32) {
    if mes == 12 {
        (anio + 1, 1)
    } else {
        (anio, mes + 1)
    }
}

fn periodo(anio: i32, mes: u32) -> String {
    format!("{anio:04}-{mes:02}")
}

struct Entorno {
    movs: SqliteStorage,
    comps: SqliteCompromisosStorage,
    tarjetas: SqliteTarjetasStorage,
    _dir: tempfile::TempDir,
}

/// Las tres bases migran sobre el mismo archivo (movements primero: las demás
/// referencian movements(id)), igual que en `AppState::new`.
fn entorno() -> Entorno {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movs = SqliteStorage::new(&db).unwrap();
    movs.migrate().unwrap();
    let comps = SqliteCompromisosStorage::new(&db).unwrap();
    comps.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    Entorno {
        movs,
        comps,
        tarjetas,
        _dir: dir,
    }
}

fn guardar_movimiento(movs: &SqliteStorage, tipo: MovementType, monto: i64, fecha: NaiveDate) {
    let m = Movement::new(
        tipo,
        monto,
        "Prueba".into(),
        fecha,
        MovementOrigin::Formulario,
    )
    .unwrap();
    movs.save(m).unwrap();
}

/// Tarjeta con un consumo de 1 cuota (sin interés) que cae en `periodo_res`:
/// el consumo se fecha el día del corte, así el resumen de ese período ya
/// cerró (FR-T02) y su vencimiento es el que dictan los días de la tarjeta.
fn tarjeta_con_resumen(
    storage: &SqliteTarjetasStorage,
    nombre: &str,
    dia_corte: u8,
    dia_vencimiento: u8,
    periodo_res: &str,
    monto: i64,
) -> Uuid {
    let t = storage
        .save_tarjeta(
            Tarjeta::new(
                nombre.into(),
                u32::from(dia_corte),
                u32::from(dia_vencimiento),
                None,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    let (anio, mes) = periodo_res.split_once('-').unwrap();
    let fecha = d(
        anio.parse::<i32>().unwrap(),
        mes.parse::<u32>().unwrap(),
        u32::from(dia_corte),
    );
    let consumo = ConsumoTarjeta::new(t.id, "Compra".into(), monto, fecha, 1, monto).unwrap();
    storage.save_consumo(consumo).unwrap();
    t.id
}

fn compromiso_mensual(
    concepto: &str,
    monto: i64,
    dia: u8,
    creado: NaiveDate,
    duracion: Duracion,
) -> Compromiso {
    let mut c =
        Compromiso::new(concepto.into(), monto, Frecuencia::Mensual(dia), duracion).unwrap();
    c.creado_en = creado
        .and_hms_opt(10, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .unwrap();
    c
}

/// US5.1/FR-T08: el resumen cerrado impago que vence dentro de la quincena en
/// curso resta del «Libre de la quincena» como un compromiso del período y
/// aparece en `resumenesTarjeta` (camelCase) con `atrasado: false`.
#[test]
fn resumen_dentro_de_la_quincena_resta_del_libre() {
    let e = entorno();
    let hoy = Local::now().date_naive();
    assert!(quincena_de_fecha(hoy, 15).contiene(hoy));
    guardar_movimiento(&e.movs, MovementType::Ingreso, 1_000_000, hoy);

    // El corte del resumen ya pasó y el vencimiento cae dentro del rango,
    // esté en la primera o en la segunda quincena del mes.
    let (anio, mes) = (hoy.year(), hoy.month());
    let (corte_t, venc_t, venc_fecha, periodo_res) = if hoy.day() <= 15 {
        (1u8, 10u8, d(anio, mes, 10), periodo(anio, mes))
    } else {
        (16u8, 25u8, d(anio, mes, 25), periodo(anio, mes))
    };
    let t = tarjeta_con_resumen(&e.tarjetas, "Visa", corte_t, venc_t, &periodo_res, 300_000);

    let plan = plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();

    assert_eq!(plan.resumenes_tarjeta.len(), 1);
    let r = &plan.resumenes_tarjeta[0];
    assert_eq!(r.tarjeta_id, t);
    assert_eq!(r.tarjeta_nombre, "Visa");
    assert_eq!(r.periodo, periodo_res);
    assert_eq!(r.total_centavos, 300_000);
    assert_eq!(r.fecha_vencimiento, venc_fecha);
    assert!(!r.atrasado);
    // C1: resta del libre de la quincena, y por ende también del real.
    assert_eq!(plan.libre_quincena_centavos, 700_000);
    assert_eq!(plan.libre_real_centavos, 700_000);

    // Contrato camelCase (plan §8): la UI lee `plan.resumenesTarjeta`.
    let json = serde_json::to_value(&plan).unwrap();
    assert!(json.as_object().unwrap().contains_key("resumenesTarjeta"));
    let item = &json["resumenesTarjeta"][0];
    for campo in [
        "tarjetaId",
        "tarjetaNombre",
        "periodo",
        "totalCentavos",
        "fechaVencimiento",
        "atrasado",
    ] {
        assert!(
            item.as_object().unwrap().contains_key(campo),
            "falta {campo}"
        );
    }
}

/// US5.2: el mismo resumen con vencimiento en otra quincena no aparece ni
/// altera el libre de la quincena en curso.
#[test]
fn resumen_que_vence_en_otra_quincena_no_resta_ni_aparece() {
    let e = entorno();
    let hoy = Local::now().date_naive();
    guardar_movimiento(&e.movs, MovementType::Ingreso, 1_000_000, hoy);

    let (anio, mes) = (hoy.year(), hoy.month());
    // Vencimiento futuro: segunda quincena del mes (día ≤ 15) o primera del
    // mes próximo (día > 15, vencimiento ≤ corte → cae en el mes siguiente).
    let (corte_t, venc_t, periodo_res, venc_fecha) = if hoy.day() <= 15 {
        (1u8, 25u8, periodo(anio, mes), d(anio, mes, 25))
    } else {
        let (na, nm) = mes_siguiente(anio, mes);
        (16u8, 5u8, periodo(anio, mes), d(na, nm, 5))
    };
    let t = tarjeta_con_resumen(&e.tarjetas, "Visa", corte_t, venc_t, &periodo_res, 300_000);

    let plan = plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();

    assert!(plan.resumenes_tarjeta.is_empty());
    assert_eq!(plan.libre_quincena_centavos, 1_000_000);
    assert_eq!(plan.libre_real_centavos, 1_000_000);

    // El resumen existe y está cerrado impago: es su fecha la que lo deja
    // fuera, no un setup vacío.
    let tarjeta = e.tarjetas.get_tarjeta(t).unwrap().unwrap();
    let consumos = e.tarjetas.list_consumos(t).unwrap();
    let pagos = e.tarjetas.pagos_de_tarjeta(t).unwrap();
    let resumenes = resumenes_de_tarjeta(&tarjeta, &consumos, &pagos, hoy);
    assert!(resumenes.iter().any(|r| {
        r.periodo == periodo_res
            && r.fecha_vencimiento == venc_fecha
            && r.total_centavos == 300_000
            && matches!(r.estado, EstadoResumen::Cerrado | EstadoResumen::Vencido)
    }));
}

/// FR-T08: el resumen vencido antes del rango es atrasado — resta del «Libre
/// real», no del libre de la quincena (misma regla que los compromisos).
#[test]
fn resumen_vencido_es_atrasado_y_resta_del_libre_real() {
    let e = entorno();
    let hoy = Local::now().date_naive();
    guardar_movimiento(&e.movs, MovementType::Ingreso, 1_000_000, hoy);

    let (anio, mes) = (hoy.year(), hoy.month());
    let (pa, pm) = mes_previo(anio, mes);
    // Período del mes anterior ya cerrado cuyo vencimiento quedó antes del
    // inicio de la quincena en curso.
    let (corte_t, venc_t, periodo_res, venc_fecha) = if hoy.day() <= 15 {
        (16u8, 25u8, periodo(pa, pm), d(pa, pm, 25))
    } else {
        (1u8, 10u8, periodo(pa, pm), d(pa, pm, 10))
    };
    let t = tarjeta_con_resumen(&e.tarjetas, "Visa", corte_t, venc_t, &periodo_res, 300_000);

    let plan = plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();

    assert_eq!(plan.resumenes_tarjeta.len(), 1);
    let r = &plan.resumenes_tarjeta[0];
    assert_eq!(r.tarjeta_id, t);
    assert_eq!(r.periodo, periodo_res);
    assert_eq!(r.fecha_vencimiento, venc_fecha);
    assert_eq!(r.total_centavos, 300_000);
    assert!(r.atrasado);
    // El atrasado no toca el libre de la quincena: solo el real.
    assert_eq!(plan.libre_quincena_centavos, 1_000_000);
    assert_eq!(plan.libre_real_centavos, 700_000);
}

/// US5.4: pagado el resumen deja de restar; el único descuento que queda es
/// el gasto de caja real del pago (C1: sin doble conteo).
#[test]
fn resumen_pagado_no_resta_ni_aparece() {
    let e = entorno();
    let hoy = Local::now().date_naive();
    guardar_movimiento(&e.movs, MovementType::Ingreso, 1_000_000, hoy);

    let (anio, mes) = (hoy.year(), hoy.month());
    let (corte_t, venc_t, periodo_res) = if hoy.day() <= 15 {
        (1u8, 10u8, periodo(anio, mes))
    } else {
        (16u8, 25u8, periodo(anio, mes))
    };
    let t = tarjeta_con_resumen(&e.tarjetas, "Visa", corte_t, venc_t, &periodo_res, 300_000);

    let antes =
        plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();
    assert_eq!(antes.resumenes_tarjeta.len(), 1);
    assert_eq!(antes.libre_quincena_centavos, 700_000);

    e.tarjetas
        .pagar_resumen_atomico(t, &periodo_res, 300_000, hoy, hoy)
        .unwrap();

    let despues =
        plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();
    assert!(despues.resumenes_tarjeta.is_empty());
    // El pago es el gasto real (FR-T06) y el libre queda igual: el resumen
    // ya no resta porque la plata ya salió de la caja.
    assert_eq!(despues.gastos_centavos, 300_000);
    assert_eq!(despues.libre_quincena_centavos, 700_000);
    assert_eq!(despues.libre_real_centavos, 700_000);
}

/// Regresión exigida (FR-T08/S13): con el puerto de tarjetas vacío el plan
/// es idéntico al de una base sin tarjetas — totales y libre sin cambios.
#[test]
fn sin_tarjetas_el_plan_es_identico_con_y_sin_puerto() {
    let e = entorno();
    let hoy = Local::now().date_naive();
    guardar_movimiento(&e.movs, MovementType::Ingreso, 1_500_000, hoy);
    guardar_movimiento(&e.movs, MovementType::Gasto, 300_000, hoy);
    // Un compromiso pendiente de hoy y uno atrasado de hace 70 días para que
    // ningún total quede en cero.
    let pendiente = compromiso_mensual(
        "Arriendo",
        500_000,
        hoy.day() as u8,
        hoy,
        Duracion::Indefinido,
    );
    e.comps.save(pendiente).unwrap();
    let creado = hoy.checked_sub_days(Days::new(70)).unwrap();
    let atrasado = compromiso_mensual("Servicio", 100_000, 1, creado, Duracion::Indefinido);
    e.comps.save(atrasado).unwrap();

    // Firma original de 003 vs la nueva con y sin puerto.
    let base = plan_de_estado(&e.movs, &e.comps, 15, None).unwrap();
    let sin_puerto = plan_de_estado_con_tarjetas(&e.movs, &e.comps, None, 15, None).unwrap();
    let puerto_vacio =
        plan_de_estado_con_tarjetas(&e.movs, &e.comps, Some(&e.tarjetas), 15, None).unwrap();

    assert_eq!(base, sin_puerto);
    assert_eq!(base, puerto_vacio);
    assert_eq!(puerto_vacio.ingresos_centavos, 1_500_000);
    assert_eq!(puerto_vacio.gastos_centavos, 300_000);
    assert_eq!(puerto_vacio.pendientes_periodo.len(), 1);
    assert_eq!(puerto_vacio.atrasados.len(), 1);
    assert!(puerto_vacio.resumenes_tarjeta.is_empty());
    assert_eq!(
        puerto_vacio.libre_quincena_centavos,
        base.libre_quincena_centavos
    );
    assert_eq!(puerto_vacio.libre_real_centavos, base.libre_real_centavos);
}

/// FR-T09: el predicado de recordatorio del loop — vence hoy sí, a exactamente
/// 3 días sí, a 4 no, vencido no — y las claves de dedupe/saneamiento viven
/// hasta que pasa su vencimiento.
#[test]
fn recordatorio_hoy_y_a_3_dias_exactos_nada_mas() {
    let hoy = Local::now().date_naive();
    let dias = |n: u64| hoy.checked_add_days(Days::new(n)).unwrap();
    let ayer = hoy.checked_sub_days(Days::new(1)).unwrap();
    let id = Uuid::new_v4();

    let resumen_en = |fecha_vencimiento: NaiveDate, estado: EstadoResumen| Resumen {
        tarjeta_id: id,
        periodo: "2026-11".into(),
        fecha_corte: ayer,
        fecha_vencimiento,
        estado,
        total_centavos: 300_000,
        cuotas: vec![],
        cargo_fijo_centavos: 0,
        saldo_anterior_centavos: 0,
        interes_incluido_centavos: 0,
        interes_pendiente_centavos: 0,
        meses_restantes: 0,
        pago: None,
    };

    let pagado = PagoResumen {
        id: Uuid::new_v4(),
        tarjeta_id: id,
        periodo: "2026-11".into(),
        total_resumen_centavos: 300_000,
        monto_centavos: 300_000,
        saldo_impago_centavos: 0,
        fecha: ayer,
        movimiento_id: Uuid::new_v4(),
        creado_en: Local::now(),
    };
    let mut resumen_pagado = resumen_en(hoy, EstadoResumen::Pagado);
    resumen_pagado.pago = Some(pagado);

    let resumenes = vec![
        resumen_en(hoy, EstadoResumen::Cerrado),     // vence hoy → sí
        resumen_en(dias(3), EstadoResumen::Cerrado), // a 3 días → sí
        resumen_en(dias(4), EstadoResumen::Cerrado), // a 4 días → no
        resumen_en(ayer, EstadoResumen::Vencido),    // ya venció → no
        resumen_en(hoy, EstadoResumen::Abierto),     // abierto → no
        resumen_pagado,                              // pagado → no
    ];
    let recordatorios = resumenes_por_vencer(&resumenes, hoy);
    assert_eq!(recordatorios.len(), 2);
    assert_eq!(
        recordatorios[0].tipo,
        kite::tarjetas::TipoRecordatorioResumen::Hoy
    );
    assert_eq!(recordatorios[0].tarjeta_id, id);
    assert_eq!(recordatorios[0].periodo, "2026-11");
    assert_eq!(recordatorios[0].monto_centavos, 300_000);
    assert_eq!(recordatorios[0].fecha_vencimiento, hoy);
    assert_eq!(
        recordatorios[1].tipo,
        kite::tarjetas::TipoRecordatorioResumen::Anticipado
    );
    assert_eq!(recordatorios[1].fecha_vencimiento, dias(3));

    // Dedupe del loop (mismo HashSet, prefijo `resumen:`) y saneamiento: la
    // clave vive hasta que su vencimiento pasa; después se descarta.
    let clave_hoy = recordatorios[0].clave();
    let clave_anticipada = recordatorios[1].clave();
    assert!(clave_hoy.starts_with("resumen:") && clave_hoy.ends_with(":hoy"));
    assert!(clave_anticipada.ends_with(":anticipado"));
    assert!(clave_resumen_vigente(&clave_hoy, hoy));
    assert!(clave_resumen_vigente(&clave_anticipada, hoy));
    assert!(clave_resumen_vigente(&clave_anticipada, dias(3)));
    assert!(!clave_resumen_vigente(&clave_hoy, dias(1)));
    assert!(!clave_resumen_vigente(&clave_anticipada, dias(4)));
    // Las claves de otros features las gobierna su propio predicado.
    assert!(!clave_resumen_vigente("gasto:id:2026-11-27:hoy", hoy));
    assert!(!clave_resumen_vigente("uuid:2026-11-27", hoy));
}

/// Riesgo item 3 (verificación independiente 2026-11-21): fija la composición
/// exacta del saneamiento del set de notificados del loop de `main.rs`, ahora
/// con tres familias — compromisos (002), gastos programados (008) y resúmenes
/// de tarjeta (009). Ninguna clave de hoy puede caer antes de tiempo y ninguna
/// anticipada puede reprimir el aviso del día de su vencimiento.
#[test]
fn saneamiento_del_loop_cubre_las_tres_familias() {
    use chrono::Days;
    use kite::gastos_programados::clave_notificada_vigente;
    use kite::tarjetas::clave_resumen_vigente;
    use std::collections::HashSet;

    let hoy = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
    let fecha_hoy = hoy.format("%Y-%m-%d").to_string();
    let compromiso = uuid::Uuid::new_v4();
    let gasto = uuid::Uuid::new_v4();
    let tarjeta = uuid::Uuid::new_v4();

    let clave_compromiso = format!("{compromiso}:{fecha_hoy}");
    let clave_gasto_hoy = format!("gasto:{gasto}:{fecha_hoy}:hoy");
    let clave_gasto_anticipada = format!(
        "gasto:{gasto}:{}:anticipado",
        (hoy + Days::new(3)).format("%Y-%m-%d")
    );
    let clave_resumen_hoy =
        format!("resumen:{tarjeta}:2026-11:{fecha_hoy}:hoy");
    let venc_resumen = (hoy + Days::new(3)).format("%Y-%m-%d").to_string();
    let clave_resumen_anticipada =
        format!("resumen:{tarjeta}:2026-11:{venc_resumen}:anticipado");

    let mut set: HashSet<String> = HashSet::new();
    for clave in [
        &clave_compromiso,
        &clave_gasto_hoy,
        &clave_gasto_anticipada,
        &clave_resumen_hoy,
        &clave_resumen_anticipada,
    ] {
        set.insert(clave.clone());
    }
    set.insert("sin-formato".into());

    // Composición idéntica a la de main.rs.
    set.retain(|k| clave_notificada_vigente(k, hoy) || clave_resumen_vigente(k, hoy));

    for clave in [
        &clave_compromiso,
        &clave_gasto_hoy,
        &clave_gasto_anticipada,
        &clave_resumen_hoy,
        &clave_resumen_anticipada,
    ] {
        assert!(set.contains(clave), "debe conservarse al día de hoy: {clave}");
    }
    assert!(!set.contains("sin-formato"));

    // Al día siguiente caen las de «hoy» de las tres familias y sobreviven las anticipadas.
    let manana = hoy + Days::new(1);
    let mut segundo_dia = set.clone();
    segundo_dia.retain(|k| clave_notificada_vigente(k, manana) || clave_resumen_vigente(k, manana));
    assert!(!segundo_dia.contains(&clave_compromiso));
    assert!(!segundo_dia.contains(&clave_gasto_hoy));
    assert!(!segundo_dia.contains(&clave_resumen_hoy));
    assert!(segundo_dia.contains(&clave_gasto_anticipada));
    assert!(segundo_dia.contains(&clave_resumen_anticipada));

    // Pasada la fecha de vencimiento, la anticipada del resumen también cae.
    let despues = hoy + Days::new(4);
    let mut tercer_dia = set.clone();
    tercer_dia.retain(|k| clave_notificada_vigente(k, despues) || clave_resumen_vigente(k, despues));
    assert!(!tercer_dia.contains(&clave_resumen_anticipada));
    assert!(!tercer_dia.contains(&clave_gasto_anticipada));
}
