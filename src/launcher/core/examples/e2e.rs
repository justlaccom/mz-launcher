//! Vérification de bout en bout contre les vrais catalogues.
//! Usage : e2e <dossier de travail vide> <scénario>
//! Scénarios : schedule, lethalcompany, repo, peak, valheim, contentwarning (avec un faux dossier de jeu), fabric, quilt, neoforge, forge:<version de Minecraft>

use std::path::PathBuf;

use anyhow::{bail, ensure, Context, Result};
use mz_core::model::*;
use mz_core::{unity, Launcher};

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
        "lethalcompany" => (Game::LethalCompany, Loader::BepInEx),
        "repo" => (Game::Repo, Loader::BepInEx),
        "peak" => (Game::Peak, Loader::BepInEx),
        "valheim" => (Game::Valheim, Loader::BepInEx),
        "contentwarning" => (Game::ContentWarning, Loader::BepInEx),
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
    if let Some(def) = unity::game(game) {
        // Un faux dossier de jeu suffit : on vérifie l'installation, pas le lancement.
        let dir = root.join("steam");
        let data = dir.join(format!("{}_Data", def.exe.trim_end_matches(".exe")));
        std::fs::create_dir_all(data)?;
        std::fs::write(dir.join(def.exe), b"")?;
        l.set_game_dir(game, Some(dir))?;
        println!("{} versions de {}", l.loader_versions(game).await?.len(), loader.name());
    }
    let new = NewInstance { name: format!("Test {scenario}"), game, loader, game_version: version, loader_version: String::new() };
    let inst = l.create(new, &on).await?;
    println!("créé : {} {} {:?}", inst.game_version, inst.loader_version, inst.version_id);
    if let Some(id) = &inst.version_id {
        ensure!(mc.join("versions").join(id).join(format!("{id}.json")).is_file(), "version absente");
        ensure!(std::fs::read_to_string(mc.join("launcher_profiles.json"))?.contains(&inst.id), "profil absent");
    }

    if loader == Loader::Fabric {
        ensure!(inst.mods.len() == 1 && inst.mods[0].name == "Fabric API" && !inst.mods[0].auto, "Fabric API absente");
    }

    // Les mods les plus téléchargés, une recherche par nom, et un pack pour les jeux BepInEx.
    let mut keys: Vec<String> =
        l.search(&inst.id, "", Kind::Mod, Sort::Downloads, 0).await?.items.into_iter().take(5).map(|i| i.key).collect();
    let queries: &[&str] = match loader {
        Loader::MelonLoader => &["S1API_Forked", "CustomStack"],
        Loader::BepInEx => &["modpack"],
        _ => &["mod menu", "jei"],
    };
    for q in queries {
        let page = l.search(&inst.id, q, Kind::Mod, Sort::Relevance, 0).await?;
        println!("« {q} » : {} résultats", page.total);
        keys.extend(page.items.first().map(|i| i.key.clone()));
    }
    for key in keys {
        let start = std::time::Instant::now();
        match l.install(&inst.id, &key, Kind::Mod, &|_| {}).await {
            Ok(done) => println!("+ {key} : {} installés en {} s, absents {:?}", done.names.len(), start.elapsed().as_secs(), done.missing),
            Err(e) => println!("! {key} : {e:#}"),
        }
    }
    let state = l.open(&inst.id).await?;
    for m in &state.mods {
        println!("  {} {} auto={} {} fichiers, {:?}", m.name, m.version, m.auto, m.files.len(), m.files.iter().find(|f| f.ends_with(".dll") || f.ends_with(".jar")));
    }
    println!("mises à jour : {}", l.updates(&inst.id).await?.len());
    println!("dossier : {}", l.store().game_dir(&inst.id).display());

    // Partage : le fichier doit redonner les mêmes mods, dans les mêmes versions et le même état.
    if let Some(m) = state.mods.last() {
        l.set_enabled(&inst.id, &m.key, false).await?;
    }
    let file = root.join("partage.mz");
    ensure!(l.share(&inst.id, &file).await?.is_empty(), "mods laissés de côté");
    let copy = l.import_share(&file, "Copie", &|_| {}).await?;
    println!("partage : {} mods, absents {:?}, changés {:?}", copy.instance.mods.len(), copy.missing, copy.changed);
    let list = |i: &Instance| {
        let mut all: Vec<_> = i.mods.iter().map(|m| (m.key.clone(), m.version.clone(), m.enabled, m.auto, m.files.clone())).collect();
        all.sort();
        all
    };
    ensure!(list(&l.open(&copy.instance.id).await?) == list(&l.open(&inst.id).await?), "la copie est différente");
    ensure!(copy.instance.loader_version == inst.loader_version, "autre version du chargeur");
    l.delete(&copy.instance.id).await?;

    let mods = l.store().game_dir(&inst.id).join(if loader == Loader::BepInEx { "BepInEx/plugins" } else if loader == Loader::MelonLoader { "Mods" } else { "mods" });
    while let Some(m) = l.open(&inst.id).await?.mods.first() {
        l.set_enabled(&inst.id, &m.key, false).await?;
        l.remove(&inst.id, &m.key).await?;
    }
    ensure!(std::fs::read_dir(&mods)?.next().is_none(), "des fichiers restent dans {}", mods.display());
    l.delete(&inst.id).await?;
    println!("OK {scenario}");
    Ok(())
}
