use crate::deseos::domain::{Deseo, DeseoError, Direccion, EstadoDeseo};
use chrono::{DateTime, Local};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum DeseosError {
    #[error("Deseo no encontrado")]
    NotFound(Uuid),
    #[error("Este deseo ya salió de la lista")]
    Cerrado(Uuid),
    #[error(transparent)]
    Dominio(#[from] DeseoError),
    #[error("Datos de deseo inválidos: {0}")]
    Integrity(String),
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

pub trait DeseosPort: Send + Sync {
    /// Guarda un deseo nuevo al final de la lista y lo devuelve con su orden.
    fn insertar(&self, deseo: Deseo) -> Result<Deseo, DeseosError>;
    /// Actualiza nombre, precio y nota.
    fn actualizar_datos(&self, deseo: &Deseo) -> Result<(), DeseosError>;
    fn obtener(&self, id: Uuid) -> Result<Option<Deseo>, DeseosError>;
    /// Deseos activos en el orden de la lista.
    fn listar_activos(&self) -> Result<Vec<Deseo>, DeseosError>;
    /// Intercambia el lugar con el vecino activo; en los bordes no hace nada.
    fn mover(&self, id: Uuid, direccion: Direccion) -> Result<(), DeseosError>;
    /// Saca un deseo activo de la lista con el estado de su salida.
    fn cerrar(
        &self,
        id: Uuid,
        estado: EstadoDeseo,
        ahora: DateTime<Local>,
    ) -> Result<Deseo, DeseosError>;
    fn eliminar(&self, id: Uuid) -> Result<(), DeseosError>;
    /// Suma de precios de los deseos descartados en ese año (sin precio suman 0).
    fn total_descartado_en_anio(&self, anio: i32) -> Result<i64, DeseosError>;
}
