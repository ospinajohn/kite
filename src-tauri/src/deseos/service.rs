use crate::deseos::domain::{Deseo, Direccion, EstadoDeseo, SalidaDeseo};
use crate::deseos::port::{DeseosError, DeseosPort};
use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::Serialize;
use uuid::Uuid;

/// Un deseo con los días que lleva en la lista (S2).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeseoVista {
    #[serde(flatten)]
    pub deseo: Deseo,
    pub dias_en_lista: i64,
}

/// La lista en su orden y lo descartado en el año de `hoy` (S3, S5).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeseosResponse {
    pub deseos: Vec<DeseoVista>,
    pub descartado_este_anio_centavos: i64,
}

pub fn alta_deseo(
    port: &dyn DeseosPort,
    nombre: String,
    precio_centavos: Option<i64>,
    nota: Option<String>,
) -> Result<Deseo, DeseosError> {
    let deseo = Deseo::nuevo(nombre, precio_centavos, nota)?;
    port.insertar(deseo)
}

pub fn editar_deseo(
    port: &dyn DeseosPort,
    id: Uuid,
    nombre: String,
    precio_centavos: Option<i64>,
    nota: Option<String>,
) -> Result<Deseo, DeseosError> {
    let actual = port.obtener(id)?.ok_or(DeseosError::NotFound(id))?;
    if actual.estado != EstadoDeseo::Activo {
        return Err(DeseosError::Cerrado(id));
    }
    let editado = actual.con_datos(nombre, precio_centavos, nota)?;
    port.actualizar_datos(&editado)?;
    Ok(editado)
}

pub fn listar_deseos(port: &dyn DeseosPort, hoy: NaiveDate) -> Result<DeseosResponse, DeseosError> {
    let deseos = port
        .listar_activos()?
        .into_iter()
        .map(|deseo| {
            let dias_en_lista = (hoy - deseo.creado_en.date_naive()).num_days().max(0);
            DeseoVista {
                deseo,
                dias_en_lista,
            }
        })
        .collect();
    Ok(DeseosResponse {
        deseos,
        descartado_este_anio_centavos: port.total_descartado_en_anio(hoy.year())?,
    })
}

pub fn mover_deseo(
    port: &dyn DeseosPort,
    id: Uuid,
    direccion: Direccion,
) -> Result<(), DeseosError> {
    port.mover(id, direccion)
}

pub fn cerrar_deseo(
    port: &dyn DeseosPort,
    id: Uuid,
    salida: SalidaDeseo,
    ahora: DateTime<Local>,
) -> Result<Deseo, DeseosError> {
    port.cerrar(id, salida.estado(), ahora)
}

pub fn eliminar_deseo(port: &dyn DeseosPort, id: Uuid) -> Result<(), DeseosError> {
    port.eliminar(id)
}
