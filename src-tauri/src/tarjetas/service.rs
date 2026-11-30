//! Orquestación de tarjetas de crédito (feature 009, T4/T5): vistas de
//! tarjeta y resumen en camelCase (contrato fijo del plan §8), agrupación de
//! resúmenes por período con cargo fijo y saldo anterior, cupo, pago con su
//! movimiento y el predicado de recordatorio (hoy y 3 días antes) que usará el
//! loop de notificaciones (FR-T09).

use crate::models::tarjeta::{calcular_resumen, EstadoResumen};
use crate::models::{
    cupo_disponible_centavos, cupo_usado_centavos, periodo_de_consumo, periodo_siguiente,
    ColorTarjeta, ConsumoTarjeta, Movement, PagoResumen, Resumen, Tarjeta,
    VENTANA_RECORDATORIO_DIAS,
};
use crate::tarjetas::port::{TarjetasError, TarjetasPort};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

/// Vista serializada hacia la UI (contrato camelCase fijo del plan §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuotaVista {
    pub consumo_id: Uuid,
    pub concepto: String,
    pub cuota_numero: u32,
    pub cuotas_totales: u32,
    pub cuota_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenVista {
    pub tarjeta_id: Uuid,
    pub periodo: String,
    pub fecha_corte: NaiveDate,
    pub fecha_vencimiento: NaiveDate,
    /// "abierto" | "cerrado" | "vencido" | "pagado" (FR-T05).
    pub estado: EstadoResumen,
    pub total_centavos: i64,
    pub cuotas: Vec<CuotaVista>,
    pub cargo_fijo_centavos: i64,
    pub saldo_anterior_centavos: i64,
    pub interes_incluido_centavos: i64,
    pub interes_pendiente_centavos: i64,
    pub meses_restantes: u32,
    pub dias_para_vencer: i64,
    pub pagado_centavos: Option<i64>,
    pub fecha_pago: Option<NaiveDate>,
}

