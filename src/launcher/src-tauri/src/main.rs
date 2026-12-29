#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use std::path::PathBuf;
use std::sync::Arc;

use mz_core::{minecraft, Launcher};
use tauri::Manager;

/// Les variables `MZ_DATA_DIR` et `MZ_MINECRAFT_DIR` permettent de tester sans toucher aux vrais dossiers.
fn folder(var: &str, default: Option<PathBuf>) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).or(default)
}

fn main() {
    let mut builder = tauri::Builder::default();
    // Une version d'essai, avec ses propres données, peut s'ouvrir à côté de l'application installée.
    if std::env::var_os("MZ_DATA_DIR").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = folder("MZ_DATA_DIR", app.path().local_data_dir().ok().map(|d| d.join("MzLauncher")));
            let mc = folder("MZ_MINECRAFT_DIR", minecraft::default_dir());
            let launcher = Launcher::new(data.ok_or("Dossier de données introuvable")?, mc.ok_or("APPDATA est introuvable")?)?;
            app.manage(Arc::new(launcher));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::loader_versions,
            commands::minecraft_versions,
            commands::create_instance,
            commands::open_instance,
            commands::rename_instance,
            commands::delete_instance,
            commands::search_mods,
            commands::install_mod,
            commands::import_files,
            commands::set_enabled,
            commands::remove_mod,
            commands::check_updates,
            commands::play,
            commands::open_folder,
            commands::set_game_dir,
            commands::share_instance,
            commands::read_share,
            commands::import_share,
            commands::newer_release,
            commands::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("Mz Launcher n'a pas pu démarrer");
}
