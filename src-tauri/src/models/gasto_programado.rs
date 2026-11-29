use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Estado persistente de un gasto programado (C1/C7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoGasto {
    Pendiente,
    Confirmado,
    Descartado,
}

impl EstadoGasto {
    pub fn as_str(&self) -> &'static str {
        match self {
            EstadoGasto::Pendiente => "pendiente",
            EstadoGasto::Confirmado => "confirmado",
            EstadoGasto::Descartado => "descartado",
        }
    }
}

/// Estado visual derivado para la UI (FR-G05). Para `confirmado`/`descartado`
/// se reporta el estado propio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoVisualGasto {
    Atrasado,
    Hoy,
    Proximo,
    Pendiente,
    Confirmado,
    Descartado,
}

#[derive(Debug, thiserror::Error)]
pub enum GastoProgramadoError {
    #[error("Concepto inválido: {0}")]
    InvalidConcept(String),
    #[error("Monto inválido: {0}")]
    InvalidAmount(String),
    #[error("Fecha inválida: {0}")]
    InvalidFecha(String),
}

/// Ventana de recordatorio aprobada (C4/FR-G04): el día y 3 días antes.
pub const VENTANA_RECORDATORIO_DIAS: i64 = 3;

/// Gasto de una sola vez con fecha futura y recordatorio (C1/C2): mientras
/// esté pendiente no afecta ningún cálculo; al confirmar se crea el gasto real.
/// Sale hacia la UI en camelCase como el resto del contrato (plan §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoProgramado {
    pub id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub estado: EstadoGasto,
    /// Movimiento creado al confirmar (FR-G03).
    pub movimiento_id: Option<Uuid>,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

/// Datos crudos de un gasto programado tal como viven en la base de datos.
#[derive(Debug, Clone)]
pub struct GastoProgramadoFila {
    pub id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub estado: EstadoGasto,
    pub movimiento_id: Option<Uuid>,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

impl GastoProgramado {
    pub fn new(
        concepto: String,
        monto_centavos: i64,
        fecha: NaiveDate,
    ) -> Result<Self, GastoProgramadoError> {
        Self::validar(&concepto, monto_centavos)?;
        let now = Local::now();
        Ok(Self {
            id: Uuid::new_v4(),
            concepto: concepto.trim().to_string(),
            monto_centavos,
            fecha,
            estado: EstadoGasto::Pendiente,
            movimiento_id: None,
            creado_en: now,
            actualizado_en: now,
        })
    }

    /// Reconstruye un gasto programado cargado de la base (sin revalidar).
    pub fn desde_fila(fila: GastoProgramadoFila) -> Self {
        Self {
            id: fila.id,
            concepto: fila.concepto,
            monto_centavos: fila.monto_centavos,
            fecha: fila.fecha,
            estado: fila.estado,
            movimiento_id: fila.movimiento_id,
            creado_en: fila.creado_en,
            actualizado_en: fila.actualizado_en,
        }
    }

    /// Edita concepto/monto/fecha conservando estado y referencia (US1.4).
    pub fn update(
        &self,
        concepto: String,
        monto_centavos: i64,
        fecha: NaiveDate,
    ) -> Result<Self, GastoProgramadoError> {
        Self::validar(&concepto, monto_centavos)?;
        Ok(Self {
            id: self.id,
            concepto: concepto.trim().to_string(),
            monto_centavos,
            fecha,
            estado: self.estado,
            movimiento_id: self.movimiento_id,
            creado_en: self.creado_en,
            actualizado_en: Local::now(),
        })
    }

    /// FR-G01: concepto no vacío (tras trim) y monto > 0. La fecha se valida
    /// al parsearla con [`parse_fecha_gasto`].
    fn validar(concepto: &str, monto_centavos: i64) -> Result<(), GastoProgramadoError> {
        if monto_centavos <= 0 {
            return Err(GastoProgramadoError::InvalidAmount(
                "El monto debe ser mayor que cero".into(),
            ));
        }
        let concepto_trim = concepto.trim();
        if concepto_trim.is_empty() {
            return Err(GastoProgramadoError::InvalidConcept(
                "El concepto es obligatorio".into(),
            ));
        }
        if concepto_trim.len() > 200 {
            return Err(GastoProgramadoError::InvalidConcept(
                "El concepto no puede exceder 200 caracteres".into(),
            ));
        }
        Ok(())
    }

