//! Versions et installation des chargeurs de mods de Minecraft.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::Value;

use crate::files::{merge_tree, write_atomic};
use crate::java;
use crate::minecraft;
use crate::model::{step, Loader, OnProgress};
use crate::net::{Checksum, Net};

const FABRIC: &str = "https://meta.fabricmc.net/v2";
const QUILT: &str = "https://meta.quiltmc.org/v3";
const NEOFORGE: &str = "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";
const FORGE: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";

#[derive(Deserialize)]
struct GameVersion {
    version: String,
}
#[derive(Deserialize)]
struct NeoVersions {
    versions: Vec<String>,
}
#[derive(Deserialize)]
struct Promos {
    promos: HashMap<String, String>,
}

/// Versions stables de Minecraft que ce chargeur prend en charge, de la plus récente à la plus ancienne.
pub async fn game_versions(net: &Net, loader: Loader) -> Result<Vec<String>> {
    let releases = minecraft::releases(net).await?;
    let supported: Vec<String> = match loader {
        Loader::Fabric | Loader::Quilt => {
            let base = if loader == Loader::Fabric { FABRIC } else { QUILT };
            let list: Vec<GameVersion> = net.json(&format!("{base}/versions/game")).await?;
            list.into_iter().map(|v| v.version).collect()
        }
        Loader::NeoForge => {
            let list: NeoVersions = net.json(NEOFORGE).await?;
            list.versions.iter().filter_map(|v| neoforge_game(v)).collect()
        }
        Loader::Forge => {
            let list: Promos = net.json(FORGE).await?;
            list.promos.keys().filter_map(|k| k.rsplit_once('-').map(|(v, _)| v.to_owned())).collect()
        }
        Loader::MelonLoader | Loader::BepInEx => bail!(tr!("{0} ne concerne pas Minecraft", loader.name())),
    };
    let mut out: Vec<String> = releases.into_iter().map(|v| v.id).filter(|id| supported.contains(id)).collect();
    if loader == Loader::Forge {
        // Les installateurs antérieurs ne savent pas s'exécuter sans fenêtre.
        if let Some(at) = out.iter().position(|v| v == FORGE_OLDEST) {
            out.truncate(at + 1);
        }
    }
    Ok(out)
}

const FORGE_OLDEST: &str = "1.12.2";

/// « 21.1.99 » → « 1.21.1 », « 26.4.1.7-beta » → « 26.4.1 ». Les versions d'essai de Mojang sont ignorées.
fn neoforge_game(version: &str) -> Option<String> {
    let base = version.strip_suffix("-beta").unwrap_or(version);
    let n: Vec<u32> = base.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    match n[..] {
        [major, 0, _] if major >= 20 => Some(format!("1.{major}")),
        [major, minor, _] if major >= 20 => Some(format!("1.{major}.{minor}")),
        [year, drop, 0, _] => Some(format!("{year}.{drop}")),
        [year, drop, fix, _] => Some(format!("{year}.{drop}.{fix}")),
        _ => None,
    }
}

/// Version conseillée du chargeur pour cette version du jeu.
pub async fn recommended(net: &Net, loader: Loader, game: &str) -> Result<String> {
    let none = || tr!("{0} n'est pas disponible pour Minecraft {1}", loader.name(), game);
    match loader {
        Loader::Fabric | Loader::Quilt => {
            let base = if loader == Loader::Fabric { FABRIC } else { QUILT };
            let list: Vec<Value> = net.json(&format!("{base}/versions/loader/{game}")).await?;
            let versions: Vec<&str> = list.iter().filter_map(|v| v["loader"]["version"].as_str()).collect();
            // Quilt annonce parfois une version avant d'en publier le profil : on prend la plus récente qui en a un.
            let mut failure = None;
            for v in by_preference(&versions).into_iter().take(3) {
                match net.json::<Value>(&format!("{base}/versions/loader/{game}/{v}/profile/json")).await {
                    Ok(_) => return Ok(v.to_owned()),
                    Err(e) => failure = failure.or(Some(e)),
                }
            }
            Err(failure.unwrap_or_else(|| anyhow::anyhow!(none())))
        }
        Loader::NeoForge => {
            let list: NeoVersions = net.json(NEOFORGE).await?;
            let mine: Vec<&String> =
                list.versions.iter().filter(|v| neoforge_game(v).as_deref() == Some(game)).collect();
            let stable = mine.iter().rev().find(|v| !v.ends_with("-beta")).or(mine.last());
            stable.map(|v| v.to_string()).with_context(none)
        }
        Loader::Forge => {
            let list: Promos = net.json(FORGE).await?;
            let get = |channel: &str| list.promos.get(&format!("{game}-{channel}")).cloned();
            get("recommended").or_else(|| get("latest")).with_context(none)
        }
        Loader::MelonLoader | Loader::BepInEx => bail!(tr!("{0} ne concerne pas Minecraft", loader.name())),
    }
}

/// Les versions stables d'abord, de la plus élevée à la plus basse, puis les versions d'essai.
/// L'API de Quilt ne trie pas ses réponses : on ne peut pas se fier à leur ordre.
fn by_preference<'a>(versions: &[&'a str]) -> Vec<&'a str> {
    let numbers = |v: &str| -> Vec<u32> { v.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect() };
    let mut sorted = versions.to_vec();
    sorted.sort_by_key(|v| std::cmp::Reverse((!v.contains('-'), numbers(v))));
    sorted
}

