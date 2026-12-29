use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Schedule1,
    Minecraft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    MelonLoader,
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl Loader {
    /// Identifiant utilisé par Modrinth.
    pub fn slug(self) -> &'static str {
        match self {
            Loader::MelonLoader => "melonloader",
            Loader::Fabric => "fabric",
            Loader::Quilt => "quilt",
            Loader::NeoForge => "neoforge",
            Loader::Forge => "forge",
        }
    }
}

/// Moteur de script de Schedule I : la branche Steam par défaut est en IL2CPP, « alternate » en Mono.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Il2cpp,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mod,
    ResourcePack,
    Shader,
}

impl Kind {
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::ResourcePack => "resourcepacks",
            Kind::Shader => "shaderpacks",
        }
    }
    pub fn modrinth_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::ResourcePack => "resourcepack",
            Kind::Shader => "shader",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Thunderstore,
    Modrinth,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMod {
    /// Identifiant stable : « Auteur-Nom » (Thunderstore), id de projet (Modrinth) ou « local:fichier ».
    pub key: String,
    pub source: Source,
    pub kind: Kind,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// Chemins relatifs au dossier de jeu, sans le suffixe « .disabled ».
    pub files: Vec<String>,
    pub enabled: bool,
    /// Installé uniquement parce qu'un autre mod en a besoin.
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub deps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub game: Game,
    pub loader: Loader,
    pub loader_version: String,
    /// Version de Minecraft ; vide pour Schedule I, qui suit la version installée par Steam.
    #[serde(default)]
    pub game_version: String,
    /// Identifiant de version dans le launcher officiel (Minecraft).
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub backend: Option<Backend>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub last_played: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub mods: Vec<InstalledMod>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewInstance {
    pub name: String,
    pub game: Game,
    pub loader: Loader,
    #[serde(default)]
    pub game_version: String,
    /// Vide : la version conseillée est choisie automatiquement.
    #[serde(default)]
    pub loader_version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub schedule_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchItem {
    pub key: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub icon: Option<String>,
    pub downloads: u64,
    pub updated: String,
    pub url: String,
    /// Le mod vise l'autre moteur de Schedule I.
    pub other_backend: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchPage {
    pub total: u64,
    pub items: Vec<SearchItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Downloads,
    Updated,
    Relevance,
}

#[derive(Debug, Clone, Serialize)]
pub struct Update {
    pub key: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub label: String,
    /// Avancement entre 0 et 1, absent quand la durée est inconnue.
    pub ratio: Option<f64>,
}

pub type OnProgress<'a> = &'a (dyn Fn(Progress) + Send + Sync);

pub fn step(on: OnProgress<'_>, label: impl Into<String>) {
    on(Progress { label: label.into(), ratio: None });
}
