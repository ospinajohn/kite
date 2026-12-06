//! Dominio de tarjetas de crédito (feature 009, T3): la tarjeta con su día de
//! corte y vencimiento, el consumo en cuotas y el **resumen** mensual derivado
//! por período `YYYY-MM`. Todo el cálculo de fechas es puro y recibe `hoy`
//! inyectado (FR-T02/T03/T04/T05). Los consumos **no** son movimientos: el
//! único gasto de caja es el pago del resumen (C1/FR-T07), así el doble conteo
//! es estructuralmente imposible.

use chrono::{DateTime, Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Tope de cuotas por consumo (FR-T04 pide `cuotas >= 1`; el derivado de
/// resúmenes recorre ese rango, así que se acota a un horizonte realista de
/// 10 años para no colgar la app con un dígito mal tipeado).
pub const MAX_CUOTAS: u32 = 120;

#[derive(Debug, thiserror::Error)]
pub enum TarjetaError {
    #[error("Nombre inválido: {0}")]
    InvalidNombre(String),
    #[error("Día de corte inválido: {0}")]
    InvalidDiaCorte(String),
    #[error("Día de vencimiento inválido: {0}")]
    InvalidDiaVencimiento(String),
    #[error("Cupo inválido: {0}")]
    InvalidCupo(String),
    #[error("Cargo fijo inválido: {0}")]
    InvalidCargoFijo(String),
    #[error("Últimos 4 dígitos inválidos: {0}")]
    InvalidUltimos4(String),
    #[error("Color inválido: {0}")]
    InvalidColor(String),
}

/// Color de la cara de la tarjeta (rediseño B, S9; colores reales, S2): la
/// paleta de Kite más los colores de plásticos reales. Solo pinta la cara de
/// la tarjeta, nunca el resto de la app. Se guarda en minúsculas; por defecto
/// «grafito».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorTarjeta {
    #[default]
    Grafito,
    Azul,
    Porcelana,
    Morado,
    Rojo,
    Verde,
    Marino,
    Negro,
    Dorado,
    Plateado,
    Naranja,
    Fucsia,
}

impl ColorTarjeta {
    pub fn as_str(&self) -> &'static str {
        match self {
            ColorTarjeta::Grafito => "grafito",
            ColorTarjeta::Azul => "azul",
            ColorTarjeta::Porcelana => "porcelana",
            ColorTarjeta::Morado => "morado",
            ColorTarjeta::Rojo => "rojo",
            ColorTarjeta::Verde => "verde",
            ColorTarjeta::Marino => "marino",
            ColorTarjeta::Negro => "negro",
            ColorTarjeta::Dorado => "dorado",
            ColorTarjeta::Plateado => "plateado",
            ColorTarjeta::Naranja => "naranja",
            ColorTarjeta::Fucsia => "fucsia",
        }
    }

    /// Acepta mayúsculas y espacios alrededor; cualquier otro valor es error.
    /// La columna vieja `color` solo acepta la paleta de Kite: un color real
    /// se guarda ahí como «grafito» (la cara se lee de `tono`, migración 009).
    pub fn color_heredado(&self) -> &'static str {
        match self {
            ColorTarjeta::Azul => "azul",
            ColorTarjeta::Porcelana => "porcelana",
            _ => "grafito",
        }
    }

    pub fn parse(valor: &str) -> Result<Self, TarjetaError> {
        match valor.trim().to_lowercase().as_str() {
            "grafito" => Ok(ColorTarjeta::Grafito),
            "azul" => Ok(ColorTarjeta::Azul),
            "porcelana" => Ok(ColorTarjeta::Porcelana),
            "morado" => Ok(ColorTarjeta::Morado),
            "rojo" => Ok(ColorTarjeta::Rojo),
            "verde" => Ok(ColorTarjeta::Verde),
            "marino" => Ok(ColorTarjeta::Marino),
            "negro" => Ok(ColorTarjeta::Negro),
            "dorado" => Ok(ColorTarjeta::Dorado),
            "plateado" => Ok(ColorTarjeta::Plateado),
            "naranja" => Ok(ColorTarjeta::Naranja),
            "fucsia" => Ok(ColorTarjeta::Fucsia),
            _ => Err(TarjetaError::InvalidColor(
                "Elegí grafito, azul, porcelana, morado, rojo, verde, marino, negro, dorado, plateado, naranja o fucsia".into(),
            )),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConsumoTarjetaError {
    #[error("Concepto inválido: {0}")]
    InvalidConcepto(String),
    #[error("Monto inválido: {0}")]
    InvalidMonto(String),
    #[error("Cuotas inválidas: {0}")]
    InvalidCuotas(String),
    #[error("Cuota inválida: {0}")]
    InvalidCuota(String),
}

/// Tarjeta de crédito con corte, vencimiento y cupo propios (C4/FR-T01).
/// Sale hacia la UI en camelCase como el resto del contrato (plan §8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tarjeta {
    pub id: Uuid,
    pub nombre: String,
    /// Día de corte del resumen (1..=28, clamp implícito: existe en todo mes).
    pub dia_corte: u8,
    /// Día de vencimiento (1..=28): el primero estrictamente posterior al corte.
    pub dia_vencimiento: u8,
    /// Cupo opcional en centavos (> 0 si existe, FR-T10).
    pub cupo_centavos: Option<i64>,
    /// Cargo fijo mensual en centavos (>= 0): línea propia de cada resumen.
    pub cargo_fijo_mensual_centavos: i64,
    pub activa: bool,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
    /// Últimos 4 dígitos del plástico, opcionales (S9): solo para reconocerla.
    pub ultimos4: Option<String>,
    /// Color en la billetera (S9).
    pub color: ColorTarjeta,
}

/// Datos crudos de una tarjeta tal como viven en la base de datos.
#[derive(Debug, Clone)]
pub struct TarjetaFila {
    pub id: Uuid,
    pub nombre: String,
    pub dia_corte: u8,
    pub dia_vencimiento: u8,
    pub cupo_centavos: Option<i64>,
    pub cargo_fijo_mensual_centavos: i64,
    pub ultimos4: Option<String>,
    pub color: ColorTarjeta,
    pub activa: bool,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

impl Tarjeta {
    /// FR-T01: nombre obligatorio, días 1–28, cupo NULL o > 0, cargo fijo >= 0.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        nombre: String,
        dia_corte: u32,
        dia_vencimiento: u32,
        cupo_centavos: Option<i64>,
        cargo_fijo_mensual_centavos: Option<i64>,
    ) -> Result<Self, TarjetaError> {
        Self::validar(
            &nombre,
            dia_corte,
            dia_vencimiento,
            cupo_centavos,
            cargo_fijo_mensual_centavos,
        )?;
        let now = Local::now();
        Ok(Self {
            id: Uuid::new_v4(),
            nombre: nombre.trim().to_string(),
            dia_corte: dia_corte as u8,
            dia_vencimiento: dia_vencimiento as u8,
            cupo_centavos,
            cargo_fijo_mensual_centavos: cargo_fijo_mensual_centavos.unwrap_or(0),
            activa: true,
            creado_en: now,
            actualizado_en: now,
            ultimos4: None,
            color: ColorTarjeta::default(),
        })
    }

    /// Reconstruye una tarjeta cargada de la base (sin revalidar).
    pub fn desde_fila(fila: TarjetaFila) -> Self {
        Self {
            id: fila.id,
            nombre: fila.nombre,
            dia_corte: fila.dia_corte,
            dia_vencimiento: fila.dia_vencimiento,
            cupo_centavos: fila.cupo_centavos,
            cargo_fijo_mensual_centavos: fila.cargo_fijo_mensual_centavos,
            activa: fila.activa,
            creado_en: fila.creado_en,
            actualizado_en: fila.actualizado_en,
            ultimos4: fila.ultimos4,
            color: fila.color,
        }
    }

    /// Cambia la apariencia (S9). `ultimos4`: `None` la conserva, vacío la
    /// borra, si no deben ser exactamente 4 dígitos ASCII. `color`: `None` lo
    /// conserva; si no, uno de la paleta.
    pub fn con_apariencia(
        self,
        ultimos4: Option<&str>,
        color: Option<&str>,
    ) -> Result<Self, TarjetaError> {
        let ultimos4 = match ultimos4.map(str::trim) {
            None => self.ultimos4.clone(),
            Some("") => None,
            Some(d) if d.len() == 4 && d.bytes().all(|b| b.is_ascii_digit()) => Some(d.to_string()),
            Some(_) => {
                return Err(TarjetaError::InvalidUltimos4(
                    "Deben ser exactamente 4 números".into(),
                ))
            }
        };
        let color = match color {
            None => self.color,
            Some(c) => ColorTarjeta::parse(c)?,
        };
        Ok(Self {
            ultimos4,
            color,
            ..self
        })
    }

    /// Edita nombre/días/cupo/cargo conservando id, estado y creación (US1.2).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &self,
        nombre: String,
        dia_corte: u32,
        dia_vencimiento: u32,
        cupo_centavos: Option<i64>,
        cargo_fijo_mensual_centavos: Option<i64>,
    ) -> Result<Self, TarjetaError> {
        Self::validar(
            &nombre,
            dia_corte,
            dia_vencimiento,
            cupo_centavos,
            cargo_fijo_mensual_centavos,
        )?;
        Ok(Self {
            id: self.id,
            nombre: nombre.trim().to_string(),
            dia_corte: dia_corte as u8,
            dia_vencimiento: dia_vencimiento as u8,
            cupo_centavos,
            cargo_fijo_mensual_centavos: cargo_fijo_mensual_centavos.unwrap_or(0),
            activa: self.activa,
            creado_en: self.creado_en,
            actualizado_en: Local::now(),
            ultimos4: self.ultimos4.clone(),
            color: self.color,
        })
    }

    fn validar(
        nombre: &str,
        dia_corte: u32,
        dia_vencimiento: u32,
        cupo_centavos: Option<i64>,
        cargo_fijo_mensual_centavos: Option<i64>,
    ) -> Result<(), TarjetaError> {
        let nombre_trim = nombre.trim();
        if nombre_trim.is_empty() {
            return Err(TarjetaError::InvalidNombre(
                "El nombre es obligatorio".into(),
            ));
        }
        if nombre_trim.len() > 200 {
            return Err(TarjetaError::InvalidNombre(
                "El nombre no puede exceder 200 caracteres".into(),
            ));
        }
        if !(1..=28).contains(&dia_corte) {
            return Err(TarjetaError::InvalidDiaCorte(
                "El día de corte debe estar entre 1 y 28".into(),
            ));
        }
        if !(1..=28).contains(&dia_vencimiento) {
            return Err(TarjetaError::InvalidDiaVencimiento(
                "El día de vencimiento debe estar entre 1 y 28".into(),
            ));
        }
        if let Some(cupo) = cupo_centavos {
            if cupo <= 0 {
                return Err(TarjetaError::InvalidCupo(
                    "El cupo debe ser mayor que cero".into(),
                ));
            }
        }
        if let Some(cargo) = cargo_fijo_mensual_centavos {
            if cargo < 0 {
                return Err(TarjetaError::InvalidCargoFijo(
                    "El cargo fijo mensual no puede ser negativo".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Consumo con tarjeta: compra diferida en N cuotas con el valor de la cuota
/// que declara el banco (C5/FR-T04). No es un movimiento de caja (FR-T07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumoTarjeta {
    pub id: Uuid,
    pub tarjeta_id: Uuid,
    pub concepto: String,
    /// Capital del consumo en centavos (> 0).
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub cuotas: u32,
    pub cuota_centavos: i64,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

/// Datos crudos de un consumo tal como viven en la base de datos.
#[derive(Debug, Clone)]
pub struct ConsumoTarjetaFila {
    pub id: Uuid,
    pub tarjeta_id: Uuid,
    pub concepto: String,
    pub monto_centavos: i64,
    pub fecha: NaiveDate,
    pub cuotas: u32,
    pub cuota_centavos: i64,
    pub creado_en: DateTime<Local>,
    pub actualizado_en: DateTime<Local>,
}

impl ConsumoTarjeta {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tarjeta_id: Uuid,
        concepto: String,
        monto_centavos: i64,
        fecha: NaiveDate,
        cuotas: u32,
        cuota_centavos: i64,
    ) -> Result<Self, ConsumoTarjetaError> {
        Self::validar(&concepto, monto_centavos, cuotas, cuota_centavos)?;
        let now = Local::now();
        Ok(Self {
            id: Uuid::new_v4(),
            tarjeta_id,
            concepto: concepto.trim().to_string(),
            monto_centavos,
            fecha,
            cuotas,
            cuota_centavos,
            creado_en: now,
            actualizado_en: now,
        })
    }

    /// Reconstruye un consumo cargado de la base (sin revalidar).
    pub fn desde_fila(fila: ConsumoTarjetaFila) -> Self {
        Self {
            id: fila.id,
            tarjeta_id: fila.tarjeta_id,
            concepto: fila.concepto,
            monto_centavos: fila.monto_centavos,
            fecha: fila.fecha,
            cuotas: fila.cuotas,
            cuota_centavos: fila.cuota_centavos,
            creado_en: fila.creado_en,
            actualizado_en: fila.actualizado_en,
        }
    }

    fn validar(
        concepto: &str,
        monto_centavos: i64,
        cuotas: u32,
        cuota_centavos: i64,
    ) -> Result<(), ConsumoTarjetaError> {
        let concepto_trim = concepto.trim();
        if concepto_trim.is_empty() {
            return Err(ConsumoTarjetaError::InvalidConcepto(
                "El concepto es obligatorio".into(),
            ));
        }
        if concepto_trim.len() > 200 {
            return Err(ConsumoTarjetaError::InvalidConcepto(
                "El concepto no puede exceder 200 caracteres".into(),
            ));
        }
        if monto_centavos <= 0 {
            return Err(ConsumoTarjetaError::InvalidMonto(
                "El monto debe ser mayor que cero".into(),
            ));
        }
        if cuotas < 1 {
            return Err(ConsumoTarjetaError::InvalidCuotas(
                "El número de cuotas debe ser al menos 1".into(),
            ));
        }
        if cuotas > MAX_CUOTAS {
            return Err(ConsumoTarjetaError::InvalidCuotas(format!(
                "El número de cuotas no puede superar {MAX_CUOTAS}"
            )));
        }
        if cuota_centavos <= 0 {
            return Err(ConsumoTarjetaError::InvalidCuota(
                "El valor de la cuota debe ser mayor que cero".into(),
            ));
        }
        // Los bancos redondean cada cuota, así que la suma puede quedar hasta un
        // peso por debajo del capital (400.000 en 3 cuotas de 133.333 =
        // 399.999). Eso es redondeo, no una cuota que no cubre: se tolera un
        // peso por cuota y se rechaza solo cuando falta capital de verdad.
        let suma_cuotas = cuota_centavos * i64::from(cuotas);
        if suma_cuotas + i64::from(cuotas) < monto_centavos {
            return Err(ConsumoTarjetaError::InvalidCuota(
                "Las cuotas no cubren la compra: revisá el valor de la cuota".into(),
            ));
        }
        Ok(())
    }

    /// Desvío crudo entre las cuotas y el capital (puede ser negativo por
    /// redondeo del banco).
    pub fn desvio_cuotas_centavos(&self) -> i64 {
        self.cuota_centavos * i64::from(self.cuotas) - self.monto_centavos
    }

    /// Tolerancia de redondeo: hasta un peso por cuota.
    fn tolerancia_redondeo_centavos(&self) -> i64 {
        i64::from(self.cuotas)
    }

    /// C5/FR-T04: interés real derivado de la cuota del banco
    /// (`cuota × N − monto`). Cero cuando la diferencia es redondeo.
    pub fn interes_total_centavos(&self) -> i64 {
        let desvio = self.desvio_cuotas_centavos();
        if desvio.abs() <= self.tolerancia_redondeo_centavos() {
            0
        } else {
            desvio.max(0)
        }
    }

    /// Diferencia de redondeo entre cuotas y capital (puede ser negativa):
    /// cero cuando la diferencia es interés o falta de capital real.
    pub fn ajuste_redondeo_centavos(&self) -> i64 {
        let desvio = self.desvio_cuotas_centavos();
        if desvio.abs() <= self.tolerancia_redondeo_centavos() {
            desvio
        } else {
            0
        }
    }

    /// FR-T02: período del resumen donde cae la compra: fecha ≤ corte → mes de
    /// la fecha; si no, mes siguiente.
    pub fn periodo_inicial(&self, dia_corte: u8) -> String {
        periodo_de_consumo(self.fecha, dia_corte)
    }

    /// Cuotas ya vencidas según `hoy`: las cuyo período de resumen cerró
    /// (corte ≤ hoy). Una cuota por resumen (C2), consecutivas.
    pub fn cuotas_vencidas(&self, dia_corte: u8, hoy: NaiveDate) -> u32 {
        match periodos_cerrados_desde(&self.periodo_inicial(dia_corte), dia_corte, hoy) {
            Some(cerrados) => cerrados.clamp(0, i64::from(self.cuotas)) as u32,
            None => 0,
        }
    }

    pub fn cuotas_restantes(&self, dia_corte: u8, hoy: NaiveDate) -> u32 {
        self.cuotas - self.cuotas_vencidas(dia_corte, hoy)
    }

    /// Capital de las primeras `vencidas` cuotas (imputación lineal).
    pub fn capital_pagado(&self, vencidas: u32) -> i64 {
        if vencidas >= self.cuotas {
            self.monto_centavos
        } else {
            self.monto_centavos / i64::from(self.cuotas) * i64::from(vencidas)
        }
    }

    /// Capital que falta por facturar en cuotas futuras (FR-T10).
    pub fn capital_pendiente(&self, dia_corte: u8, hoy: NaiveDate) -> i64 {
        self.monto_centavos - self.capital_pagado(self.cuotas_vencidas(dia_corte, hoy))
    }
}

/// Pago de un resumen (FR-T06): el gasto de caja real con su saldo impago.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagoResumen {
    pub id: Uuid,
    pub tarjeta_id: Uuid,
    pub periodo: String,
    pub total_resumen_centavos: i64,
    pub monto_centavos: i64,
    /// Parte del total que queda debiendo y arrastra al resumen siguiente.
    pub saldo_impago_centavos: i64,
    pub fecha: NaiveDate,
    pub movimiento_id: Uuid,
    pub creado_en: DateTime<Local>,
}

/// Estado derivado de un resumen (FR-T05/S11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoResumen {
    Abierto,
    Cerrado,
    Vencido,
    Pagado,
}

impl EstadoResumen {
    pub fn as_str(&self) -> &'static str {
        match self {
            EstadoResumen::Abierto => "abierto",
            EstadoResumen::Cerrado => "cerrado",
            EstadoResumen::Vencido => "vencido",
            EstadoResumen::Pagado => "pagado",
        }
    }
}

/// Línea de cuota del resumen: la cuota de un consumo que cae en el período.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineaCuota {
    pub consumo_id: Uuid,
    pub concepto: String,
    pub cuota_numero: u32,
    pub cuotas_totales: u32,
    pub cuota_centavos: i64,
    /// Capital imputado a esta cuota (FR-T05): `monto/cuotas`, el resto en la última.
    pub capital_centavos: i64,
}

/// Resumen mensual derivado por (tarjeta, período `YYYY-MM`) — no hay tabla:
/// se calcula con las cuotas del período, el cargo fijo y el saldo impago
/// anterior (FR-T05, regla 4). Puro, con `hoy` inyectado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumen {
    pub tarjeta_id: Uuid,
    pub periodo: String,
    pub fecha_corte: NaiveDate,
    pub fecha_vencimiento: NaiveDate,
    pub estado: EstadoResumen,
    pub total_centavos: i64,
    pub cuotas: Vec<LineaCuota>,
    pub cargo_fijo_centavos: i64,
    pub saldo_anterior_centavos: i64,
    /// Interés embebido en las cuotas de este resumen (Σ cuota − capital).
    pub interes_incluido_centavos: i64,
    /// Interés embebido en las cuotas futuras de estos consumos.
    pub interes_pendiente_centavos: i64,
    /// Cuotas restantes máxima de los consumos del resumen.
    pub meses_restantes: u32,
    pub pago: Option<PagoResumen>,
}

