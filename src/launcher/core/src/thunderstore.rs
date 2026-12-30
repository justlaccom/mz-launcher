use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use futures_util::{stream, StreamExt, TryStreamExt};
use serde::{Deserialize, Serialize};

use crate::files::write_atomic;
use crate::model::{Backend, Loader, SearchItem, SearchPage, Sort};
use crate::net::Net;

const MAX_AGE: Duration = Duration::from_secs(3 * 3600);
/// Autres gestionnaires de mods : ils sont au catalogue, mais n'ont rien à faire dans un environnement.
const HIDDEN: [&str; 2] = ["ebkr-r2modman", "Kesomannen-GaleModManager"];

/// Paquet du catalogue, réduit à ce qui sert : celui de Lethal Company pèse 350 Mo dans sa forme d'origine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub package_url: String,
    pub date_updated: String,
    pub is_deprecated: bool,
    pub has_nsfw_content: bool,
    pub categories: Vec<String>,
    pub downloads: u64,
    pub latest: Version,
    /// Tous les numéros de version, du plus récent au plus ancien.
    pub versions: Vec<String>,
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
}

/// Forme publiée par Thunderstore.
#[derive(Deserialize)]
struct RawPackage {
    name: String,
    full_name: String,
    owner: String,
    package_url: String,
    date_updated: String,
    #[serde(default)]
    is_deprecated: bool,
    #[serde(default)]
    has_nsfw_content: bool,
    #[serde(default)]
    categories: Vec<String>,
    versions: Vec<RawVersion>,
}

#[derive(Deserialize)]
struct RawVersion {
    version_number: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    downloads: u64,
}

impl RawPackage {
    fn compact(self) -> Option<Package> {
        let downloads = self.versions.iter().map(|v| v.downloads).sum();
        let versions = self.versions.iter().map(|v| v.version_number.clone()).collect();
        let last = self.versions.into_iter().next()?;
        Some(Package {
            latest: Version {
                version_number: last.version_number,
                description: last.description,
                icon: last.icon,
                dependencies: last.dependencies,
            },
            name: self.name,
            full_name: self.full_name,
            owner: self.owner,
            package_url: self.package_url,
            date_updated: self.date_updated,
            is_deprecated: self.is_deprecated,
            has_nsfw_content: self.has_nsfw_content,
            categories: self.categories,
            downloads,
            versions,
        })
    }
}

/// Chargeur que ce paquet installe. BepInEx a un paquet par jeu, et les mods en citent parfois un autre.
pub fn loader_of(key: &str) -> Option<Loader> {
    // Deux jeux ont un BepInEx nommé autrement.
    if ["xiaoye97-BepInEx", "bbepis-BepInEx_Rogue_Tower"].contains(&key) {
        return Some(Loader::BepInEx);
    }
    let name = key.rsplit_once('-').map_or(key, |(_, name)| name);
    match name {
        "MelonLoader" => Some(Loader::MelonLoader),
        n if n.starts_with("BepInExPack") => Some(Loader::BepInEx),
        _ => None,
    }
}

impl Package {
    pub fn title(&self) -> String {
        self.name.replace('_', " ")
    }
    pub fn download_url(&self, version: &str) -> String {
        format!("https://thunderstore.io/package/download/{}/{}/{version}/", self.owner, self.name)
    }
    pub fn is_modpack(&self) -> bool {
        self.categories.iter().any(|c| c.eq_ignore_ascii_case("Modpacks"))
    }
    /// Le paquet n'est publié que pour l'autre moteur du jeu.
    pub fn other_backend(&self, backend: Backend) -> bool {
        let has = |c: &str| self.categories.iter().any(|x| x.eq_ignore_ascii_case(c));
        match backend {
            Backend::Il2cpp => has("Mono") && !has("IL2CPP"),
            Backend::Mono => (has("IL2CPP") && !has("Mono")) || self.needs_il2cpp(),
        }
    }
    /// Le seul BepInEx demandé par le paquet est celui des jeux IL2CPP.
    fn needs_il2cpp(&self) -> bool {
        let mut packs = self.latest.dependencies.iter().map(|d| dep_key(d)).filter(|k| loader_of(k) == Some(Loader::BepInEx)).peekable();
        packs.peek().is_some() && packs.all(|k| k == "BepInEx-BepInExPack_IL2CPP")
    }
    /// Chargeur demandé par le paquet, s'il ne fonctionne pas avec celui de l'environnement.
    pub fn other_loader(&self, loader: Loader) -> Option<Loader> {
        let mut wanted = self.latest.dependencies.iter().filter_map(|d| loader_of(dep_key(d)));
        let first = wanted.next()?;
        (first != loader && wanted.all(|l| l != loader)).then_some(first)
    }
    fn installable(&self) -> bool {
        !self.is_deprecated && !self.has_nsfw_content && !HIDDEN.contains(&self.full_name.as_str()) && loader_of(&self.full_name).is_none()
    }
    /// Pourquoi il risque de ne pas fonctionner dans un environnement avec ce chargeur et ce moteur.
    pub fn warning(&self, loader: Loader, backend: Backend) -> Option<String> {
        if let Some(other) = self.other_loader(loader) {
            return Some(tr!("Demande {0}, alors que cet environnement utilise {1}", other.name(), loader.name()));
        }
        let wanted = match backend {
            Backend::Il2cpp => "Mono",
            Backend::Mono => "IL2CPP",
        };
        self.other_backend(backend).then(|| tr!("Prévu pour la version {0} du jeu", wanted))
    }
}

