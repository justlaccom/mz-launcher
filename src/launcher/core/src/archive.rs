//! Les mods arrivent en .zip, .7z ou .rar. Le reste du code ne lit que des zip : les deux autres formats y sont convertis.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{bail, ensure, Context, Result};
use zip::write::SimpleFileOptions;

/// Au-delà, une archive n'est pas un mod : elle remplirait le disque.
const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 50_000;

#[derive(Debug, PartialEq)]
pub enum Format {
    Zip,
    SevenZ,
    Rar,
}

/// D'après les premiers octets : l'extension d'un fichier téléchargé peut mentir.
pub fn format(path: &Path) -> Result<Format> {
    let mut head = [0u8; 6];
    let read = File::open(path).context(tr!("Fichier introuvable"))?.read(&mut head)?;
    let head = &head[..read];
    Ok(if head.starts_with(b"PK") {
        Format::Zip
    } else if head.starts_with(&[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C]) {
        Format::SevenZ
    } else if head.starts_with(b"Rar!") {
        Format::Rar
    } else {
        bail!(tr!("Ce fichier n'est pas une archive .zip, .7z ou .rar lisible"))
    })
}

/// Recopie une archive .7z ou .rar dans un zip sans compression.
/// Rien n'est écrit ailleurs : les noms de fichiers sont vérifiés à l'extraction du zip.
pub fn to_zip(path: &Path, format: Format, out: &Path) -> Result<()> {
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut zip = Writer { zip: zip::ZipWriter::new(File::create(out)?), bytes: 0, files: 0 };
    let result = match format {
        Format::SevenZ => seven_z(path, &mut zip),
        Format::Rar => rar(path, &mut zip),
        Format::Zip => bail!(tr!("Cette archive est déjà un zip")),
    };
    let result = result.and_then(|()| Ok(zip.zip.finish().map(drop)?));
    if result.is_err() {
        let _ = fs::remove_file(out);
    }
    result
}

struct Writer {
    zip: zip::ZipWriter<File>,
    bytes: u64,
    files: usize,
}

impl Writer {
    fn add(&mut self, name: &str, size: u64, data: &mut dyn Read) -> Result<()> {
        self.bytes = self.bytes.saturating_add(size);
        self.files += 1;
        ensure!(self.bytes <= MAX_BYTES && self.files <= MAX_FILES, tr!("Cette archive est trop grosse pour être un mod"));
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
        self.zip.start_file(name.replace('\\', "/"), options)?;
        // La taille annoncée peut mentir : rien n'est lu au-delà.
        let copied = std::io::copy(&mut data.take(size.saturating_add(1)), &mut self.zip)?;
        ensure!(copied <= size, tr!("Archive illisible"));
        self.zip.flush()?;
        Ok(())
    }
}

fn seven_z(path: &Path, zip: &mut Writer) -> Result<()> {
    let mut reader = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())
        .context(tr!("Archive .7z illisible ou protégée par un mot de passe"))?;
    let mut failed = None;
    reader
        .for_each_entries(|entry, data| {
            if entry.is_directory() {
                return Ok(true);
            }
            if let Err(e) = zip.add(entry.name(), entry.size(), data) {
                failed = Some(e);
                return Err(std::io::Error::other("interrompu").into());
            }
            Ok(true)
        })
        .map_err(|e| failed.take().unwrap_or_else(|| anyhow::anyhow!(tr!("Archive .7z illisible : {0}", e))))
}

fn rar(path: &Path, zip: &mut Writer) -> Result<()> {
    let unreadable = |e: rar_reader::Error| anyhow::anyhow!(tr!("Archive .rar illisible : {0}", e));
    let mut archive = rar_reader::Archive::open_path(path, rar_reader::Limits::default()).map_err(unreadable)?;
    for index in 0..archive.entries().len() {
        let entry = &archive.entries()[index];
        if !entry.is_file() {
            continue;
        }
        ensure!(!entry.encrypted, tr!("Cette archive est protégée par un mot de passe"));
        let (name, size) = (entry.name.clone(), entry.size);
        ensure!(size <= MAX_BYTES, tr!("Cette archive est trop grosse pour être un mod"));
        let data = archive.extract_to_vec(index).map_err(unreadable)?;
        zip.add(&name, size, &mut data.as_slice())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_7z_devient_un_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let (source, out) = (tmp.path().join("mod.zip"), tmp.path().join("out.zip"));
        let mut writer = sevenz_rust2::ArchiveWriter::create(&source).unwrap();
        let entry = sevenz_rust2::ArchiveEntry::new_file("dossier/Mod.dll");
        writer.push_archive_entry(entry, Some("contenu".as_bytes())).unwrap();
        writer.finish().unwrap();
        // L'extension ment : ce sont les octets qui décident.
        assert_eq!(format(&source).unwrap(), Format::SevenZ);
        to_zip(&source, Format::SevenZ, &out).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        let mut text = String::new();
        zip.by_name("dossier/Mod.dll").unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "contenu");
    }

    #[test]
    fn un_fichier_quelconque_est_refuse() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("faux.rar");
        fs::write(&file, "pas une archive").unwrap();
        assert!(format(&file).is_err());
    }
}
