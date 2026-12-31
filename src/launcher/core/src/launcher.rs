use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use futures_util::{stream, StreamExt};
use tokio::sync::Mutex;

use crate::files::{remove_tree, safe_name, safe_rel, with_disabled, write_atomic};
use crate::model::*;
use crate::net::{Checksum, Net};
use crate::share::Share;
use crate::store::Store;
use crate::thunderstore::{Catalog, Target};
use crate::unity::{self, UnityGame};
use crate::{archive, diagnose, gamebanana, loaders, minecraft, modrinth, shortcut, stats, steam, thunderstore, update};

const PAGE: usize = 30;

/// Sans Iris (Oculus pour Forge), un shader ne s'affiche pas.
const IRIS: &str = "YL57xq9U";
const OCULUS: &str = "GchcoXML";
/// Le mod qui lit les personnages de Bomb Rush Cyberfunk.
const CREWBOOM: &str = "SoftGoat-CrewBoom";

/// Réglages d'un profil Minecraft et ce que ce PC permet.
#[derive(Debug, serde::Serialize)]
pub struct MinecraftSettings {
    #[serde(flatten)]
    pub settings: McSettings,
    pub max_memory: u32,
}

/// Comment la dernière partie d'un environnement s'est terminée.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Exit {
    pub seconds: u64,
    pub success: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct Diagnosis {
    /// Un journal a été écrit pendant la dernière partie.
    pub analyzed: bool,
    /// L'environnement a déjà été lancé.
    pub played: bool,
    /// Fin de la dernière partie, si elle a eu lieu depuis l'ouverture de l'application.
    pub exit: Option<Exit>,
    #[serde(flatten)]
    pub findings: diagnose::Findings,
}

impl Diagnosis {
    /// Un mod n'a pas pu se charger, ou le jeu s'est refermé presque aussitôt : à montrer sans attendre.
    pub fn serious(&self) -> bool {
        self.findings.suspects.iter().any(|s| s.failed && s.enabled)
            || self.exit.is_some_and(|e| e.seconds < 60 || (!e.success && e.seconds < 180))
    }
}

type CatalogSlot = Arc<Mutex<Option<(Instant, Catalog)>>>;

pub struct Launcher {
    store: Store,
    net: Net,
    minecraft_dir: PathBuf,
    /// Un catalogue par jeu, chacun avec son verrou : charger celui d'un jeu ne bloque pas les autres.
    catalogs: StdMutex<HashMap<&'static str, CatalogSlot>>,
    /// Une seule modification à la fois : deux installations simultanées ne s'écrasent pas.
    writing: Mutex<()>,
    running: StdMutex<HashSet<String>>,
    exits: StdMutex<HashMap<String, Exit>>,
}