pub type Catalog = Arc<Vec<Package>>;

pub async fn catalog(net: &Net, cache_dir: &Path, community: &str) -> Result<Catalog> {
    let path = cache_dir.join(format!("thunderstore-{community}.json"));
    let fresh = path
        .metadata()
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < MAX_AGE));
    if fresh {
        // Un cache écrit avant la 0.5.4 ne gardait pas les numéros de version : on le refait.
        if let Some(list) = read_cache(&path).ok().filter(|list| list.iter().all(|p| !p.versions.is_empty())) {
            return Ok(Arc::new(list));
        }
    }
    match fetch(net, community).await {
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

async fn fetch(net: &Net, community: &str) -> Result<Vec<Package>> {
    let index = format!("https://thunderstore.io/c/{community}/api/v1/package-listing-index/");
    let chunks: Vec<String> = serde_json::from_slice(&gunzip(net.bytes(&index).await?)?)?;
    // Quatre morceaux à la fois : assez pour aller vite, sans garder tout le catalogue brut en mémoire.
    let parts: Vec<Vec<Package>> = stream::iter(chunks)
        .map(|url| async move {
            let data = net.bytes(&url).await?;
            tokio::task::spawn_blocking(move || read_chunk(data)).await?
        })
        .buffered(4)
        .try_collect()
        .await?;
    Ok(parts.into_iter().flatten().collect())
}

fn read_chunk(data: Vec<u8>) -> Result<Vec<Package>> {
    let raw: Vec<RawPackage> = serde_json::from_slice(&gunzip(data)?).context(tr!("Catalogue Thunderstore illisible"))?;
    Ok(raw.into_iter().filter_map(RawPackage::compact).collect())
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

/// Les dépendances d'une version qui n'est pas la dernière : le catalogue n'en garde que les numéros.
pub async fn dependencies(net: &Net, package: &Package, version: &str) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Details {
        #[serde(default)]
        dependencies: Vec<String>,
    }
    let url = format!("https://thunderstore.io/api/experimental/package/{}/{}/{version}/", package.owner, package.name);
    Ok(net.json::<Details>(&url).await?.dependencies)
}

#[allow(clippy::too_many_arguments)]
pub fn search(
    catalog: &[Package],
    query: &str,
    sort: Sort,
    offset: usize,
    limit: usize,
    loader: Loader,
    backend: Backend,
    compatible: bool,
) -> SearchPage {
    let words: Vec<String> = query.to_lowercase().split([' ', '_', '-']).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    let mut hits: Vec<(&Package, bool)> = catalog
        .iter()
        .filter(|p| p.installable())
        .filter(|p| !compatible || p.warning(loader, backend).is_none())
        .filter_map(|p| {
            let title = p.title().to_lowercase();
            let compact = title.replace(' ', "");
            let rest = format!("{} {}", p.owner, p.latest.description).to_lowercase();
            let in_title = |w: &String| title.contains(w) || compact.contains(w);
            words.iter().all(|w| in_title(w) || rest.contains(w)).then(|| (p, words.iter().all(in_title)))
        })
        .collect();
    match sort {
        Sort::Updated => hits.sort_by(|a, b| b.0.date_updated.cmp(&a.0.date_updated)),
        Sort::Downloads => hits.sort_by_key(|(p, _)| std::cmp::Reverse(p.downloads)),
        Sort::Relevance => hits.sort_by_key(|(p, title)| std::cmp::Reverse((*title, p.downloads))),
    }
    let items = hits
        .iter()
        .skip(offset)
        .take(limit)
        .map(|(p, _)| SearchItem {
            key: p.full_name.clone(),
            name: p.title(),
            author: p.owner.clone(),
            description: p.latest.description.clone(),
            icon: Some(p.latest.icon.clone()).filter(|i| !i.is_empty()),
            downloads: p.downloads,
            updated: p.date_updated.clone(),
            url: p.package_url.clone(),
            warning: p.warning(loader, backend),
        })
        .collect();
    SearchPage { next: offset + limit, total: hits.len() as u64, items }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Fichier géré par le launcher.
    Owned,
    /// Réglage : posé à la première installation, puis laissé au joueur.
    Config,
}

/// Dossiers de BepInEx qu'un mod peut viser.
const ROUTES: [&str; 6] = ["plugins", "patchers", "monomod", "core", "config", "SlimVML"];

/// Place les fichiers d'un mod BepInEx comme le font r2modman et l'application de Thunderstore, avec lesquels
/// les auteurs testent leurs mods : chaque mod a son dossier, et un dossier inconnu est aplati.
pub fn bepinex_layout(names: &[String], mod_dir: &str) -> Vec<(usize, PathBuf, Target)> {
    let mut out = vec![];
    for (i, name) in names.iter().enumerate() {
        let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
        let Some((file, dirs)) = parts.split_last() else { continue };
        if name.ends_with(['/', '\\']) || dirs.contains(&"__MACOSX") {
            continue;
        }
        // CrewBoom (Bomb Rush Cyberfunk) ne lit ses personnages que dans son dossier de réglages.
        if is_character(name, names) {
            let mut dest = PathBuf::from("BepInEx/config/CrewBoom");
            if dirs.iter().any(|d| d.eq_ignore_ascii_case("no_cypher")) {
                dest.push("no_cypher");
            }
            dest.push(file);
            out.push((i, dest, Target::Owned));
            continue;
        }
        let known = dirs.iter().enumerate().find_map(|(at, d)| ROUTES.into_iter().find(|r| r.eq_ignore_ascii_case(d)).map(|r| (at, r)));
        let mut dest = PathBuf::from("BepInEx");
        let target = match known {
            Some((at, "config")) => {
                dest.push("config");
                dest.extend(&dirs[at + 1..]);
                Target::Config
            }
            Some((at, route)) => {
                dest.extend([route, mod_dir]);
                dest.extend(&dirs[at + 1..]);
                Target::Owned
            }
            None => {
                dest.extend([if file.to_lowercase().ends_with(".mm.dll") { "monomod" } else { "plugins" }, mod_dir]);
                Target::Owned
            }
        };
        dest.push(file);
        out.push((i, dest, target));
    }
    out
}

/// Un personnage CrewBoom : son paquet « .cbb », et le « .json » du même nom qui l'accompagne.
fn is_character(name: &str, names: &[String]) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".cbb") || lower.strip_suffix(".json").is_some_and(|stem| names.iter().any(|n| n.to_lowercase() == format!("{stem}.cbb")))
}

