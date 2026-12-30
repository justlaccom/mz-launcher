//! Catalogue GameBanana, par l'interface publique de son site.

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::model::{ModVersion, SearchItem, SearchPage, Sort};
use crate::net::Net;

const API: &str = "https://gamebanana.com/apiv11";
const PREFIX: &str = "gamebanana.";

/// Identifiant d'un mod GameBanana tel qu'il est gardé dans un environnement.
pub fn key(id: u64) -> String {
    format!("{PREFIX}{id}")
}

/// Le numéro du mod, que la clé désigne le mod ou l'un de ses fichiers (« gamebanana.mod.fichier »).
pub fn parse_key(key: &str) -> Option<u64> {
    let rest = key.strip_prefix(PREFIX)?;
    match rest.split_once('.') {
        Some((id, file)) => file.parse::<u64>().ok().and(id.parse().ok()),
        None => rest.parse().ok(),
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(rename = "_aMetadata")]
    meta: Meta,
    #[serde(rename = "_aRecords", default)]
    records: Vec<Record>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "_nRecordCount", default)]
    total: u64,
}

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "_idRow")]
    id: u64,
    #[serde(rename = "_sName")]
    name: String,
    #[serde(rename = "_sProfileUrl")]
    url: String,
    #[serde(rename = "_tsDateModified", default)]
    modified: i64,
    #[serde(rename = "_nLikeCount", default)]
    likes: u64,
    #[serde(rename = "_sInitialVisibility", default)]
    visibility: String,
    #[serde(rename = "_bHasFiles", default)]
    has_files: bool,
    #[serde(rename = "_aSubmitter")]
    submitter: Option<Named>,
    #[serde(rename = "_aRootCategory")]
    category: Option<Named>,
    #[serde(rename = "_aPreviewMedia")]
    preview: Option<Preview>,
}

#[derive(Deserialize)]
struct Named {
    #[serde(rename = "_sName")]
    name: String,
}

#[derive(Debug, Deserialize)]
struct Preview {
    #[serde(rename = "_aImages", default)]
    images: Vec<Image>,
}

#[derive(Debug, Deserialize)]
struct Image {
    #[serde(rename = "_sBaseUrl")]
    base: String,
    #[serde(rename = "_sFile")]
    file: String,
    #[serde(rename = "_sFile100")]
    small: Option<String>,
}

impl Preview {
    fn icon(&self) -> Option<String> {
        let image = self.images.first()?;
        Some(format!("{}/{}", image.base, image.small.as_ref().unwrap_or(&image.file)))
    }
}

fn date(timestamp: i64) -> String {
    DateTime::<Utc>::from_timestamp(timestamp, 0).map(|d| d.to_rfc3339()).unwrap_or_default()
}

/// Mods d'un jeu. Les mods que GameBanana masque d'office (contenu pour adultes) ne sont pas listés.
pub async fn search(net: &Net, game: u32, query: &str, sort: Sort, offset: usize, limit: usize) -> Result<SearchPage> {
    let mut params = vec![
        ("_nPerpage", limit.to_string()),
        ("_nPage", (offset.div_ceil(limit) + 1).to_string()),
        ("_aFilters[Generic_Game]", game.to_string()),
        (
            "_sSort",
            match sort {
                Sort::Downloads => "Generic_MostDownloaded",
                Sort::Updated => "Generic_LatestModified",
                Sort::Relevance => "Generic_MostLiked",
            }
            .to_owned(),
        ),
    ];
    let query = query.trim();
    if !query.is_empty() {
        params.push(("_aFilters[Generic_Name]", format!("contains,{query}")));
    }
    let page: Page = net.json_query(&format!("{API}/Mod/Index"), &params).await?;
    let items = page
        .records
        .into_iter()
        .filter(|r| r.has_files && r.visibility == "show")
        .map(|r| SearchItem {
            key: key(r.id),
            name: r.name,
            author: r.submitter.map(|s| s.name).unwrap_or_default(),
            description: r.category.map(|c| c.name).unwrap_or_default(),
            icon: r.preview.and_then(|p| p.icon()),
            downloads: r.likes,
            updated: date(r.modified),
            url: r.url,
            warning: None,
        })
        .collect();
    Ok(SearchPage { next: offset + limit, total: page.meta.total, items })
}

/// La fiche d'un mod, avec ses fichiers.
#[derive(Debug, Deserialize)]
pub struct Profile {
    #[serde(rename = "_idRow")]
    pub id: u64,
    #[serde(rename = "_sName")]
    pub name: String,
    #[serde(rename = "_sProfileUrl")]
    pub url: String,
    #[serde(rename = "_sVersion", default)]
    pub version: String,
    #[serde(rename = "_aGame")]
    game: GameRef,
    #[serde(rename = "_aFiles", default)]
    files: Option<Vec<File>>,
    /// Chaque entrée est un nom suivi d'une adresse, qui peut être vide.
    #[serde(rename = "_aRequirements", default)]
    requirements: Option<Vec<Vec<String>>>,
    #[serde(rename = "_aPreviewMedia")]
    preview: Option<Preview>,
    #[serde(rename = "_bIsTrashed", default)]
    trashed: bool,
    #[serde(rename = "_bIsWithheld", default)]
    withheld: bool,
    #[serde(rename = "_bIsPrivate", default)]
    private: bool,
}

