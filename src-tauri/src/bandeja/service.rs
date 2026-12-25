use crate::bandeja::cliente::enviar;
use crate::bandeja::domain::{EstadoPendiente, GastoCelular};
use crate::bandeja::port::BandejaPort;
use serde_json::{json, Value};

const PREFIJO_URL: &str = "https://script.google.com/macros/s/";
const SUFIJO_URL: &str = "/exec";

/// Solo la URL publicada de Apps Script: la clave no debe viajar a otro sitio.
pub fn validar_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    let id = url
        .strip_prefix(PREFIJO_URL)
        .and_then(|resto| resto.strip_suffix(SUFIJO_URL))
        .unwrap_or_default();
    let valido = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valido {
        return Err(format!(
            "La URL debe empezar por {PREFIJO_URL} y terminar en {SUFIJO_URL}"
        ));
    }
    Ok(url.to_string())
}

/// Registra algo que puede venir de un pendiente del celular. El pendiente se
/// cierra antes de registrar, así un segundo intento no duplica el gasto; si
/// el registro falla, vuelve a quedar pendiente.
pub fn con_pendiente<T>(
    port: &dyn BandejaPort,
    id: Option<&str>,
    registrar: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let Some(id) = id else {
        return registrar();
    };
    let cerrado = port
        .cerrar(id, EstadoPendiente::Importado)
        .map_err(|e| e.to_string())?;
    if !cerrado {
        return Err("Este gasto del celular ya se registró o se descartó".into());
    }
    registrar().map_err(|error| match port.reabrir(id) {
        Ok(()) => error,
        Err(e) => format!("{error}. Además, no se pudo devolver a la bandeja: {e}"),
    })
}

/// Comprueba la URL y la clave de Kite sin guardar nada.
pub async fn probar_conexion(url: &str, clave: &str) -> Result<(), String> {
    enviar(url, &json!({"clave": clave, "accion": "pendientes"}))
        .await
        .map(|_| ())
}

/// Avisa a la hoja lo ya resuelto y trae lo pendiente. Un aviso que falla se
/// repite en la siguiente sincronización.
pub async fn sincronizar(port: &dyn BandejaPort, url: &str, clave: &str) -> Result<(), String> {
    let marcas = port.sin_sincronizar().map_err(|e| e.to_string())?;
    if !marcas.is_empty() {
        let lista: Vec<Value> = marcas
            .iter()
            .map(|(id, estado)| json!({"id": id, "estado": estado.en_hoja()}))
            .collect();
        enviar(
            url,
            &json!({"clave": clave, "accion": "marcar", "marcas": lista}),
        )
        .await?;
        port.marcar_sincronizados(&marcas)
            .map_err(|e| e.to_string())?;
    }

    let datos = enviar(url, &json!({"clave": clave, "accion": "pendientes"})).await?;
    let gastos: Vec<GastoCelular> = datos["pendientes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(leer_gasto)
        .collect();
    port.guardar_nuevos(&gastos).map_err(|e| e.to_string())?;
    Ok(())
}

/// Una fila sin ID o sin valor no se puede registrar y se deja en la hoja. Una
/// fecha ilegible (editada a mano) se toma como hoy: se corrige al confirmar.
fn leer_gasto(fila: &Value) -> Option<GastoCelular> {
    let id = fila["id"].as_str().filter(|id| !id.is_empty())?;
    let monto_centavos = fila["valor"].as_i64().filter(|v| *v > 0)?;
    let fecha = fila["fecha"]
        .as_str()
        .and_then(|f| f.parse().ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive());
    Some(GastoCelular {
        id: id.to_string(),
        fecha,
        monto_centavos,
        detalle: fila["detalle"].as_str().unwrap_or_default().to_string(),
        origen: fila["origen"].as_str().unwrap_or_default().to_string(),
    })
}
