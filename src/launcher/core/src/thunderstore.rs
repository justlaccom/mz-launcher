use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::files::write_atomic;
use crate::model::{Backend, SearchItem, SearchPage, Sort};
use crate::net::Net;

const INDEX: &str = "https://thunderstore.io/c/schedule-i/api/v1/package-listing-index/";
const MAX_AGE: Duration = Duration::from_secs(3600);
pub const MELONLOADER: &str = "LavaGang-MelonLoader";
/// Paquets du catalogue qui ne sont pas des mods à installer dans un environnement.
const HIDDEN: [&str; 3] = [MELONLOADER, "ebkr-r2modman", "Kesomannen-GaleModManager"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub package_url: String,
    pub date_updated: String,
    #[serde(default)]
    pub is_deprecated: bool,
    #[serde(default)]
    pub has_nsfw_content: bool,
    #[serde(default)]
    pub categories: Vec<String>,
    /// De la plus récente à la plus ancienne.
    pub versions: Vec<Version>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub version_number: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub download_url: String,
    #[serde(default)]
    pub downloads: u64,
}

impl Package {
    pub fn title(&self) -> String {
        self.name.replace('_', " ")
    }
    pub fn latest(&self) -> &Version {
        &self.versions[0]
    }
    fn downloads(&self) -> u64 {
        self.versions.iter().map(|v| v.downloads).sum()
    }
    /// Le paquet n'est publié que pour l'autre moteur du jeu.
    pub fn other_backend(&self, backend: Backend) -> bool {
        let has = |c: &str| self.categories.iter().any(|x| x.eq_ignore_ascii_case(c));
        match backend {
            Backend::Il2cpp => has("Mono") && !has("IL2CPP"),
            Backend::Mono => has("IL2CPP") && !has("Mono"),
        }
    }
    fn installable(&self) -> bool {
        !self.is_deprecated
            && !self.has_nsfw_content
            && !HIDDEN.contains(&self.full_name.as_str())
            && !self.latest().dependencies.iter().any(|d| d.starts_with("BepInEx-"))
    }
}

pub type Catalog = Arc<Vec<Package>>;

pub async fn catalog(net: &Net, cache_dir: &Path) -> Result<Catalog> {
    let path = cache_dir.join("thunderstore-schedule-i.json");
    let fresh = path
        .metadata()
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < MAX_AGE));
    if fresh {
        if let Ok(list) = read_cache(&path) {
            return Ok(Arc::new(list));
        }
    }
    match fetch(net).await {
        Ok(list) => {
            write_atomic(&path, &serde_json::to_vec(&list)?)?;
            Ok(Arc::new(list))
        }
        // Hors ligne, un catalogue un peu ancien vaut mieux qu'un écran vide.
        Err(e) => read_cache(&path).map(Arc::new).map_err(|_| e),
    }
}

fn read_cache(path: &Path) -> Result<Vec<Package>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

async fn fetch(net: &Net) -> Result<Vec<Package>> {
    let chunks: Vec<String> = serde_json::from_slice(&gunzip(net.bytes(INDEX).await?)?)?;
    let mut all: Vec<Package> = vec![];
    for url in chunks {
        let part: Vec<Package> =
            serde_json::from_slice(&gunzip(net.bytes(&url).await?)?).context("Catalogue Thunderstore illisible")?;
        all.extend(part.into_iter().filter(|p| !p.versions.is_empty()));
    }
    Ok(all)
}

fn gunzip(data: Vec<u8>) -> Result<Vec<u8>> {
    if !data.starts_with(&[0x1f, 0x8b]) {
        return Ok(data);
    }
    let mut out = vec![];
    flate2::read::GzDecoder::new(data.as_slice()).read_to_end(&mut out)?;
    Ok(out)
}

pub fn find<'a>(catalog: &'a [Package], key: &str) -> Option<&'a Package> {
    catalog.iter().find(|p| p.full_name == key)
}

/// « Auteur-Nom-1.2.3 » → « Auteur-Nom ».
pub fn dep_key(dep: &str) -> &str {
    dep.rsplit_once('-').map_or(dep, |(key, _)| key)
}

