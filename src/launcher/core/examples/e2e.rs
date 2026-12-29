//! Vérification de bout en bout contre les vrais catalogues.
//! Usage : e2e <dossier de travail vide> <scénario>
//! Scénarios : schedule, fabric, quilt, neoforge, forge:<version de Minecraft>

use std::path::PathBuf;

use anyhow::{bail, ensure, Context, Result};
use mz_core::model::*;
use mz_core::Launcher;

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().context("dossier manquant")?);
    let scenario = args.next().context("scénario manquant")?;
    let mc = root.join("minecraft");
    let l = Launcher::new(root.join("data"), mc.clone())?;
    let on = |p: Progress| {
        if p.ratio.is_none() {
            println!("  {}", p.label)
        }
    };
    let (name, game_version) = scenario.split_once(':').unwrap_or((&scenario, ""));
    let (game, loader) = match name {
        "schedule" => (Game::Schedule1, Loader::MelonLoader),
        "fabric" => (Game::Minecraft, Loader::Fabric),
        "quilt" => (Game::Minecraft, Loader::Quilt),
        "neoforge" => (Game::Minecraft, Loader::NeoForge),
        "forge" => (Game::Minecraft, Loader::Forge),
        _ => bail!("scénario inconnu"),
    };
    let mut version = game_version.to_owned();
    if game == Game::Minecraft {
        let all = l.minecraft_versions(loader).await?;
        println!("{} versions, de {} à {}", all.len(), all[0], all[all.len() - 1]);
        if version.is_empty() {
            version = all[0].clone();
        }
    }
    let new = NewInstance { name: format!("Test {scenario}"), game, loader, game_version: version, loader_version: String::new() };
    let inst = l.create(new, &on).await?;
    println!("créé : {} {} {:?}", inst.game_version, inst.loader_version, inst.version_id);
    if let Some(id) = &inst.version_id {
        ensure!(mc.join("versions").join(id).join(format!("{id}.json")).is_file(), "version absente");
        ensure!(std::fs::read_to_string(mc.join("launcher_profiles.json"))?.contains(&inst.id), "profil absent");
    }

    let queries: &[&str] = if game == Game::Schedule1 { &["S1API_Forked", "CustomStack", "SimpleMinimap"] } else { &["mod menu", "jei"] };
    for q in queries {
        let page = l.search(&inst.id, q, Kind::Mod, Sort::Relevance, 0).await?;
        let Some(first) = page.items.first() else {
            println!("« {q} » : aucun résultat");
            continue;
        };
        match l.install(&inst.id, &first.key, Kind::Mod, &|_| {}).await {
            Ok(done) => println!("« {q} » ({} résultats) : {done:?}", page.total),
            Err(e) => println!("« {q} » : {e:#}"),
        }
    }
    let state = l.open(&inst.id).await?;
    for m in &state.mods {
        println!("  {} {} auto={} {:?}", m.name, m.version, m.auto, m.files);
    }
    println!("mises à jour : {}", l.updates(&inst.id).await?.len());
    println!("dossier : {}", l.store().game_dir(&inst.id).display());
    println!("OK {scenario}");
    Ok(())
}
