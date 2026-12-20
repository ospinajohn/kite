//! Puerto/adaptador de tarjetas de crédito (feature 009, T3 — S12/S14):
//! CRUD de tarjeta y consumo, pago atómico que crea el único movimiento de
//! caja, rechazo del segundo pago sin efectos, saldo impago del pago parcial,
//! borrado rechazado de consumos con cuotas ya facturadas y cupo usado.

use chrono::{Local, NaiveDate};
use kite::models::{
    calcular_resumen, cupo_disponible_centavos, cupo_usado_centavos, ConsumoTarjeta, MovementType,
    Tarjeta,
};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::{TarjetasError, TarjetasPort};
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use std::path::Path;
use tempfile::tempdir;
use uuid::Uuid;

/// Migra movements (001–004) antes que tarjetas (006): las tablas nuevas
/// referencia movements(id), igual que en AppState::new.
fn storages(db: &Path) -> (SqliteStorage, SqliteTarjetasStorage) {
    let movements = SqliteStorage::new(db).unwrap();
    movements.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(db).unwrap();
    tarjetas.migrate().unwrap();
    (movements, tarjetas)
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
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
fn crud_roundtrip_de_tarjeta_y_consumo() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);

    let t = storage
        .save_tarjeta(Tarjeta::new("  Visa  ".into(), 15, 5, Some(500_000_000), None).unwrap())
        .unwrap();
    assert_eq!(t.nombre, "Visa"); // el dominio trimea (FR-T01)
    assert_eq!(t.dia_corte, 15);
    assert_eq!(t.dia_vencimiento, 5);
    assert_eq!(t.cupo_centavos, Some(500_000_000));
    assert_eq!(t.cargo_fijo_mensual_centavos, 0);
    assert!(t.activa);

    let loaded = storage.get_tarjeta(t.id).unwrap().unwrap();
    assert_eq!(loaded.nombre, "Visa");
    assert_eq!(loaded.cupo_centavos, Some(500_000_000));
    assert_eq!(loaded.creado_en, t.creado_en);

    // Edición (US1.2): los resúmenes se recalculan con los nuevos valores.
    let upd = loaded
        .update("Visa Gold".into(), 20, 10, Some(600_000_000), Some(50_000))
        .unwrap();
    let saved_upd = storage.update_tarjeta(upd.clone()).unwrap();
    assert_eq!(saved_upd.nombre, "Visa Gold");
    assert_eq!(saved_upd.dia_corte, 20);
    assert_eq!(saved_upd.dia_vencimiento, 10);
    assert_eq!(saved_upd.cargo_fijo_mensual_centavos, 50_000);
    let reloaded = storage.get_tarjeta(t.id).unwrap().unwrap();
    assert_eq!(reloaded.dia_corte, 20);

    // Tarjeta inexistente: get → None, update → NotFound.
    assert!(storage.get_tarjeta(Uuid::new_v4()).unwrap().is_none());
    let mut fantasma = reloaded.clone();
    fantasma.id = Uuid::new_v4();
    match storage.update_tarjeta(fantasma) {
        Err(TarjetasError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
    assert_eq!(storage.list_tarjetas().unwrap().len(), 1);

    // Consumos: el dominio trimea el concepto (FR-T04).
    let c1 = storage
        .save_consumo(consumo(
            t.id,
            "  Celular  ",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();
    assert_eq!(c1.concepto, "Celular");
    let c2 = storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();
    let loaded = storage.get_consumo(c1.id).unwrap().unwrap();
    assert_eq!(loaded.concepto, "Celular");
    assert_eq!(loaded.cuotas, 6);
    assert_eq!(loaded.cuota_centavos, 230_000);
    assert!(storage.get_consumo(Uuid::new_v4()).unwrap().is_none());

    // Orden por fecha ASC (FR-T04).
    let fechas: Vec<NaiveDate> = storage
        .list_consumos(t.id)
        .unwrap()
        .iter()
        .map(|c| c.fecha)
        .collect();
    assert_eq!(fechas, vec![c2.fecha, c1.fecha]);
    assert!(storage.list_consumos(Uuid::new_v4()).unwrap().is_empty());
}

#[test]
fn pago_atomico_crea_movimiento_y_registra_pago() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    let hoy = d(2026, 11, 20); // corte 15-11 ya pasó: el resumen 2026-11 está cerrado
    let fecha_pago = Local::now().date_naive();
    let res = storage
        .pagar_resumen_atomico(t.id, "2026-11", 300_000, fecha_pago, hoy)
        .unwrap();

    // FR-T06: el pago es el único gasto de caja (C1/FR-T07).
    assert_eq!(res.movimiento.tipo, MovementType::Gasto);
    assert_eq!(res.movimiento.concepto, "Pago tarjeta Visa 2026-11");
    assert_eq!(res.movimiento.monto_centavos, 300_000);
    assert_eq!(res.movimiento.fecha, fecha_pago);
    let historial = movements.query(None, None).unwrap();
    assert_eq!(historial.len(), 1);
    assert_eq!(historial[0].id, res.movimiento.id);

    assert_eq!(res.pago.tarjeta_id, t.id);
    assert_eq!(res.pago.periodo, "2026-11");
    assert_eq!(res.pago.total_resumen_centavos, 300_000);
    assert_eq!(res.pago.monto_centavos, 300_000);
    assert_eq!(res.pago.saldo_impago_centavos, 0);
    assert_eq!(res.pago.movimiento_id, res.movimiento.id);

    let pago = storage.pago_de_periodo(t.id, "2026-11").unwrap().unwrap();
    assert_eq!(pago.monto_centavos, 300_000);
    assert_eq!(pago.fecha, fecha_pago);
    assert_eq!(storage.pagos_de_tarjeta(t.id).unwrap().len(), 1);

    // Pagar una tarjeta inexistente → NotFound sin insertar nada.
    match storage.pagar_resumen_atomico(Uuid::new_v4(), "2026-11", 300_000, fecha_pago, hoy) {
        Err(TarjetasError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
}

#[test]
fn segundo_pago_rechazado_sin_movimientos_nuevos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    let hoy = d(2026, 11, 20);
    let fecha_pago = Local::now().date_naive();
    storage
        .pagar_resumen_atomico(t.id, "2026-11", 300_000, fecha_pago, hoy)
        .unwrap();

    // FR-T06: idempotencia por (tarjeta, período), sin duplicar el movimiento.
    match storage.pagar_resumen_atomico(t.id, "2026-11", 300_000, fecha_pago, hoy) {
        Err(TarjetasError::Integrity(msg)) => {
            assert!(msg.contains("ya tiene un pago"), "mensaje: {msg}");
        }
        other => panic!("esperaba Integrity, obtuve: {other:?}"),
    }
    assert_eq!(movements.query(None, None).unwrap().len(), 1);
    let pago = storage.pago_de_periodo(t.id, "2026-11").unwrap().unwrap();
    assert_eq!(pago.monto_centavos, 300_000);
}

#[test]
fn pago_parcial_registra_saldo_impago_que_arrastra_el_dominio() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    let hoy = d(2026, 11, 20);
    let fecha_pago = Local::now().date_naive();
    let res = storage
        .pagar_resumen_atomico(t.id, "2026-11", 200_000, fecha_pago, hoy)
        .unwrap();

    // C3/FR-T06: el saldo impago queda registrado en el pago.
    assert_eq!(res.pago.total_resumen_centavos, 300_000);
    assert_eq!(res.pago.monto_centavos, 200_000);
    assert_eq!(res.pago.saldo_impago_centavos, 100_000);

    // El dominio lo convierte en saldo anterior del resumen siguiente (FR-T05).
    let consumos = storage.list_consumos(t.id).unwrap();
    let pagos = storage.pagos_de_tarjeta(t.id).unwrap();
    let siguiente = calcular_resumen(
        &t,
        "2026-12",
        &consumos,
        pagos[0].saldo_impago_centavos,
        None,
        hoy,
    )
    .unwrap();
    assert_eq!(siguiente.saldo_anterior_centavos, 100_000);
    assert_eq!(siguiente.total_centavos, 100_000);
}

#[test]
fn borrar_consumo_con_cuotas_facturadas_rechazado() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();

    // Antes del corte (15-11): el consumo todavía no cayó en un resumen cerrado.
    let c1 = storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();
    storage.delete_consumo(c1.id, d(2026, 11, 14)).unwrap();
    assert!(storage.get_consumo(c1.id).unwrap().is_none());

    // Con el período ya cerrado, la cuota fue facturada: no se puede borrar (S7).
    let c2 = storage
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 10),
            6,
            230_000,
        ))
        .unwrap();
    match storage.delete_consumo(c2.id, d(2026, 11, 15)) {
        Err(TarjetasError::Integrity(msg)) => {
            assert!(msg.contains("no se puede eliminar"), "mensaje: {msg}");
        }
        other => panic!("esperaba Integrity, obtuve: {other:?}"),
    }
    assert!(storage.get_consumo(c2.id).unwrap().is_some());

    // Inexistente → NotFound.
    match storage.delete_consumo(Uuid::new_v4(), d(2026, 11, 15)) {
        Err(TarjetasError::NotFound(_)) => {}
        other => panic!("esperaba NotFound, obtuve: {other:?}"),
    }
}

