//! Vérification de bout en bout contre les vrais catalogues.
//! Usage : e2e <dossier de travail vide> <scénario>
//! Scénarios : l'identifiant d'un jeu Steam (avec un faux dossier de jeu), fabric, quilt, neoforge, forge:<version de Minecraft>,
//! ou jeux:<n>/<total> : le chargeur et un mod de chaque jeu Steam, par tranche.

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use mz_core::model::*;
use futures_util::{stream, StreamExt};
use mz_core::unity::{self, UnityGame};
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
    if name == "jeux" {
        return every_game(&root, game_version).await;
    }
    let (game, loader) = match name {
        "fabric" => (Game::MINECRAFT, Loader::Fabric),
        "quilt" => (Game::MINECRAFT, Loader::Quilt),
        "neoforge" => (Game::MINECRAFT, Loader::NeoForge),
        "forge" => (Game::MINECRAFT, Loader::Forge),
        id => {
            let def = unity::games().iter().find(|g| g.id == id).context("scénario inconnu")?;
            (def.game(), def.loader)
        }
    };
    let mut version = game_version.to_owned();
    if game == Game::MINECRAFT {
        let all = l.minecraft_versions(loader).await?;
        println!("{} versions, de {} à {}", all.len(), all[0], all[all.len() - 1]);
        if version.is_empty() {
            version = all[0].clone();
        }
    }
    if let Some(def) = unity::game(game) {
        fake_game(&l, def, &root.join("steam"), false)?;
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
        l.search(&inst.id, "", Kind::Mod, Sort::Downloads, 0, true).await?.items.into_iter().take(5).map(|i| i.key).collect();
    let queries: &[&str] = match loader {
        Loader::MelonLoader => &["S1API_Forked", "CustomStack"],
        Loader::BepInEx => &["modpack"],
        _ => &["mod menu", "jei"],
    };
    for q in queries {
        let page = l.search(&inst.id, q, Kind::Mod, Sort::Relevance, 0, true).await?;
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

/// Un faux dossier de jeu suffit : on vérifie l'installation, pas le lancement.
fn fake_game(l: &Launcher, def: &UnityGame, dir: &Path, il2cpp: bool) -> Result<()> {
    std::fs::create_dir_all(dir.join(format!("{}_Data", def.exe.trim_end_matches(".exe"))))?;
    std::fs::write(dir.join(def.exe), b"")?;
    if il2cpp {
        std::fs::write(dir.join("GameAssembly.dll"), b"")?;
    }
    l.set_game_dir(def.game(), Some(dir.to_owned()))
}

async fn every_game(root: &Path, slice: &str) -> Result<()> {
    let (n, total) = slice.split_once('/').context("tranche attendue : n/total")?;
    let (n, total): (usize, usize) = (n.parse()?, total.parse()?);
    let games: Vec<&UnityGame> = unity::games().iter().skip(n).step_by(total).collect();
    let results: Vec<bool> = stream::iter(&games)
        .map(|def| async move {
            let done = one_game(&root.join(def.id), def).await;
            match &done {
                Ok(text) => println!("OK {} : {text}", def.id),
                Err(e) => println!("! {} : {e:#}", def.id),
            }
            done.is_ok()
        })
        .buffer_unordered(5)
        .collect()
        .await;
    let ok = results.iter().filter(|r| **r).count();
    println!("{ok} sur {}", games.len());
    ensure!(ok == games.len(), "des jeux échouent");
    Ok(())
}

async fn one_game(root: &Path, def: &UnityGame) -> Result<String> {
    let l = Launcher::new(root.join("data"), root.join("minecraft"))?;
    let il2cpp = def.package.contains("IL2CPP") || ["v-rising", "among-us", "core-keeper", "lost-skies", "crab-game", "schedule1"].contains(&def.id);
    let steam = root.join("steam");
    fake_game(&l, def, &steam, il2cpp)?;
    let before = files(&steam)?;
    let new = NewInstance { name: "Essai".into(), game: def.game(), loader: def.loader, game_version: String::new(), loader_version: String::new() };
    let inst = l.create(new, &|_| {}).await?;
    let dir = l.store().game_dir(&inst.id);

    // Tout ce que le chargeur ira chercher au démarrage du jeu doit être là.
    let mut version = format!("{} {}", def.package, inst.loader_version);
    if def.loader == Loader::BepInEx {
        let ini = std::fs::read_to_string(dir.join("doorstop_config.ini"))?;
        let mut target = false;
        for line in ini.lines().filter(|l| !l.trim_start().starts_with(['#', ';'])) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim().to_lowercase().replace('_', ""), value.trim());
            if key == "enabled" {
                ensure!(value.eq_ignore_ascii_case("true"), "chargeur désactivé");
            }
            if ["targetassembly", "coreclrpath", "corlibdir", "configdir", "dllsearchpathoverride"].contains(&key.as_str()) && !value.is_empty() {
                ensure!(dir.join(value.replace('\\', "/")).exists(), "{key} : {value} est absent");
                target |= key == "targetassembly";
            }
        }
        ensure!(target, "le chargeur ne vise aucun fichier");
        let core = dir.join("BepInEx/core");
        let for_il2cpp = core.join("BepInEx.Unity.IL2CPP.dll").exists() || core.join("BepInEx.IL2CPP.dll").exists();
        ensure!(for_il2cpp == il2cpp, "chargeur IL2CPP : {for_il2cpp}, attendu : {il2cpp}");
        if for_il2cpp {
            version += " (IL2CPP)";
        }
    }

    // Le mod le plus téléchargé qui s'installe et contient du code. Un pack entier serait inutilement long.
    let page = l.search(&inst.id, "", Kind::Mod, Sort::Downloads, 0, true).await?;
    let (mut tried, mut installed) = (vec![], None);
    for item in page.items.iter().filter(|i| !i.name.to_lowercase().contains("pack")).take(6) {
        match l.install(&inst.id, &item.key, Kind::Mod, &|_| {}).await {
            Ok(done) => {
                let state = l.open(&inst.id).await?;
                let m = state.mods.iter().find(|m| m.key == item.key).context("mod absent après installation")?;
                ensure!(m.files.iter().all(|f| dir.join(f).is_file()), "fichiers absents");
                if m.files.iter().any(|f| f.to_lowercase().ends_with(".dll")) {
                    // Un mod compilé pour l'autre moteur ne se chargerait pas.
                    let code: Vec<Vec<u8>> = m.files.iter().filter(|f| f.ends_with(".dll")).map(|f| std::fs::read(dir.join(f))).collect::<Result<_, _>>()?;
                    let has = |word: &str| code.iter().any(|c| c.windows(word.len()).any(|w| w == word.as_bytes()));
                    let other = def.loader == Loader::BepInEx && !il2cpp && (has("BepInEx.Unity.IL2CPP") || has("Il2CppInterop")) && !has("BaseUnityPlugin");
                    let old = def.loader == Loader::BepInEx && il2cpp && has("BaseUnityPlugin") && !has("BasePlugin");
                    installed = Some(format!("{} {} ({} en tout){}", m.name, m.version, done.names.len(), if other || old { " MOTEUR ?" } else { "" }));
                    break;
                }
            }
            Err(e) => tried.push(format!("{} : {e:#}", item.key)),
        }
    }
    let installed = installed.with_context(|| format!("aucun mod sur {} : {tried:?}", page.total))?;
    while let Some(m) = l.open(&inst.id).await?.mods.first() {
        l.remove(&inst.id, &m.key).await?;
    }
    l.delete(&inst.id).await?;
    ensure!(files(&steam)? == before, "le dossier du jeu a changé");
    Ok(format!("{version} ; {installed}{}", if tried.is_empty() { String::new() } else { format!(" ; refusés : {tried:?}") }))
}

/// Contenu d'un dossier, pour vérifier que rien n'y a bougé.
fn files(dir: &Path) -> Result<Vec<(PathBuf, u64)>> {
    let mut all = vec![];
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            all.extend(files(&path)?);
        }
        all.push((path.clone(), path.metadata()?.len()));
    }
    all.sort();
    Ok(all)
}
