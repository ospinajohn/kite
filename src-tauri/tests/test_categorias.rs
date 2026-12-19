//! Categorías de movimientos (S2, S4, S5): dominio, registro y edición.

use chrono::{Duration, Local};
use kite::app::{editar_movimiento, registrar_movimiento};
use kite::models::{CategoriaMovimiento, Movement, MovementOrigin, MovementType};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::{tempdir, TempDir};
use uuid::Uuid;

fn storage() -> (TempDir, SqliteStorage) {
    let dir = tempdir().unwrap();
    let s = SqliteStorage::new(&dir.path().join("kite.db")).unwrap();
    s.migrate().unwrap();
    (dir, s)
}

fn hoy() -> chrono::NaiveDate {
    Local::now().date_naive()
}

#[test]
fn las_claves_y_los_errores_de_categoria() {
    assert_eq!(
        CategoriaMovimiento::parse(" Alimentacion ").unwrap(),
        CategoriaMovimiento::Alimentacion
    );
    assert_eq!(CategoriaMovimiento::parse("otro").unwrap().as_str(), "otro");
    let err = CategoriaMovimiento::parse("comida").unwrap_err();
    assert_eq!(
        err.to_string(),
        "Categoría inválida: Elige alimentacion, restaurantes, transporte, vivienda, suscripciones, \
         ropa, cuidado, salud, educacion, ocio, hogar, ingreso u otro"
    );
}

#[test]
fn un_movimiento_nuevo_no_tiene_categoria() {
    let m = Movement::new(
        MovementType::Gasto,
        1_000,
        "Pan".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    assert_eq!(m.categoria, None);
}

#[test]
fn la_categoria_tiene_que_coincidir_con_el_tipo() {
    let gasto = Movement::new(
        MovementType::Gasto,
        1_000,
        "Pan".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    assert!(gasto
        .clone()
        .con_categoria(Some(CategoriaMovimiento::Alimentacion))
        .is_ok());
    assert_eq!(
        gasto
            .clone()
            .con_categoria(Some(CategoriaMovimiento::Ingreso))
            .unwrap_err()
            .to_string(),
        "Categoría inválida: Un gasto no puede tener la categoría ingreso"
    );
    let ingreso = Movement::new(
        MovementType::Ingreso,
        1_000,
        "Pago".into(),
        hoy(),
        MovementOrigin::Formulario,
    )
    .unwrap();
    assert!(ingreso
        .clone()
        .con_categoria(Some(CategoriaMovimiento::Ingreso))
        .is_ok());
    assert_eq!(
        ingreso
            .con_categoria(Some(CategoriaMovimiento::Salud))
            .unwrap_err()
            .to_string(),
        "Categoría inválida: Un ingreso solo puede tener la categoría ingreso"
    );
    let aporte = Movement::new_apartado(Uuid::new_v4(), 1_000, "Meta".into(), hoy()).unwrap();
    assert!(aporte.clone().con_categoria(None).is_ok());
    assert_eq!(
        aporte
            .con_categoria(Some(CategoriaMovimiento::Otro))
            .unwrap_err()
            .to_string(),
        "Categoría inválida: Un apartado no lleva categoría"
    );
}

#[test]
fn registrar_guarda_la_categoria_y_la_devuelve_al_leer() {
    let (_d, s) = storage();
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        hoy(),
        Some("alimentacion".into()),
    )
    .unwrap();
    assert_eq!(m.categoria, Some(CategoriaMovimiento::Alimentacion));
    let leido = s.get_by_id(m.id).unwrap().unwrap();
    assert_eq!(leido.categoria, Some(CategoriaMovimiento::Alimentacion));
    let json = serde_json::to_value(&leido).unwrap();
    assert_eq!(json["categoria"], "alimentacion");
}

#[test]
fn registrar_sin_categoria_se_comporta_como_antes() {
    let (_d, s) = storage();
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        hoy(),
        None,
    )
    .unwrap();
    assert_eq!(s.get_by_id(m.id).unwrap().unwrap().categoria, None);
    // Vacío también es «sin categoría».
    let m2 = registrar_movimiento(
        &s,
        MovementType::Gasto,
        1_000,
        "Pan".into(),
        hoy(),
        Some(" ".into()),
    )
    .unwrap();
    assert_eq!(m2.categoria, None);
}

#[test]
fn registrar_con_categoria_invalida_no_guarda() {
    let (_d, s) = storage();
    let err = registrar_movimiento(
        &s,
        MovementType::Gasto,
        1_000,
        "Pan".into(),
        hoy(),
        Some("comida".into()),
    )
    .unwrap_err();
    assert!(err.starts_with("Categoría inválida"), "mensaje: {err}");
    let err = registrar_movimiento(
        &s,
        MovementType::Ingreso,
        1_000,
        "Pago".into(),
        hoy(),
        Some("ocio".into()),
    )
    .unwrap_err();
    assert!(err.starts_with("Categoría inválida"), "mensaje: {err}");
    assert!(s.query(None, None).unwrap().is_empty());
}

#[test]
fn editar_cambia_conserva_o_borra_la_categoria() {
    let (_d, s) = storage();
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        hoy(),
        Some("alimentacion".into()),
    )
    .unwrap();
    // Sin categoría en la edición: se conserva.
    let e1 = editar_movimiento(&s, m.id, 30_000, "Almuerzo".into(), hoy(), None).unwrap();
    assert_eq!(e1.monto_centavos, 30_000);
    assert_eq!(e1.categoria, Some(CategoriaMovimiento::Alimentacion));
    // Otra categoría: se cambia.
    let e2 = editar_movimiento(
        &s,
        m.id,
        30_000,
        "Almuerzo".into(),
        hoy(),
        Some("ocio".into()),
    )
    .unwrap();
    assert_eq!(
        s.get_by_id(m.id).unwrap().unwrap().categoria,
        Some(CategoriaMovimiento::Ocio)
    );
    assert_eq!(e2.tipo, MovementType::Gasto);
    // Vacío: se borra.
    editar_movimiento(
        &s,
        m.id,
        30_000,
        "Almuerzo".into(),
        hoy(),
        Some(String::new()),
    )
    .unwrap();
    assert_eq!(s.get_by_id(m.id).unwrap().unwrap().categoria, None);
}

#[test]
fn editar_devuelve_sus_errores() {
    let (_d, s) = storage();
    let err = editar_movimiento(&s, Uuid::new_v4(), 1_000, "X".into(), hoy(), None).unwrap_err();
    assert_eq!(err, "Movimiento no encontrado");
    let m = registrar_movimiento(
        &s,
        MovementType::Gasto,
        25_000,
        "Almuerzo".into(),
        hoy(),
        None,
    )
    .unwrap();
    let err = editar_movimiento(
        &s,
        m.id,
        25_000,
        "Almuerzo".into(),
        hoy() + Duration::days(1),
        None,
    )
    .unwrap_err();
    assert!(err.starts_with("Fecha inválida"), "mensaje: {err}");
    let err = editar_movimiento(
        &s,
        m.id,
        25_000,
        "Almuerzo".into(),
        hoy(),
        Some("ingreso".into()),
    )
    .unwrap_err();
    assert!(err.starts_with("Categoría inválida"), "mensaje: {err}");
    // Nada cambió.
    let leido = s.get_by_id(m.id).unwrap().unwrap();
    assert_eq!(leido.monto_centavos, 25_000);
    assert_eq!(leido.categoria, None);
}
