//! Orquestación de gastos programados (feature 008): lista agrupada para la
//! UI (badge y total informativo, FR-G05/G07), confirmación con monto editable
//! (C3/FR-G03) y regla de recordatorio (hoy y 3 días antes, C4/FR-G04).
//! Mientras estén pendientes no se toca planificación, resumen ni metas (C2).

use crate::gastos_programados::port::{GastosProgramadosError, GastosProgramadosPort};
use crate::models::{
    EstadoGasto, EstadoVisualGasto, GastoProgramado, Movement, MovementOrigin, MovementType,
    VENTANA_RECORDATORIO_DIAS,
};
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Vista serializada hacia la UI (contrato camelCase fijo del plan §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoProgramadoVista {
    pub id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub estado: EstadoGasto,
    pub estado_visual: EstadoVisualGasto,
    pub movimiento_id: Option<Uuid>,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

impl GastoProgramadoVista {
    /// Deriva `estadoVisual` con el `hoy` inyectado (FR-G05).
    pub fn desde_modelo(gasto: &GastoProgramado, hoy: NaiveDate) -> Self {
        Self {
            id: gasto.id,
            concepto: gasto.concepto.clone(),
            monto_centavos: gasto.monto_centavos,
            fecha: gasto.fecha,
            estado: gasto.estado,
            estado_visual: gasto.estado_visual(hoy),
            movimiento_id: gasto.movimiento_id,
            creado_en: gasto.creado_en,
            actualizado_en: gasto.actualizado_en,
        }
    }
}

/// FR-G05/G07: pendientes ordenados por fecha ASC + contadores + badge + total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GastosProgramadosResponse {
    pub pendientes: Vec<GastoProgramadoVista>,
    pub atrasados: u32,
    pub hoy: u32,
    pub proximos: u32,
    /// atrasados + hoy.
    pub badge: u32,
    /// Informativo (FR-G07): NO descuenta del libre hasta confirmar (C2).
    pub total_pendiente_centavos: i64,
}

/// Resultado de confirmar (FR-G03): gasto confirmado + movimiento gasto creado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmacionGastoResponse {
    pub gasto: GastoProgramadoVista,
    pub movimiento: Movement,
}

/// Ensambla la respuesta de la sección: solo pendientes, agrupados por estado
/// visual, con badge (atrasados + hoy) y total informativo. Pura salvo por
/// leer la base; `hoy` viene inyectado.
pub fn listar_gastos(
    gastos: &dyn GastosProgramadosPort,
    hoy: NaiveDate,
) -> Result<GastosProgramadosResponse, GastosProgramadosError> {
    let pendientes = gastos.list_pendientes()?;
    let mut atrasados = 0u32;
    let mut hoy_count = 0u32;
    let mut proximos = 0u32;
    let mut total = 0i64;
    let mut vistas = Vec::with_capacity(pendientes.len());
    for g in &pendientes {
        match g.estado_visual(hoy) {
            EstadoVisualGasto::Atrasado => atrasados += 1,
            EstadoVisualGasto::Hoy => hoy_count += 1,
            EstadoVisualGasto::Proximo => proximos += 1,
            _ => {}
        }
        total += g.monto_centavos;
        vistas.push(GastoProgramadoVista::desde_modelo(g, hoy));
    }
    // FR-G07: orden fecha ASC (defensivo, el puerto ya ordena igual).
    vistas.sort_by(|a, b| a.fecha.cmp(&b.fecha).then(a.creado_en.cmp(&b.creado_en)));
    Ok(GastosProgramadosResponse {
        pendientes: vistas,
        atrasados,
        hoy: hoy_count,
        proximos,
        badge: atrasados + hoy_count,
        total_pendiente_centavos: total,
    })
}

/// C3/FR-G03: confirma un gasto programado: crea el movimiento gasto con el
/// concepto del programado y el monto y la fecha recibidos (editables), y lo
/// marca confirmado con la referencia al movimiento, todo atómico. La segunda
/// confirmación se rechaza sin efectos.
pub fn confirmar_gasto(
    gastos: &dyn GastosProgramadosPort,
    id: Uuid,
    monto_centavos: i64,
    fecha: NaiveDate,
    hoy: NaiveDate,
) -> Result<ConfirmacionGastoResponse, Box<dyn std::error::Error>> {
    let programado = gastos
        .get_by_id(id)?
        .ok_or(GastosProgramadosError::NotFound(id))?;
    let movimiento = Movement::new(
        MovementType::Gasto,
        monto_centavos,
        programado.concepto.clone(),
        fecha,
        MovementOrigin::Formulario,
    )?;
    let confirmacion = gastos.confirmar_gasto_atomico(id, movimiento)?;
    Ok(ConfirmacionGastoResponse {
        gasto: GastoProgramadoVista::desde_modelo(&confirmacion.gasto, hoy),
        movimiento: confirmacion.movimiento,
    })
}

