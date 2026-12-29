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
use crate::{diagnose, history, loaders, minecraft, modrinth, shortcut, stats, steam, thunderstore, update};

const PAGE: usize = 30;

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
            Some(d) if !def.is_dir(&d) => bail!("« {} » n'est pas dans ce dossier. Choisis celui qui contient le jeu.", def.exe),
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
        thunderstore::find(&catalog, key).cloned().with_context(|| format!("{} est absent du catalogue de {}", game.loader.name(), game.name))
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
            let _ = self.install_modrinth(&mut inst, modrinth::FABRIC_API, Kind::Mod, on).await;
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
            if let Some(catalog) = &catalog {
                let backend = inst.backend.unwrap_or(Backend::Il2cpp);
                let usable = |p: &&thunderstore::Package| !p.other_backend(backend) && p.other_loader(inst.loader).is_none();
                match thunderstore::find(catalog, &m.key).filter(usable) {
                    Some(package) => self.place_thunderstore(inst, package, &m.version, m.auto, &overall).await?,
                    None => {
                        missing.push(m.name.clone());
                        continue;
                    }
                };
            } else {
                let project = projects.iter().find(|p| p.id == m.key);
                let version = match project {
                    Some(p) => modrinth::pick(&self.net, inst, &p.id, p.kind(), Some(&m.version)).await?,
                    None => None,
                };
                let (Some(project), Some(version)) = (project, version) else {
                    missing.push(m.name.clone());
                    continue;
                };
                if version.version_number != m.version {
                    changed.push(m.name.clone());
                }
                self.place_modrinth(inst, project, &version, m.auto, &overall).await?;
            }
            if !m.enabled {
                let loader = inst.loader;
                let placed = inst.mods.iter_mut().find(|x| x.key == m.key).context("Mod introuvable après son installation")?;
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
            .with_context(|| format!("{} est introuvable. Installe-le avec Steam ou indique son dossier dans « Jeux ».", game.name))?;
        step(on, "Préparation du jeu");
        let dir = self.store.game_dir(&inst.id);
        game.mirror(&steam_dir, &dir)?;
        let backend = unity::backend(&dir);
        inst.backend = Some(backend);

        step(on, "Lecture du catalogue");
        let package = self.loader_package(game, backend).await?;
        if inst.loader_version.is_empty() {
            inst.loader_version = package.latest.version_number.clone();
        } else if !package.versions.contains(&inst.loader_version) {
            bail!("Cette version de {name} n'existe pas");
        }
        let archive = self.store.cache().join(format!("{}-{}.zip", package.full_name, safe_name(&inst.loader_version)?));
        if !archive.is_file() {
            self.net.download(&package.download_url(&inst.loader_version), &archive, &Checksum::None, name, on).await?;
        }
        step(on, format!("Installation de {name}"));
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
            bail!("Choisis une version de Minecraft");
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
        step(on, "Ajout du profil dans le launcher officiel");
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

    // ---- Retour en arrière ----

    /// Garde l'état des mods, à appeler avant de les changer.
    pub async fn checkpoint(&self, id: &str) -> Result<()> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        self.sync(&mut inst);
        let dir = self.store.instance_dir(id);
        tokio::task::spawn_blocking(move || history::save(&dir, &inst.mods).and_then(|_| history::prune(&dir))).await?
    }

    pub fn history(&self, id: &str) -> Result<Vec<history::Snapshot>> {
        self.store.load(id)?;
        Ok(history::list(&self.store.instance_dir(id)))
    }

    /// Remet les mods d'un état gardé. L'état quitté est gardé à son tour. Les réglages des mods ne changent pas.
    pub async fn restore(&self, id: &str, snapshot: &str) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        self.sync(&mut inst);
        let dir = self.store.instance_dir(id);
        let target = history::load(&dir, snapshot)?;
        history::save(&dir, &inst.mods)?;
        while let Some(m) = inst.mods.pop() {
            self.delete_files(&inst, &m)?;
        }
        history::put_back(&dir, &target)?;
        inst.mods = target.mods;
        self.store.save(&inst)?;
        history::prune(&dir)?;
        Ok(inst)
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
        let log = self.log_path(id)?.map(|p| diagnose::read_log(&p)).transpose().context("Journal illisible")?;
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

    /// Crée un raccourci qui lance cet environnement, avec le logo du jeu. `app` : l'exécutable de Mz Launcher.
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

    pub async fn search(&self, id: &str, query: &str, kind: Kind, sort: Sort, offset: usize) -> Result<SearchPage> {
        let inst = self.store.load(id)?;
        match unity::game(inst.game) {
            Some(game) => {
                let catalog = self.catalog(game.community).await?;
                let backend = inst.backend.unwrap_or(Backend::Il2cpp);
                Ok(thunderstore::search(&catalog, query, sort, offset, PAGE, inst.loader, backend))
            }
            None => modrinth::search(&self.net, &inst, kind, query, sort, offset, PAGE).await,
        }
    }

    /// Installe ou met à jour un mod et ses dépendances.
    pub async fn install(&self, id: &str, key: &str, kind: Kind, on: OnProgress<'_>) -> Result<Installed> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        step(on, "Recherche des dépendances");
        if inst.game == Game::MINECRAFT {
            return Ok(Installed { names: self.install_modrinth(&mut inst, key, kind, on).await?, missing: vec![] });
        }
        self.install_thunderstore(&mut inst, key, on).await
    }

    async fn install_thunderstore(&self, inst: &mut Instance, key: &str, on: OnProgress<'_>) -> Result<Installed> {
        let game = steam_game(inst.game)?;
        let catalog = self.catalog(game.community).await?;
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        let mut plan: Vec<&thunderstore::Package> = vec![];
        // Un pack de mods est composé avec des versions précises : on les respecte.
        let mut pinned: HashMap<String, String> = HashMap::new();
        let mut missing = vec![];
        let mut queue = vec![(key.to_owned(), false)];
        while let Some((next, from_pack)) = queue.pop() {
            let main = plan.is_empty();
            if plan.iter().any(|p| p.full_name == next) || (!main && inst.mods.iter().any(|m| m.key == next)) {
                continue;
            }
            let Some(package) = thunderstore::find(&catalog, &next) else {
                // Thunderstore retire des mods du catalogue, parfois pour des raisons de sécurité : ils ne sont jamais
                // installés. Un pack reste utilisable sans eux, un mod qui en dépend directement ne l'est pas.
                if from_pack {
                    missing.push(next);
                    continue;
                }
                bail!("« {next} » est nécessaire, mais Thunderstore ne le propose pas pour {}", game.name);
            };
            if let Some(other) = package.other_loader(inst.loader) {
                bail!("« {} » demande {}, alors que cet environnement utilise {}.", package.title(), other.name(), inst.loader.name());
            }
            // Certains mods déclarent les deux variantes d'une bibliothèque ; une seule sert ici.
            if !main && package.other_backend(backend) {
                continue;
            }
            plan.push(package);
            for dep in &package.latest.dependencies {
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
        }

        let mut names = vec![];
        // Dépendances d'abord : une coupure ne laisse pas un mod sans ce dont il a besoin.
        let total = plan.len() as f64;
        for (i, package) in plan.into_iter().rev().enumerate() {
            // Un seul avancement pour l'ensemble : un pack peut compter une centaine de mods.
            let overall = |p: Progress| on(Progress { ratio: p.ratio.map(|r| (i as f64 + r) / total), ..p });
            let version = pinned.get(&package.full_name).unwrap_or(&package.latest.version_number);
            names.push(self.place_thunderstore(inst, package, version, package.full_name != key, &overall).await?);
        }
        names.reverse();
        Ok(Installed { names, missing })
    }

    /// Télécharge et pose une version précise d'un mod, sans ses dépendances. Renvoie son nom.
    async fn place_thunderstore(
        &self,
        inst: &mut Instance,
        package: &thunderstore::Package,
        version: &str,
        auto: bool,
        on: OnProgress<'_>,
    ) -> Result<String> {
        let dir = self.store.game_dir(&inst.id);
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        let file = format!("{}-{version}.zip", package.full_name);
        let archive = self.store.cache().join(safe_name(&file)?);
        self.net.download(&package.download_url(version), &archive, &Checksum::None, &package.title(), on).await?;
        let extracted = self.replace_files(inst, &package.full_name, || {
            extract(&archive, &dir, inst.loader, backend, &package.full_name, package.is_modpack())
        });
        let _ = fs::remove_file(&archive);
        let files = extracted.with_context(|| format!("Installation de {}", package.title()))?;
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
            deps: package.latest.dependencies.iter().map(|d| thunderstore::dep_key(d).to_owned()).collect(),
        };
        self.register(inst, entry)?;
        Ok(package.title())
    }

    async fn install_modrinth(&self, inst: &mut Instance, key: &str, kind: Kind, on: OnProgress<'_>) -> Result<Vec<String>> {
        let plan = modrinth::plan(&self.net, inst, key, kind).await?;
        let mut done = vec![];
        for item in plan.into_iter().rev() {
            done.push(self.place_modrinth(inst, &item.project, &item.version, item.auto, on).await?);
        }
        done.reverse();
        Ok(done)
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
            files: files.with_context(|| format!("Installation de {}", project.title))?,
            enabled: true,
            auto,
            deps: version.required(),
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

    pub async fn import(&self, id: &str, paths: &[PathBuf]) -> Result<Vec<String>> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let game = self.store.game_dir(id);
        let mut done = vec![];
        for path in paths {
            let name = path.file_name().and_then(|n| n.to_str()).context("Nom de fichier illisible")?.to_owned();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            let (kind, folder) = match (inst.loader, ext.as_str()) {
                (Loader::MelonLoader, "dll") => (Kind::Mod, "Mods"),
                (Loader::BepInEx, "dll") => (Kind::Mod, "BepInEx/plugins"),
                (Loader::MelonLoader | Loader::BepInEx, "zip") => (Kind::Mod, ""),
                (Loader::MelonLoader | Loader::BepInEx, _) => bail!("« {name} » n'est pas pris en charge. Ajoute un fichier .zip ou .dll ; décompresse d'abord les .rar et .7z."),
                (_, "jar") => (Kind::Mod, Kind::Mod.folder()),
                (_, "zip") => {
                    let kind = pack_kind(path)?;
                    (kind, kind.folder())
                }
                _ => bail!("« {name} » n'est pas pris en charge. Ajoute un fichier .jar ou .zip."),
            };
            let mut entry = local_mod(&name, kind, vec![], true);
            entry.files = self.replace_files(&inst, &entry.key, || {
                if folder.is_empty() {
                    return extract(path, &game, inst.loader, inst.backend.unwrap_or(Backend::Il2cpp), &entry.name, false);
                }
                let dest = game.join(folder).join(&name);
                if dest != *path {
                    fs::create_dir_all(dest.parent().unwrap_or(&game))?;
                    fs::copy(path, &dest).with_context(|| format!("Copie de {name} impossible"))?;
                }
                Ok(vec![format!("{folder}/{name}")])
            })?;
            done.push(entry.name.clone());
            self.register(&mut inst, entry)?;
        }
        Ok(done)
    }

    pub async fn set_enabled(&self, id: &str, key: &str, enabled: bool) -> Result<Instance> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let loader = inst.loader;
        let m = inst.mods.iter_mut().find(|m| m.key == key).context("Ce mod n'est plus installé")?;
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
                fs::rename(from, to).with_context(|| format!("{} est utilisé. Ferme le jeu et réessaie", m.name))?;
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
            let at = inst.mods.iter().position(|m| m.key == k).context("Ce mod n'est plus installé")?;
            self.delete_files(&inst, &inst.mods[at])?;
            removed.push(inst.mods.remove(at).name);
            self.store.save(&inst)?;
            next = inst.mods.iter().find(|m| m.auto && !inst.mods.iter().any(|o| o.deps.contains(&m.key))).map(|m| m.key.clone());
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
                    fs::remove_file(&path).with_context(|| format!("{} est utilisé. Ferme le jeu et réessaie", m.name))?;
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
            return Ok(inst
                .mods
                .iter()
                .filter(|m| m.source == Source::Thunderstore)
                .filter_map(|m| {
                    let latest = &thunderstore::find(&catalog, &m.key)?.latest.version_number;
                    (*latest != m.version).then(|| Update { key: m.key.clone(), version: latest.clone() })
                })
                .collect());
        }
        let mut checks = vec![];
        for m in inst.mods.iter().filter(|m| m.source == Source::Modrinth) {
            checks.push(self.newer(&inst, m));
        }
        let results: Vec<Result<Option<Update>>> = stream::iter(checks).buffered(6).collect().await;
        results.into_iter().filter_map(Result::transpose).collect()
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
            bail!("Un jeu est ouvert. Ferme-le, puis mets à jour.");
        }
        let update = update::check(&self.net, current).await?.context("Tu as déjà la dernière version.")?;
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
                    self.game_dir(inst.game).with_context(|| format!("{} est introuvable. Indique son dossier dans « Jeux ».", def.name))?;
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
            bail!("Le jeu est ouvert avec cet environnement. Ferme-le d'abord.");
        }
        Ok(())
    }
}

