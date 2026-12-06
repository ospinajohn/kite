//! Registro escribiendo con tarjeta (rediseño B, pendiente del canvas):
//! «tenis 420.000 en 3 cuotas con visa» propone una compra con tarjeta.
//! La tarjeta se reconoce contra las tarjetas activas; si el texto después de
//! «con» no es una tarjeta («cena con amigos»), se lee como antes.

use chrono::{Duration, Local};
use kite::app::{interpretar_mensaje, registrar_propuesta};
use kite::models::tarjeta::Tarjeta;
use kite::models::{CategoriaMovimiento, MovementOrigin, MovementType};
use kite::parser::port::{ParsedProposal, ParserPort};
use kite::parser::regex_impl::RegexParser;
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use tempfile::{tempdir, TempDir};

fn tarjeta(nombre: &str, ultimos4: Option<&str>) -> Tarjeta {
    let mut t = Tarjeta::new(nombre.into(), 13, 28, Some(6_000_000), None).unwrap();
    t.ultimos4 = ultimos4.map(String::from);
    t
}

fn mis_tarjetas() -> Vec<Tarjeta> {
    vec![
        tarjeta("Visa Bancolombia", Some("4329")),
        tarjeta("Mastercard Davivienda", Some("6720")),
    ]
}

fn interpretar(texto: &str, tarjetas: &[Tarjeta]) -> Option<ParsedProposal> {
    interpretar_mensaje(&RegexParser::new(), texto, tarjetas).unwrap()
}

// ---- Analizador ----

#[test]
fn el_ejemplo_del_canvas_propone_compra_con_tarjeta_en_cuotas() {
    let p = RegexParser::new()
        .parse("tenis 420.000 en 3 cuotas con visa")
        .unwrap()
        .unwrap();
    assert_eq!(p.tipo, MovementType::Gasto);
    assert_eq!(p.monto_centavos, 420_000);
    assert_eq!(p.concepto, "tenis");
    assert_eq!(p.cuotas, Some(3));
    assert_eq!(p.tarjeta_texto.as_deref(), Some("visa"));
}

#[test]
fn gaste_con_tarjeta_y_cuotas_en_cualquier_orden() {
    let p = RegexParser::new()
        .parse("gasté 420 mil en tenis con visa en 3 cuotas")
        .unwrap()
        .unwrap();
    assert_eq!(p.monto_centavos, 420_000);
    assert_eq!(p.concepto, "tenis");
    assert_eq!(p.cuotas, Some(3));
    assert_eq!(p.tarjeta_texto.as_deref(), Some("visa"));
}

#[test]
fn con_la_tarjeta_sin_cuotas() {
    let p = RegexParser::new()
        .parse("gasté 50 mil en mercado con la mastercard")
        .unwrap()
        .unwrap();
    assert_eq!(p.concepto, "mercado");
    assert_eq!(p.cuotas, None);
    assert_eq!(p.tarjeta_texto.as_deref(), Some("mastercard"));
}

#[test]
fn lo_que_ya_se_entendia_sigue_igual() {
    let p = RegexParser::new()
        .parse("gasté 18 mil en almuerzo")
        .unwrap()
        .unwrap();
    assert_eq!(p.concepto, "almuerzo");
    assert_eq!(p.monto_centavos, 18_000);
    assert_eq!(p.cuotas, None);
    assert_eq!(p.tarjeta_texto, None);
    assert_eq!(p.tarjeta_id, None);
    // Sin tarjeta, «concepto monto» sigue sin entenderse.
    assert_eq!(RegexParser::new().parse("almuerzo 18 mil").unwrap(), None);
}

// ---- Reconocer la tarjeta ----

#[test]
fn reconoce_la_tarjeta_por_nombre() {
    let tarjetas = mis_tarjetas();
    let p = interpretar("tenis 420.000 en 3 cuotas con visa", &tarjetas).unwrap();
    assert_eq!(p.tarjeta_id, Some(tarjetas[0].id));
    assert_eq!(p.cuotas, Some(3));
}