pub fn search(catalog: &[Package], query: &str, sort: Sort, offset: usize, limit: usize, backend: Backend) -> SearchPage {
    let words: Vec<String> = query.to_lowercase().split([' ', '_', '-']).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    let mut hits: Vec<(&Package, bool)> = catalog
        .iter()
        .filter(|p| p.installable())
        // En parcourant, seuls les mods utilisables ici ; une recherche par nom montre tout, avec un avertissement.
        .filter(|p| !words.is_empty() || !p.other_backend(backend))
        .filter_map(|p| {
            let title = p.title().to_lowercase();
            let compact = title.replace(' ', "");
            let rest = format!("{} {}", p.owner, p.latest().description).to_lowercase();
            let in_title = |w: &String| title.contains(w) || compact.contains(w);
            words.iter().all(|w| in_title(w) || rest.contains(w)).then(|| (p, words.iter().all(in_title)))
        })
        .collect();
    match sort {
        Sort::Updated => hits.sort_by(|a, b| b.0.date_updated.cmp(&a.0.date_updated)),
        Sort::Downloads => hits.sort_by_key(|(p, _)| std::cmp::Reverse(p.downloads())),
        Sort::Relevance => hits.sort_by_key(|(p, title)| std::cmp::Reverse((*title, p.downloads()))),
    }
    let items = hits
        .iter()
        .skip(offset)
        .take(limit)
        .map(|(p, _)| SearchItem {
            key: p.full_name.clone(),
            name: p.title(),
            author: p.owner.clone(),
            description: p.latest().description.clone(),
            icon: Some(p.latest().icon.clone()).filter(|i| !i.is_empty()),
            downloads: p.downloads(),
            updated: p.date_updated.clone(),
            url: p.package_url.clone(),
            other_backend: p.other_backend(backend),
        })
        .collect();
    SearchPage { total: hits.len() as u64, items }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Fichier géré par le launcher.
    Owned,
    /// Réglage : posé à la première installation, puis laissé au joueur.
    Config,
}

/// Décide où va chaque fichier d'une archive de mod. Les auteurs n'ont pas tous la même arborescence.
pub fn layout(names: &[String], backend: Backend) -> Result<Vec<(usize, PathBuf, Target)>, String> {
    let is_dll = |n: &str| n.to_lowercase().ends_with(".dll");
    let dlls: Vec<&String> = names.iter().filter(|n| is_dll(n)).collect();
    if !dlls.is_empty() && dlls.iter().all(|n| n.to_lowercase().contains("bepinex")) {
        return Err("Ce mod demande BepInEx, alors que cet environnement utilise MelonLoader.".into());
    }
    let has_match = dlls.iter().any(|n| variant(n) != Some(other(backend)));

    let mut out = vec![];
    for (i, name) in names.iter().enumerate() {
        let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
        let Some((file, dirs)) = parts.split_last() else { continue };
        if name.ends_with(['/', '\\']) || (dirs.is_empty() && is_metadata(file)) {
            continue;
        }
        if dirs.iter().any(|d| ["fomod", "bepinex", "melonloader", "__macosx"].contains(&d.to_lowercase().as_str())) {
            continue;
        }
        if is_dll(file) && (file.to_lowercase().contains("bepinex") || (has_match && variant(name) == Some(other(backend)))) {
            continue;
        }
        let known = dirs.iter().enumerate().find_map(|(at, d)| canonical(d).map(|c| (at, c)));
        let (root, sub) = match known {
            Some((at, root)) => (root, &dirs[at + 1..]),
            // Hors d'un dossier connu, MelonLoader ne verrait pas une DLL placée plus bas que « Mods ».
            None if is_dll(file) => ("Mods", &dirs[..0]),
            None => ("Mods", dirs),
        };
        let in_variant_dir = is_dll(file) && sub.iter().any(|d| is_variant_dir(d));
        let mut dest = PathBuf::from(root);
        if !in_variant_dir {
            dest.extend(sub);
        }
        dest.push(file);
        out.push((i, dest, if root == "UserData" { Target::Config } else { Target::Owned }));
    }
    if out.is_empty() {
        return Err("Cette archive ne contient aucun fichier de mod reconnu.".into());
    }
    Ok(out)
}

fn canonical(dir: &str) -> Option<&'static str> {
    ["Mods", "Plugins", "UserLibs", "UserData"].into_iter().find(|k| k.eq_ignore_ascii_case(dir))
}

fn is_metadata(file: &str) -> bool {
    let f = file.to_lowercase();
    f == "icon.png" || f == "manifest.json" || ["readme", "changelog", "license"].iter().any(|p| f.starts_with(p))
}

fn is_variant_dir(dir: &str) -> bool {
    dir.eq_ignore_ascii_case("mono") || dir.eq_ignore_ascii_case("il2cpp")
}

fn other(backend: Backend) -> Backend {
    match backend {
        Backend::Il2cpp => Backend::Mono,
        Backend::Mono => Backend::Il2cpp,
    }
}

