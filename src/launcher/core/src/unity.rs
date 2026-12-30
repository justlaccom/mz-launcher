//! Jeux Unity installés par Steam : reflet isolé du jeu et installation de son chargeur de mods.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::files::{is_dir_link, link_dir, link_or_copy, safe_rel, unlink_dir};
use crate::model::{Backend, Game, Loader};

#[derive(Debug, Deserialize)]
pub struct UnityGame {
    pub id: &'static str,
    pub name: &'static str,
    pub app_id: u32,
    pub exe: &'static str,
    /// Nom du jeu dans les adresses de Thunderstore.
    pub community: &'static str,
    pub loader: Loader,
    /// Paquet Thunderstore du chargeur.
    pub package: &'static str,
    /// Chargeur à prendre à la place si la version installée du jeu est en Mono.
    #[serde(default)]
    mono_package: Option<&'static str>,
    /// Numéro du jeu chez GameBanana, quand il y a des mods.
    #[serde(default)]
    pub gamebanana: Option<u32>,
}

/// Un catalogue léger qui propose le BepInEx commun, pour les jeux dont le catalogue ne l'a pas.
const COMMON_CATALOG: &str = "mage-arena";

/// Table partagée avec l'interface et le site.
/// Source : schéma publié par Thunderstore (https://thunderstore.io/api/experimental/schema/dev/latest/).
static GAMES: LazyLock<Vec<UnityGame>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../shared/games.json")).expect("games.json est embarqué et testé"));

pub fn games() -> &'static [UnityGame] {
    &GAMES
}

/// `None` pour un jeu qui ne passe pas par Steam.
pub fn game(game: Game) -> Option<&'static UnityGame> {
    GAMES.iter().find(|g| g.id == game.id())
}

/// Unity remplace ces fichiers d'une version à l'autre : ceux qui ont disparu du jeu disparaissent du reflet.
const ENGINE: [&str; 6] =
    ["UnityPlayer.dll", "GameAssembly.dll", "baselib.dll", "dstorage.dll", "dstoragecore.dll", "UnityCrashHandler64.exe"];

/// Ce qu'un gestionnaire de mods a pu laisser dans le dossier de Steam. Rien de cela n'entre dans un environnement.
fn is_modding(name: &str) -> bool {
    const NAMES: [&str; 18] = [
        "corlibs", "dotnet", "mono", "mono_fix", "unstripped_corlib", "plugins", "userdata", "userlibs", "libdoorstop.so",
        // DLL que Windows charge d'abord à côté du jeu : c'est ainsi que les chargeurs démarrent.
        "winhttp.dll", "version.dll", "winmm.dll", "dinput8.dll", "dsound.dll", "dxgi.dll", "d3d9.dll", "d3d11.dll", "psapi.dll",
    ];
    let name = name.to_lowercase();
    NAMES.contains(&name.as_str())
        || ["mods", "doorstop", ".doorstop", "vortex"].iter().any(|p| name.starts_with(p))
        || name.contains("bepinex")
        || name.contains("melonloader")
        || name == "steam_appid.txt"
}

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
    pub fn game(&self) -> Game {
        Game::from_id(self.id).expect("le jeu vient de la table")
    }

    fn data_dir(&self) -> String {
        format!("{}_Data", self.exe.trim_end_matches(".exe"))
    }

    pub fn is_dir(&self, dir: &Path) -> bool {
        dir.join(self.exe).is_file() && dir.join(self.data_dir()).is_dir()
    }

    /// Catalogue et paquet du chargeur qui convient au moteur du jeu installé.
    pub fn loader_source(&self, backend: Backend) -> (&'static str, &'static str) {
        match self.mono_package {
            Some(package) if backend == Backend::Mono => (COMMON_CATALOG, package),
            _ => (self.community, self.package),
        }
    }

    /// Reflète le jeu installé dans l'environnement, sans rien écrire dans le dossier de Steam.
    /// Appelé avant chaque lancement pour suivre les mises à jour du jeu.
    pub fn mirror(&self, steam_game: &Path, dest: &Path) -> Result<()> {
        if !self.is_dir(steam_game) {
            bail!(tr!("{0} est introuvable dans {1}", self.name, steam_game.display()));
        }
        fs::create_dir_all(dest)?;
        // Tous les liens de ce dossier sont les nôtres : on repart de zéro.
        for entry in fs::read_dir(dest)?.flatten() {
            if is_dir_link(&entry.path()) {
                unlink_dir(&entry.path())?;
            }
        }
        for name in ENGINE.into_iter().filter(|n| !steam_game.join(n).exists()) {
            let stale = dest.join(name);
            if stale.is_file() {
                fs::remove_file(&stale)?;
            }
        }
        let data_dir = self.data_dir();
        for entry in fs::read_dir(steam_game)?.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            if is_modding(&name) {
                continue;
            }
            let (src, out) = (entry.path(), dest.join(&name));
            if src.is_dir() {
                if !out.exists() {
                    link_dir(&src, &out).with_context(|| tr!("Lien vers {0} impossible", src.display()))?;
                } else if name.eq_ignore_ascii_case(&data_dir) {
                    bail!(tr!("{0} n'est pas un lien vers le jeu. Recrée cet environnement.", out.display()));
                }
            } else if [".exe", ".dll"].iter().any(|e| name.to_lowercase().ends_with(e)) {
                link_or_copy(&src, &out)?;
            } else {
                // Un fichier que le jeu peut modifier : une copie, jamais un lien vers l'original.
                copy_if_newer(&src, &out)?;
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
            .with_context(|| tr!("{0} n'a pas pu démarrer", self.name))
    }
}

