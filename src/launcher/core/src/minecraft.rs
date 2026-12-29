use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::files::write_atomic;
use crate::model::Instance;
use crate::net::Net;

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// Le launcher de Mojang et celui du Microsoft Store lisent chacun leur propre fichier.
const PROFILE_FILES: [&str; 2] = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"];
const STORE_FAMILY: &str = "Microsoft.4297127D64EC6_8wekyb3d8bbwe";

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestVersion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}

/// Versions stables, de la plus récente à la plus ancienne.
pub async fn releases(net: &Net) -> Result<Vec<ManifestVersion>> {
    let manifest: Manifest = net.json(MANIFEST).await?;
    Ok(manifest.versions.into_iter().filter(|v| v.kind == "release").collect())
}

/// Version majeure de Java demandée par cette version du jeu.
pub async fn java_major(net: &Net, version: &str) -> Result<u32> {
    let all = releases(net).await?;
    let v = all.iter().find(|v| v.id == version).with_context(|| format!("Minecraft {version} est introuvable"))?;
    let meta: Value = net.json(&v.url).await?;
    Ok(meta["javaVersion"]["majorVersion"].as_u64().unwrap_or(8) as u32)
}

/// L'icône officielle du jeu (le bloc d'herbe), sur les serveurs de Mojang.
pub async fn icon_url(net: &Net) -> Result<String> {
    let latest = releases(net).await?.into_iter().next().context("Aucune version de Minecraft")?;
    let meta: Value = net.json(&latest.url).await?;
    let index: Value = net.json(meta["assetIndex"]["url"].as_str().context("Ressources de Minecraft introuvables")?).await?;
    let hash = index["objects"]["icons/icon_256x256.png"]["hash"].as_str().filter(|h| h.len() == 40).context("Icône de Minecraft introuvable")?;
    Ok(format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2]))
}

pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(".minecraft"))
}

fn profile_key(inst: &Instance) -> String {
    format!("mz-{}", inst.id)
}

/// Ajoute ou met à jour le profil de l'environnement dans le launcher officiel.
/// `lastUsed` décide du profil présélectionné à l'ouverture. Les réglages changés par le joueur sont gardés.
pub fn upsert_profile(mc_dir: &Path, inst: &Instance, game_dir: &Path) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    edit_profiles(mc_dir, |profiles| {
        let entry = profiles.entry(profile_key(inst)).or_insert_with(|| {
            json!({
                "created": now,
                "icon": "Crafting_Table",
                "javaArgs": "-Xmx4G -XX:+UseG1GC",
                "type": "custom",
            })
        });
        entry["name"] = json!(inst.name);
        entry["lastUsed"] = json!(now);
        entry["lastVersionId"] = json!(inst.version_id);
        entry["gameDir"] = json!(game_dir);
    })
}

pub fn remove_profile(mc_dir: &Path, inst: &Instance) -> Result<()> {
    if !PROFILE_FILES.iter().any(|f| mc_dir.join(f).exists()) {
        return Ok(());
    }
    edit_profiles(mc_dir, |profiles| {
        profiles.shift_remove(&profile_key(inst));
    })
}

fn edit_profiles(mc_dir: &Path, edit: impl Fn(&mut serde_json::Map<String, Value>)) -> Result<()> {
    for name in PROFILE_FILES {
        let path = mc_dir.join(name);
        let mut doc = match std::fs::read(&path) {
            // Un fichier illisible n'est jamais écrasé : il contient les profils du joueur.
            Ok(raw) => serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))
                .with_context(|| format!("{} est illisible", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({ "profiles": {}, "settings": {}, "version": 3 }),
            Err(e) => return Err(e).with_context(|| format!("Lecture de {} impossible", path.display())),
        };
        let root = doc.as_object_mut().with_context(|| format!("{} est illisible", path.display()))?;
        let profiles = root.entry("profiles").or_insert_with(|| json!({}));
        edit(profiles.as_object_mut().with_context(|| format!("{} est illisible", path.display()))?);
        write_atomic(&path, &serde_json::to_vec_pretty(&doc)?)?;
    }
    Ok(())
}

enum Official {
    Exe(PathBuf),
    Store,
}

fn official() -> Option<Official> {
    let program_files = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_default();
    let exes = [
        program_files.join("Minecraft Launcher").join("MinecraftLauncher.exe"),
        PathBuf::from("C:\\XboxGames\\Minecraft Launcher\\Content\\Minecraft.exe"),
    ];
    if let Some(exe) = exes.into_iter().find(|p| p.is_file()) {
        return Some(Official::Exe(exe));
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    local.join("Packages").join(STORE_FAMILY).is_dir().then_some(Official::Store)
}

pub fn launcher_found() -> bool {
    official().is_some()
}

pub fn open_launcher() -> Result<()> {
    let mut cmd = match official().context("Le launcher officiel de Minecraft n'est pas installé")? {
        Official::Exe(exe) => std::process::Command::new(exe),
        Official::Store => {
            let mut c = std::process::Command::new("explorer.exe");
            c.arg(format!("shell:AppsFolder\\{STORE_FAMILY}!Minecraft"));
            c
        }
    };
    cmd.spawn().context("Le launcher officiel n'a pas pu s'ouvrir")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Game, Loader};

    fn instance() -> Instance {
        Instance {
            id: "abc".into(),
            name: "Technique".into(),
            game: Game::MINECRAFT,
            loader: Loader::Fabric,
            loader_version: "0.20.1".into(),
            game_version: "1.21.1".into(),
            version_id: Some("fabric-loader-0.20.1-1.21.1".into()),
            backend: None,
            created_at: chrono::Utc::now(),
            last_played: None,
            mods: vec![],
        }
    }

    #[test]
    fn les_autres_profils_sont_gardes() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("launcher_profiles.json");
        std::fs::write(&file, r#"{"profiles":{"perso":{"name":"Perso"}},"settings":{"keepLauncherOpen":true},"version":3}"#).unwrap();
        let inst = instance();
        upsert_profile(tmp.path(), &inst, Path::new("/jeu")).unwrap();

        let read = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
        let mut doc = read();
        assert_eq!(doc["profiles"]["perso"]["name"], "Perso");
        assert_eq!(doc["settings"]["keepLauncherOpen"], true);
        assert_eq!(doc["profiles"]["mz-abc"]["lastVersionId"], "fabric-loader-0.20.1-1.21.1");

        // La mémoire choisie par le joueur survit au lancement suivant.
        doc["profiles"]["mz-abc"]["javaArgs"] = json!("-Xmx8G");
        std::fs::write(&file, doc.to_string()).unwrap();
        upsert_profile(tmp.path(), &inst, Path::new("/jeu")).unwrap();
        assert_eq!(read()["profiles"]["mz-abc"]["javaArgs"], "-Xmx8G");

        remove_profile(tmp.path(), &inst).unwrap();
        assert!(read()["profiles"].get("mz-abc").is_none());
        assert_eq!(read()["profiles"]["perso"]["name"], "Perso");
    }

    #[test]
    fn un_fichier_illisible_n_est_pas_ecrase() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("launcher_profiles.json");
        std::fs::write(&file, "{ cassé").unwrap();
        assert!(upsert_profile(tmp.path(), &instance(), Path::new("/jeu")).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ cassé");
    }
}
