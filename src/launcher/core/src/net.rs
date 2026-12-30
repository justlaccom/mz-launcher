use std::path::Path;

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use sha2::Digest;
use tokio::io::AsyncWriteExt;

use crate::model::{OnProgress, Progress};

#[derive(Debug, Clone)]
pub enum Checksum {
    None,
    Md5(String),
    Sha1(String),
    Sha256(String),
    Sha512(String),
}

#[derive(Clone)]
pub struct Net {
    client: reqwest::Client,
}

impl Net {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!(
                "justlaccom/mz-launcher/",
                env!("CARGO_PKG_VERSION"),
                " (github.com/justlaccom/mz-launcher)"
            ))
            .connect_timeout(std::time::Duration::from_secs(15))
            .read_timeout(std::time::Duration::from_secs(45))
            .https_only(true)
            .build()?;
        Ok(Self { client })
    }

    pub async fn bytes(&self, url: &str) -> Result<Vec<u8>> {
        let res = self.client.get(url).send().await.with_context(|| unreachable_host(url))?;
        if !res.status().is_success() {
            bail!(tr!("{0} a répondu {1}", host(url), res.status()));
        }
        Ok(res.bytes().await.with_context(|| unreachable_host(url))?.to_vec())
    }

    pub async fn post_json(&self, url: &str, agent: &str, body: &serde_json::Value) -> Result<()> {
        let request = self.client.post(url).header(reqwest::header::USER_AGENT, agent).timeout(std::time::Duration::from_secs(10));
        let res = request.json(body).send().await.with_context(|| unreachable_host(url))?;
        if !res.status().is_success() {
            bail!(tr!("{0} a répondu {1}", host(url), res.status()));
        }
        Ok(())
    }

    pub async fn json<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        let body = self.bytes(url).await?;
        serde_json::from_slice(&body).with_context(|| tr!("Réponse inattendue de {0}", host(url)))
    }

    pub async fn json_query<T: DeserializeOwned>(&self, url: &str, query: &[(&str, String)]) -> Result<T> {
        let url = reqwest::Url::parse_with_params(url, query)?;
        self.json(url.as_str()).await
    }

    /// Télécharge vers un fichier temporaire voisin, vérifie l'empreinte, puis met le fichier en place.
    pub async fn download(&self, url: &str, dest: &Path, sum: &Checksum, label: &str, on: OnProgress<'_>) -> Result<()> {
        let res = self.client.get(url).send().await.with_context(|| unreachable_host(url))?;
        if !res.status().is_success() {
            bail!(tr!("Téléchargement de {0} impossible : {1} a répondu {2}", label, host(url), res.status()));
        }
        let total = res.content_length().filter(|t| *t > 0);
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut name = dest.file_name().context(tr!("Nom de fichier vide"))?.to_os_string();
        name.push(".part");
        let part = dest.with_file_name(name);

        let mut file = tokio::fs::File::create(&part).await?;
        let mut hash = Hash::new(sum);
        let (mut done, mut shown) = (0u64, -1i64);
        let mut stream = res.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.with_context(|| tr!("Téléchargement de {0} interrompu", label))?;
            file.write_all(&chunk).await?;
            hash.update(&chunk);
            done += chunk.len() as u64;
            let ratio = total.map(|t| (done as f64 / t as f64).min(1.0));
            let percent = ratio.map_or(0, |r| (r * 100.0) as i64);
            if percent != shown {
                shown = percent;
                on(Progress { label: tr!("Téléchargement de {0}", label), ratio });
            }
        }
        file.flush().await?;
        drop(file);

        if !hash.matches(sum) {
            let _ = tokio::fs::remove_file(&part).await;
            bail!(tr!("Le fichier téléchargé pour {0} est corrompu. Réessaie.", label));
        }
        tokio::fs::rename(&part, dest).await?;
        Ok(())
    }
}

fn host(url: &str) -> String {
    reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_else(|| url.to_owned())
}

fn unreachable_host(url: &str) -> String {
    tr!("Impossible de joindre {0}. Vérifie ta connexion Internet", host(url))
}

enum Hash {
    None,
    Md5(md5::Md5),
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
}

impl Hash {
    fn new(sum: &Checksum) -> Self {
        match sum {
            Checksum::None => Hash::None,
            Checksum::Md5(_) => Hash::Md5(Default::default()),
            Checksum::Sha1(_) => Hash::Sha1(Default::default()),
            Checksum::Sha256(_) => Hash::Sha256(Default::default()),
            Checksum::Sha512(_) => Hash::Sha512(Default::default()),
        }
    }
    fn update(&mut self, data: &[u8]) {
        match self {
            Hash::None => {}
            Hash::Md5(h) => h.update(data),
            Hash::Sha1(h) => h.update(data),
            Hash::Sha256(h) => h.update(data),
            Hash::Sha512(h) => h.update(data),
        }
    }
    fn matches(self, sum: &Checksum) -> bool {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        match (self, sum) {
            (Hash::Md5(h), Checksum::Md5(s)) => hex(&h.finalize()).eq_ignore_ascii_case(s.trim()),
            (Hash::Sha1(h), Checksum::Sha1(s)) => hex(&h.finalize()).eq_ignore_ascii_case(s.trim()),
            (Hash::Sha256(h), Checksum::Sha256(s)) => hex(&h.finalize()).eq_ignore_ascii_case(s.trim()),
            (Hash::Sha512(h), Checksum::Sha512(s)) => hex(&h.finalize()).eq_ignore_ascii_case(s.trim()),
            _ => true,
        }
    }
}
