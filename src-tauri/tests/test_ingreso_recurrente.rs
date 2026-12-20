//! Confirmar un ingreso recurrente (revision-ux S2): un período ya
//! confirmado se rechaza sin guardar otro movimiento.

use chrono::NaiveDate;
use kite::app::confirmar_ingreso_recurrente_en;
use kite::config::{ConfigPort, IngresoRecurrente, SqliteConfigStorage};
use kite::models::MovementType;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::{tempdir, TempDir};

fn entorno() -> (TempDir, SqliteConfigStorage, SqliteStorage) {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let storage = SqliteStorage::new(&db).unwrap();
    storage.migrate().unwrap();
    let config = SqliteConfigStorage::new(&db).unwrap();
    config.migrate().unwrap();
    config
        .add_ingreso_recurrente(&IngresoRecurrente {
            id: "sueldo".into(),
            concepto: "Sueldo".into(),
            monto_centavos: 1_775_000,
            frecuencia: "quincenal".into(),
            dia_1: 15,
            dia_2: Some(30),
            ultimo_periodo_confirmado: None,
        })
        .unwrap();
    (dir, config, storage)
}

fn hoy() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()
}

#[test]
fn la_primera_confirmacion_guarda_el_ingreso_y_marca_el_periodo() {
    let (_d, config, storage) = entorno();

    confirmar_ingreso_recurrente_en(&config, &storage, "sueldo", "2026-12-Q2", None, hoy())
        .unwrap();

    let movs = storage.query(None, None).unwrap();
    assert_eq!(movs.len(), 1);
    assert_eq!(movs[0].tipo, MovementType::Ingreso);
    assert_eq!(movs[0].monto_centavos, 1_775_000);
    let item = config.list_ingresos_recurrentes().unwrap().remove(0);
    assert_eq!(
        item.ultimo_periodo_confirmado.as_deref(),
        Some("2026-12-Q2")
    );
}

#[test]
fn confirmar_dos_veces_el_mismo_periodo_se_rechaza_sin_duplicar() {
    let (_d, config, storage) = entorno();
    confirmar_ingreso_recurrente_en(&config, &storage, "sueldo", "2026-12-Q2", None, hoy())
        .unwrap();

    let err =
        confirmar_ingreso_recurrente_en(&config, &storage, "sueldo", "2026-12-Q2", None, hoy())
            .unwrap_err();

    assert_eq!(err, "Este ingreso ya se registró en este período");
    assert_eq!(storage.query(None, None).unwrap().len(), 1);
}

#[test]
fn otro_periodo_si_se_puede_confirmar() {
    let (_d, config, storage) = entorno();
    confirmar_ingreso_recurrente_en(&config, &storage, "sueldo", "2026-12-Q1", None, hoy())
        .unwrap();

    confirmar_ingreso_recurrente_en(
        &config,
        &storage,
        "sueldo",
        "2026-12-Q2",
        Some(900_000),
        hoy(),
    )
    .unwrap();

    let movs = storage.query(None, None).unwrap();
    assert_eq!(movs.len(), 2);
    let item = config.list_ingresos_recurrentes().unwrap().remove(0);
    assert_eq!(
        item.ultimo_periodo_confirmado.as_deref(),
        Some("2026-12-Q2")
    );
}

#[test]
fn monto_cero_sigue_rechazandose() {
    let (_d, config, storage) = entorno();

    let err =
        confirmar_ingreso_recurrente_en(&config, &storage, "sueldo", "2026-12-Q2", Some(0), hoy())
            .unwrap_err();

    assert_eq!(err, "El monto debe ser mayor a cero");
    assert!(storage.query(None, None).unwrap().is_empty());
}
