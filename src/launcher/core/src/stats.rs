//! Compte les ouvertures de l'application sur les statistiques du projet (Umami) : version et système, sans identifiant.

use anyhow::Result;
use serde_json::{json, Value};

use crate::net::Net;

const ENDPOINT: &str = "https://stats.laccom.net/api/send";
/// Le « site » Umami de l'application, distinct de celui de mz.laccom.net.
const WEBSITE: &str = "938e3463-1026-4aad-b1ee-fe7c767fb6be";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Umami lit le système dans cette chaîne et écarte ce qui ressemble à un robot.
fn agent() -> String {
    let system = if cfg!(windows) { "Windows NT 10.0; Win64; x64" } else { "X11; Linux x86_64" };
    format!("Mozilla/5.0 ({system}) MzLauncher/{VERSION}")
}

/// Une « page vue » par ouverture : son adresse est la version, ce qui les répartit dans le tableau de bord.
fn launch() -> Value {
    json!({ "type": "event", "payload": { "website": WEBSITE, "hostname": "launcher.mz.laccom.net", "url": format!("/{VERSION}"), "title": "Lancement" } })
}

pub async fn send_launch(net: &Net) -> Result<()> {
    net.post_json(ENDPOINT, &agent(), &launch()).await
}