#[test]
fn cupo_usado_y_disponible_desde_el_puerto() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, Some(500_000_000), None).unwrap())
        .unwrap();
    // Diferido 6×230.000 sobre 1.200.000 (período 2026-11) y una compra saldada a 1 cuota.
    storage
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 10),
            6,
            230_000,
        ))
        .unwrap();
    storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    // Pago parcial del resumen 2026-11 (cuotas 230.000 + 300.000).
    let hoy = d(2026, 11, 27);
    let res = storage
        .pagar_resumen_atomico(t.id, "2026-11", 430_000, Local::now().date_naive(), hoy)
        .unwrap();
    assert_eq!(res.pago.saldo_impago_centavos, 100_000);

    // FR-T10: usado = capital pendiente (1.000.000) + saldo impago (100.000).
    let consumos = storage.list_consumos(t.id).unwrap();
    let pagos = storage.pagos_de_tarjeta(t.id).unwrap();
    let usado = cupo_usado_centavos(&consumos, &pagos, 15, hoy);
    assert_eq!(usado, 1_100_000);
    assert_eq!(
        cupo_disponible_centavos(t.cupo_centavos, usado),
        Some(498_900_000)
    );

    // Sin cupo configurado no hay indicador (US6.2).
    let sin_cupo = storage
        .save_tarjeta(Tarjeta::new("Master".into(), 15, 5, None, None).unwrap())
        .unwrap();
    let consumos_mc = storage.list_consumos(sin_cupo.id).unwrap();
    let pagos_mc = storage.pagos_de_tarjeta(sin_cupo.id).unwrap();
    let usado_mc = cupo_usado_centavos(&consumos_mc, &pagos_mc, 15, hoy);
    assert_eq!(usado_mc, 0);
    assert_eq!(
        cupo_disponible_centavos(sin_cupo.cupo_centavos, usado_mc),
        None
    );
}

