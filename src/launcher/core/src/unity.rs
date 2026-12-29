//! Jeux Unity installés par Steam : reflet isolé du jeu et installation de son chargeur de mods.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::files::{is_dir_link, link_dir, link_or_copy, safe_rel, unlink_dir};
use crate::model::{Backend, Game, Loader};

pub struct UnityGame {
    pub name: &'static str,
    pub app_id: u32,
    pub exe: &'static str,
    data_dir: &'static str,
    /// Nom du jeu dans les adresses de Thunderstore.
    pub community: &'static str,
    pub loader: Loader,
    /// Paquet Thunderstore du chargeur.
    pub package: &'static str,
}

const BEPINEX: &str = "BepInEx-BepInExPack";

/// Source : schéma publié par Thunderstore (https://thunderstore.io/api/experimental/schema/dev/latest/).
/// `None` pour un jeu qui ne passe pas par Steam.
pub fn game(game: Game) -> Option<&'static UnityGame> {
    Some(match game {
        Game::Minecraft => return None,
        Game::Schedule1 => &UnityGame {
            name: "Schedule I",
            app_id: 3164500,
            exe: "Schedule I.exe",
            data_dir: "Schedule I_Data",
            community: "schedule-i",
            loader: Loader::MelonLoader,
            package: "LavaGang-MelonLoader",
        },
        Game::LethalCompany => &UnityGame {
            name: "Lethal Company",
            app_id: 1966720,
            exe: "Lethal Company.exe",
            data_dir: "Lethal Company_Data",
            community: "lethal-company",
            loader: Loader::BepInEx,
            package: BEPINEX,
        },
        Game::Repo => &UnityGame {
            name: "R.E.P.O.",
            app_id: 3241660,
            exe: "REPO.exe",
            data_dir: "REPO_Data",
            community: "repo",
            loader: Loader::BepInEx,
            package: BEPINEX,
        },
        Game::Peak => &UnityGame {
            name: "PEAK",
            app_id: 3527290,
            exe: "PEAK.exe",
            data_dir: "PEAK_Data",
            community: "peak",
            loader: Loader::BepInEx,
            package: "BepInEx-BepInExPack_PEAK",
        },
        Game::Valheim => &UnityGame {
            name: "Valheim",
            app_id: 892970,
            exe: "valheim.exe",
            data_dir: "valheim_Data",
            community: "valheim",
            loader: Loader::BepInEx,
            package: "denikson-BepInExPack_Valheim",
        },
        Game::ContentWarning => &UnityGame {
            name: "Content Warning",
            app_id: 2881650,
            exe: "Content Warning.exe",
            data_dir: "Content Warning_Data",
            community: "content-warning",
            loader: Loader::BepInEx,
            package: BEPINEX,
        },
    })
}

pub const GAMES: [Game; 6] = [Game::Schedule1, Game::LethalCompany, Game::Repo, Game::Peak, Game::Valheim, Game::ContentWarning];

/// Seuls ces éléments viennent de Steam : tout mod déjà présent dans le dossier du jeu est ignoré.
/// C'est ce que Unity pose à côté de l'exécutable ; chaque jeu n'en a qu'une partie.
const FILES: [&str; 6] =
    ["UnityPlayer.dll", "GameAssembly.dll", "baselib.dll", "dstorage.dll", "dstoragecore.dll", "UnityCrashHandler64.exe"];
const DIRS: [&str; 2] = ["MonoBleedingEdge", "D3D12"];

/// Dossiers où le chargeur cherche les mods, créés d'avance.
fn mod_dirs(loader: Loader) -> &'static [&'static str] {
    match loader {
        Loader::BepInEx => &["BepInEx/plugins", "BepInEx/config"],
        _ => &["Mods", "Plugins", "UserLibs", "UserData"],
    }
}

pub fn backend(dir: &Path) -> Backend {
    if dir.join("GameAssembly.dll").is_file() {
        Backend::Il2cpp
    } else {
        Backend::Mono
    }
}

impl UnityGame {
    pub fn is_dir(&self, dir: &Path) -> bool {
        dir.join(self.exe).is_file() && dir.join(self.data_dir).is_dir()
    }

