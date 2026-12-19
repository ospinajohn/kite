use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MovementType {
    Ingreso,
    Gasto,
    Aporte,
}

impl MovementType {
    pub fn sign(&self) -> i8 {
        match self {
            MovementType::Ingreso => 1,
            MovementType::Gasto => -1,
            MovementType::Aporte => -1,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            MovementType::Ingreso => "ingreso",
            MovementType::Gasto => "gasto",
            MovementType::Aporte => "aporte",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MovementOrigin {
    Formulario,
    Mensaje,
}

/// Categoría de un movimiento (feature categorías, S2; ampliada en la 011):
/// lista fija, guardada como clave estable; la UI muestra el nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CategoriaMovimiento {
    Alimentacion,
    Restaurantes,
    Transporte,
    Vivienda,
    Suscripciones,
    Ropa,
    Cuidado,
    Salud,
    Educacion,
    Ocio,
    Hogar,
    Ingreso,
    Otro,
}

impl CategoriaMovimiento {
    pub fn as_str(&self) -> &'static str {
        match self {
            CategoriaMovimiento::Alimentacion => "alimentacion",
            CategoriaMovimiento::Restaurantes => "restaurantes",
            CategoriaMovimiento::Transporte => "transporte",
            CategoriaMovimiento::Vivienda => "vivienda",
            CategoriaMovimiento::Suscripciones => "suscripciones",
            CategoriaMovimiento::Ropa => "ropa",
            CategoriaMovimiento::Cuidado => "cuidado",
            CategoriaMovimiento::Salud => "salud",
            CategoriaMovimiento::Educacion => "educacion",
            CategoriaMovimiento::Ocio => "ocio",
            CategoriaMovimiento::Hogar => "hogar",
            CategoriaMovimiento::Ingreso => "ingreso",
            CategoriaMovimiento::Otro => "otro",
        }
    }

    /// Acepta la clave sin importar mayúsculas ni espacios alrededor.
    pub fn parse(valor: &str) -> Result<Self, MovementError> {
        match valor.trim().to_lowercase().as_str() {
            "alimentacion" => Ok(CategoriaMovimiento::Alimentacion),
            "restaurantes" => Ok(CategoriaMovimiento::Restaurantes),
            "transporte" => Ok(CategoriaMovimiento::Transporte),
            "vivienda" => Ok(CategoriaMovimiento::Vivienda),
            "suscripciones" => Ok(CategoriaMovimiento::Suscripciones),
            "ropa" => Ok(CategoriaMovimiento::Ropa),
            "cuidado" => Ok(CategoriaMovimiento::Cuidado),
            "salud" => Ok(CategoriaMovimiento::Salud),
            "educacion" => Ok(CategoriaMovimiento::Educacion),
            "ocio" => Ok(CategoriaMovimiento::Ocio),
            "hogar" => Ok(CategoriaMovimiento::Hogar),
            "ingreso" => Ok(CategoriaMovimiento::Ingreso),
            "otro" => Ok(CategoriaMovimiento::Otro),
            _ => Err(MovementError::InvalidCategory(
                "Elige alimentacion, restaurantes, transporte, vivienda, suscripciones, ropa, \
                 cuidado, salud, educacion, ocio, hogar, ingreso u otro"
                    .into(),
            )),
        }
    }

    /// Texto opcional del formulario: vacío es «sin categoría».
    pub fn parse_opcional(valor: Option<&str>) -> Result<Option<Self>, MovementError> {
        match valor.map(str::trim) {
            None | Some("") => Ok(None),
            Some(v) => Self::parse(v).map(Some),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Movement {
    pub id: Uuid,
    pub tipo: MovementType,
    pub monto_centavos: i64,
    pub concepto: String,
    pub fecha: NaiveDate,
    pub origen: MovementOrigin,
    /// Meta de ahorro asociada (solo en movimientos de tipo Aporte).
    pub meta_id: Option<Uuid>,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
    /// Categoría opcional (S2); los movimientos viejos no tienen.
    #[serde(default)]
    pub categoria: Option<CategoriaMovimiento>,
}

impl Movement {
    pub fn new(
        tipo: MovementType,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
        origen: MovementOrigin,
    ) -> Result<Self, MovementError> {
        if monto_centavos <= 0 {
            return Err(MovementError::InvalidAmount(
                "El monto debe ser mayor que cero".into(),
            ));
        }
        let concepto_trim = concepto.trim();
        if concepto_trim.is_empty() {
            return Err(MovementError::InvalidConcept(
                "El concepto es obligatorio".into(),
            ));
        }
        if concepto_trim.len() > 200 {
            return Err(MovementError::InvalidConcept(
                "El concepto no puede exceder 200 caracteres".into(),
            ));
        }
        let today = Local::now().date_naive();
        if fecha > today {
            return Err(MovementError::InvalidDate(
                "La fecha no puede ser futura".into(),
            ));
        }

        let now = Local::now();
        Ok(Self {
            id: Uuid::new_v4(),
            tipo,
            monto_centavos,
            concepto: concepto_trim.to_string(),
            fecha,
            origen,
            meta_id: None,
            creado_en: now,
            actualizado_en: now,
            categoria: None,
        })
    }

    /// Apartado a una meta: mismo tipo de validación que cualquier movimiento.
    pub fn new_apartado(
        meta_id: Uuid,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Result<Self, MovementError> {
        let mut m = Self::new(
            MovementType::Aporte,
            monto_centavos,
            concepto,
            fecha,
            MovementOrigin::Formulario,
        )?;
        m.meta_id = Some(meta_id);
        Ok(m)
    }

    pub fn update(
        &self,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Result<Self, MovementError> {
        if monto_centavos <= 0 {
            return Err(MovementError::InvalidAmount(
                "El monto debe ser mayor que cero".into(),
            ));
        }
        let concepto_trim = concepto.trim();
        if concepto_trim.is_empty() {
            return Err(MovementError::InvalidConcept(
                "El concepto es obligatorio".into(),
            ));
        }
        if concepto_trim.len() > 200 {
            return Err(MovementError::InvalidConcept(
                "El concepto no puede exceder 200 caracteres".into(),
            ));
        }
        let today = Local::now().date_naive();
        if fecha > today {
            return Err(MovementError::InvalidDate(
                "La fecha no puede ser futura".into(),
            ));
        }

        Ok(Self {
            id: self.id,
            tipo: self.tipo,
            monto_centavos,
            concepto: concepto_trim.to_string(),
            fecha,
            origen: self.origen,
            meta_id: self.meta_id,
            creado_en: self.creado_en,
            actualizado_en: Local::now(),
            categoria: self.categoria,
        })
    }

    /// Asigna la categoría validando que corresponda al tipo (S4): un gasto
    /// no es «ingreso», un ingreso solo es «ingreso» y un apartado no lleva.
    pub fn con_categoria(
        self,
        categoria: Option<CategoriaMovimiento>,
    ) -> Result<Self, MovementError> {
        if let Some(c) = categoria {
            match (self.tipo, c) {
                (MovementType::Gasto, CategoriaMovimiento::Ingreso) => {
                    return Err(MovementError::InvalidCategory(
                        "Un gasto no puede tener la categoría ingreso".into(),
                    ))
                }
                (MovementType::Ingreso, c) if c != CategoriaMovimiento::Ingreso => {
                    return Err(MovementError::InvalidCategory(
                        "Un ingreso solo puede tener la categoría ingreso".into(),
                    ))
                }
                (MovementType::Aporte, _) => {
                    return Err(MovementError::InvalidCategory(
                        "Un apartado no lleva categoría".into(),
                    ))
                }
                _ => {}
            }
        }
        Ok(Self { categoria, ..self })
    }

    pub fn format_monto(&self) -> String {
        if self.monto_centavos == 0 {
            return "+ $0".to_string();
        }
        let sign = match self.tipo {
            MovementType::Ingreso => "+",
            MovementType::Gasto => "−",
            MovementType::Aporte => "→",
        };
        let abs = self.monto_centavos.abs();
        let s = abs.to_string();
        let mut result = String::new();
        for (i, ch) in s.chars().rev().enumerate() {
            if i > 0 && i % 3 == 0 {
                result.push('.');
            }
            result.push(ch);
        }
        let formatted: String = result.chars().rev().collect();
        format!("{sign} ${formatted}")
    }

    pub fn sort_key(&self) -> (NaiveDate, DateTime<Local>) {
        (self.fecha, self.creado_en)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MovementError {
    #[error("Monto inválido: {0}")]
    InvalidAmount(String),
    #[error("Concepto inválido: {0}")]
    InvalidConcept(String),
    #[error("Fecha inválida: {0}")]
    InvalidDate(String),
    #[error("Categoría inválida: {0}")]
    InvalidCategory(String),
}

impl fmt::Display for Movement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}  {}  [{}]  {}",
            self.format_monto(),
            self.concepto,
            self.fecha.format("%d %b"),
            self.tipo.label()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, NaiveDate};

    #[test]
    fn new_gasto_ok() {
        let m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        assert_eq!(m.tipo, MovementType::Gasto);
        assert_eq!(m.monto_centavos, 18_000);
        assert_eq!(m.concepto, "Almuerzo");
        assert_eq!(m.origen, MovementOrigin::Formulario);
    }

    #[test]
    fn new_ingreso_ok() {
        let m = Movement::new(
            MovementType::Ingreso,
            1_500_000,
            "Pago quincena".into(),
            NaiveDate::from_ymd_opt(2026, 10, 15).unwrap(),
            MovementOrigin::Mensaje,
        )
        .unwrap();
        assert_eq!(m.tipo, MovementType::Ingreso);
        assert_eq!(m.format_monto(), "+ $1.500.000");
    }

    #[test]
    fn new_rechaza_monto_cero() {
        let err = Movement::new(
            MovementType::Gasto,
            0,
            "Test".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap_err();
        assert!(matches!(err, MovementError::InvalidAmount(_)));
    }

    #[test]
    fn new_rechaza_concepto_vacio() {
        let err = Movement::new(
            MovementType::Gasto,
            1000,
            "   ".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap_err();
        assert!(matches!(err, MovementError::InvalidConcept(_)));
    }

    #[test]
    fn new_rechaza_fecha_futura() {
        let tomorrow = Local::now().date_naive() + chrono::Days::new(1);
        let err = Movement::new(
            MovementType::Gasto,
            1000,
            "Test".into(),
            tomorrow,
            MovementOrigin::Formulario,
        )
        .unwrap_err();
        assert!(matches!(err, MovementError::InvalidDate(_)));
    }

    #[test]
    fn update_refresca_timestamp_y_campos() {
        let mut m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Almuerzo".into(),
            Local::now().date_naive(),
            MovementOrigin::Formulario,
        )
        .unwrap();
        let old_updated = m.actualizado_en;

        std::thread::sleep(std::time::Duration::from_millis(10));

        m = m
            .update(19_000, "Almuerzo corregido".into(), m.fecha)
            .unwrap();
        assert_eq!(m.monto_centavos, 19_000);
        assert_eq!(m.concepto, "Almuerzo corregido");
        assert!(m.actualizado_en > old_updated);
    }

    #[test]
    fn update_no_cambia_tipo_ni_origen() {
        let m = Movement::new(
            MovementType::Gasto,
            18_000,
            "Test".into(),
            Local::now().date_naive(),
            MovementOrigin::Mensaje,
        )
        .unwrap();
        let updated = m.update(20_000, "Nuevo".into(), m.fecha).unwrap();
        assert_eq!(updated.tipo, MovementType::Gasto);
        assert_eq!(updated.origen, MovementOrigin::Mensaje);
    }

    #[test]
    fn sort_key_ordena_fecha_desc_luego_creado_desc() {
        let today = Local::now().date_naive();
        let m1 = Movement::new(
            MovementType::Gasto,
            1000,
            "A".into(),
            today,
            MovementOrigin::Formulario,
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let m2 = Movement::new(
            MovementType::Gasto,
            2000,
            "B".into(),
            today,
            MovementOrigin::Formulario,
        )
        .unwrap();
        assert!(m2.sort_key() > m1.sort_key());
    }
}
