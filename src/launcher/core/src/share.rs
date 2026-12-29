//! Fichier de partage d'un environnement : le jeu, le chargeur et la liste des mods, sans aucun fichier de mod.

use std::path::Path;

use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::files::write_atomic;
use crate::model::{Game, InstalledMod, Instance, Loader, Source};

const FORMAT: u32 = 1;
/// Mille mods tiennent dans quelques centaines de Ko.
const MAX_SIZE: u64 = 2 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
pub struct Share {
    mz_launcher: u32,
    pub name: String,
    pub game: Game,
    pub loader: Loader,
    pub loader_version: String,
    #[serde(default)]
    pub game_version: String,
    pub mods: Vec<SharedMod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedMod {
    pub source: Source,
    pub key: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    #[serde(default)]
    pub auto: bool,
}

impl Share {
    /// Les mods ajoutés à la main n'ont pas d'adresse de téléchargement : ils ne peuvent pas être partagés ainsi.
    pub fn of(inst: &Instance) -> Self {
        let shared = |m: &InstalledMod| SharedMod {
            source: m.source,
            key: m.key.clone(),
            name: m.name.clone(),
            version: m.version.clone(),
            enabled: m.enabled,
            auto: m.auto,
        };
        Self {
            mz_launcher: FORMAT,
            name: inst.name.clone(),
            game: inst.game,
            loader: inst.loader,
            loader_version: inst.loader_version.clone(),
            game_version: inst.game_version.clone(),
            mods: inst.mods.iter().filter(|m| m.source != Source::Local).map(shared).collect(),
        }
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }

    pub fn read(path: &Path) -> Result<Self> {
        ensure!(path.metadata().context("Fichier introuvable")?.len() <= MAX_SIZE, "Ce fichier n'est pas un environnement partagé");
        Self::parse(&std::fs::read(path)?)
    }

    /// Le fichier vient de quelqu'un d'autre : ses valeurs servent à composer des adresses et des noms de fichiers.
    /// Seule la version d'un mod Modrinth est libre, car elle est simplement comparée à celles du catalogue.
    fn parse(data: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Header {
            mz_launcher: u32,
        }
        let unreadable = |_| anyhow!("Ce fichier n'est pas un environnement partagé par Mz Launcher");
        let header: Header = serde_json::from_slice(data).map_err(unreadable)?;
        if header.mz_launcher > FORMAT {
            bail!("Ce fichier vient d'une version plus récente de Mz Launcher. Mets l'application à jour pour l'ouvrir.");
        }
        let share: Self = serde_json::from_slice(data).map_err(unreadable)?;
        let source = if share.game == Game::MINECRAFT { Source::Modrinth } else { Source::Thunderstore };
        let valid = plain(&share.loader_version)
            && (share.game_version.is_empty() || plain(&share.game_version))
            && share.mods.iter().all(|m| m.source == source && plain(&m.key) && (source == Source::Modrinth || plain(&m.version)));
        ensure!(valid, "Ce fichier contient des valeurs refusées");
        Ok(share)
    }
}

/// Identifiant ou numéro de version sans rien qui puisse changer une adresse ou un chemin.
fn plain(s: &str) -> bool {
    (1..=128).contains(&s.len()) && !s.contains("..") && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn file(change: impl FnOnce(&mut Value)) -> Vec<u8> {
        let mut v = json!({
            "mz_launcher": 1, "name": "Entre amis", "game": "repo", "loader": "bepinex", "loader_version": "5.4.2305",
            "mods": [{ "source": "thunderstore", "key": "Zehs-REPOLib", "name": "REPOLib", "version": "4.5.3", "enabled": true }],
        });
        change(&mut v);
        v.to_string().into_bytes()
    }

    #[test]
    fn un_fichier_valide_est_lu() {
        let share = Share::parse(&file(|_| {})).unwrap();
        assert_eq!((share.name.as_str(), share.mods.len(), share.mods[0].auto), ("Entre amis", 1, false));
    }

    #[test]
    fn les_valeurs_dangereuses_sont_refusees() {
        for bad in ["../x", "a/b", "a\\b", "1.0?x=1", "a#b", "%2e%2e", "C:x", "", "a\nb"] {
            assert!(Share::parse(&file(|v| v["loader_version"] = json!(bad))).is_err(), "{bad:?}");
            assert!(Share::parse(&file(|v| v["mods"][0]["key"] = json!(bad))).is_err(), "{bad:?}");
            assert!(Share::parse(&file(|v| v["mods"][0]["version"] = json!(bad))).is_err(), "{bad:?}");
        }
        assert!(Share::parse(&file(|v| v["mods"][0]["source"] = json!("local"))).is_err());
        assert!(Share::parse(&file(|v| v["mods"][0]["source"] = json!("modrinth"))).is_err());
        assert!(Share::parse(b"PK").is_err());
    }

    #[test]
    fn un_format_plus_recent_demande_une_mise_a_jour() {
        let e = Share::parse(&file(|v| v["mz_launcher"] = json!(2))).unwrap_err().to_string();
        assert!(e.contains("plus récente"), "{e}");
    }
}