/// Copie le dossier de jeu d'un environnement. Les liens vers les dossiers du jeu ne sont pas suivis : le reflet les
/// recrée avant le prochain lancement. Tout ce que les mods peuvent réécrire devient une copie indépendante.
pub fn copy_game(from: &Path, to: &Path) -> Result<()> {
    copy_dir(from, to, true)
}

fn copy_dir(from: &Path, to: &Path, top: bool) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (src, out) = (entry.path(), to.join(entry.file_name()));
        if is_dir_link(&src) {
            continue;
        }
        if src.is_dir() {
            copy_dir(&src, &out, false)?;
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // L'exécutable et les DLL du jeu sont déjà des liens vers ceux de Steam : inutile d'en faire des copies.
        if top && !is_modding(&name) && (name.ends_with(".exe") || name.ends_with(".dll")) {
            link_or_copy(&src, &out)?;
        } else {
            fs::copy(&src, &out).with_context(|| tr!("Copie de {0} impossible", src.display()))?;
        }
    }
    Ok(())
}

fn copy_if_newer(src: &Path, dest: &Path) -> Result<()> {
    let modified = |p: &Path| p.metadata().and_then(|m| m.modified());
    if modified(dest).is_ok_and(|ours| modified(src).is_ok_and(|theirs| theirs <= ours)) {
        return Ok(());
    }
    fs::copy(src, dest).with_context(|| tr!("Copie de {0} impossible", src.display()))?;
    Ok(())
}

