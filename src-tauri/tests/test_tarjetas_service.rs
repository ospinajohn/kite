//! Servicio de tarjetas de crédito (feature 009, T4/T5 — S9/S10/S11):
//! resúmenes por período con líneas y totales, cargo fijo, saldo anterior de
//! pagos parciales, estados, interés incluido/pendiente, badge, cupo y el
//! predicado de recordatorio (hoy y exactamente 3 días) con su clave de
//! saneamiento.

use chrono::{Local, NaiveDate};
use kite::models::tarjeta::{calcular_resumen, EstadoResumen};
use kite::models::{ConsumoTarjeta, PagoResumen, Tarjeta};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use kite::tarjetas::{
    alta_consumo, alta_tarjeta, borrar_consumo, clave_resumen_vigente, editar_tarjeta,
    historico_tarjeta, listar_tarjetas, pagar_resumen, resumenes_por_vencer,
    TipoRecordatorioResumen,
};
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn storages(db: &Path) -> (SqliteStorage, SqliteTarjetasStorage) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(db).unwrap();
    tarjetas.migrate().unwrap();
    (movements, tarjetas)
}

/// Tarjeta con fecha de creación controlada: el cargo fijo genera un resumen
/// por período desde la creación y los tests lo fijan.
fn tarjeta_creada(nombre: &str, creado: NaiveDate, cargo: i64) -> Tarjeta {
    let mut t = Tarjeta::new(
        nombre.into(),
        15,
        5,
        None,
        if cargo > 0 { Some(cargo) } else { None },
    )
    .unwrap();
    t.creado_en = creado
        .and_hms_opt(10, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .unwrap();
    t
}

fn consumo(
    tarjeta_id: Uuid,
    concepto: &str,
    monto: i64,
    fecha: NaiveDate,
    cuotas: u32,
    cuota: i64,
) -> ConsumoTarjeta {
    ConsumoTarjeta::new(tarjeta_id, concepto.into(), monto, fecha, cuotas, cuota).unwrap()
}

#[test]
fn resumenes_por_periodo_con_lineas_y_totales() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 11, 1), 0))
        .unwrap();
    // Antes del corte (10-11) cae en 2026-11; después (20-11) en 2026-12 (FR-T02).
    tarjetas
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let resp = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();

    // Períodos descendentes: la primera cuota del diferido (2026-12) y las 6 cuotas.
    let periodos: Vec<&str> = resp.resumenes.iter().map(|r| r.periodo.as_str()).collect();
    assert_eq!(
        periodos,
        vec!["2027-05", "2027-04", "2027-03", "2027-02", "2027-01", "2026-12", "2026-11"]
    );

    let nov = resp.resumenes.last().unwrap();
    assert_eq!(nov.estado, EstadoResumen::Cerrado); // corte 15-11 <= hoy, vence 05-12
    assert_eq!(nov.total_centavos, 300_000);
    assert_eq!(nov.fecha_corte, d(2026, 11, 15));
    assert_eq!(nov.fecha_vencimiento, d(2026, 12, 5));
    assert_eq!(nov.dias_para_vencer, 8);
    assert_eq!(nov.cuotas.len(), 1);
    assert_eq!(nov.cuotas[0].concepto, "Silla");
    assert_eq!(nov.cuotas[0].cuota_numero, 1);
    assert_eq!(nov.cuotas[0].cuotas_totales, 1);
    assert_eq!(nov.cuotas[0].cuota_centavos, 300_000);

    let dic = &resp.resumenes[5];
    assert_eq!(dic.estado, EstadoResumen::Abierto);
    assert_eq!(dic.total_centavos, 230_000);
    assert_eq!(dic.cuotas.len(), 1);
    assert_eq!(dic.cuotas[0].concepto, "Celular");
    assert_eq!(dic.cuotas[0].cuota_numero, 1);
    assert_eq!(dic.cuotas[0].cuotas_totales, 6);

    // Los consumos llegan con sus derivados (FR-T04).
    assert_eq!(resp.consumos.len(), 2);
    let cel = resp
        .consumos
        .iter()
        .find(|c| c.concepto == "Celular")
        .unwrap();
    assert_eq!(cel.interes_total_centavos, 180_000); // 6×230.000 − 1.200.000 (C5)
    assert_eq!(cel.periodo_inicial, "2026-12");
    assert_eq!(cel.cuotas_pagadas, 0);
    assert_eq!(cel.cuotas_restantes, 6);
}