/// Installe le chargeur dans le dossier de Minecraft et renvoie l'identifiant de version à lancer.
pub async fn install(
    net: &Net,
    root: &Path,
    mc_dir: &Path,
    loader: Loader,
    game: &str,
    version: &str,
    on: OnProgress<'_>,
) -> Result<String> {
    match loader {
        Loader::Fabric | Loader::Quilt => {
            step(on, tr!("Installation de {0}", loader.name()));
            let base = if loader == Loader::Fabric { FABRIC } else { QUILT };
            let profile: Value = net.json(&format!("{base}/versions/loader/{game}/{version}/profile/json")).await?;
            let id = profile["id"].as_str().context(tr!("Profil de chargeur invalide"))?.to_owned();
            crate::files::safe_name(&id)?;
            write_atomic(
                &mc_dir.join("versions").join(&id).join(format!("{id}.json")),
                &serde_json::to_vec_pretty(&profile)?,
            )?;
            Ok(id)
        }
        Loader::NeoForge => {
            let url = format!(
                "https://maven.neoforged.net/releases/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar"
            );
            run_installer(net, root, mc_dir, "NeoForge", &url, game, on).await
        }
        Loader::Forge => {
            let full = format!("{game}-{version}");
            let url = format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar");
            run_installer(net, root, mc_dir, "Forge", &url, game, on).await
        }
        Loader::MelonLoader | Loader::BepInEx => bail!(tr!("{0} ne concerne pas Minecraft", loader.name())),
    }
}

/// Exécute l'installateur officiel dans un dossier à part, puis fusionne le résultat.
/// Les profils existants du launcher officiel ne sont donc jamais touchés par l'installateur.
async fn run_installer(
    net: &Net,
    root: &Path,
    mc_dir: &Path,
    name: &str,
    url: &str,
    game: &str,
    on: OnProgress<'_>,
) -> Result<String> {
    let sha1 = String::from_utf8(net.bytes(&format!("{url}.sha1")).await?)?;
    let java = java::ensure(net, root, minecraft::java_major(net, game).await?, on).await?;
    let work = root.join("cache").join(format!("install-{}", uuid::Uuid::new_v4().simple()));
    let result = async {
        let jar = work.join("installer.jar");
        net.download(url, &jar, &Checksum::Sha1(sha1.trim().to_owned()), name, on).await?;
        let target = work.join("minecraft");
        write_atomic(&target.join("launcher_profiles.json"), br#"{"profiles":{}}"#)?;

        step(on, tr!("Installation de {0}, une à deux minutes", name));
        let mut cmd = tokio::process::Command::new(&java);
        cmd.arg("-Djava.awt.headless=true").arg("-jar").arg(&jar).arg("--installClient").arg(&target);
        cmd.current_dir(&work).stdin(std::process::Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let out = tokio::time::timeout(std::time::Duration::from_secs(900), cmd.output())
            .await
            .with_context(|| tr!("L'installation de {0} a pris trop de temps", name))?
            .context(tr!("Java n'a pas pu démarrer"))?;
        let id = installed_version(&target);
        if !out.status.success() || id.is_none() {
            let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = text.lines().rev().filter(|l| !l.trim().is_empty()).take(3).collect();
            bail!(tr!("L'installateur de {0} a échoué : {1}", name, tail.into_iter().rev().collect::<Vec<_>>().join(" / ")));
        }
        for dir in ["libraries", "versions"] {
            let (from, to) = (target.join(dir), mc_dir.join(dir));
            if from.is_dir() {
                tokio::task::spawn_blocking(move || merge_tree(&from, &to)).await??;
            }
        }
        id.context(tr!("Version installée introuvable"))
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    result
}

/// La version ajoutée par l'installateur est la seule qui hérite d'une version officielle.
fn installed_version(target: &Path) -> Option<String> {
    std::fs::read_dir(target.join("versions")).ok()?.flatten().find_map(|e| {
        let id = e.file_name().into_string().ok()?;
        let meta: Value = serde_json::from_slice(&std::fs::read(e.path().join(format!("{id}.json"))).ok()?).ok()?;
        meta.get("inheritsFrom").is_some().then_some(id)
    })
}

#[cfg(test)]
mod tests {
    use super::{by_preference, neoforge_game};

    #[test]
    fn version_la_plus_recente_meme_dans_le_desordre() {
        assert_eq!(
            by_preference(&["0.20.0-beta.9", "0.24.0", "0.9.1", "0.30.0", "0.31.0-beta.10"]),
            ["0.30.0", "0.24.0", "0.9.1", "0.31.0-beta.10", "0.20.0-beta.9"]
        );
        assert_eq!(by_preference(&["0.31.0-beta.9", "0.31.0-beta.10"]), ["0.31.0-beta.10", "0.31.0-beta.9"]);
        assert!(by_preference(&[]).is_empty());
    }

    #[test]
    fn versions_neoforge() {
        for (neo, game) in [
            ("21.1.99", Some("1.21.1")),
            ("21.0.10-beta", Some("1.21")),
            ("20.2.88", Some("1.20.2")),
            ("26.4.1.7-beta", Some("26.4.1")),
            ("26.4.0.34-beta", Some("26.4")),
            ("0.25w14craftmine.3-beta", None),
            ("26.1.0.0-alpha.1+snapshot-1", None),
        ] {
            assert_eq!(neoforge_game(neo).as_deref(), game, "{neo}");
        }
    }
}
