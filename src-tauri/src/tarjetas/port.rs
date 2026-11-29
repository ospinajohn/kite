use crate::models::{ConsumoTarjeta, Movement, PagoResumen, Tarjeta};
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum TarjetasError {
    #[error("Tarjeta no encontrada: {0}")]
    NotFound(Uuid),
    #[error("Operación no permitida: {0}")]
    Integrity(String),
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

/// Resultado del pago atómico (FR-T06): registro del pago + movimiento creado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmacionPagoResumen {
    pub pago: PagoResumen,
    pub movimiento: Movement,
}

pub trait TarjetasPort: Send + Sync {
    fn save_tarjeta(&self, tarjeta: Tarjeta) -> Result<Tarjeta, TarjetasError>;
    fn update_tarjeta(&self, tarjeta: Tarjeta) -> Result<Tarjeta, TarjetasError>;
    fn get_tarjeta(&self, id: Uuid) -> Result<Option<Tarjeta>, TarjetasError>;
    fn list_tarjetas(&self) -> Result<Vec<Tarjeta>, TarjetasError>;

    fn save_consumo(&self, consumo: ConsumoTarjeta) -> Result<ConsumoTarjeta, TarjetasError>;
    fn get_consumo(&self, id: Uuid) -> Result<Option<ConsumoTarjeta>, TarjetasError>;
    /// Consumos de la tarjeta ordenados por fecha ASC.
    fn list_consumos(&self, tarjeta_id: Uuid) -> Result<Vec<ConsumoTarjeta>, TarjetasError>;
    /// S7: elimina un consumo solo si ninguna de sus cuotas cayó en un
    /// período ya cerrado; si no, alteraría resúmenes facturados.
    fn delete_consumo(&self, id: Uuid, hoy: NaiveDate) -> Result<(), TarjetasError>;

    fn pago_de_periodo(
        &self,
        tarjeta_id: Uuid,
        periodo: &str,
    ) -> Result<Option<PagoResumen>, TarjetasError>;
    /// Pagos de la tarjeta ordenados por período ASC.
    fn pagos_de_tarjeta(&self, tarjeta_id: Uuid) -> Result<Vec<PagoResumen>, TarjetasError>;

    /// FR-T06: paga el resumen en una sola transacción: valida tarjeta,
    /// resumen existente, sin pago previo y `0 < monto <= total`; inserta el
    /// `Movement::Gasto` (el único gasto de caja, C1) y el registro del pago
    /// con `saldo_impago = total − monto`. Un segundo pago se rechaza sin
    /// efectos (mismo patrón que `confirmar_gasto_atomico` de 008).
    fn pagar_resumen_atomico(
        &self,
        tarjeta_id: Uuid,
        periodo: &str,
        monto_centavos: i64,
        fecha: NaiveDate,
        hoy: NaiveDate,
    ) -> Result<ConfirmacionPagoResumen, TarjetasError>;

    fn migrate(&self) -> Result<(), TarjetasError>;
}
