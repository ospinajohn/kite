//! Línea de la quincena (rediseño B, etapa 1): saldo proyectado día por día,
//! desde hoy hasta el fin de la quincena, derivado del plan ya calculado.
//!
//! Regla: arranca en `ingresos − gastos − apartados` y cada pago resta en su
//! fecha. Lo vencido antes del primer día (atrasados de quincenas anteriores,
//! pendientes del período con fecha pasada, resúmenes atrasados) resta el
//! primer día. Así la línea termina exactamente en el «Libre real» del plan.
//! Los gastos programados pendientes no tocan el libre: solo bajan la serie
//! alternativa (`saldo_con_programados`).

use super::service::{PlanQuincena, RangoQuincena};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Gasto programado pendiente tal como lo consume la línea (desacoplado del
/// modelo de la feature 008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramadoPendiente {
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoEventoLinea {
    Compromiso,
    Tarjeta,
    Programado,
}

/// Un pago que baja la línea en un día. `fecha` es la fecha original del
/// vencimiento (puede ser anterior al día en que se muestra si `atrasado`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventoLinea {
    pub fecha: NaiveDate,
    pub concepto: String,
    pub monto_centavos: i64,
    pub tipo: TipoEventoLinea,
    pub atrasado: bool,
}

/// Saldo al cierre de un día, después de los pagos de ese día.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiaLinea {
    pub fecha: NaiveDate,
    pub saldo_centavos: i64,
    pub saldo_con_programados_centavos: i64,
    pub eventos: Vec<EventoLinea>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineaQuincena {
    pub rango: RangoQuincena,
    pub inicio_centavos: i64,
    pub fin_centavos: i64,
    pub fin_con_programados_centavos: i64,
    pub ingresos_centavos: i64,
    pub gastos_centavos: i64,
    pub apartados_centavos: i64,
    /// Compromisos que restan del libre real: pendientes del período + atrasados.
    pub compromisos_centavos: i64,
    /// Resúmenes de tarjeta cerrados impagos (del período y atrasados).
    pub tarjetas_centavos: i64,
    /// Programados pendientes con fecha hasta el fin de la quincena.
    pub programados_centavos: i64,
    pub dias: Vec<DiaLinea>,
}

/// Calcula la línea de la quincena del `plan` vista desde `hoy`.
pub fn linea_quincena(
    plan: &PlanQuincena,
    programados: &[ProgramadoPendiente],
    hoy: NaiveDate,
) -> LineaQuincena {
    let rango = plan.rango;
    let primer_dia = hoy.clamp(rango.desde, rango.hasta);

    let mut eventos: Vec<EventoLinea> = Vec::new();
    for p in plan.atrasados.iter().chain(plan.pendientes_periodo.iter()) {
        eventos.push(EventoLinea {
            fecha: p.fecha,
            concepto: p.concepto.clone(),
            monto_centavos: p.monto_centavos,
            tipo: TipoEventoLinea::Compromiso,
            atrasado: p.fecha < primer_dia,
        });
    }
    for r in &plan.resumenes_tarjeta {
        eventos.push(EventoLinea {
            fecha: r.fecha_vencimiento,
            concepto: r.tarjeta_nombre.clone(),
            monto_centavos: r.total_centavos,
            tipo: TipoEventoLinea::Tarjeta,
            atrasado: r.atrasado || r.fecha_vencimiento < primer_dia,
        });
    }
    for g in programados.iter().filter(|g| g.fecha <= rango.hasta) {
        eventos.push(EventoLinea {
            fecha: g.fecha,
            concepto: g.concepto.clone(),
            monto_centavos: g.monto_centavos,
            tipo: TipoEventoLinea::Programado,
            atrasado: g.fecha < primer_dia,
        });
    }
    eventos.sort_by(|a, b| a.fecha.cmp(&b.fecha).then(a.concepto.cmp(&b.concepto)));

    let compromisos_centavos: i64 = plan
        .atrasados
        .iter()
        .chain(plan.pendientes_periodo.iter())
        .map(|p| p.monto_centavos)
        .sum();
    let tarjetas_centavos: i64 = plan
        .resumenes_tarjeta
        .iter()
        .map(|r| r.total_centavos)
        .sum();
    let programados_centavos: i64 = eventos
        .iter()
        .filter(|e| e.tipo == TipoEventoLinea::Programado)
        .map(|e| e.monto_centavos)
        .sum();
    let inicio_centavos =
        plan.ingresos_centavos - plan.gastos_centavos - plan.apartados_periodo_centavos;

    let mut saldo = inicio_centavos;
    let mut saldo_alt = inicio_centavos;
    let mut dias = Vec::new();
    let mut fecha = primer_dia;
    while fecha <= rango.hasta {
        let del_dia: Vec<EventoLinea> = eventos
            .iter()
            .filter(|e| e.fecha.max(primer_dia) == fecha)
            .cloned()
            .collect();
        for e in &del_dia {
            if e.tipo != TipoEventoLinea::Programado {
                saldo -= e.monto_centavos;
            }
            saldo_alt -= e.monto_centavos;
        }
        dias.push(DiaLinea {
            fecha,
            saldo_centavos: saldo,
            saldo_con_programados_centavos: saldo_alt,
            eventos: del_dia,
        });
        match fecha.succ_opt() {
            Some(siguiente) => fecha = siguiente,
            None => break,
        }
    }

    LineaQuincena {
        rango,
        inicio_centavos,
        fin_centavos: saldo,
        fin_con_programados_centavos: saldo_alt,
        ingresos_centavos: plan.ingresos_centavos,
        gastos_centavos: plan.gastos_centavos,
        apartados_centavos: plan.apartados_periodo_centavos,
        compromisos_centavos,
        tarjetas_centavos,
        programados_centavos,
        dias,
    }
}