/// Installe le chargeur depuis son paquet Thunderstore : la DLL d'amorçage à côté du jeu, et son dossier.
pub fn install_loader(loader: Loader, archive: &Path, dest: &Path) -> Result<()> {
    let name = loader.name();
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).with_context(|| tr!("Archive de {0} illisible", name))?;
    // Le paquet range parfois tout dans un dossier : celui de la DLL d'amorçage.
    let names: Vec<PathBuf> = zip.file_names().filter_map(safe_rel).collect();
    let root = names.iter().find(|n| n.file_name().is_some_and(|f| f == "winhttp.dll")).and_then(|n| n.parent()).unwrap_or(Path::new("")).to_path_buf();
    let mut proxy = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = safe_rel(entry.name()) else { bail!(tr!("Archive de {0} refusée", name)) };
        let Some((rel, is_proxy)) = loader_file(loader, &root, &rel) else { continue };
        proxy |= is_proxy;
        // Jamais à travers un lien : ce serait écrire dans le dossier de Steam.
        if let Some(top) = rel.components().next().map(|c| dest.join(c)).filter(|t| is_dir_link(t)) {
            unlink_dir(&top)?;
        }
        let out = dest.join(rel);
        if out.is_file() {
            fs::remove_file(&out)?;
        }
        fs::create_dir_all(out.parent().unwrap_or(dest))?;
        std::io::copy(&mut entry, &mut fs::File::create(&out)?)?;
    }
    let folder = if loader == Loader::BepInEx { "BepInEx/core" } else { "MelonLoader" };
    if !proxy || !dest.join(folder).is_dir() {
        bail!(tr!("Cette version de {0} n'a pas le format attendu", name));
    }
    Ok(())
}