// --- Reglas puras de período y vencimiento (FR-T02/T03, reglas 1-2) ---

/// Parsea un período `YYYY-MM`.
pub fn parse_periodo(periodo: &str) -> Option<(i32, u32)> {
    let (anio, mes) = periodo.split_once('-')?;
    if anio.len() != 4 || mes.len() != 2 {
        return None;
    }
    let anio: i32 = anio.parse().ok()?;
    let mes: u32 = mes.parse().ok()?;
    if !(1..=12).contains(&mes) {
        return None;
    }
    Some((anio, mes))
}

pub fn format_periodo(anio: i32, mes: u32) -> String {
    format!("{anio:04}-{mes:02}")
}

/// Suma `delta` meses preservando el mes (sin día: los períodos son `YYYY-MM`).
fn sumar_meses(anio: i32, mes: u32, delta: i64) -> (i32, u32) {
    let idx = i64::from(anio) * 12 + i64::from(mes) - 1 + delta;
    let nuevo_anio = idx.div_euclid(12);
    let nuevo_mes = idx.rem_euclid(12) + 1;
    (nuevo_anio as i32, nuevo_mes as u32)
}

/// FR-T02: `fecha.day() <= dia_corte` → mes de la fecha; si no, mes siguiente.
pub fn periodo_de_consumo(fecha: NaiveDate, dia_corte: u8) -> String {
    if fecha.day() <= u32::from(dia_corte) {
        format_periodo(fecha.year(), fecha.month())
    } else {
        let (anio, mes) = sumar_meses(fecha.year(), fecha.month(), 1);
        format_periodo(anio, mes)
    }
}

