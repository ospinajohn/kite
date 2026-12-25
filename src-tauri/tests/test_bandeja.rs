//! Bandeja del celular: Kite recoge los gastos pendientes de la hoja, los
//! confirma una sola vez y avisa a la hoja, aunque falle la conexión.

use kite::bandeja::{
    con_pendiente, sincronizar, validar_url, BandejaPort, EstadoPendiente, GastoCelular,
    SqliteBandejaStorage,
};
use kite::config::{ConfigPort, SqliteConfigStorage};
use kite::storage::port::StoragePort;
use kite::storage::sqlite_impl::SqliteStorage;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread::JoinHandle;
use tempfile::{tempdir, TempDir};

fn base() -> (TempDir, PathBuf, SqliteBandejaStorage) {
    let dir = tempdir().unwrap();
    let db = dir.path().join("kite.db");
    SqliteStorage::new(&db).unwrap().migrate().unwrap();
    let bandeja = SqliteBandejaStorage::new(&db).unwrap();
    bandeja.migrate().unwrap();
    (dir, db, bandeja)
}

fn gasto(id: &str, monto: i64, detalle: &str) -> GastoCelular {
    GastoCelular {
        id: id.into(),
        fecha: "2026-12-24".parse().unwrap(),
        monto_centavos: monto,
        detalle: detalle.into(),
        origen: "Atajo".into(),
    }
}

fn ids(b: &SqliteBandejaStorage) -> Vec<String> {
    let lista = b.list_pendientes().unwrap();
    lista.into_iter().map(|g| g.id).collect()
}

/// Servidor local que responde en orden y devuelve los cuerpos recibidos.
fn servidor(respuestas: Vec<String>) -> (String, JoinHandle<Vec<Value>>) {
    let oyente = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/exec", oyente.local_addr().unwrap());
    let hilo = std::thread::spawn(move || {
        let mut cuerpos = Vec::new();
        for respuesta in respuestas {
            let (mut s, _) = oyente.accept().unwrap();
            let mut datos = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                datos.extend_from_slice(&buf[..n]);
                let texto = String::from_utf8_lossy(&datos).to_string();
                if let Some((cabeza, cuerpo)) = texto.split_once("\r\n\r\n") {
                    let largo = cabeza
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if cuerpo.len() >= largo {
                        if largo > 0 {
                            cuerpos.push(serde_json::from_str(cuerpo).unwrap());
                        }
                        break;
                    }
                }
                assert!(n > 0, "conexión cerrada antes de tiempo");
            }
            s.write_all(respuesta.as_bytes()).unwrap();
        }
        cuerpos
    });
    (url, hilo)
}

fn ok(cuerpo: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
        cuerpo.len()
    )
}

fn pendientes(items: Value) -> String {
    ok(&json!({"ok": true, "pendientes": items}).to_string())
}

fn correr(b: &SqliteBandejaStorage, url: &str) -> Result<(), String> {
    tauri::async_runtime::block_on(sincronizar(b, url, "kite_x"))
}

#[test]
fn el_mismo_id_no_entra_dos_veces_ni_vuelve_tras_cerrarse() {
    let (_d, _db, b) = base();
    assert_eq!(
        b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap(),
        1
    );
    assert_eq!(
        b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap(),
        0
    );
    assert_eq!(ids(&b), ["a"]);
    assert!(b.cerrar("a", EstadoPendiente::Descartado).unwrap());
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap();
    assert!(ids(&b).is_empty());
}

#[test]
fn confirmar_registra_una_sola_vez() {
    let (_d, _db, b) = base();
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap();
    let mut veces = 0;
    con_pendiente(&b, Some("a"), || {
        veces += 1;
        Ok(())
    })
    .unwrap();
    let repetido = con_pendiente(&b, Some("a"), || {
        veces += 1;
        Ok(())
    });
    assert!(repetido.is_err());
    assert_eq!(veces, 1);
    // Sin pendiente asociado, el registro normal no cambia.
    assert_eq!(con_pendiente(&b, None, || Ok(7)), Ok(7));
}

#[test]
fn si_el_registro_falla_el_pendiente_sigue_ahi() {
    let (_d, _db, b) = base();
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap();
    let r: Result<(), String> = con_pendiente(&b, Some("a"), || Err("fecha futura".into()));
    assert_eq!(r, Err("fecha futura".into()));
    assert_eq!(ids(&b), ["a"]);
    assert!(b.sin_sincronizar().unwrap().is_empty());
}

