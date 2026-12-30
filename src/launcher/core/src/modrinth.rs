use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::json;

use crate::model::{Instance, Kind, Loader, SearchItem, SearchPage, Sort};
use crate::net::Net;

const API: &str = "https://api.modrinth.com/v2";

#[derive(Deserialize)]
struct Hits {
    hits: Vec<Hit>,
    total_hits: u64,
}

#[derive(Deserialize)]
struct Hit {
    project_id: String,
    slug: Option<String>,
    title: String,
    author: String,
    #[serde(default)]
    description: String,
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    date_modified: String,
    /// Versions du jeu, toutes versions du mod confondues.
    #[serde(default)]
    versions: Vec<String>,
    /// Catégories, chargeurs compris.
    #[serde(default)]
    categories: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: Option<String>,
    pub title: String,
    pub icon_url: Option<String>,
    pub project_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub files: Vec<File>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub date_published: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct File {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub hashes: Hashes,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Hashes {
    pub sha512: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

impl Project {
    pub fn kind(&self) -> Kind {
        match self.project_type.as_str() {
            "resourcepack" => Kind::ResourcePack,
            "shader" => Kind::Shader,
            _ => Kind::Mod,
        }
    }
    pub fn url(&self) -> String {
        format!("https://modrinth.com/{}/{}", self.project_type, self.slug.as_ref().unwrap_or(&self.id))
    }
}

impl Version {
    /// Projets dont cette version a besoin.
    pub fn required(&self) -> Vec<String> {
        let required = self.dependencies.iter().filter(|d| d.dependency_type == "required");
        required.filter_map(|d| d.project_id.clone()).collect()
    }
    pub fn file(&self) -> Result<&File> {
        self.files.iter().find(|f| f.primary).or(self.files.first()).context("Cette version ne contient aucun fichier")
    }
    /// Pourquoi elle risque de ne pas fonctionner dans cet environnement.
    pub fn warning(&self, inst: &Instance, kind: Kind) -> Option<String> {
        incompatibility(inst, kind, &self.game_versions, &self.loaders)
    }
    /// Chargeur et versions du jeu, en clair.
    pub fn details(&self, kind: Kind) -> String {
        let mut parts = vec![];
        if kind == Kind::Mod {
            let names: Vec<&str> = self.loaders.iter().filter_map(|l| loader_name(l)).collect();
            if !names.is_empty() {
                parts.push(names.join(" et "));
            }
        }
        match self.game_versions.as_slice() {
            [] => {}
            [only] => parts.push(format!("Minecraft {only}")),
            [first, .., last] => parts.push(format!("Minecraft {first} à {last}")),
        }
        match self.version_type.as_str() {
            "beta" => parts.push("bêta".into()),
            "alpha" => parts.push("alpha".into()),
            _ => {}
        }
        parts.join(", ")
    }
}

/// Quilt charge aussi les mods Fabric.
fn loaders(loader: Loader) -> Vec<&'static str> {
    match loader {
        Loader::Quilt => vec!["quilt", "fabric"],
        other => vec![other.slug()],
    }
}

/// Les chargeurs de mods côté joueur : sans ce filtre, les extensions de serveur se mêleraient aux mods.
const CLIENT_LOADERS: [(&str, &str); 7] = [
    ("fabric", "Fabric"),
    ("forge", "Forge"),
    ("neoforge", "NeoForge"),
    ("quilt", "Quilt"),
    ("liteloader", "LiteLoader"),
    ("rift", "Rift"),
    ("modloader", "ModLoader"),
];

fn loader_name(slug: &str) -> Option<&'static str> {
    CLIENT_LOADERS.iter().find(|(s, _)| *s == slug).map(|(_, name)| *name)
}

fn incompatibility(inst: &Instance, kind: Kind, games: &[String], mod_loaders: &[String]) -> Option<String> {
    if !games.contains(&inst.game_version) {
        return Some(format!("Pas prévu pour Minecraft {}", inst.game_version));
    }
    let wanted = loaders(inst.loader);
    if kind != Kind::Mod || mod_loaders.iter().any(|l| wanted.contains(&l.as_str())) {
        return None;
    }
    let others: Vec<&str> = mod_loaders.iter().filter_map(|l| loader_name(l)).collect();
    let name = inst.loader.name();
    Some(if others.is_empty() { format!("Pas prévu pour {name}") } else { format!("Prévu pour {}, pas {name}", others.join(" et ")) })
}

/// Bibliothèque dont presque tous les mods Fabric ont besoin.
pub const FABRIC_API: &str = "P7dR8mSH";

/// Une page du catalogue. Sans `compatible`, les mods d'autres versions du jeu sont listés aussi, avec la raison.
#[allow(clippy::too_many_arguments)]
pub async fn search(
    net: &Net,
    inst: &Instance,
    kind: Kind,
    query: &str,
    sort: Sort,
    offset: usize,
    limit: usize,
    compatible: bool,
) -> Result<SearchPage> {
    let mut facets = vec![vec![format!("project_type:{}", kind.modrinth_type())]];
    if compatible {
        facets.push(vec![format!("versions:{}", inst.game_version)]);
    }
    if kind == Kind::Mod {
        let wanted: Vec<&str> = if compatible { loaders(inst.loader) } else { CLIENT_LOADERS.iter().map(|(s, _)| *s).collect() };
        facets.push(wanted.iter().map(|l| format!("categories:{l}")).collect());
    }
    let index = match sort {
        Sort::Downloads => "downloads",
        Sort::Updated => "updated",
        Sort::Relevance => "relevance",
    };
    let page: Hits = net
        .json_query(
            &format!("{API}/search"),
            &[
                ("query", query.to_owned()),
                ("facets", serde_json::to_string(&facets)?),
                ("index", index.to_owned()),
                ("offset", offset.to_string()),
                ("limit", limit.to_string()),
            ],
        )
        .await?;
    let items = page
        .hits
        .into_iter()
        .map(|h| SearchItem {
            warning: incompatibility(inst, kind, &h.versions, &h.categories),
            url: format!("https://modrinth.com/{}/{}", kind.modrinth_type(), h.slug.as_ref().unwrap_or(&h.project_id)),
            key: h.project_id,
            name: h.title,
            author: h.author,
            description: h.description,
            icon: h.icon_url.filter(|i| !i.is_empty()),
            downloads: h.downloads,
            updated: h.date_modified,
        })
        .collect();
    Ok(SearchPage { next: offset + limit, total: page.total_hits, items })
}

pub async fn projects(net: &Net, ids: &[String]) -> Result<Vec<Project>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    net.json_query(&format!("{API}/projects"), &[("ids", serde_json::to_string(ids)?)]).await
}

