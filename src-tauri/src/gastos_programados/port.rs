use crate::models::{EstadoGasto, GastoProgramado, Movement};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum GastosProgramadosError {
    #[error("Gasto programado no encontrado: {0}")]
    NotFound(Uuid),
    #[error("Operación no permitida: {0}")]
    Integrity(String),
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("Error de migración: {0}")]
    Migration(String),
}

/// Resultado de la confirmación atómica (FR-G03): gasto confirmado con la
/// referencia al movimiento creado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmacionGasto {
    pub gasto: GastoProgramado,
    pub movimiento: Movement,
}

pub trait GastosProgramadosPort: Send + Sync {
    fn save(&self, gasto: GastoProgramado) -> Result<GastoProgramado, GastosProgramadosError>;
    fn update(&self, gasto: GastoProgramado) -> Result<GastoProgramado, GastosProgramadosError>;
    fn get_by_id(&self, id: Uuid) -> Result<Option<GastoProgramado>, GastosProgramadosError>;
    /// Pendientes ordenados por fecha ASC (FR-G07).
    fn list_pendientes(&self) -> Result<Vec<GastoProgramado>, GastosProgramadosError>;
    /// Por estado, ordenados por fecha ASC.
    fn list_por_estado(
        &self,
        estado: EstadoGasto,
    ) -> Result<Vec<GastoProgramado>, GastosProgramadosError>;

    /// FR-G03: confirma en una sola transacción: valida estado `pendiente`,
    /// inserta el movimiento gasto y marca el programado como `confirmado`
    /// guardando `movimiento_id`. Una segunda confirmación se rechaza sin
    /// efectos (mismo patrón que `confirmar_pago_atomico` de compromisos).
    fn confirmar_gasto_atomico(
        &self,
        id: Uuid,
        movimiento: Movement,
    ) -> Result<ConfirmacionGasto, GastosProgramadosError>;

    /// FR-G06: `pendiente` → `descartado`, sin crear movimientos. Descartar
    /// un confirmado o descartado se rechaza.
    fn descartar(&self, id: Uuid) -> Result<GastoProgramado, GastosProgramadosError>;

    fn migrate(&self) -> Result<(), GastosProgramadosError>;
}
