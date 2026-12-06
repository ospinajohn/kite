//! Apariencia de la tarjeta (rediseño B, etapa 2 — S9): últimos 4 dígitos
//! opcionales y color entre «grafito», «azul» y «porcelana» (por defecto
//! grafito). Validación de dominio, servicio de alta/edición y vista.

use chrono::NaiveDate;
use kite::models::{ColorTarjeta, Tarjeta};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use kite::tarjetas::port::TarjetasPort;
use kite::tarjetas::sqlite_impl::SqliteTarjetasStorage;
use kite::tarjetas::{alta_tarjeta, editar_tarjeta, listar_tarjetas};
use tempfile::{tempdir, TempDir};

fn hoy() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 18).unwrap()
}

fn puerto() -> (TempDir, SqliteTarjetasStorage) {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    let movements = SqliteStorage::new(&db).unwrap();
    movements.migrate().unwrap();
    let tarjetas = SqliteTarjetasStorage::new(&db).unwrap();
    tarjetas.migrate().unwrap();
    (dir, tarjetas)
}

fn visa() -> Tarjeta {
    Tarjeta::new("Visa".into(), 13, 28, None, None).unwrap()
}

#[test]
fn una_tarjeta_nueva_es_grafito_y_sin_digitos() {
    let t = visa();
    assert_eq!(t.color, ColorTarjeta::Grafito);
    assert_eq!(t.ultimos4, None);
}

#[test]
fn ultimos4_acepta_cuatro_digitos_y_limpia_espacios() {
    let t = visa().con_apariencia(Some(" 4329 "), None).unwrap();
    assert_eq!(t.ultimos4.as_deref(), Some("4329"));
    // Sin color explícito conserva el que tenía.
    assert_eq!(t.color, ColorTarjeta::Grafito);
    // Vacío borra los dígitos.
    let sin = t.con_apariencia(Some("  "), None).unwrap();
    assert_eq!(sin.ultimos4, None);
}

#[test]
fn ultimos4_rechaza_lo_que_no_son_cuatro_digitos() {
    for malo in ["123", "43290", "12a4", "12 34", "４３２９"] {
        let err = visa().con_apariencia(Some(malo), None).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Últimos 4 dígitos inválidos: Deben ser exactamente 4 números",
            "entrada {malo:?}"
        );
    }
}

#[test]
fn color_acepta_la_paleta_y_rechaza_el_resto() {
    assert_eq!(
        visa().con_apariencia(None, Some("azul")).unwrap().color,
        ColorTarjeta::Azul
    );
    assert_eq!(
        visa()
            .con_apariencia(None, Some("Porcelana"))
            .unwrap()
            .color,
        ColorTarjeta::Porcelana
    );
    let err = visa()
        .con_apariencia(None, Some("amarillo neón"))
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Color inválido: Elige grafito, azul, porcelana, morado, rojo, verde, marino, negro, dorado, plateado, naranja o fucsia"
    );
}

/// Colores reales de tarjeta (S2): los nueve nuevos se aceptan con su clave.
#[test]
fn color_acepta_los_colores_reales_de_tarjeta() {
    for (clave, esperado) in [
        ("morado", ColorTarjeta::Morado),
        ("rojo", ColorTarjeta::Rojo),
        ("verde", ColorTarjeta::Verde),
        ("marino", ColorTarjeta::Marino),
        ("negro", ColorTarjeta::Negro),
        ("Dorado", ColorTarjeta::Dorado),
        ("plateado", ColorTarjeta::Plateado),
        ("naranja", ColorTarjeta::Naranja),
        (" fucsia ", ColorTarjeta::Fucsia),
    ] {
        let t = visa().con_apariencia(None, Some(clave)).unwrap();
        assert_eq!(t.color, esperado);
        assert_eq!(t.color.as_str(), clave.trim().to_lowercase());
    }
}

#[test]
fn alta_y_edicion_guardan_la_apariencia_y_la_vista_la_expone() {
    let (_dir, port) = puerto();
    let vista = alta_tarjeta(
        &port,
        hoy(),
        "Master".into(),
        25,
        10,
        Some(2_000_000),
        None,
        Some("6720".into()),
        Some("azul".into()),
    )
    .unwrap();
    assert_eq!(vista.ultimos4.as_deref(), Some("6720"));
    assert_eq!(vista.color, ColorTarjeta::Azul);

    let editada = editar_tarjeta(
        &port,
        hoy(),
        vista.id,
        "Master".into(),
        25,
        10,
        Some(2_000_000),
        None,
        Some(String::new()),
        Some("porcelana".into()),
    )
    .unwrap();
    assert_eq!(editada.ultimos4, None);
    assert_eq!(editada.color, ColorTarjeta::Porcelana);

    let json = serde_json::to_value(&listar_tarjetas(&port, hoy()).unwrap()).unwrap();
    let t = &json["tarjetas"][0];
    assert_eq!(t["color"], "porcelana");
    assert!(
        t.get("ultimos4").is_some(),
        "la vista debe exponer ultimos4"
    );
}

#[test]
fn alta_sin_apariencia_se_comporta_como_antes() {
    let (_dir, port) = puerto();
    let vista = alta_tarjeta(
        &port,
        hoy(),
        "Visa".into(),
        13,
        28,
        None,
        Some(40_000),
        None,
        None,
    )
    .unwrap();
    assert_eq!(vista.nombre, "Visa");
    assert_eq!(vista.cargo_fijo_mensual_centavos, 40_000);
    assert_eq!(vista.color, ColorTarjeta::Grafito);
    assert_eq!(vista.ultimos4, None);

    // Editar sin mandar apariencia conserva la que tenía.
    let con = editar_tarjeta(
        &port,
        hoy(),
        vista.id,
        "Visa".into(),
        13,
        28,
        None,
        Some(40_000),
        Some("4329".into()),
        Some("azul".into()),
    )
    .unwrap();
    let igual = editar_tarjeta(
        &port,
        hoy(),
        con.id,
        "Visa Oro".into(),
        13,
        28,
        None,
        Some(40_000),
        None,
        None,
    )
    .unwrap();
    assert_eq!(igual.nombre, "Visa Oro");
    assert_eq!(igual.ultimos4.as_deref(), Some("4329"));
    assert_eq!(igual.color, ColorTarjeta::Azul);
}

#[test]
fn alta_con_apariencia_invalida_no_guarda_nada() {
    let (_dir, port) = puerto();
    let err = alta_tarjeta(
        &port,
        hoy(),
        "Visa".into(),
        13,
        28,
        None,
        None,
        Some("12a4".into()),
        None,
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Últimos 4 dígitos inválidos: Deben ser exactamente 4 números"
    );
    assert!(listar_tarjetas(&port, hoy()).unwrap().tarjetas.is_empty());
}