pub async fn version(net: &Net, id: &str) -> Result<Version> {
    net.json(&format!("{API}/version/{id}")).await
}

/// Toutes les versions publiées, les plus récentes d'abord.
pub async fn all_versions(net: &Net, project: &str) -> Result<Vec<Version>> {
    let mut list: Vec<Version> = net.json(&format!("{API}/project/{project}/version")).await?;
    list.retain(|v| !v.files.is_empty());
    Ok(list)
}

/// Version compatible la plus récente, en préférant les versions stables.
pub async fn latest(net: &Net, inst: &Instance, project: &str, kind: Kind) -> Result<Option<Version>> {
    pick(net, inst, project, kind, None).await
}

/// La version compatible qui porte ce numéro, sinon la plus récente.
pub async fn pick(net: &Net, inst: &Instance, project: &str, kind: Kind, number: Option<&str>) -> Result<Option<Version>> {
    let mut query = vec![("game_versions", json!([inst.game_version]).to_string())];
    if kind == Kind::Mod {
        query.push(("loaders", json!(loaders(inst.loader)).to_string()));
    }
    let mut list: Vec<Version> = net.json_query(&format!("{API}/project/{project}/version"), &query).await?;
    list.retain(|v| !v.files.is_empty());
    let wanted = number.and_then(|n| list.iter().position(|v| v.version_number == n));
    let at = wanted.or_else(|| list.iter().position(|v| v.version_type == "release")).unwrap_or(0);
    Ok((!list.is_empty()).then(|| list.swap_remove(at)))
}