#[test]
fn cargo_fijo_aparece_como_linea_propia_de_cada_resumen() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 10, 1), 50_000))
        .unwrap();
    tarjetas
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 10, 10), 1, 300_000))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let resp = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();

    // Con cargo fijo hay resumen en cada período desde la creación (2026-10).
    let oct = resp
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-10")
        .unwrap();
    assert_eq!(oct.cargo_fijo_centavos, 50_000);
    assert_eq!(oct.total_centavos, 350_000); // cuota 300.000 + cargo 50.000
                                             // El período intermedio sin consumos también suma el cargo (US3.4).
    let nov = resp
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-11")
        .unwrap();
    assert!(nov.cuotas.is_empty());
    assert_eq!(nov.cargo_fijo_centavos, 50_000);
    assert_eq!(nov.total_centavos, 50_000);
    assert_eq!(nov.estado, EstadoResumen::Cerrado);
}

#[test]
fn pago_parcial_arrastra_saldo_al_resumen_siguiente() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 11, 1), 0))
        .unwrap();
    tarjetas
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let fecha_pago = Local::now().date_naive();
    let resp = pagar_resumen(&tarjetas, hoy, t.id, "2026-11", 200_000, fecha_pago).unwrap();
    assert_eq!(resp.pago.monto_centavos, 200_000);
    assert_eq!(resp.pago.total_centavos, 300_000);
    assert_eq!(resp.pago.saldo_impago_centavos, 100_000);
    assert_eq!(resp.resumen.estado, EstadoResumen::Pagado);
    assert_eq!(resp.resumen.pagado_centavos, Some(200_000));
    assert_eq!(resp.resumen.fecha_pago, Some(fecha_pago));
    assert_eq!(resp.movimiento.concepto, "Pago tarjeta Visa 2026-11");

    // US4.4: el saldo impago aparece como línea propia del resumen siguiente.
    let hist = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();
    let dic = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-12")
        .unwrap();
    assert_eq!(dic.saldo_anterior_centavos, 100_000);
    assert_eq!(dic.total_centavos, 100_000);
    assert_eq!(dic.estado, EstadoResumen::Abierto);
}

#[test]
fn estados_abierto_cerrado_vencido_y_pagado() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 10, 1), 0))
        .unwrap();
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Octubre",
            100_000,
            d(2026, 10, 10),
            1,
            100_000,
        ))
        .unwrap();
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Noviembre",
            200_000,
            d(2026, 11, 10),
            1,
            200_000,
        ))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let hist = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();
    let estado_de = |periodo: &str| {
        hist.resumenes
            .iter()
            .find(|r| r.periodo == periodo)
            .unwrap()
            .estado
    };
    // 2026-10 cerró el 15-10 y venció el 05-11: vencido (US3.2).
    assert_eq!(estado_de("2026-10"), EstadoResumen::Vencido);
    // 2026-11 cerró el 15-11 y vence el 05-12: cerrado pendiente de pago.
    assert_eq!(estado_de("2026-11"), EstadoResumen::Cerrado);
    // 2026-12 todavía no cierra: abierto (US3.1).
    assert_eq!(estado_de("2026-12"), EstadoResumen::Abierto);

    // Al pagar 2026-11 queda pagado; el vencido de 2026-10 sigue debiéndose.
    pagar_resumen(
        &tarjetas,
        hoy,
        t.id,
        "2026-11",
        200_000,
        Local::now().date_naive(),
    )
    .unwrap();
    let hist = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();
    let nov = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-11")
        .unwrap();
    assert_eq!(nov.estado, EstadoResumen::Pagado);
    let oct = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-10")
        .unwrap();
    assert_eq!(oct.estado, EstadoResumen::Vencido);
}