    /// Reflète le jeu installé dans l'environnement, sans rien écrire dans le dossier de Steam.
    /// Appelé avant chaque lancement pour suivre les mises à jour du jeu.
    pub fn mirror(&self, steam_game: &Path, dest: &Path) -> Result<()> {
        if !self.is_dir(steam_game) {
            bail!("{} est introuvable dans {}", self.name, steam_game.display());
        }
        fs::create_dir_all(dest)?;
        for name in FILES.into_iter().chain([self.exe]) {
            let (src, out) = (steam_game.join(name), dest.join(name));
            if src.is_file() {
                link_or_copy(&src, &out)?;
            } else if out.exists() {
                fs::remove_file(&out)?;
            }
        }
        for name in DIRS.into_iter().chain([self.data_dir]) {
            let (src, link) = (steam_game.join(name), dest.join(name));
            if is_dir_link(&link) {
                unlink_dir(&link)?;
            } else if link.exists() {
                bail!("{} n'est pas un lien vers le jeu. Recrée cet environnement.", link.display());
            }
            if src.is_dir() {
                link_dir(&src, &link).with_context(|| format!("Lien vers {} impossible", src.display()))?;
            }
        }
        for name in mod_dirs(self.loader) {
            fs::create_dir_all(dest.join(name))?;
        }
        // Sans ce fichier, le jeu se referme pour redémarrer depuis Steam, donc sans les mods.
        fs::write(dest.join("steam_appid.txt"), self.app_id.to_string())?;
        Ok(())
    }

    pub fn spawn(&self, dir: &Path) -> Result<tokio::process::Child> {
        let exe: PathBuf = dir.join(self.exe);
        tokio::process::Command::new(&exe)
            .current_dir(dir)
            .env("SteamAppId", self.app_id.to_string())
            .env("SteamGameId", self.app_id.to_string())
            .spawn()
            .with_context(|| format!("{} n'a pas pu démarrer", self.name))
    }
}

/// Installe le chargeur depuis son paquet Thunderstore : la DLL d'amorçage à côté du jeu, et son dossier.
pub fn install_loader(loader: Loader, archive: &Path, dest: &Path) -> Result<()> {
    let name = loader.name();
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).with_context(|| format!("Archive de {name} illisible"))?;
    let mut proxy = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = safe_rel(entry.name()) else { bail!("Archive de {name} refusée") };
        let Some((rel, is_proxy)) = loader_file(loader, &rel) else { continue };
        proxy |= is_proxy;
        let out = dest.join(rel);
        fs::create_dir_all(out.parent().unwrap_or(dest))?;
        std::io::copy(&mut entry, &mut fs::File::create(&out)?)?;
    }
    let folder = if loader == Loader::BepInEx { "BepInEx/core" } else { "MelonLoader" };
    if !proxy || !dest.join(folder).is_dir() {
        bail!("Cette version de {name} n'a pas le format attendu");
    }
    Ok(())
}

