//! Mise à jour de l'application depuis les versions publiées sur GitHub.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::model::OnProgress;
use crate::net::{Checksum, Net};

const LATEST: &str = "https://api.github.com/repos/justlaccom/mz-launcher/releases/latest";
const INSTALLER: &str = "MzLauncher-Setup.exe";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// « sha256:… », calculé par GitHub.
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Update {
    pub version: String,
    /// Nouveautés, telles qu'écrites sur GitHub.
    pub notes: String,
    url: String,
    sha256: String,
}

/// La version publiée, si elle est plus récente et que son installateur est prêt.
pub async fn check(net: &Net, current: &str) -> Result<Option<Update>> {
    Ok(newer(net.json(LATEST).await?, current))
}

fn newer(release: Release, current: &str) -> Option<Update> {
    let version = release.tag_name.trim_start_matches('v').to_owned();
    let parse = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    if parse(&version)? <= parse(current)? {
        return None;
    }
    let asset = release.assets.into_iter().find(|a| a.name == INSTALLER)?;
    let sha256 = asset.digest?.strip_prefix("sha256:")?.to_owned();
    Some(Update { version, notes: release.body.unwrap_or_default(), url: asset.browser_download_url, sha256 })
}

/// Télécharge l'installateur et vérifie son empreinte.
pub async fn download(net: &Net, update: &Update, dir: &Path, on: OnProgress<'_>) -> Result<PathBuf> {
    let path = dir.join(INSTALLER);
    net.download(&update.url, &path, &Checksum::Sha256(update.sha256.clone()), "Mz Launcher", on).await?;
    Ok(path)
}

/// Démarre l'installateur : avancement affiché sans aucune question, puis réouverture de l'application.
/// L'application doit se fermer juste après.
pub fn start(installer: &Path) -> Result<()> {
    std::process::Command::new(installer).args(["/P", "/R", "/UPDATE"]).spawn().context(tr!("L'installateur n'a pas pu démarrer"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, digest: Option<&str>) -> Release {
        serde_json::from_value(serde_json::json!({
            "tag_name": tag,
            "body": "- Partage",
            "assets": [
                { "name": "SHA256SUMS.txt", "browser_download_url": "https://x/s" },
                { "name": INSTALLER, "browser_download_url": "https://x/i", "digest": digest },
            ],
        }))
        .unwrap()
    }

    #[test]
    fn seule_une_version_plus_recente_et_verifiable_est_proposee() {
        let found = newer(release("v0.10.0", Some("sha256:ab")), "0.9.3").unwrap();
        assert_eq!(found.notes, "- Partage");
        assert_eq!((found.version.as_str(), found.url.as_str(), found.sha256.as_str()), ("0.10.0", "https://x/i", "ab"));
        assert_eq!(newer(release("v0.9.3", Some("sha256:ab")), "0.9.3"), None);
        assert_eq!(newer(release("v0.9.2", Some("sha256:ab")), "0.9.3"), None);
        assert_eq!(newer(release("v1.0.0", None), "0.9.3"), None);
        assert_eq!(newer(release("essai", Some("sha256:ab")), "0.9.3"), None);
    }
}