#[test]
fn interes_incluido_pendiente_y_meses_restantes() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 11, 1), 0))
        .unwrap();
    // Diferido 6×230.000 sobre 1.200.000: capital lineal 200.000 por cuota.
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let hist = historico_tarjeta(&tarjetas, hoy, t.id).unwrap();
    let dic = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-12")
        .unwrap();
    // Interés de la cuota del resumen: 230.000 − 200.000.
    assert_eq!(dic.interes_incluido_centavos, 30_000);
    // Interés embebido en las 6 cuotas futuras (C3).
    assert_eq!(dic.interes_pendiente_centavos, 180_000);
    assert_eq!(dic.meses_restantes, 6);
    let ene = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2027-01")
        .unwrap();
    assert_eq!(ene.interes_incluido_centavos, 30_000);
    assert_eq!(ene.interes_pendiente_centavos, 180_000);
    assert_eq!(ene.meses_restantes, 6);

    // Un mes después (antes del corte de enero): la cuota 2026-12 ya venció (S10).
    let hoy2 = d(2027, 1, 14);
    let hist = historico_tarjeta(&tarjetas, hoy2, t.id).unwrap();
    let dic = hist
        .resumenes
        .iter()
        .find(|r| r.periodo == "2026-12")
        .unwrap();
    assert_eq!(dic.interes_incluido_centavos, 30_000);
    assert_eq!(dic.interes_pendiente_centavos, 150_000); // 5×230.000 − 1.000.000
    assert_eq!(dic.meses_restantes, 5);
}

#[test]
fn badge_y_totales_de_la_tarjeta() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let t = tarjetas
        .save_tarjeta(tarjeta_creada("Visa", d(2026, 10, 1), 0))
        .unwrap();
    // Un resumen vencido impago (2026-10) y consumo abierto en 2026-12.
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Octubre",
            100_000,
            d(2026, 10, 10),
            1,
            100_000,
        ))
        .unwrap();
    tarjetas
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();

    let hoy = d(2026, 11, 27);
    let resp = listar_tarjetas(&tarjetas, hoy).unwrap();
    assert_eq!(resp.tarjetas.len(), 1);
    let v = &resp.tarjetas[0];
    assert_eq!(v.badge, 1); // solo el 2026-10 cerrado impago
    assert_eq!(v.resumen_cerrado_impago_centavos, 100_000);
    assert_eq!(v.resumen_abierto_total_centavos, 230_000); // período abierto 2026-12
    assert_eq!(v.proximo_corte, d(2026, 12, 15));
    // El impago vencido manda sobre el período abierto.
    assert_eq!(v.proximo_vencimiento, d(2026, 11, 5));
    // Capital pendiente del diferido abierto (ninguna cuota vencida).
    assert_eq!(v.cupo_usado_centavos, 1_200_000);
    assert_eq!(v.cupo_disponible_centavos, None); // sin cupo no se muestra (US6.2)
}

#[test]
fn alta_edicion_y_borrado_por_el_servicio() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let hoy = d(2026, 11, 27);

    let v = alta_tarjeta(
        &tarjetas,
        hoy,
        "  Visa  ".into(),
        15,
        5,
        Some(500_000_000),
        Some(50_000),
        None,
        None,
    )
    .unwrap();
    assert_eq!(v.nombre, "Visa");
    assert_eq!(v.dia_corte, 15);
    assert_eq!(v.cupo_disponible_centavos, Some(500_000_000));
    assert_eq!(v.resumen_abierto_total_centavos, 50_000); // solo el cargo fijo
    assert_eq!(v.badge, 0);

    // Edición (US1.2): sin cupo el indicador desaparece.
    let upd = editar_tarjeta(
        &tarjetas,
        hoy,
        v.id,
        "Visa Gold".into(),
        15,
        5,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(upd.nombre, "Visa Gold");
    assert_eq!(upd.cupo_disponible_centavos, None);
    assert_eq!(upd.cargo_fijo_mensual_centavos, 0);

    let cv = alta_consumo(
        &tarjetas,
        hoy,
        v.id,
        "  Celular  ".into(),
        1_200_000,
        d(2026, 11, 20),
        6,
        230_000,
    )
    .unwrap();
    assert_eq!(cv.concepto, "Celular");
    assert_eq!(cv.interes_total_centavos, 180_000);
    assert_eq!(cv.periodo_inicial, "2026-12");
    assert_eq!(cv.cuotas_restantes, 6);

    // Tarjeta inexistente y consumo inválido, con mensajes en español.
    let err = alta_consumo(
        &tarjetas,
        hoy,
        Uuid::new_v4(),
        "X".into(),
        1_000,
        hoy,
        1,
        1_000,
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("Tarjeta no encontrada"),
        "mensaje: {err}"
    );
    let err = alta_consumo(
        &tarjetas,
        hoy,
        v.id,
        "X".into(),
        0,
        d(2026, 11, 20),
        1,
        1_000,
    )
    .unwrap_err();
    assert!(err.to_string().contains("mayor que cero"), "mensaje: {err}");

    // Borrar: sin cuotas facturadas se puede.
    borrar_consumo(&tarjetas, hoy, cv.id).unwrap();
    let hist = historico_tarjeta(&tarjetas, hoy, v.id).unwrap();
    assert!(hist.consumos.is_empty());

    let err = historico_tarjeta(&tarjetas, hoy, Uuid::new_v4()).unwrap_err();
    assert!(
        err.to_string().contains("Tarjeta no encontrada"),
        "mensaje: {err}"
    );
}

