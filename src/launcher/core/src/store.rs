use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::files::{safe_name, write_atomic};
use crate::model::{Game, Instance, Settings};

/// Stockage local : un dossier par environnement, décrit par son `instance.json`.
#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.root.join("instances").join(id)
    }
    /// Dossier vu par le jeu : mods, configurations et sauvegardes propres à l'environnement.
    pub fn game_dir(&self, id: &str) -> PathBuf {
        self.instance_dir(id).join("game")
    }

    pub fn load(&self, id: &str) -> Result<Instance> {
        safe_name(id)?;
        let raw = fs::read(self.instance_dir(id).join("instance.json")).context(tr!("Environnement introuvable"))?;
        serde_json::from_slice(&raw).context(tr!("Le fichier instance.json de cet environnement est illisible"))
    }

    pub fn save(&self, instance: &Instance) -> Result<()> {
        write_atomic(&self.instance_dir(&instance.id).join("instance.json"), &serde_json::to_vec_pretty(instance)?)
    }

    pub fn list(&self) -> Vec<Instance> {
        let Ok(entries) = fs::read_dir(self.root.join("instances")) else { return vec![] };
        let mut all: Vec<Instance> =
            entries.flatten().filter_map(|e| self.load(e.file_name().to_str()?).ok()).collect();
        all.sort_by_key(|i| std::cmp::Reverse(i.last_played.unwrap_or(i.created_at)));
        all
    }

    pub fn settings(&self) -> Settings {
        let raw = fs::read(self.root.join("settings.json")).ok();
        let mut settings: Settings = raw.and_then(|r| serde_json::from_slice(&r).ok()).unwrap_or_default();
        if let Some(dir) = settings.schedule_dir.take() {
            if let Some(game) = Game::from_id("schedule1") {
                settings.game_dirs.entry(game).or_insert(dir);
            }
        }
        settings
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        write_atomic(&self.root.join("settings.json"), &serde_json::to_vec_pretty(settings)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reprend_le_dossier_choisi_dans_une_ancienne_version() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_path_buf());
        fs::write(tmp.path().join("settings.json"), r#"{ "schedule_dir": "D:/Jeux/Schedule I" }"#).unwrap();
        let settings = store.settings();
        assert_eq!(settings.game_dirs[&Game::from_id("schedule1").unwrap()], "D:/Jeux/Schedule I");
        store.save_settings(&settings).unwrap();
        assert_eq!(store.settings().game_dirs, settings.game_dirs);
    }
}
