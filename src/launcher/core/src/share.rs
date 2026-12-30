//! Fichier de partage d'un environnement : le jeu, le chargeur et la liste des mods, sans aucun fichier de mod.

use std::path::Path;

use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::files::write_atomic;
use crate::model::{Game, InstalledMod, Instance, Loader, Source};

/// 2 : des mods GameBanana, que les versions plus anciennes ne savent pas installer.
const FORMAT: u32 = 2;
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
    /// Installé malgré un avertissement de compatibilité.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forced: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

impl Share {
    /// Les mods ajoutés à la main n'ont pas d'adresse de téléchargement : ils ne peuvent pas être partagés ainsi.
    pub fn of(inst: &Instance) -> Self {
        let shared = |m: &InstalledMod| SharedMod {
            source: m.source,
            key: m.key.clone(),
            name: m.name.clone(),
            // Pour GameBanana, c'est le fichier choisi qui désigne la version.
            version: m.file.map_or_else(|| m.version.clone(), |f| f.to_string()),
            enabled: m.enabled,
            auto: m.auto,
            forced: m.warning.is_some(),
            pinned: m.pinned,
        };
        let gamebanana = inst.mods.iter().any(|m| m.source == Source::GameBanana);
        Self {
            mz_launcher: if gamebanana { FORMAT } else { 1 },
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
        ensure!(path.metadata().context(tr!("Fichier introuvable"))?.len() <= MAX_SIZE, tr!("Ce fichier n'est pas un environnement partagé"));
        Self::parse(&std::fs::read(path)?)
    }

    /// Le fichier vient de quelqu'un d'autre : ses valeurs servent à composer des adresses et des noms de fichiers.
    /// Seule la version d'un mod Modrinth est libre, car elle est simplement comparée à celles du catalogue.
    fn parse(data: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Header {
            mz_launcher: u32,
        }
        let unreadable = |_| anyhow!(tr!("Ce fichier n'est pas un environnement partagé par Mz Launcher"));
        let header: Header = serde_json::from_slice(data).map_err(unreadable)?;
        if header.mz_launcher > FORMAT {
            bail!(tr!("Ce fichier vient d'une version plus récente de Mz Launcher. Mets l'application à jour pour l'ouvrir."));
        }
        let share: Self = serde_json::from_slice(data).map_err(unreadable)?;
        let game = crate::unity::game(share.game);
        let allowed = |m: &SharedMod| match m.source {
            Source::Modrinth => game.is_none() && plain(&m.key),
            Source::Thunderstore => game.is_some() && plain(&m.key) && plain(&m.version),
            Source::GameBanana => {
                game.is_some_and(|g| g.gamebanana.is_some()) && crate::gamebanana::parse_key(&m.key).is_some() && m.version.parse::<u64>().is_ok()
            }
            Source::Local => false,
        };
        let valid = plain(&share.loader_version) && (share.game_version.is_empty() || plain(&share.game_version)) && share.mods.iter().all(allowed);
        ensure!(valid, tr!("Ce fichier contient des valeurs refusées"));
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
        let e = Share::parse(&file(|v| v["mz_launcher"] = json!(3))).unwrap_err().to_string();
        assert!(e.contains("plus récente"), "{e}");
    }

    #[test]
    fn les_mods_gamebanana_ne_passent_que_pour_un_jeu_qui_en_a() {
        let change = |game: &'static str| {
            file(move |v| {
                v["mz_launcher"] = json!(2);
                v["game"] = json!(game);
                v["mods"] = json!([{ "source": "gamebanana", "key": "gamebanana.12", "name": "Perso", "version": "34", "enabled": true }]);
            })
        };
        assert!(Share::parse(&change("bomb-rush-cyberfunk")).is_ok());
        assert!(Share::parse(&change("peak")).is_err());
        assert!(Share::parse(&file(|v| v["mods"][0] = json!({ "source": "gamebanana", "key": "Zehs-REPOLib", "name": "x", "version": "34", "enabled": true }))).is_err());
    }
}