#[test]
fn validaciones_de_pago_rechazadas_sin_efectos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    // Compra después del corte: su primera cuota cae en el resumen 2026-12 (FR-T02).
    storage
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();

    // Hoy, después del corte de diciembre: 2026-12 quedó cerrado y es pagable.
    let hoy = d(2026, 12, 20);
    let fecha_pago = Local::now().date_naive();
    let errores = [
        storage.pagar_resumen_atomico(t.id, "2026-12", 0, fecha_pago, hoy), // monto <= 0
        storage.pagar_resumen_atomico(t.id, "2026-12", 230_001, fecha_pago, hoy), // > total
        storage.pagar_resumen_atomico(t.id, "2027-06", 230_000, fecha_pago, hoy), // período futuro
        storage.pagar_resumen_atomico(t.id, "2027-6", 230_000, fecha_pago, hoy), // período inválido
        storage.pagar_resumen_atomico(t.id, "2026-10", 230_000, fecha_pago, hoy), // vacío
    ];
    for res in &errores {
        match res {
            Err(TarjetasError::Integrity(msg)) => {
                assert!(!msg.is_empty(), "mensaje: {msg}");
            }
            other => panic!("esperaba Integrity, obtuve: {other:?}"),
        }
    }
    assert!(storage.pago_de_periodo(t.id, "2026-12").unwrap().is_none());
    assert!(movements.query(None, None).unwrap().is_empty());

    // Con monto exacto del total del resumen cerrado sí procede.
    let res = storage
        .pagar_resumen_atomico(t.id, "2026-12", 230_000, fecha_pago, hoy)
        .unwrap();
    assert_eq!(res.pago.monto_centavos, 230_000);
}