impl Launcher {
    pub fn new(root: PathBuf, minecraft_dir: PathBuf) -> Result<Self> {
        Ok(Self {
            store: Store::new(root),
            net: Net::new()?,
            minecraft_dir,
            catalogs: StdMutex::new(HashMap::new()),
            writing: Mutex::new(()),
            running: StdMutex::new(HashSet::new()),
            exits: Default::default(),
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }
    pub fn net(&self) -> &Net {
        &self.net
    }

    // ---- Jeux ----

    /// Dossier du jeu : celui choisi à la main s'il est toujours bon, sinon celui de Steam.
    pub fn game_dir(&self, game: Game) -> Option<PathBuf> {
        locate(unity::game(game)?, &self.store.settings(), &steam::libraries())
    }

    /// Dossiers de tous les jeux Steam trouvés sur ce PC.
    pub fn game_dirs(&self) -> BTreeMap<Game, PathBuf> {
        let (settings, libraries) = (self.store.settings(), steam::libraries());
        unity::games().iter().filter_map(|g| Some((g.game(), locate(g, &settings, &libraries)?))).collect()
    }

    pub fn set_game_dir(&self, game: Game, dir: Option<PathBuf>) -> Result<()> {
        let def = steam_game(game)?;
        let mut settings = self.store.settings();
        match dir {
            Some(d) if !def.is_dir(&d) => bail!(tr!("« {0} » n'est pas dans ce dossier. Choisis celui qui contient le jeu.", def.exe)),
            Some(d) => settings.game_dirs.insert(game, d.to_string_lossy().into_owned()),
            None => settings.game_dirs.remove(&game),
        };
        self.store.save_settings(&settings)
    }

    async fn catalog(&self, community: &'static str) -> Result<Catalog> {
        let slot = self.catalogs.lock().unwrap().entry(community).or_default().clone();
        let mut slot = slot.lock().await;
        if let Some((at, list)) = slot.as_ref() {
            if at.elapsed() < Duration::from_secs(3 * 3600) {
                return Ok(list.clone());
            }
        }
        let list = thunderstore::catalog(&self.net, &self.store.cache(), community).await?;
        *slot = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// Paquet du chargeur qui convient à un jeu et à son moteur.
    async fn loader_package(&self, game: &UnityGame, backend: Backend) -> Result<thunderstore::Package> {
        let (community, key) = game.loader_source(backend);
        let catalog = self.catalog(community).await?;
        thunderstore::find(&catalog, key).cloned().with_context(|| tr!("{0} est absent du catalogue de {1}", game.loader.name(), game.name))
    }

    /// Versions du chargeur d'un jeu Steam, de la plus récente à la plus ancienne.
    pub async fn loader_versions(&self, game: Game) -> Result<Vec<String>> {
        let backend = self.game_dir(game).map_or(Backend::Il2cpp, |dir| unity::backend(&dir));
        Ok(self.loader_package(steam_game(game)?, backend).await?.versions)
    }

    pub async fn minecraft_versions(&self, loader: Loader) -> Result<Vec<String>> {
        loaders::game_versions(&self.net, loader).await
    }

    // ---- Environnements ----

    pub fn instances(&self) -> Vec<Instance> {
        self.store.list()
    }

    pub async fn create(&self, new: NewInstance, on: OnProgress<'_>) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        let mut inst = self.create_bare(new, on).await?;
        if inst.loader == Loader::Fabric {
            // Un échec ici (pas de Fabric API pour cette version, coupure) laisse un environnement utilisable, sans elle.
            let _ = self.install_modrinth(&mut inst, modrinth::FABRIC_API, Kind::Mod, None, on).await;
        }
        Ok(inst)
    }

    /// Le jeu et son chargeur, sans aucun mod.
    async fn create_bare(&self, new: NewInstance, on: OnProgress<'_>) -> Result<Instance> {
        let mut inst = Instance {
            id: uuid::Uuid::new_v4().simple().to_string()[..12].to_owned(),
            name: clean_name(&new.name)?,
            game: new.game,
            loader: new.loader,
            loader_version: new.loader_version,
            game_version: new.game_version,
            version_id: None,
            backend: None,
            created_at: chrono::Utc::now(),
            last_played: None,
            mods: vec![],
            minecraft: None,
        };
        let result = match unity::game(new.game) {
            Some(game) => self.prepare_steam(&mut inst, game, on).await,
            None => self.prepare_minecraft(&mut inst, on).await,
        };
        if let Err(e) = result.and_then(|_| self.store.save(&inst)) {
            let _ = remove_tree(&self.store.instance_dir(&inst.id));
            return Err(e);
        }
        Ok(inst)
    }

    /// Écrit le fichier de partage et renvoie les mods qui n'y sont pas, car ajoutés à la main.
    pub async fn share(&self, id: &str, path: &Path) -> Result<Vec<String>> {
        let inst = self.open(id).await?;
        Share::of(&inst).write(path)?;
        Ok(inst.mods.into_iter().filter(|m| m.source == Source::Local).map(|m| m.name).collect())
    }

    /// Recrée un environnement partagé, avec les mêmes versions des mods. En cas d'échec, rien n'est gardé.
    pub async fn import_share(&self, path: &Path, name: &str, on: OnProgress<'_>) -> Result<Imported> {
        let share = Share::read(path)?;
        let _guard = self.writing.lock().await;
        let new = NewInstance {
            name: name.to_owned(),
            game: share.game,
            loader: share.loader,
            game_version: share.game_version.clone(),
            loader_version: share.loader_version.clone(),
        };
        let mut done = Imported { instance: self.create_bare(new, on).await?, missing: vec![], changed: vec![] };
        if let Err(e) = self.install_shared(&share, &mut done, on).await {
            let _ = remove_tree(&self.store.instance_dir(&done.instance.id));
            if share.game == Game::MINECRAFT {
                let _ = minecraft::remove_profile(&self.minecraft_dir, &done.instance);
            }
            return Err(e);
        }
        Ok(done)
    }

    async fn install_shared(&self, share: &Share, done: &mut Imported, on: OnProgress<'_>) -> Result<()> {
        let Imported { instance: inst, missing, changed } = done;
        let total = share.mods.len() as f64;
        let catalog = match unity::game(share.game) {
            Some(game) => Some(self.catalog(game.community).await?),
            None => None,
        };
        let ids: Vec<String> = share.mods.iter().map(|m| m.key.clone()).collect();
        let projects = if catalog.is_none() { modrinth::projects(&self.net, &ids).await? } else { vec![] };
        for (i, m) in share.mods.iter().enumerate() {
            let overall = |p: Progress| on(Progress { ratio: p.ratio.map(|r| (i as f64 + r) / total), ..p });
            if let (Source::GameBanana, Some(mod_id)) = (m.source, gamebanana::parse_key(&m.key)) {
                let Ok(profile) = gamebanana::profile(&self.net, gamebanana_game(share.game)?, mod_id).await else {
                    missing.push(m.name.clone());
                    continue;
                };
                let wanted = profile.pick(m.version.parse().ok());
                let replaced = wanted.is_err();
                let Ok(file) = wanted.or_else(|_| profile.pick(None)) else {
                    missing.push(m.name.clone());
                    continue;
                };
                if replaced {
                    changed.push(m.name.clone());
                }
                self.place_gamebanana(inst, &profile, file, (m.key.clone(), m.name.clone()), m.auto, &overall).await?;
            } else if let Some(catalog) = &catalog {
                let backend = inst.backend.unwrap_or(Backend::Il2cpp);
                let usable = |p: &&thunderstore::Package| m.forced || (!p.other_backend(backend) && p.other_loader(inst.loader).is_none());
                match thunderstore::find(catalog, &m.key).filter(usable) {
                    Some(package) => {
                        let deps = package.latest.dependencies.clone();
                        self.place_thunderstore(inst, package, &m.version, &deps, m.auto, &overall).await?
                    }
                    None => {
                        missing.push(m.name.clone());
                        continue;
                    }
                };
            } else {
                let project = projects.iter().find(|p| p.id == m.key);
                let mut version = match project {
                    Some(p) => modrinth::pick(&self.net, inst, &p.id, p.kind(), Some(&m.version)).await?,
                    None => None,
                };
                // Version imposée par celui qui partage : la retrouver même si elle n'est pas prévue pour ce jeu.
                if let Some(p) = project.filter(|_| m.forced && version.as_ref().is_none_or(|v| v.version_number != m.version)) {
                    version = modrinth::all_versions(&self.net, &p.id).await?.into_iter().find(|v| v.version_number == m.version).or(version);
                }
                let (Some(project), Some(version)) = (project, version) else {
                    missing.push(m.name.clone());
                    continue;
                };
                if version.version_number != m.version {
                    changed.push(m.name.clone());
                }
                self.place_modrinth(inst, project, &version, m.auto, &overall).await?;
            }
            if m.pinned {
                self.pin(inst, &m.key)?;
            }
            if !m.enabled {
                let loader = inst.loader;
                let placed = inst.mods.iter_mut().find(|x| x.key == m.key).context(tr!("Mod introuvable après son installation"))?;
                self.toggle_files(&inst.id, loader, placed, false)?;
                self.store.save(inst)?;
            }
        }
        Ok(())
    }

    async fn prepare_steam(&self, inst: &mut Instance, game: &UnityGame, on: OnProgress<'_>) -> Result<()> {
        let (loader, name) = (game.loader, game.loader.name());
        if inst.loader != loader {
            bail!("{} utilise {name}", game.name);
        }
        let steam_dir = self
            .game_dir(inst.game)
            .with_context(|| tr!("{0} est introuvable. Installe-le avec Steam ou indique son dossier dans « Jeux ».", game.name))?;
        step(on, tr!("Préparation du jeu"));
        let dir = self.store.game_dir(&inst.id);
        game.mirror(&steam_dir, &dir)?;
        let backend = unity::backend(&dir);
        inst.backend = Some(backend);

        step(on, tr!("Lecture du catalogue"));
        let package = self.loader_package(game, backend).await?;
        if inst.loader_version.is_empty() {
            inst.loader_version = package.latest.version_number.clone();
        } else if !package.versions.contains(&inst.loader_version) {
            bail!(tr!("Cette version de {0} n'existe pas", name));
        }
        let archive = self.store.cache().join(format!("{}-{}.zip", package.full_name, safe_name(&inst.loader_version)?));
        if !archive.is_file() {
            self.net.download(&package.download_url(&inst.loader_version), &archive, &Checksum::None, name, on).await?;
        }
        step(on, tr!("Installation de {0}", name));
        let installed = tokio::task::spawn_blocking({
            let archive = archive.clone();
            move || unity::install_loader(loader, &archive, &dir)
        })
        .await?;
        if installed.is_err() {
            let _ = fs::remove_file(&archive);
        }
        installed
    }

    async fn prepare_minecraft(&self, inst: &mut Instance, on: OnProgress<'_>) -> Result<()> {
        if inst.game_version.is_empty() {
            bail!(tr!("Choisis une version de Minecraft"));
        }
        if inst.loader_version.is_empty() {
            inst.loader_version = loaders::recommended(&self.net, inst.loader, &inst.game_version).await?;
        }
        let id = loaders::install(
            &self.net,
            self.store.root(),
            &self.minecraft_dir,
            inst.loader,
            &inst.game_version,
            &inst.loader_version,
            on,
        )
        .await?;
        inst.version_id = Some(id);
        let game = self.store.game_dir(&inst.id);
        for kind in [Kind::Mod, Kind::ResourcePack, Kind::Shader] {
            fs::create_dir_all(game.join(kind.folder()))?;
        }
        step(on, tr!("Ajout du profil dans le launcher officiel"));
        minecraft::upsert_profile(&self.minecraft_dir, inst, &game)
    }

    pub async fn rename(&self, id: &str, name: &str) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        let mut inst = self.store.load(id)?;
        inst.name = clean_name(name)?;
        self.store.save(&inst)?;
        if inst.game == Game::MINECRAFT {
            minecraft::upsert_profile(&self.minecraft_dir, &inst, &self.store.game_dir(id))?;
        }
        Ok(inst)
    }

    /// Copie un environnement, mods et réglages compris, pour essayer sans risque.
    pub async fn duplicate(&self, id: &str) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        self.sync(&mut inst);
        inst.name = copy_name(&inst.name, &self.instances());
        inst.id = uuid::Uuid::new_v4().simple().to_string()[..12].to_owned();
        inst.created_at = chrono::Utc::now();
        inst.last_played = None;
        let (from, to) = (self.store.game_dir(id), self.store.game_dir(&inst.id));
        let copied = tokio::task::spawn_blocking(move || unity::copy_game(&from, &to)).await?;
        let finished = copied.and_then(|_| self.store.save(&inst)).and_then(|_| {
            let game = self.store.game_dir(&inst.id);
            match unity::game(inst.game) {
                // Recrée les liens vers le jeu tout de suite, pour que le dossier soit complet.
                Some(def) => match self.game_dir(inst.game) {
                    Some(steam_dir) => def.mirror(&steam_dir, &game),
                    None => Ok(()),
                },
                None => minecraft::upsert_profile(&self.minecraft_dir, &inst, &game),
            }
        });
        if let Err(e) = finished {
            let _ = remove_tree(&self.store.instance_dir(&inst.id));
            return Err(e);
        }
        Ok(inst)
    }

    // ---- Réglages Minecraft ----

    pub fn minecraft_settings(&self, id: &str) -> Result<MinecraftSettings> {
        let inst = self.store.load(id)?;
        if inst.game != Game::MINECRAFT {
            bail!(tr!("Ces réglages ne concernent que Minecraft"));
        }
        Ok(MinecraftSettings { settings: minecraft::profile_settings(&self.minecraft_dir, &inst), max_memory: minecraft::total_memory() })
    }

    pub async fn set_minecraft_settings(&self, id: &str, settings: McSettings) -> Result<()> {
        let _guard = self.writing.lock().await;
        let mut inst = self.store.load(id)?;
        if inst.game != Game::MINECRAFT {
            bail!(tr!("Ces réglages ne concernent que Minecraft"));
        }
        inst.minecraft = Some(checked(settings, minecraft::total_memory())?);
        self.store.save(&inst)?;
        minecraft::upsert_profile(&self.minecraft_dir, &inst, &self.store.game_dir(id))
    }

    // ---- Diagnostic et raccourci ----

    /// Le journal écrit par le chargeur (ou par Minecraft) pendant la dernière partie.
    pub fn log_path(&self, id: &str) -> Result<Option<PathBuf>> {
        let inst = self.store.load(id)?;
        let Some(played) = inst.last_played else { return Ok(None) };
        let file = match inst.loader {
            Loader::MelonLoader => "MelonLoader/Latest.log",
            Loader::BepInEx => "BepInEx/LogOutput.log",
            _ => "logs/latest.log",
        };
        let path = self.store.game_dir(id).join(file);
        // Un journal plus ancien que la partie : le chargeur n'a rien écrit cette fois-là.
        let since = std::time::SystemTime::from(played) - Duration::from_secs(120);
        let recent = fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|at| at >= since);
        Ok(recent.then_some(path))
    }

    pub fn diagnose(&self, id: &str) -> Result<Diagnosis> {
        let inst = self.open_unlocked(id)?;
        let log = self.log_path(id)?.map(|p| diagnose::read_log(&p)).transpose().context(tr!("Journal illisible"))?;
        Ok(Diagnosis {
            analyzed: log.is_some(),
            played: inst.last_played.is_some(),
            exit: self.exits.lock().unwrap().get(id).copied(),
            findings: log.map(|text| diagnose::analyze(&text, inst.loader, &inst.mods)).unwrap_or_default(),
        })
    }

