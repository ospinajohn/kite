//! Registro de gastos e ingresos desde el formulario: un error de validación
//! o de la base llega a la UI en vez de perderse (antes el comando respondía
//! OK aunque no se hubiera guardado nada).

use chrono::{Duration, Local};
use kite::app::registrar_movimiento;
use kite::models::MovementType;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::{tempdir, TempDir};

fn storage() -> (TempDir, SqliteStorage) {
    let dir = tempdir().unwrap();
    let s = SqliteStorage::new(&dir.path().join("kite.db")).unwrap();
    s.migrate().unwrap();
    (dir, s)
}

#[test]
fn un_gasto_valido_se_guarda() {
    let (_d, s) = storage();
    let hoy = Local::now().date_naive();
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        hoy,
        None,
    )
    .unwrap();
    assert_eq!(m.monto_centavos, 25_000);
    let todos = s.query(Some(hoy), Some(hoy)).unwrap();
    assert_eq!(todos.len(), 1);
    assert_eq!(todos[0].tipo, MovementType::Gasto);
}

#[test]
fn un_ingreso_valido_se_guarda() {
    let (_d, s) = storage();
    let hoy = Local::now().date_naive();
    registrar_movimiento(
        &s,
        MovementType::Ingreso,
        3_200_000,
        "Nómina".into(),
        hoy,
        None,
    )
    .unwrap();
    assert_eq!(
        s.query(Some(hoy), Some(hoy)).unwrap()[0].tipo,
        MovementType::Ingreso
    );
}

#[test]
fn una_fecha_futura_devuelve_el_error_y_no_guarda() {
    let (_d, s) = storage();
    let manana = Local::now().date_naive() + Duration::days(1);
    let err = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        manana,
        None,
    )
    .unwrap_err();
    assert!(err.starts_with("Fecha inválida"), "mensaje: {err}");
    assert!(s.query(None, None).unwrap().is_empty());
}

#[test]
fn monto_y_concepto_invalidos_devuelven_el_error() {
    let (_d, s) = storage();
    let hoy = Local::now().date_naive();
    let err =
        registrar_movimiento(&s, MovementType::Gasto, 0, "Almuerzo".into(), hoy, None).unwrap_err();
    assert!(err.starts_with("Monto inválido"), "mensaje: {err}");
    let err = registrar_movimiento(&s, MovementType::Ingreso, 1_000, "   ".into(), hoy, None)
        .unwrap_err();
    assert!(err.starts_with("Concepto inválido"), "mensaje: {err}");
    assert!(s.query(None, None).unwrap().is_empty());
}

/// S4: un ingreso guarda la categoría `ingreso` aunque quien lo registra no la
/// mande (el registro escribiendo llega sin categoría).
#[test]
fn un_ingreso_sin_categoria_se_guarda_como_ingreso() {
    let (_d, s) = storage();
    let hoy = Local::now().date_naive();
    for categoria in [None, Some(String::new())] {
        let m = registrar_movimiento(
            &s,
            MovementType::Ingreso,
            100_000,
            "Freelance".into(),
            hoy,
            categoria,
        )
        .unwrap();
        assert_eq!(
            m.categoria,
            Some(kite::models::CategoriaMovimiento::Ingreso)
        );
    }
    assert!(s
        .query(Some(hoy), Some(hoy))
        .unwrap()
        .iter()
        .all(|m| m.categoria == Some(kite::models::CategoriaMovimiento::Ingreso)));
}

/// Lo que ya funcionaba: un gasto sin categoría sigue quedando sin categoría.
#[test]
fn un_gasto_sin_categoria_sigue_sin_categoria() {
    let (_d, s) = storage();
    let hoy = Local::now().date_naive();
    let m = registrar_movimiento(&s, MovementType::Gasto, 5_000, "Café".into(), hoy, None).unwrap();
    assert_eq!(m.categoria, None);
}