/// Período de la cuota n: período inicial + (n−1) meses (C2).
pub fn periodo_de_cuota(periodo_inicial: &str, n: u32) -> Option<String> {
    let (anio, mes) = parse_periodo(periodo_inicial)?;
    let (anio, mes) = sumar_meses(anio, mes, i64::from(n) - 1);
    Some(format_periodo(anio, mes))
}

pub fn periodo_siguiente(periodo: &str) -> Option<String> {
    let (anio, mes) = parse_periodo(periodo)?;
    let (anio, mes) = sumar_meses(anio, mes, 1);
    Some(format_periodo(anio, mes))
}

pub fn periodo_anterior(periodo: &str) -> Option<String> {
    let (anio, mes) = parse_periodo(periodo)?;
    let (anio, mes) = sumar_meses(anio, mes, -1);
    Some(format_periodo(anio, mes))
}

fn ultimo_dia_mes(anio: i32, mes: u32) -> u32 {
    let (siguiente_anio, siguiente_mes) = sumar_meses(anio, mes, 1);
    NaiveDate::from_ymd_opt(siguiente_anio, siguiente_mes, 1)
        .expect("primer día del mes siguiente")
        .pred_opt()
        .expect("fin de mes válido")
        .day()
}

/// FR-T02: día de corte del mes del período (clamp a fin de mes).
pub fn fecha_corte(periodo: &str, dia_corte: u8) -> Option<NaiveDate> {
    let (anio, mes) = parse_periodo(periodo)?;
    let dia = u32::from(dia_corte).min(ultimo_dia_mes(anio, mes));
    NaiveDate::from_ymd_opt(anio, mes, dia)
}