    /// Lecture seule : l'environnement tel que le dossier le montre, sans rien enregistrer.
    fn open_unlocked(&self, id: &str) -> Result<Instance> {
        let mut inst = self.store.load(id)?;
        self.sync(&mut inst);
        Ok(inst)
    }

    /// Crée un raccourci qui ouvre cet environnement, avec le logo du jeu. `app` : l'exécutable de Mz Launcher.
    pub async fn shortcut(&self, id: &str, desktop: &Path, app: &Path) -> Result<PathBuf> {
        let inst = self.store.load(id)?;
        // Logo indisponible (hors ligne) : l'icône du programme du jeu, sinon celle de Mz Launcher.
        let icon = self.game_icon(inst.game).await.ok().or_else(|| {
            let def = unity::game(inst.game)?;
            Some(self.game_dir(inst.game)?.join(def.exe))
        });
        shortcut::create(desktop, &inst.name, &inst.id, app, icon.as_deref())
    }

    /// Le logo montré dans l'application, au format d'icône Windows. Gardé dans les données pour les raccourcis.
    async fn game_icon(&self, game: Game) -> Result<PathBuf> {
        let path = self.store.root().join("icons").join(format!("{}.ico", game.id()));
        if !path.is_file() {
            let url = match unity::game(game) {
                Some(def) => format!("https://gcdn.thunderstore.io/assets/{0}/{0}-icon-192x192.webp", def.community),
                None => minecraft::icon_url(&self.net).await?,
            };
            write_atomic(&path, &shortcut::to_ico(&self.net.bytes(&url).await?)?)?;
        }
        Ok(path)
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let inst = self.store.load(id)?;
        let dir = self.store.instance_dir(id);
        tokio::task::spawn_blocking(move || remove_tree(&dir)).await??;
        if inst.game == Game::MINECRAFT {
            minecraft::remove_profile(&self.minecraft_dir, &inst)?;
        }
        Ok(())
    }