/// Décide où va chaque fichier d'une archive de mod MelonLoader. Les auteurs n'ont pas tous la même arborescence.
pub fn layout(names: &[String], backend: Backend) -> Result<Vec<(usize, PathBuf, Target)>, String> {
    let is_dll = |n: &str| n.to_lowercase().ends_with(".dll");
    let dlls: Vec<&String> = names.iter().filter(|n| is_dll(n)).collect();
    if !dlls.is_empty() && dlls.iter().all(|n| n.to_lowercase().contains("bepinex")) {
        return Err(tr!("Ce mod demande BepInEx, alors que cet environnement utilise MelonLoader."));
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
        return Err(tr!("Cette archive ne contient aucun fichier de mod reconnu."));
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

    fn package(name: &str, categories: &[&str], deps: &[&str]) -> Package {
        let raw: RawPackage = serde_json::from_value(serde_json::json!({
            "name": name, "full_name": format!("A-{name}"), "owner": "A", "package_url": "", "date_updated": "",
            "categories": categories,
            "versions": [{ "version_number": "1.0.0", "downloads": 1, "dependencies": deps }, { "version_number": "0.9.0", "downloads": 2 }],
        }))
        .unwrap();
        raw.compact().unwrap()
    }

    #[test]
    fn recherche() {
        let list = [package("S1API_Forked", &["Mono", "IL2CPP"], &[]), package("Vieux_Mod", &["Mono"], &[]), package("MelonLoader", &[], &[])];
        let found = |q: &str, compatible: bool| search(&list, q, Sort::Relevance, 0, 10, Loader::MelonLoader, Backend::Il2cpp, compatible).items;
        let keys = |q: &str, compatible: bool| -> Vec<String> { found(q, compatible).into_iter().map(|i| i.key).collect() };
        assert_eq!(keys("s1api_forked", false), ["A-S1API_Forked"]);
        assert_eq!(keys("", false), ["A-S1API_Forked", "A-Vieux_Mod"]);
        assert_eq!(keys("", true), ["A-S1API_Forked"]);
        assert_eq!(found("vieux", false)[0].warning.as_deref().map(crate::tr::plain).as_deref(), Some("Prévu pour la version Mono du jeu"));
        assert_eq!(list[0].downloads, 3);
    }

    #[test]
    fn chaque_environnement_a_les_mods_de_son_chargeur() {
        let bep = package("A", &[], &["bbepis-BepInExPack-5.4.2100"]);
        let melon = package("B", &[], &["LavaGang-MelonLoader-0.7.0"]);
        let both = package("C", &[], &["LavaGang-MelonLoader-0.7.0", "BepInEx-BepInExPack_PEAK-5.4.0"]);
        assert_eq!(bep.other_loader(Loader::BepInEx), None);
        assert_eq!(bep.other_loader(Loader::MelonLoader), Some(Loader::BepInEx));
        assert_eq!(melon.other_loader(Loader::BepInEx), Some(Loader::MelonLoader));
        assert_eq!((both.other_loader(Loader::BepInEx), both.other_loader(Loader::MelonLoader)), (None, None));
        assert_eq!(loader_of("BepInEx-BepInEx_ConfigurationManager"), None);
        let il2cpp = package("D", &[], &["BepInEx-BepInExPack_IL2CPP-6.0.755"]);
        assert!(il2cpp.other_backend(Backend::Mono) && !il2cpp.other_backend(Backend::Il2cpp) && !bep.other_backend(Backend::Mono));
        assert_eq!(crate::tr::plain(&melon.warning(Loader::BepInEx, Backend::Il2cpp).unwrap()), "Demande MelonLoader, alors que cet environnement utilise BepInEx");
        assert_eq!(bep.versions, ["1.0.0", "0.9.0"]);
        assert_eq!(package("BepInExPack_Valheim", &[], &[]).versions, ["1.0.0", "0.9.0"]);
    }

    #[test]
    fn fichiers_bepinex() {
        let place = |names: &[&str]| -> Vec<String> {
            let names: Vec<String> = names.iter().map(|s| s.to_string()).collect();
            bepinex_layout(&names, "Moi-Mod").into_iter().map(|(_, p, _)| p.to_string_lossy().replace('\\', "/")).collect()
        };
        assert_eq!(place(&["icon.png", "Mod.dll"]), ["BepInEx/plugins/Moi-Mod/icon.png", "BepInEx/plugins/Moi-Mod/Mod.dll"]);
        assert_eq!(place(&["BepInEx/plugins/Mod/Mod.dll", "BepInEx/Patchers/P.dll"]), ["BepInEx/plugins/Moi-Mod/Mod/Mod.dll", "BepInEx/patchers/Moi-Mod/P.dll"]);
        assert_eq!(place(&["plugins\\a\\b.txt", "GraphicsAPI/GraphicsAPI.dll"]), ["BepInEx/plugins/Moi-Mod/a/b.txt", "BepInEx/plugins/Moi-Mod/GraphicsAPI.dll"]);
        assert_eq!(place(&["Hook.mm.dll", "BepInEx/config/x/a.cfg"]), ["BepInEx/monomod/Moi-Mod/Hook.mm.dll", "BepInEx/config/x/a.cfg"]);
        assert_eq!(bepinex_layout(&["config/a.cfg".into()], "M")[0].2, Target::Config);
    }

    #[test]
    fn cle_de_dependance() {
        assert_eq!(dep_key("ifBars-S1API_Forked-3.0.1"), "ifBars-S1API_Forked");
    }

    #[test]
    fn les_personnages_crewboom_vont_dans_les_reglages() {
        let names: Vec<String> = ["Pack/a.cbb", "Pack/A.json", "no_cypher/b.cbb", "manifest.json", "plugins/Mod.dll"].map(str::to_owned).to_vec();
        let out: Vec<String> = bepinex_layout(&names, "m").into_iter().map(|(_, d, _)| d.to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(
            out,
            ["BepInEx/config/CrewBoom/a.cbb", "BepInEx/config/CrewBoom/A.json", "BepInEx/config/CrewBoom/no_cypher/b.cbb",
             "BepInEx/plugins/m/manifest.json", "BepInEx/plugins/m/Mod.dll"]
        );
    }
}
