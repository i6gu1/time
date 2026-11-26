#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{Manager, State};
use timeguard_core::{
    Engine, EngineConfig, EngineStatus, FolderInfo, RestoreResult, SnapshotEntry, ThreatEntry,
    VaultStatus,
};

struct AppState {
    engine: Engine,
}

fn message(err: impl std::fmt::Display) -> String {
    format!("{err:#}")
}

#[tauri::command]
fn vault_status(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    state.engine.vault_status().map_err(message)
}

#[tauri::command]
fn initialize_vault(state: State<'_, AppState>, password: String) -> Result<(), String> {
    state.engine.initialize_vault(&password).map_err(message)
}

#[tauri::command]
fn unlock_vault(state: State<'_, AppState>, password: String) -> Result<(), String> {
    state.engine.unlock_vault(&password).map_err(message)
}

#[tauri::command]
fn lock_vault(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.lock_vault().map_err(message)
}

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = sender.send(folder);
    });
    let folder = receiver.await.map_err(|err| err.to_string())?;
    Ok(folder.map(|path| path.to_string()))
}

#[tauri::command]
fn add_folder(state: State<'_, AppState>, path: String) -> Result<FolderInfo, String> {
    state.engine.add_folder(&path).map_err(message)
}

#[tauri::command]
fn remove_folder(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    state.engine.remove_folder(id).map_err(message)
}

#[tauri::command]
fn list_folders(state: State<'_, AppState>) -> Result<Vec<FolderInfo>, String> {
    state.engine.list_folders().map_err(message)
}

#[tauri::command]
fn start_monitoring(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.start().map_err(message)
}

#[tauri::command]
fn stop_monitoring(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.stop().map_err(message)
}

#[tauri::command]
fn engine_status(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    state.engine.status().map_err(message)
}

#[tauri::command]
fn list_snapshots(
    state: State<'_, AppState>,
    limit: Option<i64>,
    filter: Option<String>,
) -> Result<Vec<SnapshotEntry>, String> {
    state
        .engine
        .list_snapshots(limit.unwrap_or(300), filter.as_deref().unwrap_or(""))
        .map_err(message)
}

#[tauri::command]
fn list_threats(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<ThreatEntry>, String> {
    state
        .engine
        .list_threats(limit.unwrap_or(50))
        .map_err(message)
}

#[tauri::command]
fn restore_snapshot(state: State<'_, AppState>, id: i64) -> Result<RestoreResult, String> {
    state.engine.restore_snapshot(id).map_err(message)
}

#[tauri::command]
fn clear_emergency(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.clear_emergency().map_err(message)
}

fn main() {
    tauri::Builder::default()
        // Must be registered first: a second launch focuses the existing window
        // instead of opening a competing watcher and vault.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // The default size is comfortable on a desktop monitor, but on a
            // small screen (or a scaled RDP session) a 1220x800 window would
            // be placed partly off-screen and hide the vault panel. Shrink it
            // to the current monitor before the first paint.
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(Some(monitor)) = window.current_monitor() {
                    let scale = monitor.scale_factor();
                    let screen_w = monitor.size().width as f64 / scale;
                    let screen_h = monitor.size().height as f64 / scale;
                    let width = 1220.0_f64.min(screen_w - 24.0);
                    let height = 800.0_f64.min(screen_h - 88.0);
                    if width < 1220.0 || height < 800.0 {
                        let _ = window.set_min_size(Some(tauri::LogicalSize::new(760.0, 400.0)));
                        let _ = window
                            .set_size(tauri::LogicalSize::new(width.max(760.0), height.max(400.0)));
                        let _ = window.center();
                    }
                }
            }

            // Keep the vault in a stable, human-readable folder so it survives
            // renames of the Tauri identifier and matches the installer docs.
            let data_dir = app.path().local_data_dir()?.join("TimeGuard");
            let engine = Engine::new(EngineConfig::new(data_dir)).map_err(|err| {
                std::io::Error::other(format!("cannot start the TimeGuard engine: {err:#}"))
            })?;
            app.manage(AppState { engine });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            vault_status,
            initialize_vault,
            unlock_vault,
            lock_vault,
            pick_folder,
            add_folder,
            remove_folder,
            list_folders,
            start_monitoring,
            stop_monitoring,
            engine_status,
            list_snapshots,
            list_threats,
            restore_snapshot,
            clear_emergency
        ])
        .run(tauri::generate_context!())
        .expect("error while running TimeGuard");
}