    /// Relit l'environnement et le met en accord avec le dossier : fichiers ajoutés ou retirés à la main.
    pub async fn open(&self, id: &str) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        let mut inst = self.store.load(id)?;
        if self.sync(&mut inst) {
            self.store.save(&inst)?;
        }
        Ok(inst)
    }

    fn sync(&self, inst: &mut Instance) -> bool {
        let game = self.store.game_dir(&inst.id);
        let before = inst.mods.len();
        inst.mods.retain(|m| {
            m.files.is_empty() || m.files.iter().any(|f| game.join(f).exists() || with_disabled(&game.join(f)).exists())
        });
        let mut changed = inst.mods.len() != before;

        let known: HashSet<String> = inst.mods.iter().flat_map(|m| &m.files).map(|f| f.to_lowercase()).collect();
        let folders: &[(&str, &str, Kind)] = match inst.loader {
            Loader::MelonLoader => &[("Mods", ".dll", Kind::Mod), ("Plugins", ".dll", Kind::Mod)],
            Loader::BepInEx => &[("BepInEx/plugins", ".dll", Kind::Mod)],
            _ => &[
                ("mods", ".jar", Kind::Mod),
                ("resourcepacks", ".zip", Kind::ResourcePack),
                ("shaderpacks", ".zip", Kind::Shader),
            ],
        };
        for (folder, ext, kind) in folders {
            let Ok(entries) = fs::read_dir(game.join(folder)) else { continue };
            for entry in entries.flatten() {
                let Ok(raw) = entry.file_name().into_string() else { continue };
                let name = raw.strip_suffix(".disabled").unwrap_or(&raw);
                let rel = format!("{folder}/{name}");
                if !name.to_lowercase().ends_with(ext) || known.contains(&rel.to_lowercase()) || !entry.path().is_file() {
                    continue;
                }
                inst.mods.push(local_mod(name, *kind, vec![rel], name == raw));
                changed = true;
            }
        }
        changed
    }

    // ---- Mods ----

    /// Sans `compatible`, les mods qui risquent de ne pas fonctionner sont listés aussi, avec la raison.
    pub async fn search(&self, id: &str, query: &str, kind: Kind, sort: Sort, offset: usize, compatible: bool) -> Result<SearchPage> {
        let inst = self.store.load(id)?;
        match unity::game(inst.game) {
            Some(game) => {
                let catalog = self.catalog(game.community).await?;
                let backend = inst.backend.unwrap_or(Backend::Il2cpp);
                Ok(thunderstore::search(&catalog, query, sort, offset, PAGE, inst.loader, backend, compatible))
            }
            None => modrinth::search(&self.net, &inst, kind, query, sort, offset, PAGE, compatible).await,
        }
    }

    pub async fn search_gamebanana(&self, id: &str, query: &str, sort: Sort, offset: usize) -> Result<SearchPage> {
        let game = gamebanana_game(self.store.load(id)?.game)?;
        gamebanana::search(&self.net, game, query, sort, offset, PAGE).await
    }

    /// Les versions d'un mod parmi lesquelles choisir, celles qui conviennent d'abord.
    pub async fn mod_versions(&self, id: &str, key: &str, kind: Kind) -> Result<Vec<ModVersion>> {
        let inst = self.store.load(id)?;
        if inst.game == Game::MINECRAFT {
            let mut list: Vec<ModVersion> = modrinth::all_versions(&self.net, key)
                .await?
                .into_iter()
                .map(|v| ModVersion {
                    warning: v.warning(&inst, kind),
                    details: v.details(kind),
                    size: v.file().map_or(0, |f| f.size),
                    date: v.date_published,
                    name: v.version_number,
                    id: v.id,
                    old: false,
                })
                .collect();
            // Le tri est stable : les dates restent dans l'ordre.
            list.sort_by_key(|v| v.warning.is_some());
            return Ok(list);
        }
        if let Some(mod_id) = gamebanana::parse_key(key) {
            return Ok(gamebanana::profile(&self.net, gamebanana_game(inst.game)?, mod_id).await?.choices());
        }
        let catalog = self.catalog(steam_game(inst.game)?.community).await?;
        let package = thunderstore::find(&catalog, key).context(tr!("Thunderstore ne propose plus ce mod"))?;
        let warning = package.warning(inst.loader, inst.backend.unwrap_or(Backend::Il2cpp));
        let versions = package.versions.iter().enumerate().map(|(i, v)| ModVersion {
            id: v.clone(),
            name: v.clone(),
            details: if i == 0 { tr!("Dernière version") } else { String::new() },
            date: if i == 0 { package.date_updated.clone() } else { String::new() },
            size: 0,
            warning: warning.clone(),
            old: false,
        });
        Ok(versions.collect())
    }

    /// Installe ou met à jour un mod et ses dépendances.
    pub async fn install(&self, id: &str, key: &str, kind: Kind, on: OnProgress<'_>) -> Result<Installed> {
        self.install_version(id, key, None, kind, on).await
    }

    /// Comme `install`, avec la version choisie par le joueur, même si elle n'est pas prévue pour l'environnement.
    pub async fn install_version(&self, id: &str, key: &str, version: Option<&str>, kind: Kind, on: OnProgress<'_>) -> Result<Installed> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        step(on, tr!("Recherche des dépendances"));
        if inst.game == Game::MINECRAFT {
            let mut done = self.install_modrinth(&mut inst, key, kind, version, on).await?;
            if kind == Kind::Shader {
                self.ensure_shader_loader(&mut inst, &mut done, on).await?;
            }
            return Ok(done);
        }
        match gamebanana::parse_key(key) {
            Some(mod_id) => {
                let file = version.map(str::parse::<u64>).transpose().context(tr!("Fichier GameBanana inconnu"))?;
                self.install_gamebanana(&mut inst, mod_id, key, file, on).await
            }
            None => self.install_thunderstore(&mut inst, key, version, on).await,
        }
    }

    /// Installe ou réactive le mod qui affiche les shaders.
    async fn ensure_shader_loader(&self, inst: &mut Instance, done: &mut Installed, on: OnProgress<'_>) -> Result<()> {
        if let Some(at) = inst.mods.iter().position(|m| is_shader_loader(&m.key)) {
            if !inst.mods[at].enabled {
                self.toggle_files(&inst.id, inst.loader, &mut inst.mods[at], true)?;
                self.store.save(inst)?;
            }
            return Ok(());
        }
        // Déposé à la main : on n'en ajoute pas un second.
        let by_hand = |m: &InstalledMod| m.source == Source::Local && m.kind == Kind::Mod && ["iris", "oculus", "optifine"].iter().any(|n| m.name.to_lowercase().contains(n));
        if inst.mods.iter().any(by_hand) {
            return Ok(());
        }
        let (project, name) = if inst.loader == Loader::Forge { (OCULUS, "Oculus") } else { (IRIS, "Iris") };
        match self.install_modrinth(inst, project, Kind::Mod, None, on).await {
            Ok(installed) => {
                done.names.extend(installed.names);
                if let Some(m) = inst.mods.iter_mut().find(|m| m.key == project) {
                    m.auto = true;
                }
                self.store.save(inst)?;
            }
            Err(e) => done.notes.push(tr!("Le shader est installé, mais {0}, qui l'affiche, n'a pas pu l'être : {1}", name, format!("{e:#}"))),
        }
        Ok(())
    }

    async fn install_gamebanana(&self, inst: &mut Instance, mod_id: u64, asked: &str, file: Option<u64>, on: OnProgress<'_>) -> Result<Installed> {
        step(on, tr!("Lecture de la fiche GameBanana"));
        let profile = gamebanana::profile(&self.net, gamebanana_game(inst.game)?, mod_id).await?;
        let file = profile.pick(file)?;
        let identity = profile.identity(asked, file);
        let key = identity.0.clone();
        let (name, deps) = self.place_gamebanana(inst, &profile, file, identity, false, on).await?;
        if file.is_old() {
            self.pin(inst, &key)?;
        }
        let mut done = Installed { names: vec![name], missing: vec![], notes: vec![] };
        for dep in deps.iter().filter(|d| thunderstore::loader_of(d).is_none()) {
            if inst.mods.iter().any(|m| &m.key == dep) {
                continue;
            }
            match self.install_thunderstore(inst, dep, None, on).await {
                Ok(installed) => {
                    done.names.extend(installed.names);
                    if let Some(m) = inst.mods.iter_mut().find(|m| &m.key == dep) {
                        m.auto = true;
                    }
                    self.store.save(inst)?;
                }
                Err(e) => done.notes.push(tr!("{0}, demandé par ce mod, n'a pas pu être installé : {1}", dep, format!("{e:#}"))),
            }
        }
        let (_, mut elsewhere) = profile.requirements();
        // « Crew Boom », cité avec un lien GitHub, est celui qui vient d'être installé depuis Thunderstore.
        let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        elsewhere.retain(|name| {
            !deps.iter().any(|d| inst.mods.iter().any(|m| &m.key == d) && plain(name).contains(&plain(d.rsplit('-').next().unwrap_or(d))))
        });
        if !elsewhere.is_empty() {
            done.notes.push(tr!("Sa page demande aussi : {0}. À installer toi-même.", elsewhere.join(", ")));
        } else if deps.is_empty() && inst.mods.iter().any(|m| m.key == key && !m.files.iter().any(|f| f.to_lowercase().ends_with(".dll"))) {
            done.notes.push(tr!("Ce mod ne contient pas de plugin : lis les instructions de sa page, il a peut-être besoin d'un autre mod."));
        }
        Ok(done)
    }

    /// Télécharge et pose un fichier d'un mod GameBanana. Renvoie son nom et les mods Thunderstore dont il a besoin.
    async fn place_gamebanana(
        &self,
        inst: &mut Instance,
        profile: &gamebanana::Profile,
        file: &gamebanana::File,
        (key, name): (String, String),
        auto: bool,
        on: OnProgress<'_>,
    ) -> Result<(String, Vec<String>)> {
        let dir = self.store.game_dir(&inst.id);
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        let download = self.store.cache().join(format!("gb-{}", file.id));
        self.net.download(&file.url, &download, &Checksum::Md5(file.md5.clone()), &profile.name, on).await?;
        let extracted = self.as_zip(&download).and_then(|(zip, converted)| {
            let files = self.replace_files(inst, &key, || {
                extract(&zip, &dir, inst.loader, backend, &format!("GameBanana-{}", file.id), false)
            });
            if converted {
                let _ = fs::remove_file(&zip);
            }
            files
        });
        let _ = fs::remove_file(&download);
        let files = extracted.with_context(|| tr!("Installation de {0}", profile.name))?;
        if files.is_empty() {
            bail!(tr!("« {0} » ne contient aucun fichier à installer", profile.name));
        }
        let (mut deps, _) = profile.requirements();
        if files.iter().any(|f| f.to_lowercase().ends_with(".cbb")) && !deps.iter().any(|d| d == CREWBOOM) {
            deps.push(CREWBOOM.to_owned());
        }
        let entry = InstalledMod {
            key,
            source: Source::GameBanana,
            kind: Kind::Mod,
            name: name.clone(),
            version: profile.version_of(file),
            icon: profile.icon(),
            url: Some(profile.url.clone()),
            files,
            enabled: true,
            auto,
            deps: deps.clone(),
            file: Some(file.id),
            warning: None,
            pinned: false,
        };
        self.register(inst, entry)?;
        Ok((name, deps))
    }

    /// Le zip à lire pour cette archive : elle-même, ou sa conversion, à effacer après usage (le booléen).
    fn as_zip(&self, path: &Path) -> Result<(PathBuf, bool)> {
        let format = archive::format(path)?;
        if format == archive::Format::Zip {
            return Ok((path.to_path_buf(), false));
        }
        let zip = self.store.cache().join(format!("converti-{}.zip", uuid::Uuid::new_v4().simple()));
        archive::to_zip(path, format, &zip)?;
        Ok((zip, true))
    }

    /// Avec `chosen`, le joueur impose une version : une incompatibilité ne l'arrête pas.
    async fn install_thunderstore(&self, inst: &mut Instance, key: &str, chosen: Option<&str>, on: OnProgress<'_>) -> Result<Installed> {
        let game = steam_game(inst.game)?;
        let catalog = self.catalog(game.community).await?;
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        // Un mod déjà installé malgré un avertissement se met à jour de la même façon.
        let forced = chosen.is_some() || inst.mods.iter().any(|m| m.key == key && m.warning.is_some());
        let other_backend = thunderstore::find(&catalog, key).is_some_and(|p| p.other_backend(backend));
        let mut plan: Vec<(&thunderstore::Package, Vec<String>)> = vec![];
        // Un pack de mods est composé avec des versions précises : on les respecte.
        let mut pinned: HashMap<String, String> = HashMap::new();
        let mut missing = vec![];
        let mut unavailable = vec![];
        let mut older = false;
        let mut queue = vec![(key.to_owned(), false)];
        while let Some((next, from_pack)) = queue.pop() {
            let main = plan.is_empty();
            if plan.iter().any(|(p, _)| p.full_name == next) || (!main && inst.mods.iter().any(|m| m.key == next)) {
                continue;
            }
            let Some(package) = thunderstore::find(&catalog, &next) else {
                // Thunderstore retire des mods du catalogue, parfois pour des raisons de sécurité : ils ne sont jamais
                // installés. Un pack reste utilisable sans eux, un mod qui en dépend directement ne l'est pas.
                if from_pack {
                    missing.push(next);
                    continue;
                }
                if forced && !main {
                    unavailable.push(next);
                    continue;
                }
                bail!(tr!("« {0} » est nécessaire, mais Thunderstore ne le propose pas pour {1}", next, game.name));
            };
            if let Some(other) = package.other_loader(inst.loader).filter(|_| !forced) {
                bail!(tr!("« {0} » demande {1}, alors que cet environnement utilise {2}.", package.title(), other.name(), inst.loader.name()));
            }
            // Certains mods déclarent les deux variantes d'une bibliothèque ; une seule sert ici.
            if !main && !other_backend && package.other_backend(backend) {
                continue;
            }
            let mut deps = package.latest.dependencies.clone();
            if let Some(version) = chosen.filter(|v| main && *v != package.latest.version_number) {
                if !package.versions.iter().any(|v| v == version) {
                    bail!(tr!("Thunderstore ne propose plus la version {0} de {1}", version, package.title()));
                }
                deps = thunderstore::dependencies(&self.net, package, version).await?;
                older = true;
            }
            for dep in &deps {
                let dep_key = thunderstore::dep_key(dep);
                if thunderstore::loader_of(dep_key).is_some() {
                    continue;
                }
                if package.is_modpack() {
                    let version = dep[dep_key.len()..].trim_start_matches('-');
                    pinned.entry(dep_key.to_owned()).or_insert_with(|| version.to_owned());
                }
                queue.push((dep_key.to_owned(), package.is_modpack()));
            }
            plan.push((package, deps));
        }

        let mut names = vec![];
        // Dépendances d'abord : une coupure ne laisse pas un mod sans ce dont il a besoin.
        let total = plan.len() as f64;
        for (i, (package, deps)) in plan.into_iter().rev().enumerate() {
            // Un seul avancement pour l'ensemble : un pack peut compter une centaine de mods.
            let overall = |p: Progress| on(Progress { ratio: p.ratio.map(|r| (i as f64 + r) / total), ..p });
            let version = match chosen.filter(|_| package.full_name == key) {
                Some(version) => version,
                None => pinned.get(&package.full_name).unwrap_or(&package.latest.version_number),
            };
            names.push(self.place_thunderstore(inst, package, version, &deps, package.full_name != key, &overall).await?);
        }
        names.reverse();
        if older {
            self.pin(inst, key)?;
        }
        Ok(Installed { names, missing, notes: unavailable_note(&unavailable) })
    }

    /// Le joueur tient à cette version : les mises à jour ne la remplacent plus.
    fn pin(&self, inst: &mut Instance, key: &str) -> Result<()> {
        if let Some(m) = inst.mods.iter_mut().find(|m| m.key == key) {
            m.pinned = true;
        }
        self.store.save(inst)
    }

    /// Télécharge et pose une version précise d'un mod, sans ses dépendances. Renvoie son nom.
    async fn place_thunderstore(
        &self,
        inst: &mut Instance,
        package: &thunderstore::Package,
        version: &str,
        deps: &[String],
        auto: bool,
        on: OnProgress<'_>,
    ) -> Result<String> {
        let dir = self.store.game_dir(&inst.id);
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        let file = format!("{}-{version}.zip", package.full_name);
        let archive = self.store.cache().join(safe_name(&file)?);
        self.net.download(&package.download_url(version), &archive, &Checksum::None, &package.title(), on).await?;
        // Un mod pour l'autre chargeur, installé malgré tout, garde le rangement que son chargeur attend.
        let layout = package.other_loader(inst.loader).unwrap_or(inst.loader);
        let extracted = self.replace_files(inst, &package.full_name, || {
            extract(&archive, &dir, layout, backend, &package.full_name, package.is_modpack())
        });
        let _ = fs::remove_file(&archive);
        let files = extracted.with_context(|| tr!("Installation de {0}", package.title()))?;
        let entry = InstalledMod {
            key: package.full_name.clone(),
            source: Source::Thunderstore,
            kind: Kind::Mod,
            name: package.title(),
            version: version.to_owned(),
            icon: Some(package.latest.icon.clone()).filter(|i| !i.is_empty()),
            url: Some(package.package_url.clone()),
            files,
            enabled: true,
            auto,
            deps: deps.iter().map(|d| thunderstore::dep_key(d).to_owned()).collect(),
            file: None,
            warning: package.warning(inst.loader, backend),
            pinned: false,
        };
        self.register(inst, entry)?;
        Ok(package.title())
    }

    async fn install_modrinth(&self, inst: &mut Instance, key: &str, kind: Kind, chosen: Option<&str>, on: OnProgress<'_>) -> Result<Installed> {
        let chosen = match chosen {
            Some(id) => {
                let version = modrinth::version(&self.net, id).await?;
                if version.project_id != key {
                    bail!(tr!("Cette version appartient à un autre mod"));
                }
                Some(version)
            }
            None => None,
        };
        // Prendre une autre version que celle qui serait proposée l'épingle.
        let pin = match &chosen {
            Some(v) => modrinth::latest(&self.net, inst, key, kind).await?.is_some_and(|latest| latest.id != v.id),
            None => false,
        };
        let plan = modrinth::plan(&self.net, inst, key, kind, chosen.as_ref()).await?;
        let mut names = vec![];
        for item in plan.items.into_iter().rev() {
            names.push(self.place_modrinth(inst, &item.project, &item.version, item.auto, on).await?);
        }
        names.reverse();
        if pin {
            self.pin(inst, key)?;
        }
        Ok(Installed { names, missing: vec![], notes: unavailable_note(&plan.unavailable) })
    }

    /// Télécharge et pose une version précise d'un projet, sans ses dépendances. Renvoie son nom.
    async fn place_modrinth(
        &self,
        inst: &mut Instance,
        project: &modrinth::Project,
        version: &modrinth::Version,
        auto: bool,
        on: OnProgress<'_>,
    ) -> Result<String> {
        let game = self.store.game_dir(&inst.id);
        let file = version.file()?;
        let kind = project.kind();
        let warning = version.warning(inst, kind);
        let rel = format!("{}/{}", kind.folder(), safe_name(&file.filename)?);
        let staged = self.store.cache().join(format!("mr-{}", version.id));
        self.net.download(&file.url, &staged, &Checksum::Sha512(file.hashes.sha512.clone()), &project.title, on).await?;
        let files = self.replace_files(inst, &project.id, || {
            let dest = game.join(&rel);
            fs::create_dir_all(dest.parent().unwrap_or(&game))?;
            fs::copy(&staged, &dest)?;
            Ok(vec![rel.clone()])
        });
        let _ = fs::remove_file(&staged);
        let entry = InstalledMod {
            key: project.id.clone(),
            source: Source::Modrinth,
            kind,
            name: project.title.clone(),
            version: version.version_number.clone(),
            icon: project.icon_url.clone().filter(|i| !i.is_empty()),
            url: Some(project.url()),
            files: files.with_context(|| tr!("Installation de {0}", project.title))?,
            enabled: true,
            auto,
            deps: version.required(),
            file: None,
            warning,
            pinned: false,
        };
        self.register(inst, entry)?;
        Ok(project.title.clone())
    }

    /// Retire les fichiers de l'ancienne version, puis pose les nouveaux.
    fn replace_files(&self, inst: &Instance, key: &str, place: impl FnOnce() -> Result<Vec<String>>) -> Result<Vec<String>> {
        if let Some(old) = inst.mods.iter().find(|m| m.key == key) {
            self.delete_files(inst, old)?;
        }
        place()
    }

    fn register(&self, inst: &mut Instance, mut entry: InstalledMod) -> Result<()> {
        // Un fichier déposé à la main puis repris par le catalogue change simplement de propriétaire.
        for m in inst.mods.iter_mut().filter(|m| m.source == Source::Local && m.key != entry.key) {
            m.files.retain(|f| !entry.files.iter().any(|e| e.eq_ignore_ascii_case(f)));
        }
        inst.mods.retain(|m| m.source != Source::Local || !m.files.is_empty());
        if let Some(old) = inst.mods.iter_mut().find(|m| m.key == entry.key) {
            // Mettre à jour une dépendance n'en fait pas un mod choisi par le joueur.
            entry.auto = old.auto;
            let enabled = old.enabled;
            *old = entry;
            if !enabled {
                self.toggle_files(&inst.id, inst.loader, old, false)?;
            }
        } else {
            inst.mods.push(entry);
        }
        self.store.save(inst)
    }

    pub async fn import(&self, id: &str, paths: &[PathBuf]) -> Result<Installed> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let game = self.store.game_dir(id);
        let mut done = Installed { names: vec![], missing: vec![], notes: vec![] };
        let mut shader = false;
        for path in paths {
            let name = path.file_name().and_then(|n| n.to_str()).context(tr!("Nom de fichier illisible"))?.to_owned();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            let (kind, folder) = match (inst.loader, ext.as_str()) {
                (Loader::MelonLoader, "dll") => (Kind::Mod, "Mods"),
                (Loader::BepInEx, "dll") => (Kind::Mod, "BepInEx/plugins"),
                (Loader::MelonLoader | Loader::BepInEx, "zip" | "7z" | "rar") => (Kind::Mod, ""),
                (Loader::MelonLoader | Loader::BepInEx, _) => bail!(tr!("« {0} » n'est pas pris en charge. Ajoute un fichier .zip, .7z, .rar ou .dll.", name)),
                (_, "jar") => (Kind::Mod, Kind::Mod.folder()),
                (_, "zip") => {
                    let kind = pack_kind(path)?;
                    (kind, kind.folder())
                }
                _ => bail!(tr!("« {0} » n'est pas pris en charge. Ajoute un fichier .jar ou .zip.", name)),
            };
            let mut entry = local_mod(&name, kind, vec![], true);
            entry.files = self.replace_files(&inst, &entry.key, || {
                if folder.is_empty() {
                    let (zip, converted) = self.as_zip(path)?;
                    let files = extract(&zip, &game, inst.loader, inst.backend.unwrap_or(Backend::Il2cpp), &entry.name, false);
                    if converted {
                        let _ = fs::remove_file(&zip);
                    }
                    return files;
                }
                let dest = game.join(folder).join(&name);
                if dest != *path {
                    fs::create_dir_all(dest.parent().unwrap_or(&game))?;
                    fs::copy(path, &dest).with_context(|| tr!("Copie de {0} impossible", name))?;
                }
                Ok(vec![format!("{folder}/{name}")])
            })?;
            done.names.push(entry.name.clone());
            shader |= entry.kind == Kind::Shader;
            self.register(&mut inst, entry)?;
        }
        if shader {
            self.ensure_shader_loader(&mut inst, &mut done, &|_| {}).await?;
        }
        Ok(done)
    }

    pub async fn set_enabled(&self, id: &str, key: &str, enabled: bool) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let loader = inst.loader;
        let m = inst.mods.iter_mut().find(|m| m.key == key).context(tr!("Ce mod n'est plus installé"))?;
        self.toggle_files(id, loader, m, enabled)?;
        self.store.save(&inst)?;
        Ok(inst)
    }

    fn toggle_files(&self, id: &str, loader: Loader, m: &mut InstalledMod, enabled: bool) -> Result<()> {
        let game = self.store.game_dir(id);
        // Des bibliothèques BepInEx chargent aussi des contenus sans DLL (.repobundle, .lethalbundle…) : on écarte tout.
        let loads = |f: &str| loader == Loader::BepInEx || [".dll", ".jar", ".zip"].iter().any(|e| f.to_lowercase().ends_with(e));
        for f in m.files.iter().filter(|f| loads(f)) {
            let (on, off) = (game.join(f), with_disabled(&game.join(f)));
            let (from, to) = if enabled { (&off, &on) } else { (&on, &off) };
            if from.exists() {
                fs::rename(from, to).with_context(|| tr!("{0} est utilisé. Ferme le jeu et réessaie", m.name))?;
            }
        }
        m.enabled = enabled;
        Ok(())
    }

    /// Retire un mod, ainsi que les dépendances installées automatiquement dont plus rien n'a besoin.
    pub async fn remove(&self, id: &str, key: &str) -> Result<Vec<String>> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let mut next = Some(key.to_owned());
        let mut removed = vec![];
        while let Some(k) = next {
            let at = inst.mods.iter().position(|m| m.key == k).context(tr!("Ce mod n'est plus installé"))?;
            self.delete_files(&inst, &inst.mods[at])?;
            removed.push(inst.mods.remove(at).name);
            self.store.save(&inst)?;
            let needed = |key: &str| inst.mods.iter().any(|o| o.deps.iter().any(|d| d == key) || (o.kind == Kind::Shader && is_shader_loader(key)));
            next = inst.mods.iter().find(|m| m.auto && !needed(&m.key)).map(|m| m.key.clone());
        }
        Ok(removed)
    }

    fn delete_files(&self, inst: &Instance, m: &InstalledMod) -> Result<()> {
        let game = self.store.game_dir(&inst.id);
        for f in &m.files {
            let shared = inst.mods.iter().any(|o| o.key != m.key && o.files.iter().any(|x| x.eq_ignore_ascii_case(f)));
            let Some(rel) = safe_rel(f).filter(|_| !shared) else { continue };
            for path in [game.join(&rel), with_disabled(&game.join(&rel))] {
                if path.is_file() {
                    fs::remove_file(&path).with_context(|| tr!("{0} est utilisé. Ferme le jeu et réessaie", m.name))?;
                }
            }
            // Dossiers propres au mod devenus vides ; les dossiers de base (« Mods », « BepInEx/plugins ») restent.
            let base = if inst.loader == Loader::BepInEx { 2 } else { 1 };
            let mut dir = rel.parent();
            while let Some(d) = dir.filter(|d| d.components().count() > base) {
                if fs::remove_dir(game.join(d)).is_err() {
                    break;
                }
                dir = d.parent();
            }
        }
        Ok(())
    }

    pub async fn updates(&self, id: &str) -> Result<Vec<Update>> {
        let inst = self.store.load(id)?;
        if let Some(game) = unity::game(inst.game) {
            let catalog = self.catalog(game.community).await?;
            let mut updates: Vec<Update> = inst
                .mods
                .iter()
                .filter(|m| m.source == Source::Thunderstore && !m.pinned)
                .filter_map(|m| {
                    let latest = &thunderstore::find(&catalog, &m.key)?.latest.version_number;
                    (*latest != m.version).then(|| Update { key: m.key.clone(), version: latest.clone() })
                })
                .collect();
            if let Some(id) = game.gamebanana {
                let checks: Vec<_> = inst.mods.iter().filter(|m| m.source == Source::GameBanana && !m.pinned).map(|m| self.newer_file(id, m)).collect();
                updates.extend(stream::iter(checks).buffered(4).filter_map(|r| async { r.ok().flatten() }).collect::<Vec<_>>().await);
            }
            return Ok(updates);
        }
        let mut checks = vec![];
        for m in inst.mods.iter().filter(|m| m.source == Source::Modrinth && !m.pinned) {
            checks.push(self.newer(&inst, m));
        }
        let results: Vec<Result<Option<Update>>> = stream::iter(checks).buffered(6).collect().await;
        results.into_iter().filter_map(Result::transpose).collect()
    }

    /// L'auteur a remplacé son fichier. Avec plusieurs fichiers, impossible de savoir lequel succède à celui choisi.
    async fn newer_file(&self, game: u32, m: &InstalledMod) -> Result<Option<Update>> {
        // Un complément (clé avec numéro de fichier) ne se remplace pas par un autre fichier du même mod.
        let Some(mod_id) = gamebanana::parse_key(&m.key).filter(|id| m.key == gamebanana::key(*id)) else { return Ok(None) };
        let profile = gamebanana::profile(&self.net, game, mod_id).await?;
        Ok(match profile.files().as_slice() {
            [only] if Some(only.id) != m.file => Some(Update { key: m.key.clone(), version: profile.version_of(only) }),
            _ => None,
        })
    }

    async fn newer(&self, inst: &Instance, m: &InstalledMod) -> Result<Option<Update>> {
        let latest = modrinth::latest(&self.net, inst, &m.key, m.kind).await?;
        Ok(latest.filter(|v| v.version_number != m.version).map(|v| Update { key: m.key.clone(), version: v.version_number }))
    }

    // ---- Mise à jour de l'application ----

    /// Télécharge la dernière version de l'application et renvoie son installateur, vérifié.
    /// Attend la fin d'une installation de mod en cours ; refuse tant qu'un jeu est ouvert, pour ne pas perdre son suivi.
    pub async fn download_update(&self, current: &str, on: OnProgress<'_>) -> Result<PathBuf> {
        let _guard = self.writing.lock().await;
        if !self.running().is_empty() {
            bail!(tr!("Un jeu est ouvert. Ferme-le, puis mets à jour."));
        }
        let update = update::check(&self.net, current).await?.context(tr!("Tu as déjà la dernière version."))?;
        update::download(&self.net, &update, &self.store.cache(), on).await
    }

    // ---- Statistiques ----

    pub fn stats_enabled(&self) -> bool {
        !self.store.settings().stats_off
    }

    pub fn set_stats(&self, enabled: bool) -> Result<()> {
        let mut settings = self.store.settings();
        settings.stats_off = !enabled;
        self.store.save_settings(&settings)
    }

    /// Signale une ouverture de l'application, sauf refus du joueur.
    pub async fn count_launch(&self) -> Result<()> {
        if self.stats_enabled() {
            stats::send_launch(&self.net).await?;
        }
        Ok(())
    }

    // ---- Lancement ----

    /// Lance l'environnement. Pour un jeu Steam, renvoie le processus du jeu, à suivre jusqu'à sa fin.
    pub async fn play(&self, id: &str) -> Result<Option<tokio::process::Child>> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let game = self.store.game_dir(id);
        let child = match unity::game(inst.game) {
            Some(def) => {
                let steam_dir =
                    self.game_dir(inst.game).with_context(|| tr!("{0} est introuvable. Indique son dossier dans « Jeux ».", def.name))?;
                def.mirror(&steam_dir, &game)?;
                inst.backend = Some(unity::backend(&game));
                steam::ensure_running().await?;
                let child = def.spawn(&game)?;
                self.exits.lock().unwrap().remove(id);
                self.running.lock().unwrap().insert(id.to_owned());
                Some(child)
            }
            None => {
                minecraft::upsert_profile(&self.minecraft_dir, &inst, &game)?;
                minecraft::open_launcher()?;
                None
            }
        };
        inst.last_played = Some(chrono::Utc::now());
        self.store.save(&inst)?;
        Ok(child)
    }

    pub fn stopped(&self, id: &str, exit: Exit) {
        self.running.lock().unwrap().remove(id);
        self.exits.lock().unwrap().insert(id.to_owned(), exit);
    }

    pub fn running(&self) -> Vec<String> {
        self.running.lock().unwrap().iter().cloned().collect()
    }

    fn ensure_stopped(&self, id: &str) -> Result<()> {
        if self.running.lock().unwrap().contains(id) {
            bail!(tr!("Le jeu est ouvert avec cet environnement. Ferme-le d'abord."));
        }
        Ok(())
    }
}