/// FR-T03: el primer `dia_vencimiento` estrictamente posterior a la fecha de
/// corte del resumen (si `dia_vencimiento <= dia_corte`, cae en el mes
/// siguiente, con clamp a fin de mes).
pub fn fecha_vencimiento(periodo: &str, dia_corte: u8, dia_vencimiento: u8) -> Option<NaiveDate> {
    let (anio, mes) = parse_periodo(periodo)?;
    if dia_vencimiento > dia_corte {
        let dia = u32::from(dia_vencimiento).min(ultimo_dia_mes(anio, mes));
        NaiveDate::from_ymd_opt(anio, mes, dia)
    } else {
        let (anio, mes) = sumar_meses(anio, mes, 1);
        let dia = u32::from(dia_vencimiento).min(ultimo_dia_mes(anio, mes));
        NaiveDate::from_ymd_opt(anio, mes, dia)
    }
}

/// Cantidad de períodos desde `periodo` cuyo corte ya pasó (`corte <= hoy`).
/// Los días de corte y vencimiento viven en 1..=28, así que el día existe
/// siempre y no hace falta construir fechas por cuota.
fn periodos_cerrados_desde(periodo: &str, dia_corte: u8, hoy: NaiveDate) -> Option<i64> {
    let (anio, mes) = parse_periodo(periodo)?;
    let idx = i64::from(anio) * 12 + i64::from(mes);
    let hoy_idx = i64::from(hoy.year()) * 12 + i64::from(hoy.month());
    let diff = hoy_idx - idx;
    Some(diff + i64::from(hoy.day() >= u32::from(dia_corte)))
}