#[test]
fn sincronizar_trae_pendientes_y_sigue_la_redireccion_de_google() {
    let (_d, _db, b) = base();
    let cuerpo = json!([
        {"id": "a", "fecha": "2026-12-24", "valor": 18000, "detalle": "Almuerzo", "origen": "Atajo"},
        {"id": "malo", "fecha": "2026-12-24", "valor": 0, "detalle": "x", "origen": "Atajo"}
    ]);
    let redireccion =
        "HTTP/1.1 302 Found\r\nLocation: /eco\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let (url, hilo) = servidor(vec![redireccion.into(), pendientes(cuerpo)]);
    correr(&b, &url).unwrap();
    assert_eq!(
        b.list_pendientes().unwrap(),
        [gasto("a", 18000, "Almuerzo")]
    );
    assert_eq!(
        hilo.join().unwrap(),
        [json!({"clave": "kite_x", "accion": "pendientes"})]
    );
}

#[test]
fn un_aviso_fallido_se_reintenta_y_no_duplica() {
    let (_d, _db, b) = base();
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo"), gasto("b", 5000, "Tinto")])
        .unwrap();
    con_pendiente(&b, Some("a"), || Ok(())).unwrap();
    b.cerrar("b", EstadoPendiente::Descartado).unwrap();

    // Sin servidor: falla, pero nada se pierde.
    assert!(correr(&b, "http://127.0.0.1:9/exec").is_err());
    assert_eq!(b.sin_sincronizar().unwrap().len(), 2);

    // La hoja todavía los devuelve como pendientes: no reaparecen.
    let vieja = json!([{"id": "a", "fecha": "2026-12-24", "valor": 18000, "detalle": "Almuerzo", "origen": "Atajo"}]);
    let (url, hilo) = servidor(vec![ok(r#"{"ok":true}"#), pendientes(vieja)]);
    correr(&b, &url).unwrap();
    assert!(ids(&b).is_empty());
    assert!(b.sin_sincronizar().unwrap().is_empty());
    let cuerpos = hilo.join().unwrap();
    assert_eq!(cuerpos[0]["accion"], "marcar");
    assert_eq!(
        cuerpos[0]["marcas"],
        json!([{"id": "a", "estado": "Importado"}, {"id": "b", "estado": "Descartado"}])
    );
}

#[test]
fn los_errores_de_la_hoja_se_explican() {
    let (_d, _db, b) = base();
    let (url, _h) = servidor(vec![ok(r#"{"ok":false,"error":"Clave incorrecta."}"#)]);
    assert_eq!(correr(&b, &url), Err("Clave incorrecta.".into()));
    let (url, _h) = servidor(vec![ok("<html>Iniciar sesión</html>")]);
    assert!(correr(&b, &url).unwrap_err().contains("Cualquier persona"));
}

#[test]
fn solo_acepta_urls_publicadas_de_apps_script() {
    let buena = "https://script.google.com/macros/s/AKfy_c-1/exec";
    assert_eq!(validar_url(&format!("  {buena} ")).unwrap(), buena);
    for mala in [
        "",
        "http://script.google.com/macros/s/AKfy/exec",
        "https://script.google.com.otro.co/macros/s/AKfy/exec",
        "https://script.google.com/macros/s/AKfy/dev",
        "https://script.google.com/macros/s//exec",
        "https://script.google.com/macros/s/AKfy/exec?k=cel_1",
        "https://docs.google.com/spreadsheets/d/1/edit",
    ] {
        assert!(validar_url(mala).is_err(), "{mala}");
    }
}

#[test]
fn la_migracion_se_repite_sin_perder_datos_y_empezar_de_cero_la_limpia() {
    let (_d, db, b) = base();
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo")]).unwrap();
    SqliteStorage::new(&db).unwrap().migrate().unwrap();
    b.migrate().unwrap();
    assert_eq!(ids(&b), ["a"]);
    let version: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 12);

    let config = SqliteConfigStorage::new(&db).unwrap();
    config.migrate().unwrap();
    b.guardar_nuevos(&[gasto("c", 5000, "Tinto")]).unwrap();
    b.cerrar("c", EstadoPendiente::Importado).unwrap();
    config.reset_user_data().unwrap();
    assert!(ids(&b).is_empty());
    // La hoja aún los tiene como «Pendiente»: no reaparecen y queda el aviso.
    b.guardar_nuevos(&[gasto("a", 18000, "Almuerzo"), gasto("c", 5000, "Tinto")])
        .unwrap();
    assert!(ids(&b).is_empty());
    assert_eq!(
        b.sin_sincronizar().unwrap(),
        [
            ("a".to_string(), EstadoPendiente::Descartado),
            ("c".to_string(), EstadoPendiente::Importado)
        ]
    );
    let con_detalle: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM bandeja_celular WHERE detalle <> ''",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(con_detalle, 0);
}