fn steam_game(game: Game) -> Result<&'static UnityGame> {
    unity::game(game).context(tr!("Ce jeu ne passe pas par Steam"))
}

fn locate(game: &UnityGame, settings: &Settings, libraries: &[PathBuf]) -> Option<PathBuf> {
    let chosen = settings.game_dirs.get(&game.game()).map(PathBuf::from).filter(|d| game.is_dir(d));
    chosen.or_else(|| steam::find_game(libraries, game.app_id)).filter(|d| game.is_dir(d))
}

fn checked(mut s: McSettings, max_memory: u32) -> Result<McSettings> {
    if !(1024..=max_memory).contains(&s.memory) {
        bail!(tr!("La mémoire doit être comprise entre 1 Go et {0} Go", max_memory / 1024));
    }
    if s.java_args.len() > 500 || s.java_args.chars().any(char::is_control) {
        bail!(tr!("Les arguments Java sont trop longs ou illisibles"));
    }
    // La mémoire a son propre réglage : un second « -Xmx » le contredirait.
    s.java_args = s.java_args.split_whitespace().filter(|a| !a.starts_with("-Xmx")).collect::<Vec<_>>().join(" ");
    match (s.width, s.height) {
        (None, None) => {}
        (Some(w), Some(h)) if (320..=7680).contains(&w) && (240..=4320).contains(&h) => {}
        _ => bail!(tr!("La fenêtre doit mesurer au moins 320 × 240, avec une largeur et une hauteur")),
    }
    s.java_path = s.java_path.map(|p| p.trim().to_owned()).filter(|p| !p.is_empty());
    if let Some(path) = &s.java_path {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
        if !["javaw.exe", "java.exe"].contains(&name.as_str()) || !Path::new(path).is_file() {
            bail!(tr!("Choisis le fichier javaw.exe d'une installation de Java"));
        }
    }
    Ok(s)
}