#[test]
fn resumenes_por_vencer_hoy_y_exactamente_3_dias() {
    let hoy = d(2026, 11, 10);
    // Período 2026-10: cerró el 15-10; con vencimiento el 10-11 vence hoy.
    let mut t1 = tarjeta_creada("A", d(2026, 10, 1), 0);
    t1.dia_vencimiento = 10;
    let c1 = consumo(t1.id, "Octubre", 100_000, d(2026, 10, 10), 1, 100_000);
    let r_hoy = calcular_resumen(&t1, "2026-10", std::slice::from_ref(&c1), 0, None, hoy).unwrap();
    assert_eq!(r_hoy.estado, EstadoResumen::Cerrado);

    // Con vencimiento el 13-11 vence exactamente en 3 días.
    let mut t2 = tarjeta_creada("B", d(2026, 10, 1), 0);
    t2.dia_vencimiento = 13;
    let r_3dias =
        calcular_resumen(&t2, "2026-10", std::slice::from_ref(&c1), 0, None, hoy).unwrap();
    assert_eq!(r_3dias.estado, EstadoResumen::Cerrado);

    // Vencido (05-11 < hoy), abierto y pagado no generan recordatorio.
    let mut t3 = tarjeta_creada("C", d(2026, 9, 1), 0);
    t3.dia_vencimiento = 5;
    let r_vencido =
        calcular_resumen(&t3, "2026-10", std::slice::from_ref(&c1), 0, None, hoy).unwrap();
    assert_eq!(r_vencido.estado, EstadoResumen::Vencido);
    let t4 = tarjeta_creada("D", d(2026, 11, 1), 0);
    let c_abierto = consumo(t4.id, "Noviembre", 100_000, d(2026, 11, 10), 1, 100_000);
    let r_abierto = calcular_resumen(&t4, "2026-11", &[c_abierto], 0, None, hoy).unwrap();
    assert_eq!(r_abierto.estado, EstadoResumen::Abierto);
    let pago = PagoResumen {
        id: Uuid::new_v4(),
        tarjeta_id: t4.id,
        periodo: "2026-10".into(),
        total_resumen_centavos: 100_000,
        monto_centavos: 100_000,
        saldo_impago_centavos: 0,
        fecha: hoy,
        movimiento_id: Uuid::new_v4(),
        creado_en: Local::now(),
    };
    let r_pagado = calcular_resumen(&t4, "2026-10", &[c1], 0, Some(&pago), hoy).unwrap();
    assert_eq!(r_pagado.estado, EstadoResumen::Pagado);

    let recs = resumenes_por_vencer(
        &[
            r_hoy.clone(),
            r_3dias.clone(),
            r_vencido,
            r_abierto,
            r_pagado,
        ],
        hoy,
    );
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].tipo, TipoRecordatorioResumen::Hoy);
    assert_eq!(recs[0].periodo, "2026-10");
    assert_eq!(recs[0].monto_centavos, 100_000);
    assert_eq!(
        recs[0].clave(),
        format!("resumen:{}:2026-10:{}:hoy", t1.id, hoy.format("%Y-%m-%d"))
    );
    assert_eq!(recs[1].tipo, TipoRecordatorioResumen::Anticipado);
    assert_eq!(
        recs[1].clave(),
        format!(
            "resumen:{}:2026-10:{}:anticipado",
            t2.id,
            (hoy + chrono::Days::new(3)).format("%Y-%m-%d")
        )
    );
}

