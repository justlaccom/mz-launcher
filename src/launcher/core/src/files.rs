use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

/// Écrit un fichier sans jamais laisser une version à moitié écrite.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut name = path.file_name().context(tr!("Nom de fichier vide"))?.to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path).with_context(|| tr!("Écriture de {0} impossible", path.display()))
}

/// Lien dur vers `src`, ou copie si les deux dossiers sont sur des disques différents.
pub fn link_or_copy(src: &Path, dest: &Path) -> Result<()> {
    if dest.symlink_metadata().is_ok() {
        fs::remove_file(dest).with_context(|| tr!("{0} est utilisé. Ferme le jeu et réessaie", dest.display()))?;
    }
    if fs::hard_link(src, dest).is_err() {
        fs::copy(src, dest).with_context(|| tr!("Copie de {0} impossible", src.display()))?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    junction::create(target, link)
}
#[cfg(not(windows))]
pub fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
pub fn is_dir_link(path: &Path) -> bool {
    junction::exists(path).unwrap_or(false)
}
#[cfg(not(windows))]
pub fn is_dir_link(path: &Path) -> bool {
    path.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// Retire le lien lui-même, jamais le contenu du dossier visé.
pub fn unlink_dir(link: &Path) -> io::Result<()> {
    if cfg!(windows) {
        fs::remove_dir(link)
    } else {
        fs::remove_file(link)
    }
}

/// Supprime un environnement. Les liens vers le jeu sont retirés d'abord ; s'il en reste un, on s'arrête.
pub fn remove_tree(root: &Path) -> Result<()> {
    if !root.exists() {
        return Ok(());
    }
    for dir in [root.to_path_buf(), root.join("game")] {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if is_dir_link(&entry.path()) {
                unlink_dir(&entry.path())?;
                if entry.path().symlink_metadata().is_ok() {
                    bail!(tr!("Le lien {0} n'a pas pu être retiré, suppression annulée", entry.path().display()));
                }
            }
        }
    }
    fs::remove_dir_all(root).with_context(|| tr!("Suppression de {0} impossible. Ferme le jeu et réessaie", root.display()))
}

/// Fusionne `from` dans `to` ; les fichiers déjà présents avec la même taille sont conservés.
pub fn merge_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            merge_tree(&entry.path(), &dest)?;
        } else {
            let same = dest.metadata().is_ok_and(|m| entry.metadata().is_ok_and(|e| e.len() == m.len()));
            if !same {
                fs::copy(entry.path(), &dest).with_context(|| tr!("Copie vers {0} impossible", dest.display()))?;
            }
        }
    }
    Ok(())
}

pub fn unzip(archive: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).context(tr!("Archive illisible"))?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = safe_rel(entry.name()) else { bail!(tr!("Archive refusée : chemin interdit « {0} »", entry.name())) };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out)?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            io::copy(&mut entry, &mut fs::File::create(&out)?)?;
        }
    }
    Ok(())
}

/// Chemin relatif sûr : pas de racine, de lettre de lecteur, de flux NTFS ni de « .. ».
pub fn safe_rel(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    if name.starts_with(['/', '\\']) {
        return None;
    }
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return None,
            p if p.contains(':') || p.contains('\0') => return None,
            p => out.push(p),
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Nom de fichier seul, sans dossier.
pub fn safe_name(name: &str) -> Result<&str> {
    match safe_rel(name) {
        Some(p) if p.components().count() == 1 && !name.contains(['/', '\\']) => Ok(name),
        _ => bail!(tr!("Nom de fichier refusé : « {0} »", name)),
    }
}

pub fn with_disabled(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".disabled");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemins_dangereux_refuses() {
        for bad in ["../x", "a/../../x", "/etc/x", "\\x", "C:\\x", "a/b:c", "", "."] {
            assert!(safe_rel(bad).is_none(), "{bad}");
        }
        assert_eq!(safe_rel("Mods\\a.dll").unwrap(), Path::new("Mods").join("a.dll"));
        assert!(safe_name("a/b.jar").is_err());
        assert!(safe_name("Sodium 1.0+mc.jar").is_ok());
    }

    #[test]
    fn supprimer_un_environnement_preserve_le_jeu() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("steam/Schedule I_Data");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("level0"), b"jeu").unwrap();
        fs::write(tmp.path().join("steam/UnityPlayer.dll"), b"dll").unwrap();
        let game = tmp.path().join("env/game");
        fs::create_dir_all(&game).unwrap();
        link_dir(&data, &game.join("Schedule I_Data")).unwrap();
        link_or_copy(&tmp.path().join("steam/UnityPlayer.dll"), &game.join("UnityPlayer.dll")).unwrap();
        assert!(game.join("Schedule I_Data/level0").exists());

        remove_tree(&tmp.path().join("env")).unwrap();
        assert!(!tmp.path().join("env").exists());
        assert_eq!(fs::read(data.join("level0")).unwrap(), b"jeu");
        assert_eq!(fs::read(tmp.path().join("steam/UnityPlayer.dll")).unwrap(), b"dll");
    }
}