/// « Nom (copie) », puis « Nom (copie 2) »…, sans dépasser la longueur permise.
fn copy_name(name: &str, others: &[Instance]) -> String {
    let base = name.rsplit_once(" (copie").filter(|(_, end)| end.ends_with(')')).map_or(name, |x| x.0);
    (1..)
        .map(|n| {
            let suffix = if n == 1 { " (copie)".to_owned() } else { format!(" (copie {n})") };
            let head: String = base.chars().take(40 - suffix.len()).collect();
            format!("{}{suffix}", head.trim_end())
        })
        .find(|candidate| !others.iter().any(|i| i.name.eq_ignore_ascii_case(candidate)))
        .expect("il reste toujours un numéro libre")
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    match name.chars().count() {
        0 => bail!(tr!("Donne un nom à l'environnement")),
        1..=40 => Ok(name.to_owned()),
        _ => bail!(tr!("Le nom est limité à 40 caractères")),
    }
}

fn unavailable_note(names: &[String]) -> Vec<String> {
    if names.is_empty() {
        return vec![];
    }
    vec![tr!("Introuvable pour cette version, donc non installé : {0}. Le mod risque de ne pas démarrer.", names.join(", "))]
}

fn local_mod(file: &str, kind: Kind, files: Vec<String>, enabled: bool) -> InstalledMod {
    let stem = Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or(file);
    InstalledMod {
        key: format!("local:{}", file.to_lowercase()),
        source: Source::Local,
        kind,
        name: stem.to_owned(),
        version: String::new(),
        icon: None,
        url: None,
        files,
        enabled,
        auto: false,
        deps: vec![],
        file: None,
        warning: None,
        pinned: false,
    }
}