impl ResumenVista {
    pub fn desde_modelo(resumen: &Resumen, hoy: NaiveDate) -> Self {
        Self {
            tarjeta_id: resumen.tarjeta_id,
            periodo: resumen.periodo.clone(),
            fecha_corte: resumen.fecha_corte,
            fecha_vencimiento: resumen.fecha_vencimiento,
            estado: resumen.estado,
            total_centavos: resumen.total_centavos,
            cuotas: resumen
                .cuotas
                .iter()
                .map(|l| CuotaVista {
                    consumo_id: l.consumo_id,
                    concepto: l.concepto.clone(),
                    cuota_numero: l.cuota_numero,
                    cuotas_totales: l.cuotas_totales,
                    cuota_centavos: l.cuota_centavos,
                })
                .collect(),
            cargo_fijo_centavos: resumen.cargo_fijo_centavos,
            saldo_anterior_centavos: resumen.saldo_anterior_centavos,
            interes_incluido_centavos: resumen.interes_incluido_centavos,
            interes_pendiente_centavos: resumen.interes_pendiente_centavos,
            meses_restantes: resumen.meses_restantes,
            dias_para_vencer: (resumen.fecha_vencimiento - hoy).num_days(),
            pagado_centavos: resumen.pago.as_ref().map(|p| p.monto_centavos),
            fecha_pago: resumen.pago.as_ref().map(|p| p.fecha),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumoTarjetaVista {
    pub id: Uuid,
    pub tarjeta_id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub cuotas: u32,
    pub cuota_centavos: i64,
    pub interes_total_centavos: i64,
    pub periodo_inicial: String,
    pub cuotas_pagadas: u32,
    pub cuotas_restantes: u32,
}

impl ConsumoTarjetaVista {
    /// Derivados del consumo con el `hoy` inyectado (FR-T04/S10).
    pub fn desde_modelo(consumo: &ConsumoTarjeta, dia_corte: u8, hoy: NaiveDate) -> Self {
        Self {
            id: consumo.id,
            tarjeta_id: consumo.tarjeta_id,
            concepto: consumo.concepto.clone(),
            monto_centavos: consumo.monto_centavos,
            fecha: consumo.fecha,
            cuotas: consumo.cuotas,
            cuota_centavos: consumo.cuota_centavos,
            interes_total_centavos: consumo.interes_total_centavos(),
            periodo_inicial: consumo.periodo_inicial(dia_corte),
            cuotas_pagadas: consumo.cuotas_vencidas(dia_corte, hoy),
            cuotas_restantes: consumo.cuotas_restantes(dia_corte, hoy),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagoResumenVista {
    pub tarjeta_id: Uuid,
    pub periodo: String,
    pub total_centavos: i64,
    pub monto_centavos: i64,
    pub saldo_impago_centavos: i64,
    pub fecha: NaiveDate,
    pub movimiento_id: Uuid,
}

impl PagoResumenVista {
    pub fn desde_modelo(pago: &PagoResumen) -> Self {
        Self {
            tarjeta_id: pago.tarjeta_id,
            periodo: pago.periodo.clone(),
            total_centavos: pago.total_resumen_centavos,
            monto_centavos: pago.monto_centavos,
            saldo_impago_centavos: pago.saldo_impago_centavos,
            fecha: pago.fecha,
            movimiento_id: pago.movimiento_id,
        }
    }
}

/// FR-T06: resultado de pagar: el pago, su movimiento y el resumen recalculado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PagarResumenResponse {
    pub pago: PagoResumenVista,
    pub movimiento: Movement,
    pub resumen: ResumenVista,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TarjetaVista {
    pub id: Uuid,
    pub nombre: String,
    pub dia_corte: u8,
    pub dia_vencimiento: u8,
    pub cupo_centavos: Option<i64>,
    pub cargo_fijo_mensual_centavos: i64,
    pub activa: bool,
    /// Apariencia en la billetera (rediseño B, S9).
    pub ultimos4: Option<String>,
    pub color: ColorTarjeta,
    pub cupo_usado_centavos: i64,
    pub cupo_disponible_centavos: Option<i64>,
    /// Total del resumen del período abierto (lo que llevo, US3.1).
    pub resumen_abierto_total_centavos: i64,
    /// Suma de los resúmenes cerrados sin pagar (US3.2).
    pub resumen_cerrado_impago_centavos: i64,
    /// Cantidad de resúmenes cerrados sin pagar.
    pub badge: u32,
    pub proximo_corte: NaiveDate,
    pub proximo_vencimiento: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetTarjetasResponse {
    pub tarjetas: Vec<TarjetaVista>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricoTarjetaResponse {
    /// Resúmenes derivados, del más reciente al más antiguo.
    pub resumenes: Vec<ResumenVista>,
    pub consumos: Vec<ConsumoTarjetaVista>,
}

/// Períodos con resumen para una tarjeta: los de las cuotas de sus consumos,
/// los de los pagos, el período abierto y — con cargo fijo — cada mes desde la
/// creación de la tarjeta (una línea por resumen, US3.4).
fn periodos_de_tarjeta(
    tarjeta: &Tarjeta,
    consumos: &[ConsumoTarjeta],
    pagos: &[PagoResumen],
    hoy: NaiveDate,
) -> BTreeSet<String> {
    let mut periodos = BTreeSet::new();
    for consumo in consumos {
        let inicial = consumo.periodo_inicial(tarjeta.dia_corte);
        for n in 1..=consumo.cuotas {
            if let Some(periodo) = crate::models::periodo_de_cuota(&inicial, n) {
                periodos.insert(periodo);
            }
        }
    }
    for pago in pagos {
        periodos.insert(pago.periodo.clone());
    }
    let abierto = periodo_de_consumo(hoy, tarjeta.dia_corte);
    periodos.insert(abierto.clone());
    if tarjeta.cargo_fijo_mensual_centavos > 0 {
        // Acotado por la vida de la tarjeta (y por 100 años defensivos).
        let mut periodo = periodo_de_consumo(tarjeta.creado_en.date_naive(), tarjeta.dia_corte);
        for _ in 0..1200 {
            if periodo > abierto {
                break;
            }
            periodos.insert(periodo.clone());
            match periodo_siguiente(&periodo) {
                Some(siguiente) => periodo = siguiente,
                None => break,
            }
        }
    }
    periodos
}

/// Resúmenes derivados de la tarjeta, del más reciente al más antiguo (FR-T05).
/// Cada período arrastra el saldo impago del pago parcial anterior como línea
/// propia (C3/US4.4). Pura salvo por los datos que recibe.
pub fn resumenes_de_tarjeta(
    tarjeta: &Tarjeta,
    consumos: &[ConsumoTarjeta],
    pagos: &[PagoResumen],
    hoy: NaiveDate,
) -> Vec<Resumen> {
    let periodos = periodos_de_tarjeta(tarjeta, consumos, pagos, hoy);
    periodos
        .into_iter()
        .rev()
        .filter_map(|periodo| {
            let saldo_anterior = crate::models::periodo_anterior(&periodo)
                .and_then(|anterior| {
                    pagos
                        .iter()
                        .find(|pago| pago.periodo == anterior)
                        .map(|pago| pago.saldo_impago_centavos)
                })
                .unwrap_or(0);
            let pago = pagos.iter().find(|pago| pago.periodo == periodo).cloned();
            calcular_resumen(
                tarjeta,
                &periodo,
                consumos,
                saldo_anterior,
                pago.as_ref(),
                hoy,
            )
        })
        .collect()
}

/// Vista de una tarjeta con cupo, badge y próximos corte/vencimiento (C4/C5).
pub fn tarjeta_vista(
    tarjeta: &Tarjeta,
    consumos: &[ConsumoTarjeta],
    pagos: &[PagoResumen],
    hoy: NaiveDate,
) -> TarjetaVista {
    let resumenes = resumenes_de_tarjeta(tarjeta, consumos, pagos, hoy);
    let abierto = periodo_de_consumo(hoy, tarjeta.dia_corte);
    let resumen_abierto = resumenes
        .iter()
        .find(|r| r.periodo == abierto)
        .expect("el período abierto siempre genera resumen");
    let impagos: Vec<&Resumen> = resumenes
        .iter()
        .filter(|r| matches!(r.estado, EstadoResumen::Cerrado | EstadoResumen::Vencido))
        .collect();
    let proximo_corte = resumen_abierto.fecha_corte;
    // El impago más viejo manda sobre el período abierto; si no hay, el
    // vencimiento del resumen en curso (US1.1).
    let proximo_vencimiento = impagos
        .iter()
        .map(|r| r.fecha_vencimiento)
        .min()
        .unwrap_or(resumen_abierto.fecha_vencimiento);
    let cupo_usado = cupo_usado_centavos(consumos, pagos, tarjeta.dia_corte, hoy);
    TarjetaVista {
        id: tarjeta.id,
        nombre: tarjeta.nombre.clone(),
        dia_corte: tarjeta.dia_corte,
        dia_vencimiento: tarjeta.dia_vencimiento,
        cupo_centavos: tarjeta.cupo_centavos,
        cargo_fijo_mensual_centavos: tarjeta.cargo_fijo_mensual_centavos,
        activa: tarjeta.activa,
        ultimos4: tarjeta.ultimos4.clone(),
        color: tarjeta.color,
        cupo_usado_centavos: cupo_usado,
        cupo_disponible_centavos: cupo_disponible_centavos(tarjeta.cupo_centavos, cupo_usado),
        resumen_abierto_total_centavos: resumen_abierto.total_centavos,
        resumen_cerrado_impago_centavos: impagos.iter().map(|r| r.total_centavos).sum(),
        badge: impagos.len() as u32,
        proximo_corte,
        proximo_vencimiento,
    }
}

/// FR-T05/S8: lista de tarjetas con sus vistas derivadas, `hoy` inyectado.
pub fn listar_tarjetas(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
) -> Result<GetTarjetasResponse, TarjetasError> {
    let mut vistas = Vec::new();
    for tarjeta in tarjetas.list_tarjetas()? {
        let consumos = tarjetas.list_consumos(tarjeta.id)?;
        let pagos = tarjetas.pagos_de_tarjeta(tarjeta.id)?;
        vistas.push(tarjeta_vista(&tarjeta, &consumos, &pagos, hoy));
    }
    Ok(GetTarjetasResponse { tarjetas: vistas })
}

/// US3: histórico de una tarjeta: resúmenes (reciente → antiguo) + consumos.
pub fn historico_tarjeta(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    tarjeta_id: Uuid,
) -> Result<HistoricoTarjetaResponse, Box<dyn std::error::Error>> {
    let tarjeta = tarjetas
        .get_tarjeta(tarjeta_id)?
        .ok_or(TarjetasError::NotFound(tarjeta_id))?;
    let consumos = tarjetas.list_consumos(tarjeta_id)?;
    let pagos = tarjetas.pagos_de_tarjeta(tarjeta_id)?;
    let resumenes = resumenes_de_tarjeta(&tarjeta, &consumos, &pagos, hoy);
    Ok(HistoricoTarjetaResponse {
        resumenes: resumenes
            .iter()
            .map(|r| ResumenVista::desde_modelo(r, hoy))
            .collect(),
        consumos: consumos
            .iter()
            .map(|c| ConsumoTarjetaVista::desde_modelo(c, tarjeta.dia_corte, hoy))
            .collect(),
    })
}

/// FR-T01/US1: alta de tarjeta con validación de dominio. `ultimos4` y
/// `color` (S9) son opcionales: sin ellos queda grafito y sin dígitos.
#[allow(clippy::too_many_arguments)]
pub fn alta_tarjeta(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    nombre: String,
    dia_corte: u32,
    dia_vencimiento: u32,
    cupo_centavos: Option<i64>,
    cargo_fijo_mensual_centavos: Option<i64>,
    ultimos4: Option<String>,
    color: Option<String>,
) -> Result<TarjetaVista, Box<dyn std::error::Error>> {
    let tarjeta = Tarjeta::new(
        nombre,
        dia_corte,
        dia_vencimiento,
        cupo_centavos,
        cargo_fijo_mensual_centavos,
    )?
    .con_apariencia(ultimos4.as_deref(), color.as_deref())?;
    let saved = tarjetas.save_tarjeta(tarjeta)?;
    let consumos = tarjetas.list_consumos(saved.id)?;
    let pagos = tarjetas.pagos_de_tarjeta(saved.id)?;
    Ok(tarjeta_vista(&saved, &consumos, &pagos, hoy))
}

/// US1.2: edición de tarjeta; los resúmenes se recalculan solos al derivarse.
/// `ultimos4`/`color` en `None` conservan la apariencia actual (S9).
#[allow(clippy::too_many_arguments)]
pub fn editar_tarjeta(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    id: Uuid,
    nombre: String,
    dia_corte: u32,
    dia_vencimiento: u32,
    cupo_centavos: Option<i64>,
    cargo_fijo_mensual_centavos: Option<i64>,
    ultimos4: Option<String>,
    color: Option<String>,
) -> Result<TarjetaVista, Box<dyn std::error::Error>> {
    let actual = tarjetas
        .get_tarjeta(id)?
        .ok_or(TarjetasError::NotFound(id))?;
    // El período de cada cuota se deriva del día de corte. Si ya hay resúmenes
    // pagados, mover el corte reasigna cuotas a otros períodos: dinero ya
    // pagado reaparecía como deuda y otra cuota quedaba «cubierta» por un pago
    // que no la cubrió (hallazgo de la verificación independiente 2026-11-21).
    if u32::from(actual.dia_corte) != dia_corte && !tarjetas.pagos_de_tarjeta(id)?.is_empty() {
        return Err(TarjetasError::Integrity(
            "No se puede cambiar el día de corte: la tarjeta ya tiene resúmenes pagados. \
             Creá una tarjeta nueva con el corte correcto y desactivá esta."
                .into(),
        )
        .into());
    }
    let actualizado = actual
        .update(
            nombre,
            dia_corte,
            dia_vencimiento,
            cupo_centavos,
            cargo_fijo_mensual_centavos,
        )?
        .con_apariencia(ultimos4.as_deref(), color.as_deref())?;
    let saved = tarjetas.update_tarjeta(actualizado)?;
    let consumos = tarjetas.list_consumos(saved.id)?;
    let pagos = tarjetas.pagos_de_tarjeta(saved.id)?;
    Ok(tarjeta_vista(&saved, &consumos, &pagos, hoy))
}

/// US2/FR-T04: alta de consumo en cuotas sobre una tarjeta existente.
#[allow(clippy::too_many_arguments)]
pub fn alta_consumo(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    tarjeta_id: Uuid,
    concepto: String,
    monto_centavos: i64,
    fecha: NaiveDate,
    cuotas: u32,
    cuota_centavos: i64,
) -> Result<ConsumoTarjetaVista, Box<dyn std::error::Error>> {
    let tarjeta = tarjetas
        .get_tarjeta(tarjeta_id)?
        .ok_or(TarjetasError::NotFound(tarjeta_id))?;
    let consumo = ConsumoTarjeta::new(
        tarjeta_id,
        concepto,
        monto_centavos,
        fecha,
        cuotas,
        cuota_centavos,
    )?;
    let saved = tarjetas.save_consumo(consumo)?;
    Ok(ConsumoTarjetaVista::desde_modelo(
        &saved,
        tarjeta.dia_corte,
        hoy,
    ))
}

/// S7: borra un consumo si el puerto acepta (sin cuotas facturadas).
pub fn borrar_consumo(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    id: Uuid,
) -> Result<(), Box<dyn std::error::Error>> {
    tarjetas.delete_consumo(id, hoy)?;
    Ok(())
}

/// FR-T06/US4: paga un resumen — atómico en el puerto — y devuelve el pago, el
/// movimiento creado y el resumen recalculado (pagado, con su saldo impago
/// arrastrado al período siguiente).
pub fn pagar_resumen(
    tarjetas: &dyn TarjetasPort,
    hoy: NaiveDate,
    tarjeta_id: Uuid,
    periodo: &str,
    monto_centavos: i64,
    fecha: NaiveDate,
) -> Result<PagarResumenResponse, Box<dyn std::error::Error>> {
    let confirmacion =
        tarjetas.pagar_resumen_atomico(tarjeta_id, periodo, monto_centavos, fecha, hoy)?;
    let tarjeta = tarjetas
        .get_tarjeta(tarjeta_id)?
        .ok_or(TarjetasError::NotFound(tarjeta_id))?;
    let consumos = tarjetas.list_consumos(tarjeta_id)?;
    let pagos = tarjetas.pagos_de_tarjeta(tarjeta_id)?;
    let resumen = resumenes_de_tarjeta(&tarjeta, &consumos, &pagos, hoy)
        .into_iter()
        .find(|r| r.periodo == periodo)
        .ok_or_else(|| {
            TarjetasError::Integrity(format!("No se pudo recalcular el resumen {periodo}"))
        })?;
    Ok(PagarResumenResponse {
        pago: PagoResumenVista::desde_modelo(&confirmacion.pago),
        movimiento: confirmacion.movimiento,
        resumen: ResumenVista::desde_modelo(&resumen, hoy),
    })
}

// --- Recordatorio de resúmenes (FR-T09): función pura para el loop (T6) ---

/// Tipo de recordatorio: el día del vencimiento o 3 días antes (C4 de 008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoRecordatorioResumen {
    Hoy,
    Anticipado,
}

impl TipoRecordatorioResumen {
    /// Sufijo de la clave de deduplicación diaria.
    pub fn sufijo(&self) -> &'static str {
        match self {
            TipoRecordatorioResumen::Hoy => "hoy",
            TipoRecordatorioResumen::Anticipado => "anticipado",
        }
    }
}

/// Un recordatorio que debe emitirse hoy por un resumen cerrado impago.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordatorioResumen {
    pub tarjeta_id: Uuid,
    pub periodo: String,
    pub monto_centavos: i64,
    pub fecha_vencimiento: NaiveDate,
    pub tipo: TipoRecordatorioResumen,
}

impl RecordatorioResumen {
    /// Clave de deduplicación por día y por resumen (FR-T09):
    /// `resumen:{tarjeta_id}:{periodo}:{fecha}:{hoy|anticipado}`. Incluye la
    /// fecha de vencimiento para que el saneamiento del loop sepa hasta cuándo
    /// conservarla (la anticipada vive hasta su vencimiento).
    pub fn clave(&self) -> String {
        format!(
            "resumen:{}:{}:{}:{}",
            self.tarjeta_id,
            self.periodo,
            self.fecha_vencimiento.format("%Y-%m-%d"),
            self.tipo.sufijo()
        )
    }
}

/// FR-T09: recordatorios del día sobre resúmenes cerrados sin pagar: vencen
/// hoy → «hoy»; faltan exactamente 3 días → anticipado. Vencidos (ya pasaron),
/// abiertos y pagados no generan notificación. Pura, con `hoy` inyectado.
pub fn resumenes_por_vencer(resumenes: &[Resumen], hoy: NaiveDate) -> Vec<RecordatorioResumen> {
    resumenes
        .iter()
        .filter(|r| matches!(r.estado, EstadoResumen::Cerrado | EstadoResumen::Vencido))
        .filter_map(|r| {
            let dias = (r.fecha_vencimiento - hoy).num_days();
            let tipo = if dias == 0 {
                TipoRecordatorioResumen::Hoy
            } else if dias == VENTANA_RECORDATORIO_DIAS {
                TipoRecordatorioResumen::Anticipado
            } else {
                return None;
            };
            Some(RecordatorioResumen {
                tarjeta_id: r.tarjeta_id,
                periodo: r.periodo.clone(),
                monto_centavos: r.total_centavos,
                fecha_vencimiento: r.fecha_vencimiento,
                tipo,
            })
        })
        .collect()
}

/// Indica si una clave de deduplicación de resumen sigue vigente (su
/// vencimiento todavía no pasó). El saneamiento del loop de notificaciones
/// conservará las anticipadas hasta el día de su vencimiento y descartará las
/// de días anteriores; las de compromisos/gastos no son claves de resumen.
pub fn clave_resumen_vigente(clave: &str, hoy: NaiveDate) -> bool {
    // Formato: resumen:{uuid}:{periodo}:{fecha}:{hoy|anticipado}
    // (ni UUID ni período traen ':').
    let partes: Vec<&str> = clave.split(':').collect();
    if partes.len() != 5 || partes[0] != "resumen" {
        return false;
    }
    match NaiveDate::parse_from_str(partes[3], "%Y-%m-%d") {
        Ok(fecha) => fecha >= hoy,
        Err(_) => false,
    }
}