#[test]
fn clave_resumen_vigente_conserva_la_anticipada() {
    let hoy = d(2026, 11, 10);
    let id = Uuid::new_v4();

    let clave_hoy = format!("resumen:{id}:2026-10:{}:hoy", hoy.format("%Y-%m-%d"));
    assert!(clave_resumen_vigente(&clave_hoy, hoy));
    // Mañana la clave de hoy ya no sirve (se notificó una sola vez).
    assert!(!clave_resumen_vigente(
        &clave_hoy,
        hoy + chrono::Days::new(1)
    ));

    let clave_anticipada = format!(
        "resumen:{id}:2026-10:{}:anticipado",
        (hoy + chrono::Days::new(3)).format("%Y-%m-%d")
    );
    assert!(clave_resumen_vigente(&clave_anticipada, hoy));
    assert!(clave_resumen_vigente(
        &clave_anticipada,
        hoy + chrono::Days::new(2)
    ));
    // El día del vencimiento sigue vigente (la anticipada no suprime la de hoy).
    assert!(clave_resumen_vigente(
        &clave_anticipada,
        hoy + chrono::Days::new(3)
    ));
    assert!(!clave_resumen_vigente(
        &clave_anticipada,
        hoy + chrono::Days::new(4)
    ));

    // Claves de compromisos/gastos y basura no son claves de resumen.
    let clave_compromiso = format!("{}:{}", id, hoy.format("%Y-%m-%d"));
    assert!(!clave_resumen_vigente(&clave_compromiso, hoy));
    let clave_gasto = format!("gasto:{id}:{}:hoy", hoy.format("%Y-%m-%d"));
    assert!(!clave_resumen_vigente(&clave_gasto, hoy));
    assert!(!clave_resumen_vigente("basura", hoy));
    assert!(!clave_resumen_vigente("resumen:no-id:2026-10", hoy));
}

/// Verificación independiente 2026-11-21 (hallazgo bloqueante): el período de
/// cada cuota se deriva del día de corte, así que mover el corte después de
/// haber pagado reasignaba cuotas ya pagadas — la plata pagada reaparecía como
/// deuda y otra cuota quedaba «cubierta» por un pago que no la cubrió.
#[test]
fn cambiar_el_dia_de_corte_rechazado_si_hay_resumenes_pagados() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, tarjetas) = storages(&db);
    let hoy = d(2026, 9, 27);

    let t = alta_tarjeta(&tarjetas, hoy, "Visa".into(), 15, 5, None, None, None, None).unwrap();
    // Compra del 20-09 con corte 15: la primera cuota cae en 2026-10.
    alta_consumo(
        &tarjetas,
        hoy,
        t.id,
        "Celular".into(),
        1_200_000,
        d(2026, 9, 20),
        6,
        230_000,
    )
    .unwrap();

    // Antes de pagar nada, cambiar el corte es legítimo (corrige un error de carga).
    let sin_pagos = editar_tarjeta(
        &tarjetas,
        hoy,
        t.id,
        "Visa".into(),
        20,
        5,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(sin_pagos.dia_corte, 20);
    editar_tarjeta(
        &tarjetas,
        hoy,
        t.id,
        "Visa".into(),
        15,
        5,
        None,
        None,
        None,
        None,
    )
    .unwrap();

    // Con el resumen 2026-10 pagado, mover el corte se rechaza.
    let hoy_pago = d(2026, 10, 20);
    pagar_resumen(&tarjetas, hoy_pago, t.id, "2026-10", 230_000, hoy_pago).unwrap();
    let pagos_antes = tarjetas.pagos_de_tarjeta(t.id).unwrap().len();
    let consumos_antes = tarjetas.list_consumos(t.id).unwrap().len();

    let rechazo = editar_tarjeta(
        &tarjetas,
        hoy_pago,
        t.id,
        "Visa".into(),
        25,
        5,
        None,
        None,
        None,
        None,
    );
    let msg = rechazo
        .err()
        .map(|e| e.to_string())
        .expect("esperaba rechazo al mover el corte después de un pago");
    assert!(
        msg.contains("día de corte"),
        "el mensaje debe explicar el motivo: {msg}"
    );
    assert_eq!(tarjetas.pagos_de_tarjeta(t.id).unwrap().len(), pagos_antes);
    assert_eq!(tarjetas.list_consumos(t.id).unwrap().len(), consumos_antes);
    assert_eq!(
        tarjetas.get_tarjeta(t.id).unwrap().unwrap().dia_corte,
        15,
        "la tarjeta no debe quedar modificada"
    );

    // Cambiar nombre, vencimiento, cupo o cargo fijo sigue permitido.
    let permitido = editar_tarjeta(
        &tarjetas,
        hoy_pago,
        t.id,
        "Visa Gold".into(),
        15,
        10,
        Some(300_000_000),
        Some(0),
        None,
        None,
    )
    .unwrap();
    assert_eq!(permitido.nombre, "Visa Gold");
    assert_eq!(permitido.dia_vencimiento, 10);
}