/// Destination d'un fichier du paquet, et s'il s'agit de la DLL d'amorçage. `None` : fichier inutile ici.
fn loader_file(loader: Loader, rel: &Path) -> Option<(PathBuf, bool)> {
    let is_root = |p: &Path| p.components().count() == 1;
    if loader == Loader::BepInEx {
        // Tout est rangé dans un dossier « BepInExPack… », à côté de la présentation du paquet.
        let pack = rel.components().next()?.as_os_str().to_str()?;
        let inner = rel.strip_prefix(pack).ok().filter(|_| pack.starts_with("BepInExPack"))?;
        let is_proxy = inner == Path::new("winhttp.dll");
        let wanted = is_proxy || inner.starts_with("BepInEx") || (is_root(inner) && [Path::new("doorstop_config.ini"), Path::new(".doorstop_version")].contains(&inner));
        return wanted.then(|| (inner.to_path_buf(), is_proxy));
    }
    let is_proxy = is_root(rel) && rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"));
    (is_proxy || rel.starts_with("MelonLoader")).then(|| (rel.to_path_buf(), is_proxy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn le_miroir_ignore_les_mods_deja_installes() {
        let schedule = game(Game::Schedule1).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("steam");
        for d in [schedule.data_dir, "Mods", "MelonLoader"] {
            fs::create_dir_all(steam.join(d)).unwrap();
        }
        for f in [schedule.exe, "GameAssembly.dll", "UnityPlayer.dll", "version.dll", "Mods/Autre.dll"] {
            fs::write(steam.join(f), b"v1").unwrap();
        }
        let env = tmp.path().join("env");
        schedule.mirror(&steam, &env).unwrap();
        assert!(env.join("Schedule I_Data").is_dir());
        assert!(!env.join("version.dll").exists());
        assert!(!env.join("Mods/Autre.dll").exists());
        assert_eq!(backend(&env), Backend::Il2cpp);

        // Mise à jour Steam (fichier remplacé), puis passage à la branche Mono.
        fs::remove_file(steam.join("UnityPlayer.dll")).unwrap();
        fs::write(steam.join("UnityPlayer.dll"), b"v2").unwrap();
        fs::remove_file(steam.join("GameAssembly.dll")).unwrap();
        fs::create_dir_all(steam.join("MonoBleedingEdge")).unwrap();
        schedule.mirror(&steam, &env).unwrap();
        assert_eq!(fs::read(env.join("UnityPlayer.dll")).unwrap(), b"v2");
        assert_eq!(backend(&env), Backend::Mono);
        assert!(env.join("MonoBleedingEdge").is_dir());
        assert_eq!(fs::read(steam.join("version.dll")).unwrap(), b"v1");
    }

    #[test]
    fn chaque_jeu_bepinex_se_reflete_avec_son_chargeur() {
        let tmp = tempfile::tempdir().unwrap();
        let pack = tmp.path().join("pack.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
        for f in ["manifest.json", "BepInExPack_X/winhttp.dll", "BepInExPack_X/doorstop_config.ini", "BepInExPack_X/start_game_bepinex.sh", "BepInExPack_X/BepInEx/core/BepInEx.Preloader.dll"] {
            z.start_file(f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"nous").unwrap();
        }
        z.finish().unwrap();

        for g in GAMES.into_iter().filter_map(game).filter(|g| g.loader == Loader::BepInEx) {
            let (steam, env) = (tmp.path().join(g.community), tmp.path().join(format!("{}-env", g.community)));
            assert!(g.mirror(&steam, &env).is_err(), "dossier vide refusé");
            // Un BepInEx déjà posé dans le dossier de Steam ne doit ni être repris, ni être modifié.
            fs::create_dir_all(steam.join(g.data_dir)).unwrap();
            fs::create_dir_all(steam.join("BepInEx/plugins")).unwrap();
            for f in [g.exe, "UnityPlayer.dll", "winhttp.dll", "BepInEx/plugins/Ancien.dll"] {
                fs::write(steam.join(f), b"steam").unwrap();
            }
            g.mirror(&steam, &env).unwrap();
            install_loader(g.loader, &pack, &env).unwrap();
            g.mirror(&steam, &env).unwrap();
            assert_eq!(fs::read(env.join("winhttp.dll")).unwrap(), b"nous");
            assert_eq!(fs::read(steam.join("winhttp.dll")).unwrap(), b"steam");
            assert!(env.join("BepInEx/core/BepInEx.Preloader.dll").is_file() && env.join("BepInEx/plugins").is_dir());
            assert!(!env.join("BepInEx/plugins/Ancien.dll").exists() && !env.join("start_game_bepinex.sh").exists());
            assert_eq!(fs::read_to_string(env.join("steam_appid.txt")).unwrap(), g.app_id.to_string());
            assert_eq!(backend(&env), Backend::Mono);
        }
    }

    #[test]
    fn refuse_un_paquet_qui_n_est_pas_le_chargeur() {
        let tmp = tempfile::tempdir().unwrap();
        let pack = tmp.path().join("pack.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
        z.start_file("plugins/X.dll", zip::write::SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
        assert!(install_loader(Loader::BepInEx, &pack, tmp.path()).is_err());
    }
}