/// FR-T05 (regla 4): capital lineal por cuota — `monto/cuotas`, con el resto
/// en la última. `n` en 1..=cuotas.
pub fn capital_cuota(monto_centavos: i64, cuotas: u32, n: u32) -> i64 {
    let base = monto_centavos / i64::from(cuotas);
    if n >= cuotas {
        monto_centavos - base * (i64::from(cuotas) - 1)
    } else {
        base
    }
}

/// FR-T05 (reglas 4-5): resumen de (tarjeta, período) con sus líneas (una por
/// consumo con cuota en el período), cargo fijo, saldo anterior, total,
/// interés incluido/pendiente, meses restantes y estado. Puro, `hoy` inyectado.
pub fn calcular_resumen(
    tarjeta: &Tarjeta,
    periodo: &str,
    consumos: &[ConsumoTarjeta],
    saldo_anterior_centavos: i64,
    pago: Option<&PagoResumen>,
    hoy: NaiveDate,
) -> Option<Resumen> {
    let (anio, mes) = parse_periodo(periodo)?;
    let idx_periodo = i64::from(anio) * 12 + i64::from(mes);
    let fecha_corte = fecha_corte(periodo, tarjeta.dia_corte)?;
    let fecha_venc = fecha_vencimiento(periodo, tarjeta.dia_corte, tarjeta.dia_vencimiento)?;

    let mut cuotas = Vec::new();
    let mut total = 0i64;
    let mut interes_incluido = 0i64;
    let mut interes_pendiente = 0i64;
    let mut meses_restantes = 0u32;
    for consumo in consumos {
        let inicial = consumo.periodo_inicial(tarjeta.dia_corte);
        let Some((pi_anio, pi_mes)) = parse_periodo(&inicial) else {
            continue;
        };
        // La cuota n cae en período inicial + (n−1) meses (C2): despejamos n.
        let n = idx_periodo - (i64::from(pi_anio) * 12 + i64::from(pi_mes)) + 1;
        if n < 1 || n > i64::from(consumo.cuotas) {
            continue;
        }
        let n = n as u32;
        let capital = capital_cuota(consumo.monto_centavos, consumo.cuotas, n);
        total += consumo.cuota_centavos;
        interes_incluido += consumo.cuota_centavos - capital;
        let restantes = consumo.cuotas_restantes(tarjeta.dia_corte, hoy);
        interes_pendiente += consumo.cuota_centavos * i64::from(restantes)
            - consumo.capital_pendiente(tarjeta.dia_corte, hoy);
        meses_restantes = meses_restantes.max(restantes);
        cuotas.push(LineaCuota {
            consumo_id: consumo.id,
            concepto: consumo.concepto.clone(),
            cuota_numero: n,
            cuotas_totales: consumo.cuotas,
            cuota_centavos: consumo.cuota_centavos,
            capital_centavos: capital,
        });
    }
    total += tarjeta.cargo_fijo_mensual_centavos + saldo_anterior_centavos;

    // FR-T05 (regla 5): pagado > vencido > cerrado > abierto.
    let estado = if pago.is_some() {
        EstadoResumen::Pagado
    } else if fecha_corte <= hoy && fecha_venc < hoy {
        EstadoResumen::Vencido
    } else if fecha_corte <= hoy {
        EstadoResumen::Cerrado
    } else {
        EstadoResumen::Abierto
    };

    Some(Resumen {
        tarjeta_id: tarjeta.id,
        periodo: periodo.to_string(),
        fecha_corte,
        fecha_vencimiento: fecha_venc,
        estado,
        total_centavos: total,
        cuotas,
        cargo_fijo_centavos: tarjeta.cargo_fijo_mensual_centavos,
        saldo_anterior_centavos,
        interes_incluido_centavos: interes_incluido.max(0),
        interes_pendiente_centavos: interes_pendiente.max(0),
        meses_restantes,
        pago: pago.cloned(),
    })
}

/// FR-T10 (regla 8): cupo usado = capital pendiente de consumos no saldados +
/// saldos impagos de pagos parciales.
pub fn cupo_usado_centavos(
    consumos: &[ConsumoTarjeta],
    pagos: &[PagoResumen],
    dia_corte: u8,
    hoy: NaiveDate,
) -> i64 {
    consumos
        .iter()
        .map(|c| c.capital_pendiente(dia_corte, hoy))
        .sum::<i64>()
        + pagos.iter().map(|p| p.saldo_impago_centavos).sum::<i64>()
}

