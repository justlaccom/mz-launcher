#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mz_core::{minecraft, shortcut, Launcher};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

/// Les variables `MZ_DATA_DIR` et `MZ_MINECRAFT_DIR` permettent de tester sans toucher aux vrais dossiers.
fn folder(var: &str, default: Option<PathBuf>) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).or(default)
}

/// L'environnement demandé par un raccourci : « --jouer <identifiant> ».
fn requested(args: impl IntoIterator<Item = String>) -> Option<String> {
    let mut args = args.into_iter();
    args.find(|a| a == shortcut::PLAY_ARG)?;
    args.next()
}

/// Les lancements demandés par un raccourci et pas encore partis.
static PENDING: AtomicUsize = AtomicUsize::new(0);

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Un raccourci lance le jeu seul : la fenêtre n'apparaît que s'il y a un problème à montrer.
/// Ouverte uniquement pour ce lancement, l'application se referme une fois le jeu parti.
fn play_shortcut(app: &AppHandle, id: String, counting: Option<JoinHandle<()>>) {
    PENDING.fetch_add(1, Ordering::SeqCst);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if commands::start(&app, id.clone()).await.is_err() {
            // L'interface refait l'essai, sur la page de l'environnement, et dit ce qui ne va pas.
            *app.state::<commands::Requested>().0.lock().unwrap() = Some(id);
            show_window(&app);
            let _ = app.emit("play-requested", ());
        } else {
            let _ = app.emit("game-started", ());
        }
        // Le temps que l'ouverture soit comptée, avant de se fermer.
        if let Some(counting) = counting {
            let _ = counting.await;
        }
        let shown = app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(true));
        if PENDING.fetch_sub(1, Ordering::SeqCst) == 1 && !shown {
            app.exit(0);
        }
    });
}

fn main() {
    let mut builder = tauri::Builder::default();
    // Une version d'essai, avec ses propres données, peut s'ouvrir à côté de l'application installée.
    if std::env::var_os("MZ_DATA_DIR").is_none() || std::env::var_os("MZ_SINGLE").is_some() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| match requested(args) {
            // Un raccourci cliqué alors que l'application est déjà ouverte : le jeu part sans la mettre devant.
            Some(id) => play_shortcut(app, id, None),
            None => show_window(app),
        }));
    }
    builder
        .manage(commands::Requested(Mutex::new(requested(std::env::args()))))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = folder("MZ_DATA_DIR", app.path().local_data_dir().ok().map(|d| d.join("MzLauncher")));
            let mc = folder("MZ_MINECRAFT_DIR", minecraft::default_dir());
            let launcher = Launcher::new(data.ok_or("Dossier de données introuvable")?, mc.ok_or("APPDATA est introuvable")?)?;
            let launcher = Arc::new(launcher);
            app.manage(launcher.clone());
            // Une copie d'essai n'est pas comptée. Hors ligne, l'envoi échoue sans rien dire.
            let counting = (std::env::var_os("MZ_DATA_DIR").is_none() || std::env::var_os("MZ_STATS").is_some()).then(|| {
                tauri::async_runtime::spawn(async move {
                    let _ = launcher.count_launch().await;
                })
            });
            // La fenêtre est créée cachée : un raccourci ne la montre pas.
            let shortcut = app.state::<commands::Requested>().0.lock().unwrap().take();
            match shortcut {
                Some(id) => play_shortcut(app.handle(), id, counting),
                None => show_window(app.handle()),
            }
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
            commands::mod_versions,
            commands::minecraft_settings,
            commands::set_minecraft_settings,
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
            commands::duplicate_instance,
            commands::diagnose,
            commands::open_log,
            commands::create_shortcut,
            commands::take_requested,
            commands::set_stats,
        ])
        .run(tauri::generate_context!())
        .expect("Mz Launcher n'a pas pu démarrer");
}
