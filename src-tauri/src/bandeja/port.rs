use crate::bandeja::domain::{EstadoPendiente, GastoCelular};

#[derive(Debug, thiserror::Error)]
pub enum BandejaError {
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

pub trait BandejaPort: Send + Sync {
    fn list_pendientes(&self) -> Result<Vec<GastoCelular>, BandejaError>;
    /// Guarda los que no estaban (por ID, en cualquier estado). Devuelve cuántos entraron.
    fn guardar_nuevos(&self, gastos: &[GastoCelular]) -> Result<usize, BandejaError>;
    /// Cierra un pendiente. `false` si no existe o ya estaba cerrado.
    fn cerrar(&self, id: &str, estado: EstadoPendiente) -> Result<bool, BandejaError>;
    /// Devuelve a pendiente uno cerrado cuyo registro falló.
    fn reabrir(&self, id: &str) -> Result<(), BandejaError>;
    /// Cerrados que la hoja todavía no conoce, en orden de ID.
    fn sin_sincronizar(&self) -> Result<Vec<(String, EstadoPendiente)>, BandejaError>;
    fn marcar_sincronizados(
        &self,
        marcas: &[(String, EstadoPendiente)],
    ) -> Result<(), BandejaError>;
}
