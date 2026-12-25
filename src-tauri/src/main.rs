#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kite::gastos_programados::{formatear_monto_centavos, TipoRecordatorio};
use kite::AppState;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    body: Option<String>,
}

#[tauri::command]
async fn check_for_update(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(update) => Ok(Some(UpdateInfo {
            version: update.version,
            body: update.body,
        })),
        None => Ok(None),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

/// Revisa periódicamente los compromisos que vencen hoy (002, FR-C08), los
/// gastos programados que vencen hoy o exactamente en 3 días (008, FR-G04)
/// y los resúmenes de tarjeta cerrados sin pagar que vencen hoy o
/// exactamente en 3 días (009, FR-T09), y notifica una vez por día por
/// elemento mientras la app está en ejecución. No hay scheduler externo
/// (plan §1). Un fallo de notificación no tumba el loop: se registra y se
/// sigue.
fn notificar_vencimientos_del_dia(app: tauri::AppHandle) {
    use tauri::Manager;
    let notificados: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
    loop {
        let state = app.state::<AppState>();
        let hoy = chrono::Local::now().date_naive();

        // --- Compromisos (002): los que vencen hoy, igual que antes. ---
        match kite::compromisos::calcular_vencimientos(state.compromisos().as_ref(), hoy) {
            Ok(vencimientos) => {
                for item in &vencimientos.hoy {
                    let clave = format!("{}:{}", item.compromiso.id, hoy.format("%Y-%m-%d"));
                    let ya_notificado = {
                        let mut set = notificados.lock().unwrap();
                        if set.contains(&clave) {
                            true
                        } else {
                            set.insert(clave);
                            false
                        }
                    };
                    if ya_notificado {
                        continue;
                    }
                    let concepto = &item.compromiso.concepto;
                    let cuerpo =
                        format!("«{concepto}» vence hoy. Registralo desde la pestaña Compromisos.");
                    if let Err(e) = app
                        .notification()
                        .builder()
                        .title("Kite · Compromiso vence hoy")
                        .body(&cuerpo)
                        .show()
                    {
                        eprintln!("[kite] No se pudo notificar el compromiso '{concepto}': {e}");
                    }
                }
            }
            Err(e) => eprintln!("[kite] Error calculando vencimientos para notificar: {e}"),
        }

        // --- Gastos programados (008): hoy y exactamente 3 días antes (C4). ---
        match state.gastos_programados().list_pendientes() {
            Ok(pendientes) => {
                for recordatorio in
                    kite::gastos_programados::recordatorios_del_dia(&pendientes, hoy)
                {
                    let clave = recordatorio.clave();
                    let ya_notificado = {
                        let mut set = notificados.lock().unwrap();
                        if set.contains(&clave) {
                            true
                        } else {
                            set.insert(clave);
                            false
                        }
                    };
                    if ya_notificado {
                        continue;
                    }
                    let titulo = match recordatorio.tipo {
                        TipoRecordatorio::Hoy => "Kite · Gasto programado para hoy",
                        TipoRecordatorio::Anticipado => "Kite · Gasto programado en 3 días",
                    };
                    let cuerpo = format!(
                        "«{}» — {}",
                        recordatorio.concepto,
                        formatear_monto_centavos(recordatorio.monto_centavos)
                    );
                    if let Err(e) = app
                        .notification()
                        .builder()
                        .title(titulo)
                        .body(&cuerpo)
                        .show()
                    {
                        eprintln!(
                            "[kite] No se pudo notificar el gasto programado '{}': {e}",
                            recordatorio.concepto
                        );
                    }
                }
            }
            Err(e) => eprintln!("[kite] Error listando gastos programados para notificar: {e}"),
        }

        // --- Resúmenes de tarjeta (009): vencen hoy o exactamente 3 días antes (FR-T09). ---
        // El predicado y las claves de dedupe/saneamiento viven en `tarjetas`
        // y están fijados por test; este bloque solo ensambla: por tarjeta,
        // sus resúmenes derivados → recordatorios del día. Un fallo de
        // notificación o de cálculo no tumba el loop.
        let recordatorios_resumen = (|| {
            let puerto = state.tarjetas();
            let mut salida = Vec::new();
            for tarjeta in puerto.list_tarjetas()? {
                let consumos = puerto.list_consumos(tarjeta.id)?;
                let pagos = puerto.pagos_de_tarjeta(tarjeta.id)?;
                let resumenes =
                    kite::tarjetas::resumenes_de_tarjeta(&tarjeta, &consumos, &pagos, hoy);
                for recordatorio in kite::tarjetas::resumenes_por_vencer(&resumenes, hoy) {
                    // Cuerpo «{tarjeta} · {periodo}» — {monto} (plan §7).
                    salida.push((recordatorio, tarjeta.nombre.clone()));
                }
            }
            Result::<_, kite::tarjetas::TarjetasError>::Ok(salida)
        })();
        match recordatorios_resumen {
            Ok(recordatorios) => {
                for (recordatorio, tarjeta_nombre) in recordatorios {
                    let clave = recordatorio.clave();
                    let ya_notificado = {
                        let mut set = notificados.lock().unwrap();
                        if set.contains(&clave) {
                            true
                        } else {
                            set.insert(clave);
                            false
                        }
                    };
                    if ya_notificado {
                        continue;
                    }
                    let titulo = match recordatorio.tipo {
                        kite::tarjetas::TipoRecordatorioResumen::Hoy => {
                            "Kite · Resumen de tarjeta vence hoy"
                        }
                        kite::tarjetas::TipoRecordatorioResumen::Anticipado => {
                            "Kite · Resumen de tarjeta vence en 3 días"
                        }
                    };
                    let cuerpo = format!(
                        "«{tarjeta_nombre} · {}» — {}",
                        recordatorio.periodo,
                        formatear_monto_centavos(recordatorio.monto_centavos)
                    );
                    if let Err(e) = app
                        .notification()
                        .builder()
                        .title(titulo)
                        .body(&cuerpo)
                        .show()
                    {
                        eprintln!(
                            "[kite] No se pudo notificar el resumen de '{tarjeta_nombre}': {e}"
                        );
                    }
                }
            }
            Err(e) => eprintln!("[kite] Error calculando resúmenes de tarjeta para notificar: {e}"),
        }

        // Limpia claves de días anteriores para no crecer sin límite: las de
        // compromisos terminan en la fecha de hoy; las de gastos programados
        // (`gasto:{id}:{fecha}:{hoy|anticipado}`) y las de resúmenes de
        // tarjeta (`resumen:{id}:{periodo}:{fecha}:{hoy|anticipado}`, 009)
        // se conservan mientras su fecha no haya pasado (la anticipada vive
        // hasta su día). La regla vive en cada módulo y está fijada por test.
        if let Ok(mut set) = notificados.lock() {
            set.retain(|k| {
                kite::gastos_programados::clave_notificada_vigente(k, hoy)
                    || kite::tarjetas::clave_resumen_vigente(k, hoy)
            });
        }
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn main() {
    let app_state = AppState::new().expect("Failed to initialize app state");

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                notificar_vencimientos_del_dia(handle);
            });
            Ok(())
        })
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            kite::app::register_expense,
            kite::app::register_income,
            kite::app::parse_message,
            kite::app::confirm_proposal,
            kite::app::cancel_proposal,
            kite::app::get_history,
            kite::app::get_summary,
            kite::app::edit_movement,
            kite::app::delete_movement,
            kite::app::minimize_window,
            kite::app::toggle_maximize_window,
            kite::app::close_window,
            kite::app::list_compromisos,
            kite::app::add_compromiso,
            kite::app::update_compromiso,
            kite::app::delete_compromiso,
            kite::app::set_compromiso_estado,
            kite::app::get_vencimientos,
            kite::app::confirmar_pago_compromiso,
            kite::app::get_planificacion,
            kite::app::get_linea_quincena,
            kite::app::set_dia_corte,
            kite::app::get_dia_corte,
            kite::app::get_perfil_onboarding,
            kite::app::completar_onboarding,
            kite::app::set_usuario_nombre,
            kite::app::reset_datos_app,
            kite::app::list_ingresos_recurrentes,
            kite::app::add_ingreso_recurrente,
            kite::app::delete_ingreso_recurrente,
            kite::app::confirmar_ingreso_recurrente,
            kite::app::simular_impacto_deuda,
            kite::app::list_metas,
            kite::app::add_meta,
            kite::app::update_meta,
            kite::app::cancelar_meta,
            kite::app::reactivar_meta,
            kite::app::add_apartado,
            kite::app::edit_apartado,
            kite::app::delete_apartado,
            kite::app::add_gasto_programado,
            kite::app::update_gasto_programado,
            kite::app::get_gastos_programados,
            kite::app::confirmar_gasto_programado,
            kite::app::descartar_gasto_programado,
            kite::app::add_tarjeta,
            kite::app::update_tarjeta,
            kite::app::get_tarjetas,
            kite::app::get_resumenes_tarjeta,
            kite::app::add_consumo_tarjeta,
            kite::app::delete_consumo_tarjeta,
            kite::app::pagar_resumen_tarjeta,
            kite::app::get_bandeja,
            kite::app::sincronizar_bandeja,
            kite::app::conectar_bandeja,
            kite::app::desconectar_bandeja,
            kite::app::descartar_gasto_celular,
            kite::app::list_deseos,
            kite::app::add_deseo,
            kite::app::update_deseo,
            kite::app::mover_deseo,
            kite::app::cerrar_deseo,
            kite::app::eliminar_deseo,
            check_for_update,
            install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