#[derive(Debug, Deserialize)]
struct GameRef {
    #[serde(rename = "_idRow")]
    id: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct File {
    #[serde(rename = "_idRow")]
    pub id: u64,
    #[serde(rename = "_sFile")]
    pub name: String,
    #[serde(rename = "_nFilesize", default)]
    pub size: u64,
    #[serde(rename = "_tsDateAdded", default)]
    added: i64,
    #[serde(rename = "_sDescription", default)]
    pub description: String,
    #[serde(rename = "_sDownloadUrl")]
    pub url: String,
    #[serde(rename = "_sMd5Checksum")]
    pub md5: String,
    #[serde(rename = "_sAvResult", default)]
    antivirus: String,
    #[serde(rename = "_bIsArchived", default)]
    archived: bool,
}

impl File {
    /// Remplacé par son auteur.
    pub fn is_old(&self) -> bool {
        self.archived
    }

    fn choice(&self) -> ModVersion {
        ModVersion {
            id: self.id.to_string(),
            name: self.name.clone(),
            details: self.description.trim().to_owned(),
            date: date(self.added),
            size: self.size,
            warning: None,
            old: self.archived,
        }
    }
}

impl Profile {
    /// Fichiers à jour que l'antivirus de GameBanana n'a pas signalés.
    pub fn files(&self) -> Vec<&File> {
        self.safe_files().into_iter().filter(|f| !f.archived).collect()
    }

    /// Les mêmes, anciens fichiers compris, les plus récents d'abord.
    fn safe_files(&self) -> Vec<&File> {
        let mut files: Vec<&File> = self.files.iter().flatten().filter(|f| f.antivirus == "clean").collect();
        files.sort_by_key(|f| std::cmp::Reverse(f.added));
        files
    }

    /// Ce que le joueur peut choisir : les fichiers à jour, puis les anciens.
    pub fn choices(&self) -> Vec<ModVersion> {
        let mut list: Vec<ModVersion> = self.safe_files().into_iter().map(File::choice).collect();
        list.sort_by_key(|v| v.old);
        list
    }

    /// Le fichier demandé, ou le seul qui existe.
    pub fn pick(&self, wanted: Option<u64>) -> Result<&File> {
        match wanted {
            // Demandé par son numéro, un ancien fichier reste installable.
            Some(id) => self.safe_files().into_iter().find(|f| f.id == id).context(tr!("Ce fichier n'est plus proposé par GameBanana")),
            None => match self.files().as_slice() {
                [only] => Ok(only),
                [] => bail!(tr!("« {0} » n'a aucun fichier à installer", self.name)),
                _ => bail!(tr!("« {0} » propose plusieurs fichiers : choisis-en un dans le catalogue", self.name)),
            },
        }
    }

    /// Sous quelle clé et quel nom garder ce fichier. Les fichiers d'un même mod se complètent souvent (personnage,
    /// planche, vélo) : quand il y en a plusieurs, chacun s'installe à part.
    pub fn identity(&self, asked: &str, file: &File) -> (String, String) {
        let several = self.files().len() > 1;
        let own = asked.len() > key(self.id).len();
        let id = match (own, several) {
            // Une mise à jour garde la clé sous laquelle le fichier est déjà installé.
            (true, _) => asked.to_owned(),
            (false, true) => format!("{}.{}", key(self.id), file.id),
            (false, false) => key(self.id),
        };
        if !own && !several {
            return (id, self.name.clone());
        }
        let label = Some(file.description.trim()).filter(|d| (1..=40).contains(&d.chars().count()));
        let stem = file.name.rsplit_once('.').map_or(file.name.as_str(), |x| x.0);
        (id, format!("{} ({})", self.name, label.unwrap_or(stem)))
    }

    /// Ce que ce fichier affichera comme version.
    pub fn version_of(&self, file: &File) -> String {
        if self.version.trim().is_empty() {
            date(file.added).chars().take(10).collect()
        } else {
            self.version.trim().to_owned()
        }
    }

    pub fn icon(&self) -> Option<String> {
        self.preview.as_ref().and_then(Preview::icon)
    }

