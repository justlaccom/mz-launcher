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
}

#[derive(Debug, Clone, Deserialize)]
pub struct File {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub hashes: Hashes,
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
}

/// Quilt charge aussi les mods Fabric.
fn loaders(loader: Loader) -> Vec<&'static str> {
    match loader {
        Loader::Quilt => vec!["quilt", "fabric"],
        other => vec![other.slug()],
    }
}

/// Bibliothèque dont presque tous les mods Fabric ont besoin.
pub const FABRIC_API: &str = "P7dR8mSH";

pub async fn search(net: &Net, inst: &Instance, kind: Kind, query: &str, sort: Sort, offset: usize, limit: usize) -> Result<SearchPage> {
    let mut facets = vec![
        vec![format!("project_type:{}", kind.modrinth_type())],
        vec![format!("versions:{}", inst.game_version)],
    ];
    if kind == Kind::Mod {
        facets.push(loaders(inst.loader).iter().map(|l| format!("categories:{l}")).collect());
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
            url: format!("https://modrinth.com/{}/{}", kind.modrinth_type(), h.slug.as_ref().unwrap_or(&h.project_id)),
            key: h.project_id,
            name: h.title,
            author: h.author,
            description: h.description,
            icon: h.icon_url.filter(|i| !i.is_empty()),
            downloads: h.downloads,
            updated: h.date_modified,
            other_backend: false,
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

/// Le mod demandé et toutes ses dépendances obligatoires qui ne sont pas encore installées.
pub async fn plan(net: &Net, inst: &Instance, key: &str, kind: Kind) -> Result<Vec<Planned>> {
    let mut found: Vec<(Version, bool)> = vec![];
    let mut queue: Vec<(Option<String>, Option<String>)> = vec![(Some(key.to_owned()), None)];
    while let Some((project, pinned)) = queue.pop() {
        let first = found.is_empty();
        let v = match (&project, pinned) {
            (Some(p), _) if first => latest(net, inst, p, kind).await?,
            (Some(p), pinned) => match latest(net, inst, p, Kind::Mod).await? {
                Some(v) => Some(v),
                None => match pinned {
                    Some(id) => Some(version(net, &id).await?),
                    None => None,
                },
            },
            (None, Some(id)) => Some(version(net, &id).await?),
            (None, None) => continue,
        };
        let Some(v) = v else {
            let id = project.unwrap_or_default();
            let name = projects(net, std::slice::from_ref(&id)).await.ok().and_then(|p| p.first().map(|p| p.title.clone()));
            bail!(
                "{} n'existe pas pour Minecraft {} avec {}",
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
    found
        .into_iter()
        .map(|(version, auto)| {
            let project = infos.iter().find(|p| p.id == version.project_id).cloned().context("Projet Modrinth introuvable")?;
            Ok(Planned { project, version, auto })
        })
        .collect()
}