pub struct Planned {
    pub project: Project,
    pub version: Version,
    pub auto: bool,
}

/// Ce qu'il faut poser, et ce qui est nécessaire mais introuvable.
pub struct Plan {
    pub items: Vec<Planned>,
    pub unavailable: Vec<String>,
}

/// Le mod demandé et toutes ses dépendances obligatoires qui ne sont pas encore installées.
/// Avec `chosen`, le joueur impose une version, compatible ou non : ses dépendances sont alors cherchées au mieux,
/// et celles qui manquent sont signalées sans bloquer l'installation.
pub async fn plan(net: &Net, inst: &Instance, key: &str, kind: Kind, chosen: Option<&Version>) -> Result<Plan> {
    let mut found: Vec<(Version, bool)> = vec![];
    let mut unavailable = vec![];
    let mut queue: Vec<(Option<String>, Option<String>)> = vec![(Some(key.to_owned()), None)];
    while let Some((project, pinned)) = queue.pop() {
        let first = found.is_empty();
        let v = match (&project, pinned) {
            (Some(_), _) if first && chosen.is_some() => chosen.cloned(),
            (Some(p), _) if first => latest(net, inst, p, kind).await?,
            (Some(p), pinned) => match latest(net, inst, p, Kind::Mod).await? {
                Some(v) => Some(v),
                None => match (pinned, chosen) {
                    (Some(id), _) => Some(version(net, &id).await?),
                    // La version imposée vise un autre jeu ou chargeur : sa dépendance doit viser le même.
                    (None, Some(main)) => all_versions(net, p).await?.into_iter().find(|v| {
                        v.game_versions.iter().any(|g| main.game_versions.contains(g)) && v.loaders.iter().any(|l| main.loaders.contains(l))
                    }),
                    (None, None) => None,
                },
            },
            (None, Some(id)) => Some(version(net, &id).await?),
            (None, None) => continue,
        };
        let Some(v) = v else {
            let id = project.unwrap_or_default();
            let name = projects(net, std::slice::from_ref(&id)).await.ok().and_then(|p| p.first().map(|p| p.title.clone()));
            if chosen.is_some() && !first {
                unavailable.push(name.unwrap_or(id));
                continue;
            }
            bail!(
                "{} n'existe pas pour Minecraft {} avec {}. Choisis une version à la main.",
                name.unwrap_or(id),
                inst.game_version,
                inst.loader.name()
            );
        };
        if found.iter().any(|(f, ..)| f.project_id == v.project_id) {
            continue;
        }
        for d in v.dependencies.iter().filter(|d| d.dependency_type == "required") {
            if let Some(p) = &d.project_id {
                if inst.mods.iter().any(|m| &m.key == p) || found.iter().any(|(f, ..)| &f.project_id == p) {
                    continue;
                }
            }
            queue.push((d.project_id.clone(), d.version_id.clone()));
        }
        found.push((v, !first));
    }
    let ids: Vec<String> = found.iter().map(|(v, ..)| v.project_id.clone()).collect();
    let infos = projects(net, &ids).await?;
    let items = found
        .into_iter()
        .map(|(version, auto)| {
            let project = infos.iter().find(|p| p.id == version.project_id).cloned().context("Projet Modrinth introuvable")?;
            Ok(Planned { project, version, auto })
        })
        .collect::<Result<_>>()?;
    Ok(Plan { items, unavailable })
}
