//! Retour en arrière : l'état des mods d'un environnement, gardé avant chaque changement.
//!
//! Les fichiers sont copiés dans `history/blobs`, rangés par empreinte : une version inchangée d'un mod n'est gardée
//! qu'une fois, et rien n'est partagé avec le dossier du jeu, que des mods peuvent réécrire.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::files::{safe_name, safe_rel, with_disabled, write_atomic};
use crate::model::InstalledMod;

const KEEP: usize = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub date: DateTime<Utc>,
    pub mods: Vec<InstalledMod>,
    /// Chemin dans le dossier du jeu (avec « .disabled » s'il y est) et empreinte du contenu.
    pub files: BTreeMap<String, String>,
}

fn folder(instance: &Path) -> PathBuf {
    instance.join("history")
}

/// Du plus récent au plus ancien.
pub fn list(instance: &Path) -> Vec<Snapshot> {
    let Ok(entries) = fs::read_dir(folder(instance)) else { return vec![] };
    let mut all: Vec<Snapshot> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok())
        .collect();
    all.sort_by(|a, b| b.id.cmp(&a.id));
    all
}

fn hash(path: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Garde l'état actuel. Un même état n'apparaît qu'une fois, à sa date la plus récente.
pub fn save(instance: &Path, mods: &[InstalledMod]) -> Result<()> {
    let game = instance.join("game");
    let blobs = folder(instance).join("blobs");
    fs::create_dir_all(&blobs)?;
    let mut files = BTreeMap::new();
    for f in mods.iter().flat_map(|m| &m.files) {
        let Some(rel) = safe_rel(f) else { continue };
        let on = game.join(&rel);
        let off = with_disabled(&on);
        for (path, name) in [(on, f.clone()), (off, format!("{f}.disabled"))] {
            if !path.is_file() {
                continue;
            }
            let digest = hash(&path).with_context(|| format!("Lecture de {} impossible", path.display()))?;
            let blob = blobs.join(&digest);
            if !blob.is_file() {
                // Copie puis renommage : une copie interrompue ne passe pas pour complète.
                let part = blobs.join(format!("{digest}.tmp"));
                fs::copy(&path, &part).with_context(|| format!("Sauvegarde de {f} impossible"))?;
                fs::rename(&part, &blob)?;
            }
            files.insert(name, digest);
        }
    }

    let previous = list(instance);
    let same = |s: &&Snapshot| s.files == files && serde_json::to_value(&s.mods).ok() == serde_json::to_value(mods).ok();
    for twin in previous.iter().filter(same) {
        fs::remove_file(folder(instance).join(format!("{}.json", twin.id)))?;
    }
    // L'identifiant suit l'heure, et reste croissant même pour deux sauvegardes dans la même milliseconde.
    let date = Utc::now();
    let last = previous.first().and_then(|s| s.id.parse::<i64>().ok()).unwrap_or(0);
    let id = format!("{:015}", date.timestamp_millis().max(last + 1));
    let snapshot = Snapshot { id: id.clone(), date, mods: mods.to_vec(), files };
    write_atomic(&folder(instance).join(format!("{id}.json")), &serde_json::to_vec(&snapshot)?)
}

/// Lit un état et vérifie que tous ses fichiers sont là, avant que quoi que ce soit ne soit effacé.
pub fn load(instance: &Path, id: &str) -> Result<Snapshot> {
    let raw = fs::read(folder(instance).join(format!("{}.json", safe_name(id)?))).context("Cet état n'existe plus")?;
    let snapshot: Snapshot = serde_json::from_slice(&raw).context("Cet état est illisible")?;
    for (name, digest) in &snapshot.files {
        if safe_rel(name).is_none() || !folder(instance).join("blobs").join(safe_name(digest)?).is_file() {
            bail!("La copie de « {name} » a disparu : ce retour en arrière n'est pas possible");
        }
    }
    Ok(snapshot)
}

/// Remet les fichiers d'un état dans le dossier du jeu.
pub fn put_back(instance: &Path, snapshot: &Snapshot) -> Result<()> {
    let game = instance.join("game");
    let blobs = folder(instance).join("blobs");
    for (name, digest) in &snapshot.files {
        let rel = safe_rel(name).context("Chemin refusé")?;
        let out = game.join(&rel);
        // Jamais les deux à la fois : « mod.dll » et « mod.dll.disabled ».
        let other = match name.strip_suffix(".disabled") {
            Some(on) => game.join(safe_rel(on).context("Chemin refusé")?),
            None => with_disabled(&out),
        };
        if other.is_file() {
            fs::remove_file(&other)?;
        }
        if out.is_file() {
            fs::remove_file(&out)?;
        }
        fs::create_dir_all(out.parent().unwrap_or(&game))?;
        fs::copy(blobs.join(digest), &out).with_context(|| format!("Impossible de remettre {name}. Ferme le jeu et réessaie"))?;
    }
    Ok(())
}

/// Ne garde que les derniers états, et les copies qu'ils utilisent.
pub fn prune(instance: &Path) -> Result<()> {
    let all = list(instance);
    for old in all.iter().skip(KEEP) {
        fs::remove_file(folder(instance).join(format!("{}.json", old.id)))?;
    }
    let used: HashSet<&String> = all.iter().take(KEEP).flat_map(|s| s.files.values()).collect();
    let Ok(entries) = fs::read_dir(folder(instance).join("blobs")) else { return Ok(()) };
    for entry in entries.flatten() {
        if !entry.file_name().into_string().is_ok_and(|n| used.contains(&n)) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}
