//! Llamadas HTTP al script de Google. Los mensajes de error son propios: los
//! de `reqwest` incluyen la URL privada.

use serde_json::Value;
use std::time::Duration;

const ESPERA: Duration = Duration::from_secs(25);
const SIN_CONEXION: &str = "No se pudo conectar con tu hoja de Google. Revisa el internet.";
const RESPUESTA_AJENA: &str = "La URL no respondió como la bandeja de Kite. Revisa que esté \
     publicada como aplicación web con acceso para «Cualquier persona».";

/// Envía un POST JSON y devuelve la respuesta si trae `ok: true`. Apps Script
/// responde con una redirección 302 que se sigue con GET.
pub(super) async fn enviar(url: &str, cuerpo: &Value) -> Result<Value, String> {
    // reqwest viene sin proveedor TLS; si el actualizador ya lo instaló, este
    // intento falla sin consecuencias.
    // Se usa ring, igual que él, para no compilar un segundo proveedor.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cliente = reqwest::Client::builder()
        .timeout(ESPERA)
        .build()
        .map_err(|_| SIN_CONEXION.to_string())?;
    let respuesta = cliente
        .post(url)
        .json(cuerpo)
        .send()
        .await
        .map_err(|_| SIN_CONEXION.to_string())?;
    let texto = respuesta
        .text()
        .await
        .map_err(|_| SIN_CONEXION.to_string())?;
    let datos: Value = serde_json::from_str(&texto).map_err(|_| RESPUESTA_AJENA.to_string())?;
    if datos["ok"] == Value::Bool(true) {
        return Ok(datos);
    }
    Err(datos["error"]
        .as_str()
        .unwrap_or(RESPUESTA_AJENA)
        .to_string())
}