fn steam_game(game: Game) -> Result<&'static UnityGame> {
    unity::game(game).context("Ce jeu ne passe pas par Steam")
}

fn locate(game: &UnityGame, settings: &Settings, libraries: &[PathBuf]) -> Option<PathBuf> {
    let chosen = settings.game_dirs.get(&game.game()).map(PathBuf::from).filter(|d| game.is_dir(d));
    chosen.or_else(|| steam::find_game(libraries, game.app_id)).filter(|d| game.is_dir(d))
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
        0 => bail!("Donne un nom à l'environnement"),
        1..=40 => Ok(name.to_owned()),
        _ => bail!("Le nom est limité à 40 caractères"),
    }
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
    }
}

fn pack_kind(path: &Path) -> Result<Kind> {
    let zip = zip::ZipArchive::new(fs::File::open(path)?).context("Archive illisible")?;
    let has = |prefix: &str| zip.file_names().any(|n| n.starts_with(prefix));
    if has("shaders/") {
        Ok(Kind::Shader)
    } else if has("pack.mcmeta") {
        Ok(Kind::ResourcePack)
    } else {
        bail!("Ce fichier .zip n'est ni un pack de ressources, ni un shader")
    }
}

/// Extrait une archive de mod et renvoie les fichiers posés. `mod_dir` est le dossier donné au mod dans BepInEx.
/// `may_be_empty` : un pack de mods peut n'être qu'une liste de dépendances.
fn extract(archive: &Path, game: &Path, loader: Loader, backend: Backend, mod_dir: &str, may_be_empty: bool) -> Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).context("Archive illisible")?;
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
        let rel = safe_rel(&rel).context("Archive refusée : chemin interdit")?;
        let out = game.join(&rel);
        if target == Target::Config && out.exists() {
            continue;
        }
        fs::create_dir_all(out.parent().unwrap_or(game))?;
        let mut file = fs::File::create(&out).with_context(|| format!("{} est utilisé. Ferme le jeu et réessaie", out.display()))?;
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
    async fn revenir_en_arriere() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let game = l.store.game_dir(&id);
        let (a, b) = (tmp.path().join("A.dll"), tmp.path().join("B.dll"));
        fs::write(&a, "a1").unwrap();
        fs::write(&b, "b1").unwrap();
        l.import(&id, &[a.clone()]).await.unwrap();
        l.set_enabled(&id, "local:a.dll", false).await.unwrap();
        l.checkpoint(&id).await.unwrap();
        l.checkpoint(&id).await.unwrap();
        assert_eq!(l.history(&id).unwrap().len(), 1, "deux états identiques n'en font qu'un");

        l.set_enabled(&id, "local:a.dll", true).await.unwrap();
        fs::write(&a, "a2").unwrap();
        l.import(&id, &[a, b]).await.unwrap();
        let before = l.history(&id).unwrap().remove(0);

        let back = l.restore(&id, &before.id).await.unwrap();
        assert_eq!(back.mods.len(), 1);
        assert_eq!(fs::read_to_string(game.join("Mods/A.dll.disabled")).unwrap(), "a1");
        assert!(!game.join("Mods/A.dll").exists() && !game.join("Mods/B.dll").exists());

        // L'état quitté est gardé : on peut y retourner.
        let left = l.history(&id).unwrap().remove(0);
        assert_eq!(left.mods.len(), 2);
        l.restore(&id, &left.id).await.unwrap();
        assert_eq!(fs::read_to_string(game.join("Mods/A.dll")).unwrap(), "a2");
        assert_eq!(fs::read_to_string(game.join("Mods/B.dll")).unwrap(), "b1");

        // Un mod qui se réécrit ne change pas sa copie gardée.
        fs::write(game.join("Mods/B.dll"), "modifié").unwrap();
        l.restore(&id, &left.id).await.unwrap();
        assert_eq!(fs::read_to_string(game.join("Mods/B.dll")).unwrap(), "b1");

        // Une copie disparue : rien n'est effacé.
        fs::remove_dir_all(l.store.instance_dir(&id).join("history/blobs")).unwrap();
        let oldest = l.history(&id).unwrap().pop().unwrap();
        assert!(l.restore(&id, &oldest.id).await.is_err());
        assert!(game.join("Mods/B.dll").exists());
        assert!(l.restore(&id, "../x").await.is_err());
    }

    #[tokio::test]
    async fn seuls_les_derniers_etats_sont_gardes() {
        let tmp = tempfile::tempdir().unwrap();
        let (l, id) = setup(tmp.path());
        let dll = tmp.path().join("A.dll");
        for i in 0..14 {
            fs::write(&dll, format!("version {i}")).unwrap();
            l.import(&id, &[dll.clone()]).await.unwrap();
            l.checkpoint(&id).await.unwrap();
        }
        assert_eq!(l.history(&id).unwrap().len(), 10);
        assert_eq!(fs::read_dir(l.store.instance_dir(&id).join("history/blobs")).unwrap().count(), 10);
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
        l.checkpoint(&id).await.unwrap();

        let copy = l.duplicate(&id).await.unwrap();
        assert_eq!((copy.name.as_str(), copy.mods.len()), ("Test (copie)", 1));
        assert_ne!(copy.id, id);
        assert_eq!(l.duplicate(&copy.id).await.unwrap().name, "Test (copie 2)");
        let dir = l.store.game_dir(&copy.id);
        assert_eq!(fs::read_to_string(dir.join("UserData/mod.cfg")).unwrap(), "réglage");
        assert!(is_dir_link(&dir.join("Schedule I_Data")), "le jeu reste un lien, pas une copie");
        assert!(l.history(&copy.id).unwrap().is_empty());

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
}