/// Moteur visé d'après le chemin. « Mono » doit être un mot entier : « Monopoly.dll » n'en fait pas partie.
fn variant(path: &str) -> Option<Backend> {
    if path.to_lowercase().contains("il2cpp") {
        return Some(Backend::Il2cpp);
    }
    let bytes = path.as_bytes();
    path.match_indices("Mono").chain(path.match_indices("mono")).chain(path.match_indices("MONO")).find_map(|(at, w)| {
        let after = bytes.get(at + w.len()).is_none_or(|b| !b.is_ascii_lowercase());
        let before = w != "mono" || at == 0 || !bytes[at - 1].is_ascii_alphabetic();
        (after && before).then_some(Backend::Mono)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str], backend: Backend) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
        layout(&names, backend)
            .unwrap()
            .into_iter()
            .map(|(_, p, _)| p.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn dll_a_la_racine() {
        assert_eq!(paths(&["icon.png", "README.md", "SimpleMinimap.dll"], Backend::Il2cpp), ["Mods/SimpleMinimap.dll"]);
    }

    #[test]
    fn garde_la_bonne_variante() {
        let files = ["fomod/info.xml", "CustomStack-IL2CPP.dll", "CustomStack-Mono.dll"];
        assert_eq!(paths(&files, Backend::Il2cpp), ["Mods/CustomStack-IL2CPP.dll"]);
        assert_eq!(paths(&files, Backend::Mono), ["Mods/CustomStack-Mono.dll"]);
        let dirs = ["Mods/StackLimitPlus/Mono/S.dll", "Mods/StackLimitPlus/Il2Cpp/S.dll"];
        assert_eq!(paths(&dirs, Backend::Il2cpp), ["Mods/S.dll"]);
    }

    #[test]
    fn s1api() {
        let files = [
            "Mods/S1API.Mono.BepInEx.dll",
            "Mods/S1API.Mono.MelonLoader.dll",
            "Mods/S1API.Il2Cpp.MelonLoader.dll",
            "Plugins/S1APILoader.BepInEx.dll",
            "Plugins/S1APILoader.MelonLoader.dll",
        ];
        assert_eq!(
            paths(&files, Backend::Il2cpp),
            ["Mods/S1API.Il2Cpp.MelonLoader.dll", "Plugins/S1APILoader.MelonLoader.dll"]
        );
    }

    #[test]
    fn dossiers_imbriques_et_configurations() {
        assert_eq!(
            paths(&["Pack/mods/A.dll", "Pack/userdata/a.cfg", "Silkroad/Icon.png"], Backend::Il2cpp),
            ["Mods/A.dll", "UserData/a.cfg", "Mods/Silkroad/Icon.png"]
        );
        let names = vec!["UserData/a.cfg".to_string()];
        assert_eq!(layout(&names, Backend::Mono).unwrap()[0].2, Target::Config);
    }

    #[test]
    fn bepinex_refuse_et_variantes_reconnues() {
        assert!(layout(&["BepInEx/plugins/X.dll".to_string()], Backend::Mono).is_err());
        assert_eq!(variant("Monopoly.dll"), None);
        assert_eq!(variant("MoreGunsMono.dll"), Some(Backend::Mono));
        assert_eq!(variant("Section97-Mono-1.3.0.dll"), Some(Backend::Mono));
        // Une seule variante publiée : on l'installe quand même.
        assert_eq!(paths(&["AutoRestockMono.dll"], Backend::Il2cpp), ["Mods/AutoRestockMono.dll"]);
    }

    fn package(name: &str, categories: &[&str]) -> Package {
        serde_json::from_value(serde_json::json!({
            "name": name, "full_name": format!("A-{name}"), "owner": "A", "package_url": "", "date_updated": "",
            "categories": categories,
            "versions": [{ "version_number": "1.0.0", "download_url": "", "downloads": 1 }],
        }))
        .unwrap()
    }

    #[test]
    fn recherche() {
        let list = [package("S1API_Forked", &["Mono", "IL2CPP"]), package("Vieux_Mod", &["Mono"]), package("r2modman", &[])];
        let keys = |q: &str| -> Vec<String> {
            search(&list, q, Sort::Relevance, 0, 10, Backend::Il2cpp).items.into_iter().map(|i| i.key).collect()
        };
        assert_eq!(keys("s1api_forked"), ["A-S1API_Forked"]);
        assert_eq!(keys("vieux"), ["A-Vieux_Mod"]);
        assert!(!keys("").contains(&"A-Vieux_Mod".to_string()));
    }

    #[test]
    fn cle_de_dependance() {
        assert_eq!(dep_key("ifBars-S1API_Forked-3.0.1"), "ifBars-S1API_Forked");
    }
}