#[test]
fn reconoce_la_tarjeta_por_sus_ultimos_4() {
    let tarjetas = mis_tarjetas();
    let p = interpretar("tenis 420 mil con 6720", &tarjetas).unwrap();
    assert_eq!(p.tarjeta_id, Some(tarjetas[1].id));
}

#[test]
fn con_algo_que_no_es_tarjeta_se_lee_como_antes() {
    let p = interpretar("gasté 20 mil en cena con amigos", &mis_tarjetas()).unwrap();
    assert_eq!(p.concepto, "cena con amigos");
    assert_eq!(p.monto_centavos, 20_000);
    assert_eq!(p.tarjeta_texto, None);
    assert_eq!(p.tarjeta_id, None);
    assert_eq!(p.cuotas, None);
}

#[test]
fn tarjeta_desconocida_propone_sin_elegirla() {
    let p = interpretar("tenis 420 mil con amex", &mis_tarjetas()).unwrap();
    assert_eq!(p.tarjeta_texto.as_deref(), Some("amex"));
    assert_eq!(p.tarjeta_id, None);
}

#[test]
fn dos_tarjetas_que_coinciden_no_se_elige_ninguna() {
    let tarjetas = vec![
        tarjeta("Visa Bancolombia", None),
        tarjeta("Visa Falabella", None),
    ];
    let p = interpretar("tenis 420 mil con visa", &tarjetas).unwrap();
    assert_eq!(p.tarjeta_texto.as_deref(), Some("visa"));
    assert_eq!(p.tarjeta_id, None);
}

#[test]
fn una_tarjeta_inactiva_no_se_reconoce() {
    let mut t = tarjeta("Visa Bancolombia", None);
    t.activa = false;
    let p = interpretar("tenis 420 mil con visa", &[t]).unwrap();
    assert_eq!(p.tarjeta_id, None);
}

// ---- Confirmar una propuesta sin tarjeta ----

fn storage() -> (TempDir, SqliteStorage) {
    let dir = tempdir().unwrap();
    let s = SqliteStorage::new(&dir.path().join("kite.db")).unwrap();
    s.migrate().unwrap();
    (dir, s)
}

#[test]
fn un_ingreso_escrito_se_guarda_como_ingreso_y_de_mensaje() {
    let (_d, s) = storage();
    let p = RegexParser::new()
        .parse("recibí 1.500.000 de pago quincena")
        .unwrap()
        .unwrap();
    let m = registrar_propuesta(&s, p).unwrap();
    assert_eq!(m.categoria, Some(CategoriaMovimiento::Ingreso));
    assert_eq!(m.origen, MovementOrigin::Mensaje);
    let guardados = s.query(None, None).unwrap();
    assert_eq!(guardados.len(), 1);
    assert_eq!(guardados[0].categoria, Some(CategoriaMovimiento::Ingreso));
}

#[test]
fn una_propuesta_invalida_devuelve_el_error_y_no_guarda() {
    let (_d, s) = storage();
    let mut p = RegexParser::new()
        .parse("gasté 18 mil en almuerzo")
        .unwrap()
        .unwrap();
    p.fecha = Local::now().date_naive() + Duration::days(1);
    assert!(registrar_propuesta(&s, p).is_err());
    assert!(s.query(None, None).unwrap().is_empty());
}

// ---- «pagué», el ejemplo que muestra el Registro rápido ----

#[test]
fn pague_es_un_gasto() {
    let p = RegexParser::new()
        .parse("pagué 85 mil de internet")
        .unwrap()
        .unwrap();
    assert_eq!(p.tipo, MovementType::Gasto);
    assert_eq!(p.monto_centavos, 85_000);
    assert_eq!(p.concepto, "internet");
    let p = RegexParser::new()
        .parse("pague 40.000 en gasolina con visa")
        .unwrap()
        .unwrap();
    assert_eq!(p.concepto, "gasolina");
    assert_eq!(p.tarjeta_texto.as_deref(), Some("visa"));
}
