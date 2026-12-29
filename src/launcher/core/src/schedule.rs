use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::files::{is_dir_link, link_dir, link_or_copy, unlink_dir};
use crate::model::Backend;

pub const APP_ID: u32 = 3164500;
pub const EXE: &str = "Schedule I.exe";
const DATA_DIR: &str = "Schedule I_Data";
/// Seuls ces éléments viennent de Steam : tout mod déjà présent dans le dossier du jeu est ignoré.
const FILES: [&str; 5] = [EXE, "UnityPlayer.dll", "GameAssembly.dll", "baselib.dll", "UnityCrashHandler64.exe"];
const DIRS: [&str; 3] = [DATA_DIR, "MonoBleedingEdge", "D3D12"];
const MOD_DIRS: [&str; 4] = ["Mods", "Plugins", "UserLibs", "UserData"];

pub fn is_game_dir(dir: &Path) -> bool {
    dir.join(EXE).is_file() && dir.join(DATA_DIR).is_dir()
}

pub fn backend(game: &Path) -> Backend {
    if game.join("GameAssembly.dll").is_file() {
        Backend::Il2cpp
    } else {
        Backend::Mono
    }
}

/// Reflète le jeu installé dans l'environnement, sans rien écrire dans le dossier de Steam.
/// Appelé avant chaque lancement pour suivre les mises à jour du jeu.
pub fn mirror(steam_game: &Path, dest: &Path) -> Result<()> {
    if !is_game_dir(steam_game) {
        bail!("Schedule I est introuvable dans {}", steam_game.display());
    }
    fs::create_dir_all(dest)?;
    for name in FILES {
        let (src, out) = (steam_game.join(name), dest.join(name));
        if src.is_file() {
            link_or_copy(&src, &out)?;
        } else if out.exists() {
            fs::remove_file(&out)?;
        }
    }
    for name in DIRS {
        let (src, link) = (steam_game.join(name), dest.join(name));
        if is_dir_link(&link) {
            unlink_dir(&link)?;
        } else if link.exists() {
            bail!("{} n'est pas un lien vers le jeu. Recrée cet environnement.", link.display());
        }
        if src.is_dir() {
            link_dir(&src, &link).with_context(|| format!("Lien vers {} impossible", src.display()))?;
        }
    }
    for name in MOD_DIRS {
        fs::create_dir_all(dest.join(name))?;
    }
    // Sans ce fichier, le jeu se referme pour redémarrer depuis Steam, donc sans les mods.
    fs::write(dest.join("steam_appid.txt"), APP_ID.to_string())?;
    Ok(())
}

/// Installe MelonLoader depuis son paquet Thunderstore : la DLL d'amorçage et le dossier `MelonLoader`.
pub fn install_melonloader(archive: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).context("Archive de MelonLoader illisible")?;
    let mut proxy = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = crate::files::safe_rel(entry.name()) else { bail!("Archive de MelonLoader refusée") };
        let at_root = rel.components().count() == 1;
        let is_proxy = at_root && rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"));
        if entry.is_dir() || !(is_proxy || rel.starts_with("MelonLoader")) {
            continue;
        }
        proxy |= is_proxy;
        let out = dest.join(rel);
        fs::create_dir_all(out.parent().unwrap_or(dest))?;
        std::io::copy(&mut entry, &mut fs::File::create(&out)?)?;
    }
    if !proxy {
        bail!("Cette version de MelonLoader n'a pas le format attendu");
    }
    Ok(())
}

pub fn spawn(game: &Path) -> Result<tokio::process::Child> {
    let exe: PathBuf = game.join(EXE);
    tokio::process::Command::new(&exe)
        .current_dir(game)
        .env("SteamAppId", APP_ID.to_string())
        .env("SteamGameId", APP_ID.to_string())
        .spawn()
        .context("Schedule I n'a pas pu démarrer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_miroir_ignore_les_mods_deja_installes() {
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("steam");
        for d in [DATA_DIR, "Mods", "MelonLoader"] {
            fs::create_dir_all(steam.join(d)).unwrap();
        }
        for f in [EXE, "GameAssembly.dll", "UnityPlayer.dll", "version.dll", "Mods/Autre.dll"] {
            fs::write(steam.join(f), b"v1").unwrap();
        }
        let env = tmp.path().join("env");
        mirror(&steam, &env).unwrap();
        assert!(env.join("Schedule I_Data").is_dir());
        assert!(!env.join("version.dll").exists());
        assert!(!env.join("Mods/Autre.dll").exists());
        assert_eq!(backend(&env), Backend::Il2cpp);

        // Mise à jour Steam (fichier remplacé), puis passage à la branche Mono.
        fs::remove_file(steam.join("UnityPlayer.dll")).unwrap();
        fs::write(steam.join("UnityPlayer.dll"), b"v2").unwrap();
        fs::remove_file(steam.join("GameAssembly.dll")).unwrap();
        fs::create_dir_all(steam.join("MonoBleedingEdge")).unwrap();
        mirror(&steam, &env).unwrap();
        assert_eq!(fs::read(env.join("UnityPlayer.dll")).unwrap(), b"v2");
        assert_eq!(backend(&env), Backend::Mono);
        assert!(env.join("MonoBleedingEdge").is_dir());
        assert_eq!(fs::read(steam.join("version.dll")).unwrap(), b"v1");
    }
}