/// Destination d'un fichier du paquet, et s'il s'agit de la DLL d'amorçage. `None` : fichier inutile ici.
fn loader_file(loader: Loader, root: &Path, rel: &Path) -> Option<(PathBuf, bool)> {
    let is_root = |p: &Path| p.components().count() == 1;
    let has_ext = |p: &Path, all: &[&str]| p.extension().is_some_and(|e| all.iter().any(|x| e.eq_ignore_ascii_case(x)));
    if loader == Loader::BepInEx {
        let inner = rel.strip_prefix(root).ok()?;
        // Selon le jeu, le chargeur a aussi « dotnet », « corlibs », « mono »… Seuls la présentation du paquet et Linux sont écartés.
        let useless = inner.starts_with("doorstop_libs") || (is_root(inner) && has_ext(inner, &["md", "txt", "png", "json", "sh", "so", "dylib"]));
        return (!useless).then(|| (inner.to_path_buf(), inner == Path::new("winhttp.dll")));
    }
    let is_proxy = is_root(rel) && has_ext(rel, &["dll"]);
    (is_proxy || rel.starts_with("MelonLoader")).then(|| (rel.to_path_buf(), is_proxy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn by_id(id: &str) -> &'static UnityGame {
        games().iter().find(|g| g.id == id).unwrap()
    }

    #[test]
    fn la_table_des_jeux_est_coherente() {
        let unique = |f: fn(&UnityGame) -> String| games().iter().map(f).collect::<std::collections::HashSet<_>>().len();
        assert_eq!((unique(|g| g.id.into()), unique(|g| g.app_id.to_string()), unique(|g| g.name.to_lowercase())), (games().len(), games().len(), games().len()));
        for g in games() {
            assert!(g.exe.ends_with(".exe") && !g.exe.contains(['/', '\\']), "{}", g.id);
            assert_eq!(crate::thunderstore::loader_of(g.package), Some(g.loader), "{}", g.id);
            assert_eq!(serde_json::to_string(&g.game()).unwrap(), format!("\"{}\"", g.id));
        }
        // Identifiants écrits dans les environnements des versions précédentes.
        for old in ["schedule1", "minecraft", "lethalcompany", "repo", "peak", "valheim", "contentwarning"] {
            assert!(Game::from_id(old).is_some(), "{old}");
        }
        assert!(serde_json::from_str::<Game>("\"inconnu\"").is_err());
        assert_eq!(by_id("lucky-shot").loader_source(Backend::Mono), (COMMON_CATALOG, "BepInEx-BepInExPack"));
        assert_eq!(by_id("lucky-shot").loader_source(Backend::Il2cpp), ("lucky-shot", "BepInEx-BepInExPack_IL2CPP"));
    }

    #[test]
    fn le_reflet_garde_les_fichiers_propres_au_jeu() {
        let g = by_id("dyson-sphere-program");
        let tmp = tempfile::tempdir().unwrap();
        let (steam, env) = (tmp.path().join("steam"), tmp.path().join("env"));
        for d in ["DSPGAME_Data", "Locale", "corlibs", "dotnet"] {
            fs::create_dir_all(steam.join(d)).unwrap();
        }
        for f in ["DSPGAME.exe", "steam_api64.dll", "reglages.ini", "winhttp.dll", "corlibs/ancien.dll"] {
            fs::write(steam.join(f), b"steam").unwrap();
        }
        g.mirror(&steam, &env).unwrap();
        assert!(is_dir_link(&env.join("Locale")) && env.join("steam_api64.dll").is_file());
        assert!(!env.join("winhttp.dll").exists() && !env.join("corlibs").exists());
        // Le jeu modifie son réglage : l'original ne bouge pas, et le reflet suivant garde la modification.
        fs::write(env.join("reglages.ini"), b"moi").unwrap();
        g.mirror(&steam, &env).unwrap();
        assert_eq!(fs::read(env.join("reglages.ini")).unwrap(), b"moi");
        assert_eq!(fs::read(steam.join("reglages.ini")).unwrap(), b"steam");

        // Un paquet sans dossier de tête, et un dossier qui porte le nom d'un lien vers le jeu.
        let pack = tmp.path().join("pack.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
        for f in ["README.md", "winhttp.dll", "BepInEx/core/BepInEx.dll", "Locale/x.dll", "steam_api64.dll"] {
            z.start_file(f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"nous").unwrap();
        }
        z.finish().unwrap();
        install_loader(Loader::BepInEx, &pack, &env).unwrap();
        assert!(env.join("Locale/x.dll").is_file() && !env.join("README.md").exists());
        assert!(!steam.join("Locale/x.dll").exists());
        assert_eq!(fs::read(steam.join("steam_api64.dll")).unwrap(), b"steam");
        g.mirror(&steam, &env).unwrap();
        assert!(env.join("Locale/x.dll").is_file());
    }

    #[test]
    fn le_miroir_ignore_les_mods_deja_installes() {
        let schedule = by_id("schedule1");
        let tmp = tempfile::tempdir().unwrap();
        let steam = tmp.path().join("steam");
        for d in ["Schedule I_Data", "Mods", "MelonLoader"] {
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
        for f in ["manifest.json", "BepInExPack_X/winhttp.dll", "BepInExPack_X/doorstop_config.ini", "BepInExPack_X/start_game_bepinex.sh", "BepInExPack_X/dotnet/coreclr.dll", "BepInExPack_X/BepInEx/core/BepInEx.Preloader.dll"] {
            z.start_file(f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"nous").unwrap();
        }
        z.finish().unwrap();

        for g in games().iter().filter(|g| g.loader == Loader::BepInEx) {
            let (steam, env) = (tmp.path().join(g.id), tmp.path().join(format!("{}-env", g.id)));
            assert!(g.mirror(&steam, &env).is_err(), "dossier vide refusé");
            // Un BepInEx déjà posé dans le dossier de Steam ne doit ni être repris, ni être modifié.
            fs::create_dir_all(steam.join(g.data_dir())).unwrap();
            fs::create_dir_all(steam.join("BepInEx/plugins")).unwrap();
            for f in [g.exe, "UnityPlayer.dll", "winhttp.dll", "BepInEx/plugins/Ancien.dll"] {
                fs::write(steam.join(f), b"steam").unwrap();
            }
            g.mirror(&steam, &env).unwrap();
            install_loader(g.loader, &pack, &env).unwrap();
            g.mirror(&steam, &env).unwrap();
            assert_eq!(fs::read(env.join("winhttp.dll")).unwrap(), b"nous");
            assert_eq!(fs::read(steam.join("winhttp.dll")).unwrap(), b"steam");
            assert!(env.join("dotnet/coreclr.dll").is_file());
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