/// revision-ux S9: el mensaje de un pago mayor que el resumen habla en pesos
/// y con el mes por su nombre, no en «centavos» ni con la clave `2026-12`.
#[test]
fn pago_mayor_que_el_resumen_explica_el_total_en_pesos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (_movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    storage
        .save_consumo(consumo(
            t.id,
            "Celular",
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000,
        ))
        .unwrap();

    let hoy = d(2026, 12, 20);
    match storage.pagar_resumen_atomico(t.id, "2026-12", 230_001, hoy, hoy) {
        Err(TarjetasError::Integrity(msg)) => assert_eq!(
            msg,
            "El monto supera el total del resumen de diciembre 2026 ($ 230.000)"
        ),
        other => panic!("esperaba Integrity, obtuve: {other:?}"),
    }
}

/// FR-T06/C3: el resumen **abierto** no se paga. Si se permitiera, las cuotas
/// que entren después en ese mismo período quedarían impagables para siempre
/// (`UNIQUE(tarjeta, período)`) y el resumen mostraría «pagado» un total que
/// ya creció.
#[test]
fn pago_del_resumen_abierto_rechazado_sin_movimientos() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let (movements, storage) = storages(&db);
    let t = storage
        .save_tarjeta(Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap())
        .unwrap();
    storage
        .save_consumo(consumo(t.id, "Silla", 300_000, d(2026, 11, 10), 1, 300_000))
        .unwrap();

    // 2026-11-10: el corte (15-11) todavía no llegó, el resumen 2026-11 está abierto.
    let hoy = d(2026, 11, 10);
    match storage.pagar_resumen_atomico(t.id, "2026-11", 300_000, hoy, hoy) {
        Err(TarjetasError::Integrity(msg)) => assert!(
            msg.contains("abierto"),
            "el mensaje debe explicar que el resumen sigue abierto: {msg}"
        ),
        other => panic!("esperaba Integrity por resumen abierto, obtuve: {other:?}"),
    }
    assert!(storage.pago_de_periodo(t.id, "2026-11").unwrap().is_none());
    assert_eq!(movements.query(None, None).unwrap().len(), 0);

    // Un período futuro tampoco tiene resumen que pagar.
    match storage.pagar_resumen_atomico(t.id, "2027-01", 300_000, hoy, hoy) {
        Err(TarjetasError::Integrity(msg)) => assert!(msg.contains("no tiene resumen"), "{msg}"),
        other => panic!("esperaba Integrity por período futuro, obtuve: {other:?}"),
    }
    assert_eq!(movements.query(None, None).unwrap().len(), 0);
}
