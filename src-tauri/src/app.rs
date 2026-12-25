use crate::compromisos::port::CompromisosPort;
use crate::config::ConfigPort;
use crate::gastos_programados::port::GastosProgramadosPort;
use crate::metas::port::MetasPort;
use crate::metas::{domain::EstadoMeta, service::recalcular_estado_meta};
use crate::models::{
    CategoriaMovimiento, Frecuencia, Movement, MovementOrigin, MovementType, Quincena,
};
use crate::parser::port::{ParsedProposal, ParserPort};
use crate::simulacion_deuda::{
    simular_impacto, DeudaSimulada, DuracionSimulacion, ResultadoSimulacion,
};
use crate::storage::port::StoragePort;
use crate::tarjetas::port::TarjetasPort;
use crate::ui::port::AppCommand;
use chrono::NaiveDate;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const DB_DIR: &str = "Kite";
const DB_FILE: &str = "Kite.db";
const LEGACY_DB_FILE: &str = "pocketflow.db";

pub struct AppState {
    storage: Arc<dyn StoragePort>,
    parser: Arc<dyn ParserPort>,
    compromisos: Arc<dyn crate::compromisos::port::CompromisosPort>,
    config: Arc<dyn crate::config::ConfigPort>,
    metas: Arc<dyn crate::metas::port::MetasPort>,
    gastos_programados: Arc<dyn crate::gastos_programados::port::GastosProgramadosPort>,
    tarjetas: Arc<dyn TarjetasPort>,
    deseos: Arc<dyn crate::deseos::DeseosPort>,
    bandeja: Arc<dyn crate::bandeja::BandejaPort>,
    pending_proposal: Mutex<Option<ParsedProposal>>,
}

fn default_db_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().join(DB_DIR).join(DB_FILE))
        .unwrap_or_else(|| PathBuf::from(DB_FILE))
}

fn legacy_db_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    for organization in ["PocketFlow", "pocketflow"] {
        if let Some(dirs) = directories::ProjectDirs::from("com", organization, "PocketFlow") {
            candidates.push(dirs.data_dir().join(LEGACY_DB_FILE));
        }
    }

    if let Some(dirs) = directories::BaseDirs::new() {
        let appdata = dirs.data_dir();
        candidates.push(appdata.join("PocketFlow").join(LEGACY_DB_FILE));
        candidates.push(
            appdata
                .join("PocketFlow")
                .join("PocketFlow")
                .join("data")
                .join(LEGACY_DB_FILE),
        );
        // Ubicación usada por versiones intermedias de Kite antes de unificar la ruta.
        candidates.push(
            appdata
                .join("kite")
                .join("Kite")
                .join("data")
                .join("kite.db"),
        );
    }

    candidates
}

fn migrate_legacy_database(
    target: &Path,
    candidates: impl IntoIterator<Item = PathBuf>,
) -> std::io::Result<Option<PathBuf>> {
    if target.exists() {
        return Ok(None);
    }

    for source in candidates {
        if !source.is_file() {
            continue;
        }

        if let Some(parent) = target.parent().filter(|path| !path.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&source, target)?;

        // La base antigua puede tener movimientos pendientes en el WAL: copiarlo evita perderlos.
        let target_name = target.file_name().unwrap_or_default().to_string_lossy();
        let wal_source = source.with_extension(format!(
            "{}-wal",
            source
                .extension()
                .map(|extension| extension.to_string_lossy())
                .unwrap_or_default()
        ));
        if wal_source.is_file() {
            std::fs::copy(
                &wal_source,
                target.with_file_name(format!("{target_name}-wal")),
            )?;
        }

        return Ok(Some(source));
    }

    Ok(None)
}

impl AppState {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let db_path = default_db_path();
        match migrate_legacy_database(&db_path, legacy_db_candidates()) {
            Ok(Some(source)) => eprintln!(
                "[kite] Base de datos migrada desde '{}' a '{}'. La base original no se modificó.",
                source.display(),
                db_path.display()
            ),
            Ok(None) => {}
            Err(error) => eprintln!(
                "[kite] Aviso: no se pudo migrar la base de datos antigua a '{}': {error}",
                db_path.display()
            ),
        }

        let storage = crate::storage::sqlite_impl::SqliteStorage::new(&db_path)?;
        storage.migrate()?;
        let compromisos = crate::compromisos::sqlite_impl::SqliteCompromisosStorage::new(&db_path)?;
        compromisos.migrate()?;
        let config = crate::config::SqliteConfigStorage::new(&db_path)?;
        config.migrate()?;
        let metas = crate::metas::sqlite_impl::SqliteMetasStorage::new(&db_path)?;
        metas.migrate()?;
        let gastos_programados =
            crate::gastos_programados::sqlite_impl::SqliteGastosProgramadosStorage::new(&db_path)?;
        gastos_programados.migrate()?;
        let tarjetas = crate::tarjetas::sqlite_impl::SqliteTarjetasStorage::new(&db_path)?;
        tarjetas.migrate()?;
        // Migración 010: después de tarjetas (009).
        let deseos = crate::deseos::SqliteDeseosStorage::new(&db_path)?;
        deseos.migrate()?;
        // Migración 012: la última del arranque.
        let bandeja = crate::bandeja::SqliteBandejaStorage::new(&db_path)?;
        bandeja.migrate()?;

        Ok(Self {
            storage: Arc::new(storage),
            parser: Arc::new(crate::parser::regex_impl::RegexParser::new()),
            compromisos: Arc::new(compromisos),
            config: Arc::new(config),
            metas: Arc::new(metas),
            gastos_programados: Arc::new(gastos_programados),
            tarjetas: Arc::new(tarjetas),
            deseos: Arc::new(deseos),
            bandeja: Arc::new(bandeja),
            pending_proposal: Mutex::new(None),
        })
    }

    pub fn storage(&self) -> Arc<dyn StoragePort> {
        self.storage.clone()
    }

    pub fn deseos(&self) -> Arc<dyn crate::deseos::DeseosPort> {
        self.deseos.clone()
    }

    pub fn bandeja(&self) -> Arc<dyn crate::bandeja::BandejaPort> {
        self.bandeja.clone()
    }

    pub fn compromisos(&self) -> Arc<dyn crate::compromisos::port::CompromisosPort> {
        self.compromisos.clone()
    }

    pub fn parser(&self) -> Arc<dyn ParserPort> {
        self.parser.clone()
    }

    pub fn config(&self) -> Arc<dyn crate::config::ConfigPort> {
        self.config.clone()
    }

    pub fn metas(&self) -> Arc<dyn crate::metas::port::MetasPort> {
        self.metas.clone()
    }

    pub fn gastos_programados(
        &self,
    ) -> Arc<dyn crate::gastos_programados::port::GastosProgramadosPort> {
        self.gastos_programados.clone()
    }

    pub fn tarjetas(&self) -> Arc<dyn TarjetasPort> {
        self.tarjetas.clone()
    }

    pub fn take_pending_proposal(&self) -> Option<ParsedProposal> {
        self.pending_proposal.lock().unwrap().take()
    }

    pub fn set_pending_proposal(&self, proposal: ParsedProposal) {
        *self.pending_proposal.lock().unwrap() = Some(proposal);
    }
}

