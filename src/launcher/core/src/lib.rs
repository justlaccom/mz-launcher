//! Cœur de Mz Launcher : création d'environnements, chargeurs de mods et catalogues.
//! Ce crate ne dépend pas de Tauri, ce qui permet de le tester seul.

#[macro_use]
pub mod tr;

pub mod archive;
pub mod diagnose;
pub mod files;
pub mod gamebanana;
pub mod java;
pub mod loaders;
pub mod minecraft;
pub mod model;
pub mod modrinth;
pub mod net;
pub mod share;
pub mod shortcut;
pub mod stats;
pub mod steam;
pub mod store;
pub mod thunderstore;
pub mod unity;
pub mod update;

mod launcher;

pub use launcher::{Diagnosis, Exit, Launcher, MinecraftSettings};