/// FR-T10: disponible solo si hay cupo configurado.
pub fn cupo_disponible_centavos(cupo_centavos: Option<i64>, usado_centavos: i64) -> Option<i64> {
    cupo_centavos.map(|cupo| cupo - usado_centavos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn consumo_c(monto: i64, cuotas: u32, cuota: i64, fecha: NaiveDate) -> ConsumoTarjeta {
        ConsumoTarjeta::new(Uuid::new_v4(), "Compra".into(), monto, fecha, cuotas, cuota).unwrap()
    }

    #[test]
    fn periodo_de_consumo_antes_en_y_despues_del_corte() {
        // FR-T02: día <= corte → mes de la fecha (incluye el día del corte).
        assert_eq!(periodo_de_consumo(d(2026, 11, 10), 15), "2026-11");
        assert_eq!(periodo_de_consumo(d(2026, 11, 15), 15), "2026-11");
        // Día > corte → mes siguiente, incluso cruzando el año.
        assert_eq!(periodo_de_consumo(d(2026, 11, 16), 15), "2026-12");
        assert_eq!(periodo_de_consumo(d(2026, 12, 20), 15), "2027-01");
    }

    #[test]
    fn periodo_de_cuota_encadena_y_cruza_el_anio() {
        // C2: una cuota por resumen consecutivo; n=1 es el período inicial.
        assert_eq!(periodo_de_cuota("2026-11", 1).unwrap(), "2026-11");
        assert_eq!(periodo_de_cuota("2026-11", 3).unwrap(), "2027-01");
        assert_eq!(periodo_de_cuota("2026-11", 14).unwrap(), "2027-12");
        assert_eq!(periodo_de_cuota("2026-12", 13).unwrap(), "2027-12");
        assert!(periodo_de_cuota("2026-13", 2).is_none());
    }

    #[test]
    fn fecha_vencimiento_es_el_primer_dia_posterior_al_corte() {
        // FR-T03: vencimiento 5 <= corte 15 → mes siguiente del período.
        let fv = fecha_vencimiento("2026-11", 15, 5).unwrap();
        assert_eq!(fv, d(2026, 12, 5));
        // Vencimiento posterior al corte → mismo mes.
        assert_eq!(
            fecha_vencimiento("2026-11", 15, 25).unwrap(),
            d(2026, 11, 25)
        );
        // Borde: vencimiento igual al corte cae en el mes siguiente.
        assert_eq!(
            fecha_vencimiento("2026-11", 15, 15).unwrap(),
            d(2026, 12, 15)
        );
        // El corte del período siempre existe (1..=28) y no se clamp-ea.
        assert_eq!(fecha_corte("2026-02", 28).unwrap(), d(2026, 2, 28));
        assert_eq!(fecha_corte("2026-11", 15).unwrap(), d(2026, 11, 15));
    }

    #[test]
    fn consumo_de_una_cuota_sin_interes_y_con_interes_real() {
        // S10: N=1 con cuota == monto → interés 0.
        let sin_interes = consumo_c(300_000, 1, 300_000, d(2026, 11, 10));
        assert_eq!(sin_interes.interes_total_centavos(), 0);
        // Si la cuota no coincide, se reporta el interés que sale (C5).
        let con_interes = consumo_c(300_000, 1, 310_000, d(2026, 11, 10));
        assert_eq!(con_interes.interes_total_centavos(), 10_000);
    }

    #[test]
    fn interes_total_derivado_de_la_cuota_del_banco() {
        // S6/C5: 6 cuotas de 230.000 sobre 1.200.000 → 180.000.
        let cel = consumo_c(1_200_000, 6, 230_000, d(2026, 11, 20));
        assert_eq!(cel.interes_total_centavos(), 180_000);
        assert_eq!(cel.periodo_inicial(15), "2026-12");
    }

    #[test]
    fn imputacion_lineal_de_capital_con_ajuste_en_la_ultima() {
        // Regla 4: capital_cuota = monto/cuotas, el resto en la última.
        assert_eq!(capital_cuota(100, 3, 1), 33);
        assert_eq!(capital_cuota(100, 3, 2), 33);
        assert_eq!(capital_cuota(100, 3, 3), 34);
        let consumo = consumo_c(100, 3, 40, d(2026, 11, 10));
        assert_eq!(consumo.capital_pagado(2), 66);
        assert_eq!(consumo.capital_pagado(3), 100); // agotado: todo el capital
                                                    // 6×230.000 sobre 1.200.000: capital lineal de 200.000 por cuota.
        let cel = consumo_c(1_200_000, 6, 230_000, d(2026, 11, 10));
        assert_eq!(cel.capital_pagado(1), 200_000);
        assert_eq!(cel.capital_pendiente(15, d(2026, 11, 27)), 1_000_000);
    }

    #[test]
    fn cuotas_vencidas_y_restantes_segun_hoy() {
        // Período inicial 2026-11 (fecha 10-11, corte 15): corte el 15-11.
        let consumo = consumo_c(900_000, 3, 300_000, d(2026, 11, 10));
        assert_eq!(consumo.cuotas_vencidas(15, d(2026, 11, 14)), 0);
        assert_eq!(consumo.cuotas_restantes(15, d(2026, 11, 14)), 3);
        assert_eq!(consumo.cuotas_vencidas(15, d(2026, 11, 15)), 1);
        assert_eq!(consumo.cuotas_restantes(15, d(2026, 11, 15)), 2);
        // Las tres cuotas (2026-11, 2026-12, 2027-01) cerraron en enero.
        assert_eq!(consumo.cuotas_vencidas(15, d(2027, 1, 20)), 3);
        assert_eq!(consumo.cuotas_restantes(15, d(2027, 1, 20)), 0);
        // Consumo futuro: ninguna cuota vencida aunque el corte ya pasó.
        let futuro = consumo_c(900_000, 3, 300_000, d(2026, 11, 20));
        assert_eq!(futuro.periodo_inicial(15), "2026-12");
        assert_eq!(futuro.cuotas_vencidas(15, d(2026, 11, 27)), 0);
    }

    #[test]
    fn estados_del_resumen() {
        let tarjeta = Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap();
        let consumo = consumo_c(300_000, 1, 300_000, d(2026, 11, 10));
        let hoy = d(2026, 11, 27);

        // Abierto: el corte del período todavía no llegó.
        let abierto = calcular_resumen(
            &tarjeta,
            "2026-12",
            std::slice::from_ref(&consumo),
            0,
            None,
            hoy,
        )
        .unwrap();
        assert_eq!(abierto.estado, EstadoResumen::Abierto);
        // Cerrado: corte pasado, vencimiento futuro (2026-12-05).
        let cerrado = calcular_resumen(
            &tarjeta,
            "2026-11",
            std::slice::from_ref(&consumo),
            0,
            None,
            hoy,
        )
        .unwrap();
        assert_eq!(cerrado.estado, EstadoResumen::Cerrado);
        // Vencido: cerrado y vencimiento < hoy (2026-11-05).
        let vencido = calcular_resumen(
            &tarjeta,
            "2026-10",
            std::slice::from_ref(&consumo),
            0,
            None,
            hoy,
        )
        .unwrap();
        assert_eq!(vencido.estado, EstadoResumen::Vencido);
        // Pagado: con pago registrado manda sobre todo lo demás.
        let pago = PagoResumen {
            id: Uuid::new_v4(),
            tarjeta_id: tarjeta.id,
            periodo: "2026-10".into(),
            total_resumen_centavos: 300_000,
            monto_centavos: 200_000,
            saldo_impago_centavos: 100_000,
            fecha: d(2026, 11, 6),
            movimiento_id: Uuid::new_v4(),
            creado_en: Local::now(),
        };
        let pagado =
            calcular_resumen(&tarjeta, "2026-10", &[consumo], 0, Some(&pago), hoy).unwrap();
        assert_eq!(pagado.estado, EstadoResumen::Pagado);
        assert_eq!(pagado.pago.as_ref().unwrap().monto_centavos, 200_000);
        assert_eq!(pagado.estado.as_str(), "pagado"); // serializa en minúsculas
    }

    #[test]
    fn resumen_con_lineas_cargo_fijo_y_saldo_anterior() {
        let mut tarjeta = Tarjeta::new("Visa".into(), 15, 5, None, Some(50_000)).unwrap();
        let cel = consumo_c(1_200_000, 6, 230_000, d(2026, 11, 20)); // período inicial 2026-12
        let hoy = d(2026, 11, 27);

        // Regla 4: cuotas del período + cargo fijo + saldo anterior = total.
        let resumen = calcular_resumen(
            &tarjeta,
            "2026-12",
            std::slice::from_ref(&cel),
            100_000,
            None,
            hoy,
        )
        .unwrap();
        assert_eq!(resumen.cuotas.len(), 1);
        assert_eq!(resumen.cuotas[0].cuota_numero, 1);
        assert_eq!(resumen.cuotas[0].cuota_centavos, 230_000);
        assert_eq!(resumen.cargo_fijo_centavos, 50_000);
        assert_eq!(resumen.saldo_anterior_centavos, 100_000);
        assert_eq!(resumen.total_centavos, 380_000);
        // Interés de la cuota del resumen: 230.000 − 200.000 de capital.
        assert_eq!(resumen.interes_incluido_centavos, 30_000);
        // Interés embebido en las 6 cuotas futuras (C3).
        assert_eq!(resumen.interes_pendiente_centavos, 180_000);
        assert_eq!(resumen.meses_restantes, 6);

        // Un consumo no aporta línea a períodos fuera de su rango de cuotas.
        let lejano = calcular_resumen(&tarjeta, "2027-07", &[cel], 0, None, hoy).unwrap();
        assert!(lejano.cuotas.is_empty());
        // Sin cargo fijo el período intermedio queda en cero.
        tarjeta.cargo_fijo_mensual_centavos = 0;
        let vacio = calcular_resumen(&tarjeta, "2026-11", &[], 0, None, hoy).unwrap();
        assert_eq!(vacio.total_centavos, 0);
        // Período inválido → None.
        assert!(calcular_resumen(&tarjeta, "202-11", &[], 0, None, hoy).is_none());
    }

    #[test]
    fn cupo_usado_y_disponible() {
        let hoy = d(2026, 11, 27);
        let diferido = consumo_c(1_200_000, 6, 230_000, d(2026, 11, 10)); // 1 cuota vencida
        let saldado = consumo_c(300_000, 1, 300_000, d(2026, 11, 10)); // capital agotado
        let pagos = vec![PagoResumen {
            id: Uuid::new_v4(),
            tarjeta_id: Uuid::new_v4(),
            periodo: "2026-11".into(),
            total_resumen_centavos: 530_000,
            monto_centavos: 430_000,
            saldo_impago_centavos: 100_000,
            fecha: d(2026, 11, 20),
            movimiento_id: Uuid::new_v4(),
            creado_en: Local::now(),
        }];
        // Regla 8: capital pendiente (1.000.000) + saldo impago (100.000).
        let usado = cupo_usado_centavos(&[diferido, saldado], &pagos, 15, hoy);
        assert_eq!(usado, 1_100_000);
        assert_eq!(
            cupo_disponible_centavos(Some(500_000_000), usado),
            Some(498_900_000)
        );
        // Sin cupo configurado no hay disponible (US6.2).
        assert_eq!(cupo_disponible_centavos(None, usado), None);
    }

    #[test]
    fn validaciones_de_tarjeta() {
        assert!(Tarjeta::new("  Visa  ".into(), 15, 5, Some(500_000), Some(0)).is_ok());
        for nombre in ["", "   "] {
            let err = Tarjeta::new(nombre.into(), 15, 5, None, None).unwrap_err();
            assert!(matches!(err, TarjetaError::InvalidNombre(_)));
        }
        let err = Tarjeta::new("X".repeat(201), 15, 5, None, None).unwrap_err();
        assert!(matches!(err, TarjetaError::InvalidNombre(_)));
        for corte in [0u32, 29, 100] {
            let err = Tarjeta::new("V".into(), corte, 5, None, None).unwrap_err();
            assert!(matches!(err, TarjetaError::InvalidDiaCorte(_)));
        }
        for venc in [0u32, 29] {
            let err = Tarjeta::new("V".into(), 15, venc, None, None).unwrap_err();
            assert!(matches!(err, TarjetaError::InvalidDiaVencimiento(_)));
        }
        for cupo in [Some(0i64), Some(-5)] {
            let err = Tarjeta::new("V".into(), 15, 5, cupo, None).unwrap_err();
            assert!(matches!(err, TarjetaError::InvalidCupo(_)));
        }
        let err = Tarjeta::new("V".into(), 15, 5, None, Some(-1)).unwrap_err();
        assert!(matches!(err, TarjetaError::InvalidCargoFijo(_)));

        // Update revalida y conserva id/activa/creación (US1.2).
        let t = Tarjeta::new("Visa".into(), 15, 5, Some(500_000), None).unwrap();
        let upd = t.update("Visa Gold".into(), 20, 10, None, None).unwrap();
        assert_eq!(upd.id, t.id);
        assert_eq!(upd.nombre, "Visa Gold");
        assert_eq!(upd.dia_corte, 20);
        assert_eq!(upd.cargo_fijo_mensual_centavos, 0);
        assert!(upd.activa);
        assert_eq!(upd.creado_en, t.creado_en);
        assert!(t.update("".into(), 20, 10, None, None).is_err());
    }

    #[test]
    fn validaciones_de_consumo() {
        let id = Uuid::new_v4();
        assert!(ConsumoTarjeta::new(
            id,
            "  Celular  ".into(),
            1_200_000,
            d(2026, 11, 20),
            6,
            230_000
        )
        .is_ok());
        for concepto in ["", "   "] {
            let err =
                ConsumoTarjeta::new(id, concepto.into(), 1, d(2026, 11, 20), 1, 1).unwrap_err();
            assert!(matches!(err, ConsumoTarjetaError::InvalidConcepto(_)));
        }
        for monto in [0i64, -1] {
            let err =
                ConsumoTarjeta::new(id, "X".into(), monto, d(2026, 11, 20), 1, 1).unwrap_err();
            assert!(matches!(err, ConsumoTarjetaError::InvalidMonto(_)));
        }
        for cuotas in [0u32, MAX_CUOTAS + 1] {
            let err =
                ConsumoTarjeta::new(id, "X".into(), 1, d(2026, 11, 20), cuotas, 1).unwrap_err();
            assert!(matches!(err, ConsumoTarjetaError::InvalidCuotas(_)));
        }
        for cuota in [0i64, -1] {
            let err =
                ConsumoTarjeta::new(id, "X".into(), 1, d(2026, 11, 20), 1, cuota).unwrap_err();
            assert!(matches!(err, ConsumoTarjetaError::InvalidCuota(_)));
        }
    }

    #[test]
    fn serializa_el_contrato_en_camel_case() {
        // Plan §8: las vistas viajan en camelCase y el estado en minúsculas.
        let consumo = consumo_c(300_000, 1, 300_000, d(2026, 11, 10));
        let json = serde_json::to_value(&consumo).unwrap();
        assert!(json.as_object().unwrap().contains_key("montoCentavos"));
        assert!(json.as_object().unwrap().contains_key("tarjetaId"));
        let tarjeta = Tarjeta::new("Visa".into(), 15, 5, None, None).unwrap();
        let json = serde_json::to_value(&tarjeta).unwrap();
        assert!(json.as_object().unwrap().contains_key("diaCorte"));
        assert!(json
            .as_object()
            .unwrap()
            .contains_key("cargoFijoMensualCentavos"));
        let resumen =
            calcular_resumen(&tarjeta, "2026-11", &[consumo], 0, None, d(2026, 11, 27)).unwrap();
        let json = serde_json::to_value(&resumen).unwrap();
        let obj = json.as_object().unwrap();
        assert!(obj.contains_key("fechaCorte"));
        assert!(obj.contains_key("totalCentavos"));
        assert!(obj.contains_key("saldoAnteriorCentavos"));
        assert_eq!(json["estado"], "cerrado");
        assert!(json["cuotas"][0]
            .as_object()
            .unwrap()
            .contains_key("cuotaNumero"));
    }

    /// Reporte del líder (2026-11-21): el banco redondea cada cuota, así que
    /// 400.000 en 3 cuotas de 133.333 suma 399.999. Eso es redondeo, no una
    /// cuota que no cubre: no debe bloquear la carga ni inventar interés.
    #[test]
    fn redondeo_del_banco_no_bloquea_ni_inventa_interes() {
        let abajo = consumo_c(400_000, 3, 133_333, d(2026, 11, 10));
        assert_eq!(abajo.desvio_cuotas_centavos(), -1);
        assert_eq!(abajo.interes_total_centavos(), 0);
        assert_eq!(abajo.ajuste_redondeo_centavos(), -1);

        // Redondeo hacia arriba tampoco es interés.
        let arriba = consumo_c(400_000, 3, 133_334, d(2026, 11, 10));
        assert_eq!(arriba.interes_total_centavos(), 0);
        assert_eq!(arriba.ajuste_redondeo_centavos(), 2); // 133.334 × 3 = 400.002

        // El interés real sigue saliendo.
        let con_interes = consumo_c(300_000, 3, 110_000, d(2026, 11, 10));
        assert_eq!(con_interes.interes_total_centavos(), 30_000);
        assert_eq!(con_interes.ajuste_redondeo_centavos(), 0);

        // Una cuota que no cubre el capital de verdad sí se rechaza.
        assert!(ConsumoTarjeta::new(
            Uuid::new_v4(),
            "Mal cargado".into(),
            400_000,
            d(2026, 11, 10),
            3,
            100_000,
        )
        .is_err());
    }
}
