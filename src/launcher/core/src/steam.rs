use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};

/// Extrait les valeurs d'une clé d'un fichier VDF de Steam (`"clé"  "valeur"`).
fn vdf_values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(5, '"');
            let (_, k, _, v) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            k.eq_ignore_ascii_case(key).then(|| v.replace("\\\\", "\\"))
        })
        .collect()
}

#[cfg(windows)]
fn steam_key() -> Option<winreg::RegKey> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()
}

pub fn steam_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        steam_key()?.get_value::<String, _>("SteamPath").ok().map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Bibliothèques Steam de ce PC. Vide si Steam n'est pas installé.
pub fn libraries() -> Vec<PathBuf> {
    steam_dir().map(|dir| libraries_of(&dir)).unwrap_or_default()
}

fn libraries_of(steam: &Path) -> Vec<PathBuf> {
    let mut all = vec![steam.to_path_buf()];
    if let Ok(text) = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) {
        all.extend(vdf_values(&text, "path").into_iter().map(PathBuf::from));
    }
    all
}

/// Dossier d'un jeu, s'il est installé dans une de ces bibliothèques.
pub fn find_game(libraries: &[PathBuf], app_id: u32) -> Option<PathBuf> {
    libraries.iter().find_map(|lib| {
        let apps = lib.join("steamapps");
        let manifest = std::fs::read_to_string(apps.join(format!("appmanifest_{app_id}.acf"))).ok()?;
        let dir = apps.join("common").join(vdf_values(&manifest, "installdir").first()?);
        dir.is_dir().then_some(dir)
    })
}

#[cfg(windows)]
fn signed_in() -> bool {
    steam_key()
        .and_then(|k| k.open_subkey("ActiveProcess").ok())
        .and_then(|k| k.get_value::<u32, _>("ActiveUser").ok())
        .is_some_and(|user| user != 0)
}
#[cfg(not(windows))]
fn signed_in() -> bool {
    false
}

/// Le jeu a besoin de Steam ouvert et connecté : on le démarre si nécessaire.
pub async fn ensure_running() -> Result<()> {
    if signed_in() {
        return Ok(());
    }
    let exe = steam_dir().context(tr!("Steam n'est pas installé"))?.join("steam.exe");
    tokio::process::Command::new(exe).arg("-silent").spawn().context(tr!("Impossible de démarrer Steam"))?;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if signed_in() {
            return Ok(());
        }
    }
    bail!(tr!("Steam n'est pas connecté. Connecte-toi dans Steam, puis relance le jeu."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouve_le_jeu_dans_une_autre_bibliotheque() {
        let tmp = tempfile::tempdir().unwrap();
        let (steam, lib) = (tmp.path().join("steam"), tmp.path().join("lib"));
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        std::fs::create_dir_all(lib.join("steamapps/common/Schedule I")).unwrap();
        let escaped = lib.display().to_string().replace('\\', "\\\\");
        std::fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t}}\n}}"),
        )
        .unwrap();
        std::fs::write(lib.join("steamapps/appmanifest_3164500.acf"), "\t\"installdir\"\t\t\"Schedule I\"\n").unwrap();
        assert_eq!(find_game(&libraries_of(&steam), 3164500), Some(lib.join("steamapps/common/Schedule I")));
        assert_eq!(find_game(&libraries_of(&steam), 1), None);
    }
}