    /// FR-G05: estado visual derivado, lógica pura con `hoy` inyectado.
    /// `atrasado` (fecha < hoy), `hoy`, `proximo` (0 < falta <= 3 días),
    /// `pendiente` (falta más). Confirmado/descartado reportan su estado.
    pub fn estado_visual(&self, hoy: NaiveDate) -> EstadoVisualGasto {
        match self.estado {
            EstadoGasto::Confirmado => EstadoVisualGasto::Confirmado,
            EstadoGasto::Descartado => EstadoVisualGasto::Descartado,
            EstadoGasto::Pendiente => {
                if self.fecha < hoy {
                    EstadoVisualGasto::Atrasado
                } else if self.fecha == hoy {
                    EstadoVisualGasto::Hoy
                } else if (self.fecha - hoy).num_days() <= VENTANA_RECORDATORIO_DIAS {
                    EstadoVisualGasto::Proximo
                } else {
                    EstadoVisualGasto::Pendiente
                }
            }
        }
    }
}

/// FR-G01: parsea la fecha `YYYY-MM-DD` tal como entra/sale de la UI.
pub fn parse_fecha_gasto(s: &str) -> Result<NaiveDate, GastoProgramadoError> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .map_err(|_| GastoProgramadoError::InvalidFecha("se esperaba el formato YYYY-MM-DD".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn new_ok_y_trimea_concepto() {
        let g = GastoProgramado::new("  Auriculares  ".into(), 8_000_000, d(2026, 11, 30)).unwrap();
        assert_eq!(g.concepto, "Auriculares");
        assert_eq!(g.monto_centavos, 8_000_000);
        assert_eq!(g.fecha, d(2026, 11, 30));
        assert_eq!(g.estado, EstadoGasto::Pendiente);
        assert_eq!(g.movimiento_id, None);
        assert_eq!(g.creado_en, g.actualizado_en);
    }

    #[test]
    fn new_rechaza_monto_no_positivo() {
        for monto in [0i64, -1] {
            let err = GastoProgramado::new("X".into(), monto, d(2026, 11, 30)).unwrap_err();
            assert!(matches!(err, GastoProgramadoError::InvalidAmount(_)));
        }
    }

    #[test]
    fn new_rechaza_concepto_vacio() {
        for concepto in ["", "   "] {
            let err = GastoProgramado::new(concepto.into(), 1_000, d(2026, 11, 30)).unwrap_err();
            assert!(matches!(err, GastoProgramadoError::InvalidConcept(_)));
        }
    }

    #[test]
    fn new_rechaza_concepto_excesivamente_largo() {
        let err = GastoProgramado::new("X".repeat(201), 1_000, d(2026, 11, 30)).unwrap_err();
        assert!(matches!(err, GastoProgramadoError::InvalidConcept(_)));
    }

    #[test]
    fn fecha_debe_ser_parseable() {
        assert_eq!(parse_fecha_gasto("2026-11-30").unwrap(), d(2026, 11, 30));
        assert_eq!(parse_fecha_gasto(" 2026-11-30 ").unwrap(), d(2026, 11, 30));
        let err = parse_fecha_gasto("30/11/2026").unwrap_err();
        assert!(matches!(err, GastoProgramadoError::InvalidFecha(_)));
        assert!(err.to_string().contains("YYYY-MM-DD"));
    }

    #[test]
    fn estados_visuales_de_pendientes() {
        let hoy = d(2026, 11, 27);
        let atrasado = GastoProgramado::new("A".into(), 1, d(2026, 11, 26)).unwrap();
        assert_eq!(atrasado.estado_visual(hoy), EstadoVisualGasto::Atrasado);
        let de_hoy = GastoProgramado::new("H".into(), 1, hoy).unwrap();
        assert_eq!(de_hoy.estado_visual(hoy), EstadoVisualGasto::Hoy);
        let proximo = GastoProgramado::new("P".into(), 1, d(2026, 11, 29)).unwrap();
        assert_eq!(proximo.estado_visual(hoy), EstadoVisualGasto::Proximo);
        let pendiente = GastoProgramado::new("L".into(), 1, d(2026, 12, 10)).unwrap();
        assert_eq!(pendiente.estado_visual(hoy), EstadoVisualGasto::Pendiente);
    }

    #[test]
    fn borde_de_tres_dias() {
        let hoy = d(2026, 11, 27);
        assert_eq!(VENTANA_RECORDATORIO_DIAS, 3);
        // Exactamente 3 días → próximo.
        let tres = GastoProgramado::new("T".into(), 1, d(2026, 11, 30)).unwrap();
        assert_eq!(tres.estado_visual(hoy), EstadoVisualGasto::Proximo);
        // 4 días → pendiente simple.
        let cuatro = GastoProgramado::new("C".into(), 1, d(2026, 12, 1)).unwrap();
        assert_eq!(cuatro.estado_visual(hoy), EstadoVisualGasto::Pendiente);
    }

    #[test]
    fn confirmado_y_descartado_reportan_su_estado() {
        let hoy = d(2026, 11, 27);
        let mut confirmado = GastoProgramado::new("C".into(), 1, hoy).unwrap();
        confirmado.estado = EstadoGasto::Confirmado;
        confirmado.movimiento_id = Some(Uuid::new_v4());
        assert_eq!(confirmado.estado_visual(hoy), EstadoVisualGasto::Confirmado);
        // Aunque la fecha ya pasó, un descartado no se reporta atrasado (FR-G06).
        let mut descartado = GastoProgramado::new("D".into(), 1, d(2026, 11, 20)).unwrap();
        descartado.estado = EstadoGasto::Descartado;
        assert_eq!(descartado.estado_visual(hoy), EstadoVisualGasto::Descartado);
    }

    #[test]
    fn update_revalida_y_conserva_estado() {
        let g = GastoProgramado::new("A".into(), 1_000, d(2026, 11, 30)).unwrap();
        let mut confirmado = g;
        confirmado.estado = EstadoGasto::Confirmado;
        confirmado.movimiento_id = Some(Uuid::new_v4());
        let upd = confirmado
            .update("B".into(), 2_000, d(2026, 12, 1))
            .unwrap();
        assert_eq!(upd.concepto, "B");
        assert_eq!(upd.monto_centavos, 2_000);
        assert_eq!(upd.fecha, d(2026, 12, 1));
        assert_eq!(upd.estado, EstadoGasto::Confirmado);
        assert_eq!(upd.movimiento_id, confirmado.movimiento_id);
        assert_eq!(upd.creado_en, confirmado.creado_en);
        // Revalida igual que new.
        assert!(confirmado
            .update("  ".into(), 2_000, d(2026, 12, 1))
            .is_err());
        assert!(confirmado.update("B".into(), 0, d(2026, 12, 1)).is_err());
    }

    /// Plan §4: el retorno de los comandos de alta/edición viaja en camelCase,
    /// igual que `GastoProgramadoVista` y el resto de la superficie Tauri.
    #[test]
    fn serializa_en_camel_case_para_la_ui() {
        let g = GastoProgramado::new("Auriculares".into(), 8_000_000, d(2026, 11, 30)).unwrap();
        let json = serde_json::to_value(&g).unwrap();
        let obj = json.as_object().unwrap();
        assert!(obj.contains_key("montoCentavos"));
        assert!(obj.contains_key("movimientoId"));
        assert!(obj.contains_key("creadoEn"));
        assert!(!obj.contains_key("monto_centavos"));
        assert!(!obj.contains_key("movimiento_id"));
        assert_eq!(json["montoCentavos"], 8_000_000);
        assert_eq!(json["estado"], "pendiente");
    }
}
