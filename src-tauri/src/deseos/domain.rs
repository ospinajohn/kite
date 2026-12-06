//! Dominio de la lista de deseos: cosas que el usuario quiere comprar a
//! futuro, antes de decidir si son meta, compra programada o nada (S1-S3).
//! Un deseo no toca la plata: no resta del libre ni entra en la quincena (S4).

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Dónde está el deseo: en la lista o fuera de ella por una de las tres salidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoDeseo {
    Activo,
    Meta,
    Programado,
    Descartado,
}

impl EstadoDeseo {
    pub fn as_str(&self) -> &'static str {
        match self {
            EstadoDeseo::Activo => "activo",
            EstadoDeseo::Meta => "meta",
            EstadoDeseo::Programado => "programado",
            EstadoDeseo::Descartado => "descartado",
        }
    }

    pub fn desde_str(s: &str) -> Option<Self> {
        match s {
            "activo" => Some(EstadoDeseo::Activo),
            "meta" => Some(EstadoDeseo::Meta),
            "programado" => Some(EstadoDeseo::Programado),
            "descartado" => Some(EstadoDeseo::Descartado),
            _ => None,
        }
    }
}

/// Las tres salidas de la lista (S3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SalidaDeseo {
    /// «Convertir en meta».
    Meta,
    /// «Programar la compra».
    Programado,
    /// «Ya no lo quiero»: suma a lo descartado del año.
    Descartado,
}

impl SalidaDeseo {
    pub fn estado(&self) -> EstadoDeseo {
        match self {
            SalidaDeseo::Meta => EstadoDeseo::Meta,
            SalidaDeseo::Programado => EstadoDeseo::Programado,
            SalidaDeseo::Descartado => EstadoDeseo::Descartado,
        }
    }

    pub fn parse(s: &str) -> Result<Self, DeseoError> {
        match s.trim() {
            "meta" => Ok(SalidaDeseo::Meta),
            "programado" => Ok(SalidaDeseo::Programado),
            "descartado" => Ok(SalidaDeseo::Descartado),
            _ => Err(DeseoError::SalidaInvalida),
        }
    }
}

/// Orden manual de la lista (S5): la lista es el ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direccion {
    Arriba,
    Abajo,
}

impl Direccion {
    pub fn parse(s: &str) -> Result<Self, DeseoError> {
        match s.trim() {
            "arriba" => Ok(Direccion::Arriba),
            "abajo" => Ok(Direccion::Abajo),
            _ => Err(DeseoError::DireccionInvalida),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DeseoError {
    #[error("Nombre inválido: Escribe qué quieres comprar")]
    NombreInvalido,
    #[error("Precio inválido: Debe ser mayor a cero")]
    PrecioInvalido,
    #[error("Salida inválida: Usa meta, programado o descartado")]
    SalidaInvalida,
    #[error("Dirección inválida: Usa arriba o abajo")]
    DireccionInvalida,
}

/// Un deseo de la lista. Sale hacia la UI en camelCase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deseo {
    pub id: Uuid,
    pub nombre: String,
    /// Precio aproximado; opcional para poder anotar rápido.
    pub precio_centavos: Option<i64>,
    /// Nota o link; opcional.
    pub nota: Option<String>,
    /// Lugar en la lista (menor = más arriba).
    pub orden: i64,
    pub estado: EstadoDeseo,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
    /// Cuándo salió de la lista (meta, programado o descartado).
    pub cerrado_en: Option<DateTime<Local>>,
}

/// Valida y normaliza los datos que escribe el usuario.
fn limpiar(
    nombre: &str,
    precio_centavos: Option<i64>,
    nota: Option<String>,
) -> Result<(String, Option<i64>, Option<String>), DeseoError> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(DeseoError::NombreInvalido);
    }
    if matches!(precio_centavos, Some(p) if p <= 0) {
        return Err(DeseoError::PrecioInvalido);
    }
    let nota = nota.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    Ok((nombre.to_string(), precio_centavos, nota))
}

impl Deseo {
    /// Deseo nuevo, activo. El orden lo asigna el storage (va al final).
    pub fn nuevo(
        nombre: String,
        precio_centavos: Option<i64>,
        nota: Option<String>,
    ) -> Result<Self, DeseoError> {
        let (nombre, precio_centavos, nota) = limpiar(&nombre, precio_centavos, nota)?;
        let ahora = Local::now();
        Ok(Self {
            id: Uuid::new_v4(),
            nombre,
            precio_centavos,
            nota,
            orden: 0,
            estado: EstadoDeseo::Activo,
            creado_en: ahora,
            actualizado_en: ahora,
            cerrado_en: None,
        })
    }

    /// Cambia nombre, precio y nota; conserva lugar, estado y fecha de alta.
    pub fn con_datos(
        &self,
        nombre: String,
        precio_centavos: Option<i64>,
        nota: Option<String>,
    ) -> Result<Self, DeseoError> {
        let (nombre, precio_centavos, nota) = limpiar(&nombre, precio_centavos, nota)?;
        Ok(Self {
            nombre,
            precio_centavos,
            nota,
            actualizado_en: Local::now(),
            ..self.clone()
        })
    }
}
