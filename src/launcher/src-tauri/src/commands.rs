use std::path::PathBuf;
use std::sync::Arc;

use mz_core::model::*;
use mz_core::{minecraft, Launcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

type App<'a> = State<'a, Arc<Launcher>>;
type Res<T> = Result<T, String>;

/// Message complet, avec ses causes, affiché tel quel dans l'interface.
fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[derive(Serialize)]
pub struct AppState {
    instances: Vec<Instance>,
    running: Vec<String>,
    schedule_dir: Option<String>,
    minecraft_launcher: bool,
    version: &'static str,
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
        schedule_dir: l.schedule_dir().map(|d| d.display().to_string()),
        minecraft_launcher: minecraft::launcher_found(),
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[tauri::command]
pub async fn melonloader_versions(l: App<'_>) -> Res<Vec<String>> {
    l.melonloader_versions().await.map_err(text)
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
pub async fn search_mods(l: App<'_>, id: String, query: String, kind: Kind, sort: Sort, offset: usize) -> Res<SearchPage> {
    l.search(&id, &query, kind, sort, offset).await.map_err(text)
}

#[tauri::command]
pub async fn install_mod(app: AppHandle, l: App<'_>, id: String, key: String, kind: Kind, task: String) -> Res<Vec<String>> {
    l.install(&id, &key, kind, &reporter(app, task)).await.map_err(text)
}

#[tauri::command]
pub async fn import_files(l: App<'_>, id: String, paths: Vec<PathBuf>) -> Res<Vec<String>> {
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

#[tauri::command]
pub async fn play(app: AppHandle, l: App<'_>, id: String) -> Res<()> {
    if let Some(mut child) = l.play(&id).await.map_err(text)? {
        let launcher = l.inner().clone();
        tauri::async_runtime::spawn(async move {
            let _ = child.wait().await;
            launcher.stopped(&id);
            let _ = app.emit("game-closed", id);
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn open_folder(app: AppHandle, l: App<'_>, id: String) -> Res<()> {
    let inst = l.open(&id).await.map_err(text)?;
    let dir = l.store().game_dir(&inst.id);
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_schedule_dir(l: App<'_>, dir: Option<PathBuf>) -> Res<()> {
    l.set_schedule_dir(dir).map_err(text)
}

/// Numéro de la dernière version publiée, si elle est plus récente que celle-ci.
#[tauri::command]
pub async fn newer_release(l: App<'_>) -> Res<Option<String>> {
    let release: serde_json::Value =
        l.net().json("https://api.github.com/repos/justlaccom/mz-launcher/releases/latest").await.map_err(text)?;
    let parse = |v: &str| v.trim_start_matches('v').split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    let tag = release["tag_name"].as_str().unwrap_or_default();
    Ok((parse(tag) > parse(env!("CARGO_PKG_VERSION"))).then(|| tag.trim_start_matches('v').to_owned()))
}
