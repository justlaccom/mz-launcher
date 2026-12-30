use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Un jeu pris en charge : Minecraft, ou un jeu Steam décrit dans `shared/games.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Game(&'static str);

impl Game {
    pub const MINECRAFT: Game = Game("minecraft");

    pub fn from_id(id: &str) -> Option<Game> {
        if id == Self::MINECRAFT.0 {
            return Some(Self::MINECRAFT);
        }
        crate::unity::games().iter().find(|g| g.id == id).map(|g| Game(g.id))
    }
    pub fn id(self) -> &'static str {
        self.0
    }
}

impl<'de> Deserialize<'de> for Game {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = String::deserialize(d)?;
        Game::from_id(&id).ok_or_else(|| serde::de::Error::custom(format!("jeu inconnu : {id}")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    MelonLoader,
    BepInEx,
    Fabric,
    Quilt,
    NeoForge,
    Forge,
}

impl Loader {
    pub fn name(self) -> &'static str {
        match self {
            Loader::MelonLoader => "MelonLoader",
            Loader::BepInEx => "BepInEx",
            Loader::Fabric => "Fabric",
            Loader::Quilt => "Quilt",
            Loader::NeoForge => "NeoForge",
            Loader::Forge => "Forge",
        }
    }
    /// Identifiant utilisé par Modrinth.
    pub fn slug(self) -> &'static str {
        match self {
            Loader::MelonLoader => "melonloader",
            Loader::BepInEx => "bepinex",
            Loader::Fabric => "fabric",
            Loader::Quilt => "quilt",
            Loader::NeoForge => "neoforge",
            Loader::Forge => "forge",
        }
    }
}

/// Moteur de script d'un jeu Unity. Schedule I a les deux : sa branche Steam par défaut est en IL2CPP, « alternate » en Mono.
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
    GameBanana,
    Modrinth,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMod {
    /// Identifiant stable : « Auteur-Nom » (Thunderstore), « gamebanana.123 », id de projet (Modrinth) ou « local:fichier ».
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
    /// Fichier choisi sur GameBanana, où un mod peut en proposer plusieurs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<u64>,
    /// Installé malgré une incompatibilité annoncée, qui est gardée ici.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// Version choisie par le joueur à la place de la dernière : les mises à jour la laissent en place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub game: Game,
    pub loader: Loader,
    pub loader_version: String,
    /// Version de Minecraft ; vide pour les jeux Steam, qui suivent la version installée.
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
    /// Réglages du profil Minecraft. Absents : ceux du launcher officiel sont laissés tels quels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft: Option<McSettings>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McSettings {
    /// Mémoire donnée au jeu, en Mo.
    pub memory: u32,
    /// Taille de la fenêtre ; absente : celle de Minecraft.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Autres arguments Java, sans la mémoire.
    #[serde(default)]
    pub java_args: String,
    /// Java à utiliser ; absent : celui que fournit le launcher officiel.
    #[serde(default)]
    pub java_path: Option<String>,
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
    /// Dossiers choisis à la main, quand Steam ne suffit pas à trouver le jeu.
    #[serde(default)]
    pub game_dirs: BTreeMap<Game, String>,
    /// Le joueur a refusé que les ouvertures de l'application soient comptées.
    #[serde(default)]
    pub stats_off: bool,
    /// Ancien réglage (jusqu'à la 0.2.0), repris dans `game_dirs` à la lecture.
    #[serde(default, skip_serializing)]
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
    /// Pourquoi ce mod risque de ne pas fonctionner dans l'environnement ; absent quand rien ne s'y oppose.
    pub warning: Option<String>,
}

/// Une version d'un mod proposée au choix.
#[derive(Debug, Clone, Serialize)]
pub struct ModVersion {
    /// Numéro de version (Thunderstore), id de version (Modrinth) ou de fichier (GameBanana).
    pub id: String,
    pub name: String,
    /// Ce qui la distingue : chargeur, versions du jeu, description du fichier.
    pub details: String,
    pub date: String,
    pub size: u64,
    pub warning: Option<String>,
    /// Remplacée par son auteur.
    pub old: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchPage {
    /// Position à demander pour la page suivante.
    pub next: usize,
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

/// Résultat d'une installation : le mod demandé en premier, puis ses dépendances.
#[derive(Debug, Clone, Serialize)]
pub struct Installed {
    pub names: Vec<String>,
    /// Mods d'un pack que Thunderstore ne propose plus, donc non installés.
    pub missing: Vec<String>,
    /// Ce que le joueur doit savoir : une dépendance à aller chercher, un shader sans moteur.
    pub notes: Vec<String>,
}

/// Résultat de l'ouverture d'un environnement partagé.
#[derive(Debug, Clone, Serialize)]
pub struct Imported {
    pub instance: Instance,
    /// Mods qui ne sont plus proposés, ou qui ne conviennent pas à ce PC.
    pub missing: Vec<String>,
    /// Mods installés dans une autre version, la leur ayant disparu.
    pub changed: Vec<String>,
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