    /// Les mods demandés qui sont sur Thunderstore (installables ici), et les noms des autres.
    pub fn requirements(&self) -> (Vec<String>, Vec<String>) {
        let (mut here, mut elsewhere) = (vec![], vec![]);
        for r in self.requirements.iter().flatten() {
            let name = r.first().map(|n| n.trim()).unwrap_or_default();
            let url = r.get(1).map(String::as_str).unwrap_or_default();
            // Des pages citent leur gestionnaire de mods, parfois avec un lien Thunderstore : ce n'est pas un mod.
            let both = format!("{name} {url}").to_lowercase();
            if ["r2modman", "modmanager", "mod manager", "mod-manager"].iter().any(|x| both.contains(x)) {
                continue;
            }
            match thunderstore_key(url) {
                Some(key) => here.push(key),
                // Le chargeur est déjà en place.
                None if ["bepinex", "melonloader"].iter().any(|x| name.to_lowercase().contains(x)) => {}
                None if !name.is_empty() => elsewhere.push(name.to_owned()),
                None => {}
            }
        }
        (here, elsewhere)
    }
}

/// « Auteur-Nom » d'après l'adresse d'une page Thunderstore.
fn thunderstore_key(url: &str) -> Option<String> {
    let url = reqwest::Url::parse(url).ok()?;
    if url.host_str()? != "thunderstore.io" {
        return None;
    }
    let parts: Vec<&str> = url.path_segments()?.filter(|p| !p.is_empty()).collect();
    let at = parts.iter().position(|p| *p == "p" || *p == "package")?;
    let (author, name) = (parts.get(at + 1)?, parts.get(at + 2)?);
    Some(format!("{author}-{name}"))
}

/// La fiche du mod, refusée si elle n'appartient pas à ce jeu ou n'est plus publiée.
pub async fn profile(net: &Net, game: u32, id: u64) -> Result<Profile> {
    let profile: Profile = net.json(&format!("{API}/Mod/{id}/ProfilePage")).await?;
    if profile.game.id != game {
        bail!(tr!("Ce mod GameBanana n'est pas fait pour ce jeu"));
    }
    if profile.trashed || profile.withheld || profile.private {
        bail!(tr!("« {0} » n'est plus proposé par GameBanana", profile.name));
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile_with(files: serde_json::Value, requirements: serde_json::Value) -> Profile {
        serde_json::from_value(json!({
            "_idRow": 1, "_sName": "Mod", "_sProfileUrl": "https://gamebanana.com/mods/1", "_aGame": { "_idRow": 2 },
            "_aFiles": files, "_aRequirements": requirements,
        }))
        .unwrap()
    }

    fn file(id: u64, av: &str, archived: bool) -> serde_json::Value {
        json!({ "_idRow": id, "_sFile": "a.zip", "_sDownloadUrl": "https://gamebanana.com/dl/1", "_sMd5Checksum": "x",
                "_sAvResult": av, "_bIsArchived": archived, "_tsDateAdded": id })
    }

    #[test]
    fn seuls_les_fichiers_sains_et_a_jour_sont_proposes() {
        let p = profile_with(json!([file(1, "clean", false), file(2, "infected", false), file(3, "clean", true)]), json!(null));
        assert_eq!(p.pick(None).unwrap().id, 1);
        // Un fichier signalé n'est jamais proposé ; un ancien ne s'installe que si le joueur le choisit.
        assert!(p.pick(Some(2)).is_err());
        assert!(p.pick(Some(3)).unwrap().is_old());
        let choices: Vec<(String, bool)> = p.choices().into_iter().map(|v| (v.id, v.old)).collect();
        assert_eq!(choices, [("1".to_owned(), false), ("3".to_owned(), true)]);
        let two = profile_with(json!([file(1, "clean", false), file(4, "clean", false)]), json!(null));
        assert_eq!(p.identity("gamebanana.1", p.pick(None).unwrap()), ("gamebanana.1".to_owned(), "Mod".to_owned()));
        let second = two.pick(Some(4)).unwrap();
        assert_eq!(two.identity("gamebanana.1", second), ("gamebanana.1.4".to_owned(), "Mod (a)".to_owned()));
        assert_eq!(p.identity("gamebanana.1.4", p.pick(None).unwrap()).0, "gamebanana.1.4");
        assert!(two.pick(None).is_err());
        assert_eq!(two.files()[0].id, 4, "le plus récent d'abord");
    }

    #[test]
    fn les_dependances_de_thunderstore_sont_reconnues() {
        let p = profile_with(
            json!([]),
            json!([
                ["CrewBoom", "https://thunderstore.io/c/bomb-rush-cyberfunk/p/SoftGoat/CrewBoom/"],
                ["DripRemix", "https://thunderstore.io/package/AndyLobjois/DripRemix/"],
                ["BepInEx", "https://github.com/BepInEx/BepInEx"],
                ["r2modman", "https://thunderstore.io/package/ebkr/r2modman/"],
                ["Autre chose", ""],
                ["Piège", "https://thunderstore.io.exemple.net/c/x/p/a/b/"]
            ]),
        );
        let (here, elsewhere) = p.requirements();
        assert_eq!(here, ["SoftGoat-CrewBoom", "AndyLobjois-DripRemix"]);
        assert_eq!(elsewhere, ["Autre chose", "Piège"]);
    }

    #[test]
    fn les_cles_ne_se_confondent_pas_avec_thunderstore() {
        assert_eq!(parse_key(&key(42)), Some(42));
        assert_eq!(parse_key("BepInEx-BepInExPack"), None);
        assert_eq!(parse_key("gamebanana.42.7"), Some(42));
        assert_eq!(parse_key("gamebanana.x"), None);
        assert_eq!(parse_key("gamebanana.42.x"), None);
    }
}
