use chrono::NaiveDate;
use serde::Serialize;

/// Gasto anotado en el celular que todavía no es un movimiento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoCelular {
    pub id: String,
    pub fecha: NaiveDate,
    pub monto_centavos: i64,
    pub detalle: String,
    pub origen: String,
}

/// Cómo termina un pendiente. No hay vuelta atrás salvo que falle el registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPendiente {
    Importado,
    Descartado,
}

impl EstadoPendiente {
    pub fn as_str(&self) -> &'static str {
        match self {
            EstadoPendiente::Importado => "importado",
            EstadoPendiente::Descartado => "descartado",
        }
    }

    /// Texto de la columna Estado en la hoja.
    pub fn en_hoja(&self) -> &'static str {
        match self {
            EstadoPendiente::Importado => "Importado",
            EstadoPendiente::Descartado => "Descartado",
        }
    }
}
