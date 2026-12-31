//! Raccourci Windows qui ouvre Mz Launcher sur un environnement.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::imageops::{resize, FilterType};
use image::ExtendedColorType;

/// L'argument que le raccourci passe à l'application, avant l'identifiant de l'environnement.
pub const PLAY_ARG: &str = "--jouer";

/// Convertit un logo (PNG ou WebP) en icône Windows, aux tailles que l'Explorateur affiche.
pub fn to_ico(logo: &[u8]) -> Result<Vec<u8>> {
    let logo = image::load_from_memory(logo).context(tr!("Logo illisible"))?.into_rgba8();
    let frames = [16, 24, 32, 48, 64, 128, 256]
        .into_iter()
        .map(|size| IcoFrame::as_png(resize(&logo, size, size, FilterType::Lanczos3).as_raw(), size, size, ExtendedColorType::Rgba8))
        .collect::<image::ImageResult<Vec<_>>>()?;
    let mut out = vec![];
    IcoEncoder::new(&mut out).encode_images(&frames)?;
    Ok(out)
}

/// Nom de fichier permis par Windows, à partir du nom de l'environnement.
fn file_stem(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).collect();
    match clean.trim_matches([' ', '.']) {
        "" => "Environnement".into(),
        stem => stem.to_owned(),
    }
}

/// Un emplacement libre, ou déjà occupé par le raccourci de ce même environnement. Ceux des autres ne sont pas écrasés.
fn destination(dir: &Path, name: &str, args: &str) -> Result<PathBuf> {
    let stem = file_stem(name);
    // Un .lnk range ses arguments en UTF-16.
    let needle: Vec<u8> = args.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let ours = |path: &Path| fs::read(path).is_ok_and(|raw| raw.windows(needle.len()).any(|w| w == needle));
    let candidates = [format!("{stem}.lnk"), format!("{stem} (Mz Launcher).lnk")]
        .into_iter()
        .chain((2..20).map(|n| format!("{stem} (Mz Launcher {n}).lnk")));
    for file in candidates {
        let path = dir.join(file);
        if !path.exists() || ours(&path) {
            return Ok(path);
        }
    }
    bail!(tr!("Trop de raccourcis portent déjà ce nom sur le Bureau"))
}

/// Crée (ou refait) le raccourci dans `dir` et renvoie son chemin. `icon` : le programme dont prendre le logo.
pub fn create(dir: &Path, name: &str, id: &str, target: &Path, icon: Option<&Path>) -> Result<PathBuf> {
    let args = format!("{PLAY_ARG} {id}");
    let path = destination(dir, name, &args)?;
    write(&path, &windows_path(target), &args, &windows_path(icon.unwrap_or(target)))?;
    Ok(path)
}

/// Steam donne son dossier avec des « / » ; un raccourci attend des « \ ».
fn windows_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_string_lossy().replace('/', "\\").into()
    } else {
        path.to_owned()
    }
}

#[cfg(windows)]
fn write(path: &Path, target: &Path, args: &str, icon: &Path) -> Result<()> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let save = || -> windows::core::Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target.as_os_str()))?;
            link.SetArguments(&HSTRING::from(args))?;
            if let Some(dir) = target.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_os_str()), true)
        }
    };
    // Sur un fil dédié : COM s'y initialise à notre façon, sans gêner celui qui appelle.
    std::thread::scope(|s| {
        s.spawn(|| unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = save();
            CoUninitialize();
            result
        })
        .join()
    })
    .map_err(|_| anyhow::anyhow!(tr!("La création du raccourci a échoué")))?
    .context(tr!("Le raccourci n'a pas pu être créé sur le Bureau"))
}

#[cfg(not(windows))]
fn write(path: &Path, target: &Path, args: &str, icon: &Path) -> Result<()> {
    // Hors Windows (tests), un fichier témoin à la place du .lnk.
    let text = format!("{}\n{}\n", target.display(), icon.display());
    let mut raw: Vec<u8> = args.encode_utf16().flat_map(u16::to_le_bytes).collect();
    raw.extend_from_slice(text.as_bytes());
    Ok(fs::write(path, raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_converti_en_icone() {
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_pixel(192, 192, image::Rgba([1, 2, 3, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let ico = to_ico(png.get_ref()).unwrap();
        assert_eq!(&ico[..6], [0, 0, 1, 0, 7, 0], "sept tailles");
        assert!(to_ico(b"<html>").is_err());
    }

    #[test]
    fn les_raccourcis_des_autres_sont_gardes() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("Schedule I.lnk"), "celui du joueur").unwrap();
        let exe = Path::new("mz.exe");
        let first = create(tmp.path(), "Schedule I", "abc", exe, None).unwrap();
        assert_eq!(first.file_name().unwrap(), "Schedule I (Mz Launcher).lnk");
        assert_eq!(create(tmp.path(), "Schedule I", "abc", exe, None).unwrap(), first, "refait au même endroit");
        let other = create(tmp.path(), "Schedule I", "def", exe, None).unwrap();
        assert_eq!(other.file_name().unwrap(), "Schedule I (Mz Launcher 2).lnk");
        assert_eq!(fs::read_to_string(tmp.path().join("Schedule I.lnk")).unwrap(), "celui du joueur");
        assert_eq!(file_stem(r#"..\a:b*?"<>| "#), "ab");
    }
}
