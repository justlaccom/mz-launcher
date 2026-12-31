use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use mz_core::model::*;
use mz_core::share::Share;
use mz_core::{minecraft, update, Diagnosis, Exit, Launcher, MinecraftSettings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type App<'a> = State<'a, Arc<Launcher>>;
type Res<T> = Result<T, String>;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Message complet, avec ses causes, affiché tel quel dans l'interface.
fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[derive(Serialize)]
pub struct AppState {
    instances: Vec<Instance>,
    running: Vec<String>,
    /// Jeux Steam trouvés, avec leur dossier.
    game_dirs: BTreeMap<Game, PathBuf>,
    minecraft_launcher: bool,
    version: &'static str,
    /// Les ouvertures de l'application sont comptées.
    stats: bool,
}

/// L'environnement demandé par un raccourci, en attente que l'interface le prenne.
#[derive(Default)]
pub struct Requested(pub Mutex<Option<String>>);

#[derive(Clone, Serialize)]
struct GameClosed {
    id: String,
    /// Un mod ne s'est pas chargé ou le jeu s'est refermé aussitôt : le diagnostic est à montrer.
    trouble: bool,
}

#[derive(Clone, Serialize)]
struct TaskProgress {
    task: String,
    #[serde(flatten)]
    progress: Progress,
}

/// Transmet l'avancement à l'interface, étiqueté avec la tâche qui l'a demandé.
fn reporter(app: AppHandle, task: String) -> impl Fn(Progress) + Send + Sync {
    move |progress| {
        let _ = app.emit("progress", TaskProgress { task: task.clone(), progress });
    }
}

#[tauri::command]
pub async fn app_state(l: App<'_>) -> Res<AppState> {
    Ok(AppState {
        instances: l.instances(),
        running: l.running(),
        game_dirs: l.game_dirs(),
        minecraft_launcher: minecraft::launcher_found(),
        version: VERSION,
        stats: l.stats_enabled(),
    })
}

#[tauri::command]
pub async fn loader_versions(l: App<'_>, game: Game) -> Res<Vec<String>> {
    l.loader_versions(game).await.map_err(text)
}

#[tauri::command]
pub async fn minecraft_versions(l: App<'_>, loader: Loader) -> Res<Vec<String>> {
    l.minecraft_versions(loader).await.map_err(text)
}

#[tauri::command]
pub async fn create_instance(app: AppHandle, l: App<'_>, new: NewInstance, task: String) -> Res<Instance> {
    l.create(new, &reporter(app, task)).await.map_err(text)
}

#[tauri::command]
pub async fn open_instance(l: App<'_>, id: String) -> Res<Instance> {
    l.open(&id).await.map_err(text)
}

#[tauri::command]
pub async fn rename_instance(l: App<'_>, id: String, name: String) -> Res<Instance> {
    l.rename(&id, &name).await.map_err(text)
}

#[tauri::command]
pub async fn delete_instance(l: App<'_>, id: String) -> Res<()> {
    l.delete(&id).await.map_err(text)
}

#[tauri::command]
pub async fn duplicate_instance(l: App<'_>, id: String) -> Res<Instance> {
    l.duplicate(&id).await.map_err(text)
}

#[tauri::command]
pub async fn diagnose(l: App<'_>, id: String) -> Res<Diagnosis> {
    let launcher = l.inner().clone();
    tauri::async_runtime::spawn_blocking(move || launcher.diagnose(&id)).await.map_err(|e| e.to_string())?.map_err(text)
}

#[tauri::command]
pub async fn open_log(app: AppHandle, l: App<'_>, id: String) -> Res<()> {
    let log = l.log_path(&id).map_err(text)?.ok_or_else(|| mz_core::tr!("Aucun journal pour la dernière partie"))?;
    app.opener().open_path(log.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// Renvoie le nom du raccourci posé sur le Bureau.
#[tauri::command]
pub async fn create_shortcut(app: AppHandle, l: App<'_>, id: String) -> Res<String> {
    let desktop = match std::env::var_os("MZ_DESKTOP_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => app.path().desktop_dir().map_err(|e| mz_core::tr!("Bureau introuvable : {0}", e))?,
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = l.shortcut(&id, &desktop, &exe).await.map_err(text)?;
    Ok(path.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn set_stats(l: App<'_>, enabled: bool) -> Res<()> {
    l.set_stats(enabled).map_err(text)
}

#[tauri::command]
pub fn take_requested(requested: State<'_, Requested>) -> Option<String> {
    requested.0.lock().unwrap().take()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn search_mods(
    l: App<'_>,
    id: String,
    query: String,
    kind: Kind,
    sort: Sort,
    offset: usize,
    gamebanana: bool,
    compatible: bool,
) -> Res<SearchPage> {
    if gamebanana {
        return l.search_gamebanana(&id, &query, sort, offset).await.map_err(text);
    }
    l.search(&id, &query, kind, sort, offset, compatible).await.map_err(text)
}

#[tauri::command]
pub async fn mod_versions(l: App<'_>, id: String, key: String, kind: Kind) -> Res<Vec<ModVersion>> {
    l.mod_versions(&id, &key, kind).await.map_err(text)
}

#[tauri::command]
pub async fn minecraft_settings(l: App<'_>, id: String) -> Res<MinecraftSettings> {
    l.minecraft_settings(&id).map_err(text)
}

#[tauri::command]
pub async fn set_minecraft_settings(l: App<'_>, id: String, settings: McSettings) -> Res<()> {
    l.set_minecraft_settings(&id, settings).await.map_err(text)
}

#[tauri::command]
pub async fn install_mod(app: AppHandle, l: App<'_>, id: String, key: String, version: Option<String>, kind: Kind, task: String) -> Res<Installed> {
    l.install_version(&id, &key, version.as_deref(), kind, &reporter(app, task)).await.map_err(text)
}

#[tauri::command]
pub async fn import_files(l: App<'_>, id: String, paths: Vec<PathBuf>) -> Res<Installed> {
    l.import(&id, &paths).await.map_err(text)
}

#[tauri::command]
pub async fn set_enabled(l: App<'_>, id: String, key: String, enabled: bool) -> Res<Instance> {
    l.set_enabled(&id, &key, enabled).await.map_err(text)
}

#[tauri::command]
pub async fn remove_mod(l: App<'_>, id: String, key: String) -> Res<Vec<String>> {
    l.remove(&id, &key).await.map_err(text)
}

#[tauri::command]
pub async fn check_updates(l: App<'_>, id: String) -> Res<Vec<Update>> {
    l.updates(&id).await.map_err(text)
}

/// Lance l'environnement et, pour un jeu Steam, le suit jusqu'à sa fermeture.
pub async fn start(app: &AppHandle, id: String) -> Res<()> {
    let launcher = app.state::<Arc<Launcher>>().inner().clone();
    if let Some(mut child) = launcher.play(&id).await.map_err(text)? {
        let app = app.clone();
        let started = Instant::now();
        tauri::async_runtime::spawn(async move {
            let status = child.wait().await;
            let exit = Exit { seconds: started.elapsed().as_secs(), success: status.is_ok_and(|s| s.success()) };
            launcher.stopped(&id, exit);
            let trouble = launcher.diagnose(&id).is_ok_and(|d| d.serious());
            let _ = app.emit("game-closed", GameClosed { id, trouble });
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn play(app: AppHandle, id: String) -> Res<()> {
    start(&app, id).await
}

#[tauri::command]
pub async fn open_folder(app: AppHandle, l: App<'_>, id: String) -> Res<()> {
    let inst = l.open(&id).await.map_err(text)?;
    let dir = l.store().game_dir(&inst.id);
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_game_dir(l: App<'_>, game: Game, dir: Option<PathBuf>) -> Res<()> {
    l.set_game_dir(game, dir).map_err(text)
}

#[tauri::command]
pub async fn share_instance(l: App<'_>, id: String, path: PathBuf) -> Res<Vec<String>> {
    l.share(&id, &path).await.map_err(text)
}

#[tauri::command]
pub async fn read_share(path: PathBuf) -> Res<Share> {
    Share::read(&path).map_err(text)
}

#[tauri::command]
pub async fn import_share(app: AppHandle, l: App<'_>, path: PathBuf, name: String, task: String) -> Res<Imported> {
    l.import_share(&path, &name, &reporter(app, task)).await.map_err(text)
}

#[derive(Serialize)]
pub struct NewRelease {
    version: String,
    notes: String,
}

/// La dernière version publiée, si elle est plus récente que celle-ci.
#[tauri::command]
pub async fn newer_release(l: App<'_>) -> Res<Option<NewRelease>> {
    let found = update::check(l.net(), VERSION).await.map_err(text)?;
    Ok(found.map(|u| NewRelease { version: u.version, notes: u.notes }))
}

/// Télécharge la nouvelle version, démarre son installateur et ferme l'application, qui se rouvrira à jour.
#[tauri::command]
pub async fn install_update(app: AppHandle, l: App<'_>, task: String) -> Res<()> {
    let installer = l.download_update(VERSION, &reporter(app.clone(), task)).await.map_err(text)?;
    if std::env::var_os("MZ_DATA_DIR").is_some() {
        return Err("Version d'essai : l'installateur est téléchargé et vérifié, mais il n'est pas lancé.".into());
    }
    update::start(&installer).map_err(text)?;
    app.exit(0);
    Ok(())
}