/// Registra un gasto o ingreso del formulario. Un error de validación o de
/// la base se devuelve con su mensaje: antes solo se imprimía y el comando
/// respondía OK aunque no se hubiera guardado nada.
/// `categoria` (feature categorías, S4) es opcional: vacío o ausente es
/// «sin categoría»; tiene que corresponder al tipo.
pub fn registrar_movimiento(
    storage: &dyn StoragePort,
    tipo: MovementType,
    monto_centavos: i64,
    concepto: String,
    fecha: NaiveDate,
    categoria: Option<String>,
) -> Result<Movement, String> {
    registrar_con_origen(
        storage,
        tipo,
        monto_centavos,
        concepto,
        fecha,
        categoria,
        MovementOrigin::Formulario,
    )
}

/// Confirma una propuesta del registro escribiendo con las mismas reglas que
/// el formulario: un ingreso queda en «ingreso» y los errores llegan a la UI
/// (antes se imprimían y el comando respondía OK).
pub fn registrar_propuesta(
    storage: &dyn StoragePort,
    proposal: ParsedProposal,
) -> Result<Movement, String> {
    registrar_con_origen(
        storage,
        proposal.tipo,
        proposal.monto_centavos,
        proposal.concepto,
        proposal.fecha,
        None,
        proposal.origen,
    )
}

/// Interpreta el registro escribiendo y reconoce la tarjeta escrita después
/// de «con» entre las tarjetas activas, por nombre o últimos 4 dígitos. Si no
/// coincide ninguna y el texto se entiende sin tarjeta («cena con amigos»),
/// se lee como antes. Si coinciden varias, se propone sin elegir ninguna.
pub fn interpretar_mensaje(
    parser: &dyn ParserPort,
    text: &str,
    tarjetas: &[crate::models::tarjeta::Tarjeta],
) -> Result<Option<ParsedProposal>, String> {
    let Some(mut p) = parser.parse(text).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let Some(escrito) = p.tarjeta_texto.clone() else {
        return Ok(Some(p));
    };
    let buscado = escrito.to_lowercase();
    let coinciden: Vec<_> = tarjetas
        .iter()
        .filter(|t| t.activa)
        .filter(|t| {
            t.nombre.to_lowercase().contains(&buscado)
                || t.ultimos4.as_deref() == Some(buscado.as_str())
        })
        .collect();
    match coinciden.as_slice() {
        [t] => p.tarjeta_id = Some(t.id),
        [] => {
            if let Some(sin) = parser.parse_sin_tarjeta(text).map_err(|e| e.to_string())? {
                return Ok(Some(sin));
            }
        }
        _ => {}
    }
    Ok(Some(p))
}

fn registrar_con_origen(
    storage: &dyn StoragePort,
    tipo: MovementType,
    monto_centavos: i64,
    concepto: String,
    fecha: NaiveDate,
    categoria: Option<String>,
    origen: MovementOrigin,
) -> Result<Movement, String> {
    let categoria =
        CategoriaMovimiento::parse_opcional(categoria.as_deref()).map_err(|e| e.to_string())?;
    // S4: un ingreso siempre es «ingreso», aunque llegue sin categoría
    // (el registro escribiendo no la manda).
    let categoria = match (tipo, categoria) {
        (MovementType::Ingreso, None) => Some(CategoriaMovimiento::Ingreso),
        (_, c) => c,
    };
    let movement = Movement::new(tipo, monto_centavos, concepto, fecha, origen)
        .and_then(|m| m.con_categoria(categoria))
        .map_err(|e| e.to_string())?;
    storage
        .save(movement.clone())
        .map_err(|e| format!("No se pudo guardar el movimiento: {e}"))?;
    Ok(movement)
}