fn gamebanana_game(game: Game) -> Result<u32> {
    unity::game(game).and_then(|g| g.gamebanana).context(tr!("Ce jeu n'a pas de mods sur GameBanana"))
}

fn is_shader_loader(key: &str) -> bool {
    key == IRIS || key == OCULUS
}

fn pack_kind(path: &Path) -> Result<Kind> {
    let zip = zip::ZipArchive::new(fs::File::open(path)?).context(tr!("Archive illisible"))?;
    let has = |prefix: &str| zip.file_names().any(|n| n.starts_with(prefix));
    if has("shaders/") {
        Ok(Kind::Shader)
    } else if has("pack.mcmeta") {
        Ok(Kind::ResourcePack)
    } else {
        bail!(tr!("Ce fichier .zip n'est ni un pack de ressources, ni un shader"))
    }
}

/// Extrait une archive de mod et renvoie les fichiers posés. `mod_dir` est le dossier donné au mod dans BepInEx.
/// `may_be_empty` : un pack de mods peut n'être qu'une liste de dépendances.
fn extract(archive: &Path, game: &Path, loader: Loader, backend: Backend, mod_dir: &str, may_be_empty: bool) -> Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).context(tr!("Archive illisible"))?;
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index_raw(i).map(|e| e.name().to_owned())).collect::<Result<_, _>>()?;
    let plan = match loader {
        Loader::BepInEx => thunderstore::bepinex_layout(&names, mod_dir),
        _ => match thunderstore::layout(&names, backend) {
            Err(_) if may_be_empty => vec![],
            plan => plan.map_err(anyhow::Error::msg)?,
        },
    };
    let mut owned: Vec<String> = vec![];
    let mut seen = HashSet::new();
    for (i, dest, target) in plan {
        let rel = dest.to_string_lossy().replace('\\', "/");
        let rel = safe_rel(&rel).context(tr!("Archive refusée : chemin interdit"))?;
        let out = game.join(&rel);
        if target == Target::Config && out.exists() {
            continue;
        }
        fs::create_dir_all(out.parent().unwrap_or(game))?;
        let mut file = fs::File::create(&out).with_context(|| tr!("{0} est utilisé. Ferme le jeu et réessaie", out.display()))?;
        std::io::copy(&mut zip.by_index(i)?, &mut file)?;
        // Un dossier aplati peut donner deux fois le même nom : le dernier fichier gagne, une seule entrée suffit.
        if target == Target::Owned && seen.insert(rel.to_string_lossy().to_lowercase()) {
            owned.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::is_dir_link;
    use std::io::Write;

    fn game(id: &str) -> Game {
        Game::from_id(id).unwrap()
    }

    fn zip_of(path: &Path, files: &[&str]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for f in files {
            z.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(f.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn setup(tmp: &Path) -> (Launcher, String) {
        setup_for(tmp, game("schedule1"), Loader::MelonLoader)
    }

    fn setup_for(tmp: &Path, game: Game, loader: Loader) -> (Launcher, String) {
        let launcher = Launcher::new(tmp.join("data"), tmp.join("mc")).unwrap();
        let inst = Instance {
            id: "test".into(),
            name: "Test".into(),
            game,
            loader,
            loader_version: "0.7.5".into(),
            game_version: String::new(),
            version_id: None,
            backend: Some(Backend::Il2cpp),
            created_at: chrono::Utc::now(),
            last_played: None,
            mods: vec![],
            minecraft: None,
        };
        fs::create_dir_all(launcher.store.game_dir("test").join("Mods")).unwrap();
        launcher.store.save(&inst).unwrap();
        (launcher, "test".into())
    }

    #[tokio::test]
    async fn importer_desactiver_puis_retirer() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let archive = tmp.path().join("Pack.zip");
        zip_of(&archive, &["Pack-IL2CPP.dll", "Pack-Mono.dll", "Pack/icon.png", "UserData/pack.cfg"]);
        l.import(&id, &[archive.clone()]).await.unwrap();

        let game = l.store.game_dir(&id);
        assert!(game.join("Mods/Pack-IL2CPP.dll").exists());
        assert!(!game.join("Mods/Pack-Mono.dll").exists());
        assert!(game.join("Mods/Pack/icon.png").exists());

        // Le réglage modifié par le joueur survit à une réinstallation.
        fs::write(game.join("UserData/pack.cfg"), "perso").unwrap();
        l.set_enabled(&id, "local:pack.zip", false).await.unwrap();
        assert!(game.join("Mods/Pack-IL2CPP.dll.disabled").exists());
        l.import(&id, &[archive]).await.unwrap();
        assert_eq!(fs::read_to_string(game.join("UserData/pack.cfg")).unwrap(), "perso");
        assert!(game.join("Mods/Pack-IL2CPP.dll.disabled").exists(), "un mod désactivé le reste après mise à jour");
        assert!(!game.join("Mods/Pack-IL2CPP.dll").exists());

        l.remove(&id, "local:pack.zip").await.unwrap();
        assert!(!game.join("Mods/Pack-IL2CPP.dll.disabled").exists());
        assert!(!game.join("Mods/Pack").exists());
        assert!(game.join("Mods").is_dir());
        assert!(l.open(&id).await.unwrap().mods.is_empty());
    }

    #[tokio::test]
    async fn mod_bepinex_importer_desactiver_retirer() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup_for(tmp.path(), game("repo"), Loader::BepInEx);
        let archive = tmp.path().join("Pack.zip");
        zip_of(&archive, &["icon.png", "Pack.dll", "BepInEx/patchers/P.dll", "assets/x.repobundle", "config/pack.cfg"]);
        let dll = tmp.path().join("Seul.dll");
        fs::write(&dll, b"x").unwrap();
        l.import(&id, &[archive.clone(), dll]).await.unwrap();
        let game = l.store.game_dir(&id);
        for f in ["plugins/Pack/Pack.dll", "patchers/Pack/P.dll", "plugins/Pack/x.repobundle", "config/pack.cfg", "plugins/Seul.dll"] {
            assert!(game.join("BepInEx").join(f).exists(), "{f}");
        }
        assert_eq!(l.open(&id).await.unwrap().mods.len(), 2);

        l.set_enabled(&id, "local:pack.zip", false).await.unwrap();
        assert!(game.join("BepInEx/plugins/Pack/x.repobundle.disabled").exists());
        assert!(!game.join("BepInEx/patchers/Pack/P.dll").exists());
        assert!(game.join("BepInEx/config/pack.cfg").exists());

        l.remove(&id, "local:pack.zip").await.unwrap();
        l.remove(&id, "local:seul.dll").await.unwrap();
        assert!(!game.join("BepInEx/plugins/Pack").exists() && !game.join("BepInEx/patchers/Pack").exists());
        assert!(game.join("BepInEx/plugins").is_dir());
        assert!(l.open(&id).await.unwrap().mods.is_empty());
    }

    #[test]
    fn dossier_de_jeu_choisi_a_la_main() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, _) = setup(tmp.path());
        let dir = tmp.path().join("PEAK");
        fs::create_dir_all(dir.join("PEAK_Data")).unwrap();
        assert!(l.set_game_dir(game("peak"), Some(dir.clone())).is_err());
        fs::write(dir.join("PEAK.exe"), b"x").unwrap();
        l.set_game_dir(game("peak"), Some(dir.clone())).unwrap();
        assert_eq!(l.game_dirs().get(&game("peak")), Some(&dir));
        assert!(l.set_game_dir(Game::MINECRAFT, Some(dir)).is_err());
        l.set_game_dir(game("peak"), None).unwrap();
        assert!(l.store.settings().game_dirs.is_empty());
    }

    #[tokio::test]
    async fn fichiers_ajoutes_ou_retires_a_la_main() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let file = l.store.game_dir(&id).join("Mods/Manuel.dll");
        fs::write(&file, b"x").unwrap();
        let inst = l.open(&id).await.unwrap();
        assert_eq!((inst.mods.len(), inst.mods[0].name.as_str()), (1, "Manuel"));
        fs::remove_file(&file).unwrap();
        assert!(l.open(&id).await.unwrap().mods.is_empty());
    }

    #[tokio::test]
    async fn dependances_orphelines_retirees() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let mut inst = l.store.load(&id).unwrap();
        for (key, auto, deps) in [("A", false, vec!["Lib"]), ("B", false, vec!["Lib"]), ("Lib", true, vec!["Base"]), ("Base", true, vec![])] {
            let mut m = local_mod(key, Kind::Mod, vec![format!("Mods/{key}.dll")], true);
            (m.key, m.auto, m.deps) = (key.into(), auto, deps.into_iter().map(str::to_owned).collect());
            fs::write(l.store.game_dir(&id).join(&m.files[0]), b"x").unwrap();
            inst.mods.push(m);
        }
        l.store.save(&inst).unwrap();
        assert_eq!(l.remove(&id, "A").await.unwrap().len(), 1, "B a encore besoin de Lib");
        assert_eq!(l.remove(&id, "B").await.unwrap().len(), 3);
        assert_eq!(fs::read_dir(l.store.game_dir(&id).join("Mods")).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn une_dependance_mise_a_jour_reste_une_dependance() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let mut inst = l.store.load(&id).unwrap();
        let mut lib = local_mod("Lib", Kind::Mod, vec![], true);
        (lib.source, lib.auto) = (Source::Thunderstore, true);
        l.register(&mut inst, lib.clone()).unwrap();
        (lib.version, lib.auto) = ("2.0.0".into(), false);
        l.register(&mut inst, lib).unwrap();
        assert_eq!((inst.mods.len(), inst.mods[0].auto, inst.mods[0].version.as_str()), (1, true, "2.0.0"));
    }

    #[tokio::test]
    async fn refuse_les_identifiants_et_formats_dangereux() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        assert!(l.delete("../mc").await.is_err());
        assert!(l.import(&id, &[tmp.path().join("x.exe")]).await.is_err());
        l.running.lock().unwrap().insert(id.clone());
        assert!(l.delete(&id).await.is_err());
    }

    #[tokio::test]
    async fn dupliquer_sans_toucher_a_l_original_ni_au_jeu() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let steam = tmp.path().join("steam");
        fs::create_dir_all(steam.join("Schedule I_Data")).unwrap();
        fs::write(steam.join("Schedule I_Data/level0"), "jeu").unwrap();
        fs::write(steam.join("Schedule I.exe"), "exe").unwrap();
        l.set_game_dir(game("schedule1"), Some(steam.clone())).unwrap();
        let original = l.store.game_dir(&id);
        unity::game(game("schedule1")).unwrap().mirror(&steam, &original).unwrap();
        fs::create_dir_all(original.join("UserData")).unwrap();
        fs::write(original.join("UserData/mod.cfg"), "réglage").unwrap();
        let dll = tmp.path().join("A.dll");
        fs::write(&dll, "a").unwrap();
        l.import(&id, &[dll]).await.unwrap();

        let copy = l.duplicate(&id).await.unwrap();
        assert_eq!((copy.name.as_str(), copy.mods.len()), ("Test (copie)", 1));
        assert_ne!(copy.id, id);
        assert_eq!(l.duplicate(&copy.id).await.unwrap().name, "Test (copie 2)");
        let dir = l.store.game_dir(&copy.id);
        assert_eq!(fs::read_to_string(dir.join("UserData/mod.cfg")).unwrap(), "réglage");
        assert!(is_dir_link(&dir.join("Schedule I_Data")), "le jeu reste un lien, pas une copie");

        fs::write(dir.join("Mods/A.dll"), "changé dans la copie").unwrap();
        assert_eq!(fs::read_to_string(original.join("Mods/A.dll")).unwrap(), "a");
        l.delete(&copy.id).await.unwrap();
        assert_eq!(fs::read_to_string(steam.join("Schedule I_Data/level0")).unwrap(), "jeu");
        assert_eq!(fs::read_to_string(steam.join("Schedule I.exe")).unwrap(), "exe");
    }

    #[test]
    fn diagnostic_de_la_derniere_partie() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let game = l.store.game_dir(&id);
        fs::write(game.join("Mods/Casse.dll"), "x").unwrap();
        assert!(!l.diagnose(&id).unwrap().played);

        let mut inst = l.store.load(&id).unwrap();
        inst.last_played = Some(chrono::Utc::now() + chrono::Duration::hours(1));
        l.store.save(&inst).unwrap();
        fs::create_dir_all(game.join("MelonLoader")).unwrap();
        fs::write(game.join("MelonLoader/Latest.log"), "[10:00:00.000] [ERROR] Failed to load Melon Assembly from 'C:\\j\\Mods\\Casse.dll': boom").unwrap();
        assert!(!l.diagnose(&id).unwrap().analyzed, "le journal d'une partie plus ancienne ne compte pas");

        inst.last_played = Some(chrono::Utc::now());
        l.store.save(&inst).unwrap();
        let report = l.diagnose(&id).unwrap();
        assert!(report.analyzed && report.serious());
        assert_eq!(report.findings.suspects[0].name, "Casse");
        l.stopped(&id, Exit { seconds: 3600, success: true });
        assert!(l.diagnose(&id).unwrap().serious(), "un mod non chargé reste à signaler");
    }

    fn placed(key: &str, kind: Kind, auto: bool) -> InstalledMod {
        let mut m = local_mod(key, kind, vec![], true);
        (m.key, m.source, m.auto) = (key.to_owned(), Source::Modrinth, auto);
        m
    }

    #[tokio::test]
    async fn iris_reste_tant_qu_un_shader_en_a_besoin() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup_for(tmp.path(), Game::MINECRAFT, Loader::Fabric);
        let mut inst = l.store.load(&id).unwrap();
        inst.mods = vec![placed("s1", Kind::Shader, false), placed("s2", Kind::Shader, false), placed(IRIS, Kind::Mod, true)];
        l.store.save(&inst).unwrap();

        assert_eq!(l.remove(&id, "s1").await.unwrap().len(), 1);
        assert_eq!(l.remove(&id, "s2").await.unwrap().len(), 2, "le dernier shader emporte Iris");
        assert!(l.store.load(&id).unwrap().mods.is_empty());
    }

    #[tokio::test]
    async fn les_reglages_minecraft_sont_verifies_puis_ecrits_dans_le_profil() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup_for(tmp.path(), Game::MINECRAFT, Loader::Fabric);
        fs::create_dir_all(tmp.path().join("mc")).unwrap();
        let good = McSettings { memory: 6144, width: Some(1280), height: Some(720), java_args: " -Xmx99G  -XX:+UseZGC ".into(), java_path: None };
        for bad in [
            McSettings { memory: 100, ..good.clone() },
            McSettings { memory: u32::MAX, ..good.clone() },
            McSettings { height: None, ..good.clone() },
            McSettings { java_args: "a\nb".into(), ..good.clone() },
            McSettings { java_path: Some("C:/Windows/notepad.exe".into()), ..good.clone() },
        ] {
            assert!(l.set_minecraft_settings(&id, bad.clone()).await.is_err(), "{bad:?}");
        }

        l.set_minecraft_settings(&id, good).await.unwrap();
        let read = l.minecraft_settings(&id).unwrap().settings;
        assert_eq!((read.memory, read.width, read.height, read.java_args.as_str()), (6144, Some(1280), Some(720), "-XX:+UseZGC"));
    }

    #[tokio::test]
    async fn une_archive_7z_est_ajoutee_comme_un_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup_for(tmp.path(), game("bomb-rush-cyberfunk"), Loader::BepInEx);
        let archive = tmp.path().join("perso.7z");
        let mut writer = sevenz_rust2::ArchiveWriter::create(&archive).unwrap();
        for name in ["Perso/perso.cbb", "Perso/perso.json"] {
            writer.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(name.as_bytes())).unwrap();
        }
        writer.finish().unwrap();

        l.import(&id, &[archive]).await.unwrap();
        let dir = l.store.game_dir(&id);
        assert!(dir.join("BepInEx/config/CrewBoom/perso.cbb").is_file() && dir.join("BepInEx/config/CrewBoom/perso.json").is_file());
        l.remove(&id, "local:perso.7z").await.unwrap();
        assert!(!dir.join("BepInEx/config/CrewBoom/perso.cbb").exists());
        assert!(fs::read_dir(l.store.cache()).map_or(true, |mut left| left.next().is_none()), "la conversion est effacée");
    }
}
