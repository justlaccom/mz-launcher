use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::files::unzip;
use crate::model::{step, OnProgress};
use crate::net::{Checksum, Net};

#[derive(Deserialize)]
struct Asset {
    binary: Binary,
}
#[derive(Deserialize)]
struct Binary {
    package: Package,
}
#[derive(Deserialize)]
struct Package {
    link: String,
    checksum: String,
}

/// Version LTS disponible chez Adoptium la plus proche de celle demandée par le jeu.
fn lts(major: u32) -> u32 {
    [8, 11, 17, 21, 25].into_iter().find(|v| *v >= major).unwrap_or(major)
}

/// Java portable, réservé au launcher : rien n'est installé dans Windows.
pub async fn ensure(net: &Net, root: &Path, major: u32, on: OnProgress<'_>) -> Result<PathBuf> {
    let major = lts(major);
    let dir = root.join("java").join(major.to_string());
    if let Some(exe) = find(&dir) {
        return Ok(exe);
    }
    step(on, tr!("Préparation de Java {0}", major));
    let assets: Vec<Asset> = net
        .json(&format!(
            "https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture=x64&image_type=jre&os=windows&vendor=eclipse"
        ))
        .await?;
    let package = assets.into_iter().next().map(|a| a.binary.package).with_context(|| tr!("Java {0} est introuvable", major))?;
    let archive = root.join("cache").join(format!("java-{major}.zip"));
    net.download(&package.link, &archive, &Checksum::Sha256(package.checksum), &format!("Java {major}"), on).await?;
    let staging = root.join("java").join(format!(".{major}"));
    let (from, to) = (archive.clone(), staging.clone());
    tokio::task::spawn_blocking(move || -> Result<()> {
        if to.exists() {
            std::fs::remove_dir_all(&to)?;
        }
        unzip(&from, &to)
    })
    .await??;
    tokio::fs::rename(&staging, &dir).await?;
    let _ = tokio::fs::remove_file(&archive).await;
    find(&dir).context(tr!("L'archive de Java ne contient pas java.exe"))
}

fn find(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path().join("bin").join("java.exe")).find(|p| p.is_file())
}