/// Edita monto, concepto, fecha y categoría (S5). `categoria`: `None`
/// conserva la actual, vacío la borra. Los errores llegan a la UI (antes la
/// edición también los perdía).
pub fn editar_movimiento(
    storage: &dyn StoragePort,
    id: Uuid,
    monto_centavos: i64,
    concepto: String,
    fecha: NaiveDate,
    categoria: Option<String>,
) -> Result<Movement, String> {
    let actual = storage
        .get_by_id(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Movimiento no encontrado".to_string())?;
    let nueva_categoria = match categoria {
        None => actual.categoria,
        Some(c) => CategoriaMovimiento::parse_opcional(Some(&c)).map_err(|e| e.to_string())?,
    };
    let editado = actual
        .update(monto_centavos, concepto, fecha)
        .and_then(|m| m.con_categoria(nueva_categoria))
        .map_err(|e| e.to_string())?;
    storage
        .update(editado.clone())
        .map_err(|e| format!("No se pudo guardar el movimiento: {e}"))?;
    Ok(editado)
}

impl AppCommand for AppState {
    fn handle_new_expense(
        &self,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Result<(), String> {
        registrar_movimiento(
            self.storage.as_ref(),
            MovementType::Gasto,
            monto_centavos,
            concepto,
            fecha,
            None,
        )
        .map(|_| ())
    }

    fn handle_new_income(
        &self,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Result<(), String> {
        registrar_movimiento(
            self.storage.as_ref(),
            MovementType::Ingreso,
            monto_centavos,
            concepto,
            fecha,
            None,
        )
        .map(|_| ())
    }

    fn handle_parse_message(&self, text: String) {
        let tarjetas = self.tarjetas.list_tarjetas().unwrap_or_default();
        match interpretar_mensaje(self.parser.as_ref(), &text, &tarjetas) {
            Ok(Some(proposal)) => {
                self.set_pending_proposal(proposal.clone());
            }
            Ok(None) => {
                eprintln!("No se pudo interpretar el mensaje");
            }
            Err(e) => {
                eprintln!("Error parsing: {}", e);
            }
        }
    }

    fn handle_confirm_proposal(&self, proposal: ParsedProposal) -> Result<(), String> {
        registrar_propuesta(self.storage.as_ref(), proposal).map(|_| ())
    }

    fn handle_open_history(&self, desde: Option<NaiveDate>, hasta: Option<NaiveDate>) {
        match self.storage.query(desde, hasta) {
            Ok(movements) => {
                println!("History query returned {} movements", movements.len());
            }
            Err(e) => {
                eprintln!("Error querying history: {}", e);
            }
        }
    }

    fn handle_open_summary(&self, desde: Option<NaiveDate>, hasta: Option<NaiveDate>) {
        match self.storage.summary(desde, hasta) {
            Ok(summary) => {
                println!(
                    "Summary: ingresos={}, gastos={}, diff={}",
                    summary.ingresos_centavos, summary.gastos_centavos, summary.diferencia_centavos
                );
            }
            Err(e) => {
                eprintln!("Error getting summary: {}", e);
            }
        }
    }

    fn handle_edit_movement(
        &self,
        id: Uuid,
        monto_centavos: i64,
        concepto: String,
        fecha: NaiveDate,
    ) -> Result<(), String> {
        editar_movimiento(
            self.storage.as_ref(),
            id,
            monto_centavos,
            concepto,
            fecha,
            None,
        )
        .map(|_| ())
    }

    fn handle_delete_movement(&self, id: Uuid) {
        if let Err(e) = self.storage.delete(id) {
            eprintln!("Error deleting movement: {}", e);
        }
    }

    fn shutdown(&self) {
        println!("Shutting down...");
    }
}

#[tauri::command]
pub async fn register_expense(
    state: tauri::State<'_, AppState>,
    monto_centavos: i64,
    concepto: String,
    fecha: String,
    categoria: Option<String>,
    bandeja_id: Option<String>,
) -> Result<(), String> {
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    crate::bandeja::con_pendiente(state.bandeja().as_ref(), bandeja_id.as_deref(), || {
        registrar_movimiento(
            state.storage.as_ref(),
            MovementType::Gasto,
            monto_centavos,
            concepto,
            fecha,
            categoria,
        )
        .map(|_| ())
    })
}

#[tauri::command]
pub async fn register_income(
    state: tauri::State<'_, AppState>,
    monto_centavos: i64,
    concepto: String,
    fecha: String,
    categoria: Option<String>,
    bandeja_id: Option<String>,
) -> Result<(), String> {
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    crate::bandeja::con_pendiente(state.bandeja().as_ref(), bandeja_id.as_deref(), || {
        registrar_movimiento(
            state.storage.as_ref(),
            MovementType::Ingreso,
            monto_centavos,
            concepto,
            fecha,
            categoria,
        )
        .map(|_| ())
    })
}

#[tauri::command]
pub async fn parse_message(
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<Option<crate::parser::port::ParsedProposal>, String> {
    state.handle_parse_message(text);
    Ok(state.take_pending_proposal())
}

#[tauri::command]
pub async fn confirm_proposal(
    state: tauri::State<'_, AppState>,
    proposal: crate::parser::port::ParsedProposal,
) -> Result<(), String> {
    state.handle_confirm_proposal(proposal)
}

#[tauri::command]
pub async fn cancel_proposal(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.pending_proposal.lock().unwrap().take();
    Ok(())
}

#[tauri::command]
pub async fn get_history(
    state: tauri::State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<Vec<crate::models::Movement>, String> {
    let desde = desde.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let hasta = hasta.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    state.storage.query(desde, hasta).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_summary(
    state: tauri::State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<crate::models::summary::PeriodSummary, String> {
    let desde = desde.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    let hasta = hasta.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    state
        .storage
        .summary(desde, hasta)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn edit_movement(
    state: tauri::State<'_, AppState>,
    id: String,
    monto_centavos: i64,
    concepto: String,
    fecha: String,
    categoria: Option<String>,
) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    editar_movimiento(
        state.storage.as_ref(),
        id,
        monto_centavos,
        concepto,
        fecha,
        categoria,
    )
    .map(|_| ())
}

#[tauri::command]
pub async fn delete_movement(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.handle_delete_movement(id);
    Ok(())
}

// --- Compromisos recurrentes (feature 002) ---

#[derive(serde::Serialize, serde::Deserialize)]
pub struct CompromisoUI {
    pub compromiso: crate::models::Compromiso,
    pub proximo: Option<crate::models::Vencimiento>,
    pub periodos_pagados: Vec<String>,
}

#[tauri::command]
pub async fn list_compromisos(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<CompromisoUI>, String> {
    let hoy = chrono::Local::now().date_naive();
    let storage = state.compromisos();
    let mut items = Vec::new();
    for c in storage.list().map_err(|e| e.to_string())? {
        let pagados = storage.periodos_pagados(c.id).map_err(|e| e.to_string())?;
        let proximo = crate::compromisos::proximo_vencimiento(&c, hoy, &pagados);
        items.push(CompromisoUI {
            compromiso: c,
            proximo,
            periodos_pagados: pagados,
        });
    }
    Ok(items)
}

#[tauri::command]
pub async fn add_compromiso(
    state: tauri::State<'_, AppState>,
    concepto: String,
    monto_centavos: i64,
    frecuencia: crate::models::Frecuencia,
    duracion: crate::models::Duracion,
) -> Result<crate::models::Compromiso, String> {
    let c = crate::models::Compromiso::new(concepto, monto_centavos, frecuencia, duracion)
        .map_err(|e| e.to_string())?;
    state.compromisos().save(c).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_compromiso(
    state: tauri::State<'_, AppState>,
    id: String,
    concepto: String,
    monto_centavos: i64,
    frecuencia: crate::models::Frecuencia,
    duracion: crate::models::Duracion,
) -> Result<crate::models::Compromiso, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let actual = state
        .compromisos()
        .get_by_id(id)
        .map_err(|e| e.to_string())?
        .ok_or("Compromiso no encontrado")?;
    let actualizado = actual
        .update(concepto, monto_centavos, frecuencia, duracion)
        .map_err(|e| e.to_string())?;
    state
        .compromisos()
        .update(actualizado)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_compromiso(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.compromisos().delete(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_compromiso_estado(
    state: tauri::State<'_, AppState>,
    id: String,
    pausado: bool,
) -> Result<crate::models::Compromiso, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let estado = if pausado {
        crate::models::EstadoCompromiso::Pausado
    } else {
        crate::models::EstadoCompromiso::Activo
    };
    state
        .compromisos()
        .set_estado(id, estado)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_vencimientos(
    state: tauri::State<'_, AppState>,
) -> Result<crate::compromisos::VencimientosResponse, String> {
    let hoy = chrono::Local::now().date_naive();
    crate::compromisos::calcular_vencimientos(state.compromisos().as_ref(), hoy)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn confirmar_pago_compromiso(
    state: tauri::State<'_, AppState>,
    id: String,
    periodo_key: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::models::Movement, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    let compromiso = state
        .compromisos()
        .get_by_id(id)
        .map_err(|e| e.to_string())?
        .ok_or("Compromiso no encontrado")?;
    crate::compromisos::confirmar_pago(
        state.compromisos().as_ref(),
        &compromiso,
        periodo_key,
        monto_centavos,
        fecha,
    )
    .map_err(|e| e.to_string())
}

// --- Planificación quincenal (feature 003) ---

#[tauri::command]
pub async fn get_planificacion(
    state: tauri::State<'_, AppState>,
    desde: Option<String>,
    hasta: Option<String>,
) -> Result<crate::planificacion::service::PlanConProgramados, String> {
    // La quincena se deriva de `desde` (o de hoy). Si se recibe `hasta`, debe
    // coincidir con el fin del período calculado; no se acepta un rango ajeno.
    let hasta = hasta
        .map(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| "Fecha inválida: se esperaba el formato YYYY-MM-DD".to_string())?;
    let referencia = desde
        .map(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| "Fecha inválida: se esperaba el formato YYYY-MM-DD".to_string())?;
    let plan = plan_con_tarjetas(&state, referencia)?;
    if let Some(hasta) = hasta {
        if hasta != plan.rango.hasta {
            return Err(
                "El parámetro 'hasta' no coincide con el rango de la quincena calculada"
                    .to_string(),
            );
        }
    }
    // Los programados pendientes se muestran aparte y no restan del libre (008/C2).
    let programados = state
        .gastos_programados()
        .list_pendientes()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|g| crate::planificacion::service::ProgramadoQuincena {
            id: g.id,
            concepto: g.concepto,
            monto_centavos: g.monto_centavos,
            fecha: g.fecha,
            atrasado: false,
        })
        .collect();
    Ok(crate::planificacion::service::con_programados(
        plan,
        programados,
    ))
}

/// Plan de la quincena que contiene `referencia` (o hoy) con el día de corte
/// configurado (15 por defecto) y los resúmenes de tarjeta (009/FR-T08: los
/// cerrados impagos restan del libre en la quincena de su vencimiento).
fn plan_con_tarjetas(
    state: &tauri::State<'_, AppState>,
    referencia: Option<NaiveDate>,
) -> Result<crate::planificacion::PlanQuincena, String> {
    let corte = match state.config().get("dia_corte").map_err(|e| e.to_string())? {
        Some(valor) => valor
            .parse::<u32>()
            .map_err(|_| format!("El día de corte configurado no es válido: {valor}"))?,
        None => 15,
    };
    crate::planificacion::service::plan_de_estado_con_tarjetas(
        state.storage().as_ref(),
        state.compromisos().as_ref(),
        Some(state.tarjetas().as_ref()),
        corte,
        referencia,
    )
    .map_err(|e| e.to_string())
}

/// Línea de la quincena actual para la gráfica del Dashboard (rediseño B,
/// etapa 1): saldo día por día desde hoy, que termina en el «Libre real», y
/// una serie alternativa que además cuenta los gastos programados pendientes.
#[tauri::command]
pub async fn get_linea_quincena(
    state: tauri::State<'_, AppState>,
) -> Result<crate::planificacion::LineaQuincena, String> {
    let hoy = chrono::Local::now().date_naive();
    let plan = plan_con_tarjetas(&state, None)?;
    let programados: Vec<crate::planificacion::ProgramadoPendiente> = state
        .gastos_programados()
        .list_pendientes()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|g| crate::planificacion::ProgramadoPendiente {
            concepto: g.concepto,
            monto_centavos: g.monto_centavos,
            fecha: g.fecha,
        })
        .collect();
    Ok(crate::planificacion::linea_quincena(
        &plan,
        &programados,
        hoy,
    ))
}

/// Valida el día de corte (1..=28, FR-P01/FR-P07). Extraída del comando para
/// poder testearla sin Tauri State.
pub fn validar_dia_corte(valor: u32) -> Result<u32, String> {
    if !(1..=28).contains(&valor) {
        return Err("El día de corte debe estar entre 1 y 28".into());
    }
    Ok(valor)
}

#[tauri::command]
pub async fn set_dia_corte(state: tauri::State<'_, AppState>, valor: u32) -> Result<(), String> {
    let valor = validar_dia_corte(valor)?;
    state
        .config()
        .set("dia_corte", &valor.to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_dia_corte(state: tauri::State<'_, AppState>) -> Result<u32, String> {
    match state.config().get("dia_corte").map_err(|e| e.to_string())? {
        Some(valor) => valor
            .parse::<u32>()
            .map_err(|_| format!("El día de corte configurado no es válido: {valor}")),
        None => Ok(15),
    }
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfilOnboarding {
    pub nombre: Option<String>,
    pub onboarding_completado: bool,
    pub dia_corte: u32,
}

#[tauri::command]
pub async fn get_perfil_onboarding(
    state: tauri::State<'_, AppState>,
) -> Result<PerfilOnboarding, String> {
    let nombre = state
        .config()
        .get("usuario_nombre")
        .map_err(|e| e.to_string())?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let onboarding_completado = state
        .config()
        .get("onboarding_completado")
        .map_err(|e| e.to_string())?
        .as_deref()
        == Some("1");
    let dia_corte = match state.config().get("dia_corte").map_err(|e| e.to_string())? {
        Some(v) => v.parse::<u32>().unwrap_or(15),
        None => 15,
    };
    Ok(PerfilOnboarding {
        nombre,
        onboarding_completado,
        dia_corte,
    })
}

#[tauri::command]
pub async fn completar_onboarding(
    state: tauri::State<'_, AppState>,
    nombre: String,
    dia_corte: u32,
) -> Result<(), String> {
    let dia_corte = validar_dia_corte(dia_corte)?;
    let limpio = nombre.trim();
    if !limpio.is_empty() {
        state
            .config()
            .set("usuario_nombre", limpio)
            .map_err(|e| e.to_string())?;
    }
    state
        .config()
        .set("dia_corte", &dia_corte.to_string())
        .map_err(|e| e.to_string())?;
    state
        .config()
        .set("onboarding_completado", "1")
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn set_usuario_nombre(
    state: tauri::State<'_, AppState>,
    nombre: String,
) -> Result<(), String> {
    state
        .config()
        .set("usuario_nombre", nombre.trim())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reset_datos_app(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.config().reset_user_data().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_ingresos_recurrentes(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::config::IngresoRecurrente>, String> {
    state
        .config()
        .list_ingresos_recurrentes()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_ingreso_recurrente(
    state: tauri::State<'_, AppState>,
    concepto: String,
    monto_centavos: i64,
    frecuencia: String,
    dia_1: u32,
    dia_2: Option<u32>,
) -> Result<crate::config::IngresoRecurrente, String> {
    let concepto = concepto.trim().to_string();
    if concepto.is_empty() {
        return Err("El concepto no puede estar vacío".to_string());
    }
    if monto_centavos <= 0 {
        return Err("El monto debe ser mayor a cero".to_string());
    }
    if frecuencia != "quincenal" && frecuencia != "mensual" {
        return Err("La frecuencia debe ser quincenal o mensual".to_string());
    }
    if !(1..=31).contains(&dia_1) {
        return Err("El día 1 debe estar entre 1 y 31".to_string());
    }
    let dia_2 = if frecuencia == "quincenal" {
        let d2 = dia_2.unwrap_or(30);
        if !(1..=31).contains(&d2) {
            return Err("El día 2 debe estar entre 1 y 31".to_string());
        }
        Some(d2)
    } else {
        None
    };
    let item = crate::config::IngresoRecurrente {
        id: uuid::Uuid::new_v4().to_string(),
        concepto,
        monto_centavos,
        frecuencia,
        dia_1,
        dia_2,
        ultimo_periodo_confirmado: None,
    };
    state
        .config()
        .add_ingreso_recurrente(&item)
        .map_err(|e| e.to_string())?;
    Ok(item)
}

#[tauri::command]
pub async fn delete_ingreso_recurrente(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state
        .config()
        .delete_ingreso_recurrente(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn confirmar_ingreso_recurrente(
    state: tauri::State<'_, AppState>,
    id: String,
    periodo_key: String,
    monto_centavos: Option<i64>,
) -> Result<(), String> {
    confirmar_ingreso_recurrente_en(
        state.config().as_ref(),
        state.storage().as_ref(),
        &id,
        &periodo_key,
        monto_centavos,
        chrono::Local::now().date_naive(),
    )
}

/// Registra el ingreso del período y lo marca como confirmado. Un período ya
/// confirmado se rechaza antes de guardar nada, así un segundo clic no
/// duplica el ingreso (revision-ux S2).
pub fn confirmar_ingreso_recurrente_en(
    config: &dyn ConfigPort,
    storage: &dyn StoragePort,
    id: &str,
    periodo_key: &str,
    monto_centavos: Option<i64>,
    hoy: NaiveDate,
) -> Result<(), String> {
    let lista = config
        .list_ingresos_recurrentes()
        .map_err(|e| e.to_string())?;
    let item = lista
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| "No se encontró el ingreso recurrente".to_string())?;
    if item.ultimo_periodo_confirmado.as_deref() == Some(periodo_key) {
        return Err("Este ingreso ya se registró en este período".to_string());
    }
    let monto = monto_centavos.unwrap_or(item.monto_centavos);
    if monto <= 0 {
        return Err("El monto debe ser mayor a cero".to_string());
    }
    let mov = Movement::new(
        MovementType::Ingreso,
        monto,
        item.concepto,
        hoy,
        MovementOrigin::Formulario,
    )
    .map_err(|e| e.to_string())?
    .con_categoria(Some(CategoriaMovimiento::Ingreso))
    .map_err(|e| e.to_string())?;
    storage.save(mov).map_err(|e| e.to_string())?;
    config
        .mark_ingreso_recurrente_confirmado(id, periodo_key)
        .map_err(|e| e.to_string())?;
    Ok(())
}

// --- Metas y apartados (feature 005), funciones libres testeables sin Tauri State ---

pub fn listar_metas(
    metas: &dyn MetasPort,
) -> Result<Vec<crate::metas::domain::MetaUI>, crate::metas::domain::MetasError> {
    crate::metas::service::listar_metas(metas)
}

pub fn alta_apartado(
    movs: &dyn StoragePort,
    metas: &dyn MetasPort,
    meta_id: Uuid,
    monto_centavos: i64,
    fecha: NaiveDate,
) -> Result<Movement, String> {
    let meta = metas
        .get_by_id(meta_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Meta no encontrada".to_string())?;
    if meta.estado != EstadoMeta::Activa {
        return Err("La meta no acepta apartados".to_string());
    }
    let movimiento = Movement::new_apartado(
        meta_id,
        monto_centavos,
        format!("Apartado · {}", meta.nombre),
        fecha,
    )
    .map_err(|e| e.to_string())?;
    let saved = movs.save(movimiento).map_err(|e| e.to_string())?;
    recalcular_estado_meta(metas, meta_id).map_err(|e| e.to_string())?;
    Ok(saved)
}

pub fn editar_apartado(
    movs: &dyn StoragePort,
    metas: &dyn MetasPort,
    apartado_id: Uuid,
    monto_centavos: i64,
    concepto: String,
    fecha: NaiveDate,
) -> Result<Movement, String> {
    let mov = movs
        .get_by_id(apartado_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Movimiento no encontrado".to_string())?;
    if mov.tipo != MovementType::Aporte {
        return Err("El movimiento no es un apartado".to_string());
    }
    let actualizado = mov
        .update(monto_centavos, concepto, fecha)
        .map_err(|e| e.to_string())?;
    let saved = movs.update(actualizado).map_err(|e| e.to_string())?;
    if let Some(meta_id) = saved.meta_id {
        recalcular_estado_meta(metas, meta_id).map_err(|e| e.to_string())?;
    }
    Ok(saved)
}

pub fn borrar_apartado(
    movs: &dyn StoragePort,
    metas: &dyn MetasPort,
    apartado_id: Uuid,
) -> Result<bool, String> {
    let mov = movs
        .get_by_id(apartado_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Movimiento no encontrado".to_string())?;
    if mov.tipo != MovementType::Aporte {
        return Err("El movimiento no es un apartado".to_string());
    }
    let meta_id = mov.meta_id;
    let deleted = movs.delete(apartado_id).map_err(|e| e.to_string())?;
    if let Some(meta_id) = meta_id {
        recalcular_estado_meta(metas, meta_id).map_err(|e| e.to_string())?;
    }
    Ok(deleted)
}

pub fn actualizar_meta(
    metas: &dyn MetasPort,
    id: Uuid,
    nombre: String,
    monto_objetivo_centavos: i64,
    fecha_objetivo: Option<NaiveDate>,
) -> Result<crate::metas::domain::Meta, String> {
    let meta = metas
        .get_by_id(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Meta no encontrada".to_string())?;
    let actualizado = meta
        .update(nombre, monto_objetivo_centavos, fecha_objetivo)
        .map_err(|e| e.to_string())?;
    metas.update(actualizado).map_err(|e| e.to_string())?;
    recalcular_estado_meta(metas, id).map_err(|e| e.to_string())
}

// --- Tauri commands: metas ---

#[tauri::command]
pub async fn list_metas(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<crate::metas::domain::MetaUI>, String> {
    crate::metas::service::listar_metas(state.metas().as_ref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_meta(
    state: tauri::State<'_, AppState>,
    nombre: String,
    monto_objetivo_centavos: i64,
    fecha_objetivo: Option<String>,
) -> Result<crate::metas::domain::Meta, String> {
    let fecha = fecha_objetivo
        .as_deref()
        .map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d"))
        .transpose()
        .map_err(|e| e.to_string())?;
    let meta = crate::metas::domain::Meta::new(nombre, monto_objetivo_centavos, fecha)
        .map_err(|e| e.to_string())?;
    state.metas().save(meta).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_meta(
    state: tauri::State<'_, AppState>,
    id: String,
    nombre: String,
    monto_objetivo_centavos: i64,
    fecha_objetivo: Option<String>,
) -> Result<crate::metas::domain::Meta, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = fecha_objetivo
        .as_deref()
        .map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d"))
        .transpose()
        .map_err(|e| e.to_string())?;
    actualizar_meta(
        state.metas().as_ref(),
        id,
        nombre,
        monto_objetivo_centavos,
        fecha,
    )
}

#[tauri::command]
pub async fn cancelar_meta(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<crate::metas::domain::Meta, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.metas().cancelar(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reactivar_meta(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<crate::metas::domain::Meta, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.metas().reactivar(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_apartado(
    state: tauri::State<'_, AppState>,
    meta_id: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::models::Movement, String> {
    let meta_id = Uuid::parse_str(&meta_id).map_err(|e| e.to_string())?;
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    alta_apartado(
        state.storage().as_ref(),
        state.metas().as_ref(),
        meta_id,
        monto_centavos,
        fecha,
    )
}

#[tauri::command]
pub async fn edit_apartado(
    state: tauri::State<'_, AppState>,
    id: String,
    monto_centavos: i64,
    concepto: String,
    fecha: String,
) -> Result<crate::models::Movement, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = NaiveDate::parse_from_str(&fecha, "%Y-%m-%d").map_err(|e| e.to_string())?;
    editar_apartado(
        state.storage().as_ref(),
        state.metas().as_ref(),
        id,
        monto_centavos,
        concepto,
        fecha,
    )
}

#[tauri::command]
pub async fn delete_apartado(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    borrar_apartado(state.storage().as_ref(), state.metas().as_ref(), id)
}

// --- Lista de deseos (feature deseos) ---

const CLAVE_URL_CELULAR: &str = "celular_url";
const CLAVE_SECRETA_CELULAR: &str = "celular_clave";

/// Estado de la bandeja para la interfaz. La clave guardada nunca sale de aquí.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BandejaVista {
    pub conectada: bool,
    pub url: String,
    pub pendientes: Vec<crate::bandeja::GastoCelular>,
}

/// URL y clave guardadas, o `None` si el celular no está conectado.
fn conexion_celular(state: &AppState) -> Result<Option<(String, String)>, String> {
    let leer = |clave: &str| {
        state
            .config()
            .get(clave)
            .map(|v| v.filter(|v| !v.is_empty()))
            .map_err(|e| e.to_string())
    };
    Ok(leer(CLAVE_URL_CELULAR)?.zip(leer(CLAVE_SECRETA_CELULAR)?))
}

fn vista_bandeja(state: &AppState) -> Result<BandejaVista, String> {
    let conexion = conexion_celular(state)?;
    Ok(BandejaVista {
        conectada: conexion.is_some(),
        url: conexion.map(|(url, _)| url).unwrap_or_default(),
        pendientes: state
            .bandeja()
            .list_pendientes()
            .map_err(|e| e.to_string())?,
    })
}

/// Lo último que se trajo del celular, sin usar internet.
#[tauri::command]
pub async fn get_bandeja(state: tauri::State<'_, AppState>) -> Result<BandejaVista, String> {
    vista_bandeja(&state)
}

/// Trae los pendientes de la hoja. Sin celular conectado no hace nada.
#[tauri::command]
pub async fn sincronizar_bandeja(
    state: tauri::State<'_, AppState>,
) -> Result<BandejaVista, String> {
    if let Some((url, clave)) = conexion_celular(&state)? {
        crate::bandeja::sincronizar(state.bandeja().as_ref(), &url, &clave).await?;
    }
    vista_bandeja(&state)
}

/// Prueba la conexión y solo la guarda si la hoja responde. Con la clave vacía
/// se conserva la que ya estaba guardada.
#[tauri::command]
pub async fn conectar_bandeja(
    state: tauri::State<'_, AppState>,
    url: String,
    clave: String,
) -> Result<(), String> {
    let url = crate::bandeja::validar_url(&url)?;
    let clave = match (clave.trim(), conexion_celular(&state)?) {
        ("", Some((_, guardada))) => guardada,
        ("", None) => return Err("Pega la clave de Kite, la que empieza por kite_".into()),
        (nueva, _) => nueva.to_string(),
    };
    crate::bandeja::probar_conexion(&url, &clave).await?;
    let config = state.config();
    config
        .set(CLAVE_URL_CELULAR, &url)
        .and_then(|_| config.set(CLAVE_SECRETA_CELULAR, &clave))
        .map_err(|e| e.to_string())
}

/// Olvida la URL y la clave. Lo que ya se trajo sigue pendiente en Kite.
#[tauri::command]
pub async fn desconectar_bandeja(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let config = state.config();
    config
        .set(CLAVE_URL_CELULAR, "")
        .and_then(|_| config.set(CLAVE_SECRETA_CELULAR, ""))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn descartar_gasto_celular(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    state
        .bandeja()
        .cerrar(&id, crate::bandeja::EstadoPendiente::Descartado)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_deseos(
    state: tauri::State<'_, AppState>,
) -> Result<crate::deseos::DeseosResponse, String> {
    let hoy = chrono::Local::now().date_naive();
    crate::deseos::listar_deseos(state.deseos().as_ref(), hoy).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_deseo(
    state: tauri::State<'_, AppState>,
    nombre: String,
    precio_centavos: Option<i64>,
    nota: Option<String>,
) -> Result<crate::deseos::Deseo, String> {
    crate::deseos::alta_deseo(state.deseos().as_ref(), nombre, precio_centavos, nota)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_deseo(
    state: tauri::State<'_, AppState>,
    id: String,
    nombre: String,
    precio_centavos: Option<i64>,
    nota: Option<String>,
) -> Result<crate::deseos::Deseo, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    crate::deseos::editar_deseo(state.deseos().as_ref(), id, nombre, precio_centavos, nota)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn mover_deseo(
    state: tauri::State<'_, AppState>,
    id: String,
    direccion: String,
) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let direccion = crate::deseos::Direccion::parse(&direccion).map_err(|e| e.to_string())?;
    crate::deseos::mover_deseo(state.deseos().as_ref(), id, direccion).map_err(|e| e.to_string())
}

/// Saca el deseo de la lista: `salida` es «meta», «programado» o «descartado».
#[tauri::command]
pub async fn cerrar_deseo(
    state: tauri::State<'_, AppState>,
    id: String,
    salida: String,
) -> Result<crate::deseos::Deseo, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let salida = crate::deseos::SalidaDeseo::parse(&salida).map_err(|e| e.to_string())?;
    crate::deseos::cerrar_deseo(state.deseos().as_ref(), id, salida, chrono::Local::now())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn eliminar_deseo(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    crate::deseos::eliminar_deseo(state.deseos().as_ref(), id).map_err(|e| e.to_string())
}

// --- Gastos programados (feature 008), contrato fijo del plan §4 ---

#[tauri::command]
pub async fn add_gasto_programado(
    state: tauri::State<'_, AppState>,
    concepto: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::models::GastoProgramado, String> {
    let fecha = crate::models::parse_fecha_gasto(&fecha).map_err(|e| e.to_string())?;
    let gasto = crate::models::GastoProgramado::new(concepto, monto_centavos, fecha)
        .map_err(|e| e.to_string())?;
    state
        .gastos_programados()
        .save(gasto)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_gasto_programado(
    state: tauri::State<'_, AppState>,
    id: String,
    concepto: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::models::GastoProgramado, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = crate::models::parse_fecha_gasto(&fecha).map_err(|e| e.to_string())?;
    let actual = state
        .gastos_programados()
        .get_by_id(id)
        .map_err(|e| e.to_string())?
        .ok_or("Gasto programado no encontrado")?;
    let actualizado = actual
        .update(concepto, monto_centavos, fecha)
        .map_err(|e| e.to_string())?;
    state
        .gastos_programados()
        .update(actualizado)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_gastos_programados(
    state: tauri::State<'_, AppState>,
) -> Result<crate::gastos_programados::GastosProgramadosResponse, String> {
    let hoy = chrono::Local::now().date_naive();
    crate::gastos_programados::listar_gastos(state.gastos_programados().as_ref(), hoy)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn confirmar_gasto_programado(
    state: tauri::State<'_, AppState>,
    id: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::gastos_programados::ConfirmacionGastoResponse, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let fecha = crate::models::parse_fecha_gasto(&fecha).map_err(|e| e.to_string())?;
    let hoy = chrono::Local::now().date_naive();
    crate::gastos_programados::confirmar_gasto(
        state.gastos_programados().as_ref(),
        id,
        monto_centavos,
        fecha,
        hoy,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn descartar_gasto_programado(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .gastos_programados()
        .descartar(id)
        .map_err(|e| e.to_string())
        .map(|_| ())
}

// --- Tarjetas de crédito (feature 009), contrato fijo del plan §8 ---

/// Parsea la fecha `YYYY-MM-DD` de los comandos de tarjetas con mensaje en
/// español (misma regla que `parse_fecha_gasto`).
fn parse_fecha_tarjeta(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .map_err(|_| "Fecha inválida: se esperaba el formato YYYY-MM-DD".to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn add_tarjeta(
    state: tauri::State<'_, AppState>,
    nombre: String,
    dia_corte: u32,
    dia_vencimiento: u32,
    cupo_centavos: Option<i64>,
    cargo_fijo_mensual_centavos: Option<i64>,
    ultimos4: Option<String>,
    color: Option<String>,
) -> Result<crate::tarjetas::TarjetaVista, String> {
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::alta_tarjeta(
        state.tarjetas().as_ref(),
        hoy,
        nombre,
        dia_corte,
        dia_vencimiento,
        cupo_centavos,
        cargo_fijo_mensual_centavos,
        ultimos4,
        color,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn update_tarjeta(
    state: tauri::State<'_, AppState>,
    id: String,
    nombre: String,
    dia_corte: u32,
    dia_vencimiento: u32,
    cupo_centavos: Option<i64>,
    cargo_fijo_mensual_centavos: Option<i64>,
    ultimos4: Option<String>,
    color: Option<String>,
) -> Result<crate::tarjetas::TarjetaVista, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::editar_tarjeta(
        state.tarjetas().as_ref(),
        hoy,
        id,
        nombre,
        dia_corte,
        dia_vencimiento,
        cupo_centavos,
        cargo_fijo_mensual_centavos,
        ultimos4,
        color,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_tarjetas(
    state: tauri::State<'_, AppState>,
) -> Result<crate::tarjetas::GetTarjetasResponse, String> {
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::listar_tarjetas(state.tarjetas().as_ref(), hoy).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_resumenes_tarjeta(
    state: tauri::State<'_, AppState>,
    tarjeta_id: String,
) -> Result<crate::tarjetas::HistoricoTarjetaResponse, String> {
    let tarjeta_id = Uuid::parse_str(&tarjeta_id).map_err(|e| e.to_string())?;
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::historico_tarjeta(state.tarjetas().as_ref(), hoy, tarjeta_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_consumo_tarjeta(
    state: tauri::State<'_, AppState>,
    tarjeta_id: String,
    concepto: String,
    monto_centavos: i64,
    fecha: String,
    cuotas: u32,
    cuota_centavos: i64,
    bandeja_id: Option<String>,
) -> Result<crate::tarjetas::ConsumoTarjetaVista, String> {
    let tarjeta_id = Uuid::parse_str(&tarjeta_id).map_err(|e| e.to_string())?;
    let fecha = parse_fecha_tarjeta(&fecha)?;
    let hoy = chrono::Local::now().date_naive();
    crate::bandeja::con_pendiente(state.bandeja().as_ref(), bandeja_id.as_deref(), || {
        crate::tarjetas::alta_consumo(
            state.tarjetas().as_ref(),
            hoy,
            tarjeta_id,
            concepto,
            monto_centavos,
            fecha,
            cuotas,
            cuota_centavos,
        )
        .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub async fn delete_consumo_tarjeta(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::borrar_consumo(state.tarjetas().as_ref(), hoy, id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pagar_resumen_tarjeta(
    state: tauri::State<'_, AppState>,
    tarjeta_id: String,
    periodo: String,
    monto_centavos: i64,
    fecha: String,
) -> Result<crate::tarjetas::PagarResumenResponse, String> {
    let tarjeta_id = Uuid::parse_str(&tarjeta_id).map_err(|e| e.to_string())?;
    let fecha = parse_fecha_tarjeta(&fecha)?;
    let hoy = chrono::Local::now().date_naive();
    crate::tarjetas::pagar_resumen(
        state.tarjetas().as_ref(),
        hoy,
        tarjeta_id,
        &periodo,
        monto_centavos,
        fecha,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn minimize_window(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_maximize_window(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn close_window(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn migra_la_base_antigua_cuando_no_existe_la_nueva() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("pocketflow.db");
        let legacy_wal = dir.path().join("pocketflow.db-wal");
        fs::write(&legacy, b"contenido").unwrap();
        fs::write(&legacy_wal, b"wal").unwrap();
        let target = dir.path().join("Kite").join("Kite.db");

        let migrated = migrate_legacy_database(&target, vec![legacy.clone()]).unwrap();

        assert_eq!(migrated, Some(legacy));
        assert_eq!(fs::read(&target).unwrap(), b"contenido");
        assert_eq!(
            fs::read(dir.path().join("Kite").join("Kite.db-wal")).unwrap(),
            b"wal"
        );
    }

    #[test]
    fn no_sobrescribe_la_base_nueva_existente() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("pocketflow.db");
        fs::write(&legacy, b"antigua").unwrap();
        let target = dir.path().join("Kite.db");
        fs::write(&target, b"actual").unwrap();

        let migrated = migrate_legacy_database(&target, vec![legacy]).unwrap();

        assert_eq!(migrated, None);
        assert_eq!(fs::read(&target).unwrap(), b"actual");
    }

    #[test]
    fn no_hace_nada_cuando_no_hay_candidatos() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Kite.db");

        let migrated =
            migrate_legacy_database(&target, vec![dir.path().join("pocketflow.db")]).unwrap();

        assert_eq!(migrated, None);
        assert!(!target.exists());
    }

    #[test]
    fn la_ruta_por_defecto_termina_en_kite_kite_db() {
        let path = default_db_path();
        assert!(path.ends_with(Path::new("Kite").join(DB_FILE)));
    }

    #[test]
    fn conserva_los_movimientos_al_migrar_una_base_sqlite_real() {
        use crate::storage::sqlite_impl::SqliteStorage;

        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("pocketflow.db");
        {
            let storage = SqliteStorage::new(&legacy).unwrap();
            storage.migrate().unwrap();
            let movement = Movement::new(
                MovementType::Gasto,
                18_000,
                "Almuerzo".into(),
                chrono::Local::now().date_naive(),
                MovementOrigin::Formulario,
            )
            .unwrap();
            storage.save(movement).unwrap();
        }

        let target = dir.path().join("Kite").join("Kite.db");
        let migrated = migrate_legacy_database(&target, vec![legacy.clone()]).unwrap();
        assert_eq!(migrated, Some(legacy));

        let storage = SqliteStorage::new(&target).unwrap();
        storage.migrate().unwrap();
        let movements = storage.query(None, None).unwrap();
        assert_eq!(movements.len(), 1);
        assert_eq!(movements[0].monto_centavos, 18_000);
        assert_eq!(movements[0].concepto, "Almuerzo");
    }

    #[test]
    fn dia_corte_valido_se_acepta() {
        assert_eq!(validar_dia_corte(1).unwrap(), 1);
        assert_eq!(validar_dia_corte(15).unwrap(), 15);
        assert_eq!(validar_dia_corte(28).unwrap(), 28);
    }

    #[test]
    fn dia_corte_fuera_de_rango_se_rechaza() {
        for valor in [0u32, 29, 100] {
            let err = validar_dia_corte(valor).unwrap_err();
            assert_eq!(err, "El día de corte debe estar entre 1 y 28");
        }
    }
}

// --- Simulador de impacto de nuevas deudas (feature 006) ---

#[derive(Debug, Deserialize)]
pub struct SimularImpactoDeudaInput {
    pub concepto: Option<String>,
    pub monto_cuota_centavos: i64,
    pub frecuencia: String,
    pub dia_mes: Option<u8>,
    pub quincena: Option<String>,
    pub primer_vencimiento: String,
    pub duracion_tipo: String,
    pub cuotas: Option<u32>,
    pub fecha_fin: Option<String>,
    pub quincenas_proyeccion: Option<u32>,
}

#[tauri::command]
pub async fn simular_impacto_deuda(
    state: tauri::State<'_, AppState>,
    input: SimularImpactoDeudaInput,
) -> Result<ResultadoSimulacion, String> {
    let primer_vencimiento = NaiveDate::parse_from_str(&input.primer_vencimiento, "%Y-%m-%d")
        .map_err(|_| "La fecha del primer vencimiento no es válida (YYYY-MM-DD)".to_string())?;

    let frecuencia = match input.frecuencia.as_str() {
        "mensual" => {
            let dia = input
                .dia_mes
                .ok_or("Debés indicar el día del mes para frecuencia mensual")?;
            Frecuencia::Mensual(dia)
        }
        "quincenal" => {
            let q = match input.quincena.as_deref() {
                Some("primera") => Quincena::Primera,
                Some("segunda") => Quincena::Segunda,
                _ => return Err("Debés indicar la quincena (primera o segunda)".to_string()),
            };
            Frecuencia::Quincenal(q)
        }
        _ => return Err("Frecuencia no válida".to_string()),
    };

    let duracion = match input.duracion_tipo.as_str() {
        "cuotas" => {
            let n = input.cuotas.ok_or("Debés indicar la cantidad de cuotas")?;
            DuracionSimulacion::Cuotas(n)
        }
        "fecha_fin" => {
            let f = input.fecha_fin.ok_or("Debés indicar la fecha fin")?;
            let f = NaiveDate::parse_from_str(&f, "%Y-%m-%d")
                .map_err(|_| "La fecha fin no es válida (YYYY-MM-DD)".to_string())?;
            DuracionSimulacion::FechaFin(f)
        }
        "indefinida" => DuracionSimulacion::Indefinida,
        _ => return Err("Duración no válida".to_string()),
    };

    let deuda = DeudaSimulada {
        concepto: input
            .concepto
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty()),
        monto_cuota_centavos: input.monto_cuota_centavos,
        frecuencia,
        primer_vencimiento,
        duracion,
        quincenas_proyeccion: input.quincenas_proyeccion,
    };

    let corte = match state.config().get("dia_corte").map_err(|e| e.to_string())? {
        Some(valor) => valor
            .parse::<u32>()
            .map_err(|_| format!("El día de corte configurado no es válido: {valor}"))?,
        None => 15,
    };
    let hoy = chrono::Local::now().date_naive();

    simular_impacto(
        state.storage().as_ref(),
        state.compromisos().as_ref(),
        state.metas().as_ref(),
        &deuda,
        hoy,
        corte,
    )
    .map_err(|e| e.to_string())
}