/// Tipo de recordatorio (C4/FR-G04): el día del gasto o exactamente 3 días antes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoRecordatorio {
    Hoy,
    Anticipado,
}

impl TipoRecordatorio {
    /// Sufijo de la clave de deduplicación diaria.
    pub fn sufijo(&self) -> &'static str {
        match self {
            TipoRecordatorio::Hoy => "hoy",
            TipoRecordatorio::Anticipado => "anticipado",
        }
    }
}

/// Un recordatorio que debe emitirse hoy por un gasto programado pendiente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordatorioGasto {
    pub gasto_id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub tipo: TipoRecordatorio,
}

impl RecordatorioGasto {
    /// Clave de deduplicación por día y por gasto (FR-G04):
    /// `gasto:{id}:{fecha}:{hoy|anticipado}`.
    pub fn clave(&self) -> String {
        format!(
            "gasto:{}:{}:{}",
            self.gasto_id,
            self.fecha.format("%Y-%m-%d"),
            self.tipo.sufijo()
        )
    }
}

/// FR-G04: recordatorios del día sobre los pendientes: fecha hoy → «para hoy»;
/// faltan exactamente `VENTANA_RECORDATORIO_DIAS` (3) → anticipado. Atrasados,
/// 4+ días o no pendientes no generan notificación. Pura, con `hoy` inyectado.
pub fn recordatorios_del_dia(
    pendientes: &[GastoProgramado],
    hoy: NaiveDate,
) -> Vec<RecordatorioGasto> {
    pendientes
        .iter()
        .filter(|g| g.estado == EstadoGasto::Pendiente)
        .filter_map(|g| {
            let tipo = if g.fecha == hoy {
                TipoRecordatorio::Hoy
            } else if (g.fecha - hoy).num_days() == VENTANA_RECORDATORIO_DIAS {
                TipoRecordatorio::Anticipado
            } else {
                return None;
            };
            Some(RecordatorioGasto {
                gasto_id: g.id,
                concepto: g.concepto.clone(),
                monto_centavos: g.monto_centavos,
                fecha: g.fecha,
                tipo,
            })
        })
        .collect()
}

/// Indica si una clave de deduplicación de gasto programado sigue vigente
/// (su fecha aún no pasó). El saneamiento del loop de notificaciones descarta
/// las claves de días anteriores para no crecer sin límite; las anticipadas
/// viven hasta que llega su fecha.
pub fn clave_gasto_vigente(clave: &str, hoy: NaiveDate) -> bool {
    // Formato: gasto:{uuid}:{fecha}:{hoy|anticipado} (los UUID no traen ':').
    let partes: Vec<&str> = clave.split(':').collect();
    if partes.len() != 4 || partes[0] != "gasto" {
        return false;
    }
    match NaiveDate::parse_from_str(partes[2], "%Y-%m-%d") {
        Ok(fecha) => fecha >= hoy,
        Err(_) => false,
    }
}

/// Regla única de saneamiento del set de notificados del loop periódico
/// (002 + 008): conserva la clave si corresponde a hoy (las de compromisos
/// terminan en la fecha notificada) o si es un gasto programado cuya fecha
/// todavía no pasó. Extraída del loop para que un test la fije: perder una
/// clave de hoy duplicaría avisos y descartarla antes de tiempo los reprimiría.
pub fn clave_notificada_vigente(clave: &str, hoy: NaiveDate) -> bool {
    let prefijo_hoy = hoy.format("%Y-%m-%d").to_string();
    clave.ends_with(&prefijo_hoy) || clave_gasto_vigente(clave, hoy)
}

/// Formato de moneda para las notificaciones: `$` + miles con punto, el mismo
/// criterio que el `formatMoney` de la UI (compromisos no tiene formateador
/// propio en el backend).
pub fn formatear_monto_centavos(monto_centavos: i64) -> String {
    let digitos = monto_centavos.unsigned_abs().to_string();
    let n = digitos.len();
    let mut out = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    format!("$ {out}")
}
