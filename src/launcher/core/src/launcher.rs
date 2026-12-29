use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex as StdMutex;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use futures_util::{stream, StreamExt};
use tokio::sync::Mutex;

use crate::files::{remove_tree, safe_name, safe_rel, with_disabled};
use crate::model::*;
use crate::net::{Checksum, Net};
use crate::store::Store;
use crate::thunderstore::{Catalog, Target, MELONLOADER};
use crate::{loaders, minecraft, modrinth, schedule, steam, thunderstore};

const PAGE: usize = 30;

pub struct Launcher {
    store: Store,
    net: Net,
    minecraft_dir: PathBuf,
    catalog: Mutex<Option<(Instant, Catalog)>>,
    /// Une seule modification à la fois : deux installations simultanées ne s'écrasent pas.
    writing: Mutex<()>,
    running: StdMutex<HashSet<String>>,
}

impl Launcher {
    pub fn new(root: PathBuf, minecraft_dir: PathBuf) -> Result<Self> {
        Ok(Self {
            store: Store::new(root),
            net: Net::new()?,
            minecraft_dir,
            catalog: Mutex::new(None),
            writing: Mutex::new(()),
            running: StdMutex::new(HashSet::new()),
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }
    pub fn net(&self) -> &Net {
        &self.net
    }

    // ---- Jeux ----

    pub fn schedule_dir(&self) -> Option<PathBuf> {
        let chosen = self.store.settings().schedule_dir.map(PathBuf::from).filter(|d| schedule::is_game_dir(d));
        chosen.or_else(|| steam::find_game(schedule::APP_ID)).filter(|d| schedule::is_game_dir(d))
    }

    pub fn set_schedule_dir(&self, dir: Option<PathBuf>) -> Result<()> {
        if let Some(d) = &dir {
            if !schedule::is_game_dir(d) {
                bail!("« {} » n'est pas dans ce dossier. Choisis celui qui contient le jeu.", schedule::EXE);
            }
        }
        let mut settings = self.store.settings();
        settings.schedule_dir = dir.map(|d| d.to_string_lossy().into_owned());
        self.store.save_settings(&settings)
    }

    pub async fn catalog(&self) -> Result<Catalog> {
        let mut slot = self.catalog.lock().await;
        if let Some((at, list)) = slot.as_ref() {
            if at.elapsed() < Duration::from_secs(3600) {
                return Ok(list.clone());
            }
        }
        let list = thunderstore::catalog(&self.net, &self.store.cache()).await?;
        *slot = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    pub async fn melonloader_versions(&self) -> Result<Vec<String>> {
        let catalog = self.catalog().await?;
        let package = thunderstore::find(&catalog, MELONLOADER).context("MelonLoader est absent du catalogue")?;
        Ok(package.versions.iter().map(|v| v.version_number.clone()).collect())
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
        let result = match new.game {
            Game::Schedule1 => self.prepare_schedule(&mut inst, on).await,
            Game::Minecraft => self.prepare_minecraft(&mut inst, on).await,
        };
        if let Err(e) = result.and_then(|_| self.store.save(&inst)) {
            let _ = remove_tree(&self.store.instance_dir(&inst.id));
            return Err(e);
        }
        Ok(inst)
    }

    async fn prepare_schedule(&self, inst: &mut Instance, on: OnProgress<'_>) -> Result<()> {
        if inst.loader != Loader::MelonLoader {
            bail!("Schedule I utilise MelonLoader");
        }
        let steam_game = self.schedule_dir().context("Schedule I est introuvable. Installe-le avec Steam ou indique son dossier dans les réglages.")?;
        step(on, "Préparation du jeu");
        let game = self.store.game_dir(&inst.id);
        schedule::mirror(&steam_game, &game)?;
        inst.backend = Some(schedule::backend(&game));

        let catalog = self.catalog().await?;
        let package = thunderstore::find(&catalog, MELONLOADER).context("MelonLoader est absent du catalogue")?;
        let version = if inst.loader_version.is_empty() {
            package.latest()
        } else {
            package.versions.iter().find(|v| v.version_number == inst.loader_version).context("Cette version de MelonLoader n'existe pas")?
        };
        inst.loader_version = version.version_number.clone();
        let archive = self.store.cache().join(format!("melonloader-{}.zip", safe_name(&inst.loader_version)?));
        if !archive.is_file() {
            self.net.download(&version.download_url, &archive, &Checksum::None, "MelonLoader", on).await?;
        }
        step(on, "Installation de MelonLoader");
        let installed = tokio::task::spawn_blocking({
            let archive = archive.clone();
            move || schedule::install_melonloader(&archive, &game)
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
        if inst.game == Game::Minecraft {
            minecraft::upsert_profile(&self.minecraft_dir, &inst, &self.store.game_dir(id))?;
        }
        Ok(inst)
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let inst = self.store.load(id)?;
        let dir = self.store.instance_dir(id);
        tokio::task::spawn_blocking(move || remove_tree(&dir)).await??;
        if inst.game == Game::Minecraft {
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
        let folders: &[(&str, &str, Kind)] = match inst.game {
            Game::Schedule1 => &[("Mods", ".dll", Kind::Mod), ("Plugins", ".dll", Kind::Mod)],
            Game::Minecraft => &[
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
        match inst.game {
            Game::Schedule1 => {
                let catalog = self.catalog().await?;
                let backend = inst.backend.unwrap_or(Backend::Il2cpp);
                Ok(thunderstore::search(&catalog, query, sort, offset, PAGE, backend))
            }
            Game::Minecraft => modrinth::search(&self.net, &inst, kind, query, sort, offset, PAGE).await,
        }
    }

    /// Installe ou met à jour un mod et ses dépendances. Renvoie les noms de ce qui a été installé.
    pub async fn install(&self, id: &str, key: &str, kind: Kind, on: OnProgress<'_>) -> Result<Vec<String>> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        step(on, "Recherche des dépendances");
        match inst.game {
            Game::Schedule1 => self.install_thunderstore(&mut inst, key, on).await,
            Game::Minecraft => self.install_modrinth(&mut inst, key, kind, on).await,
        }
    }

    async fn install_thunderstore(&self, inst: &mut Instance, key: &str, on: OnProgress<'_>) -> Result<Vec<String>> {
        let catalog = self.catalog().await?;
        let backend = inst.backend.unwrap_or(Backend::Il2cpp);
        let mut plan: Vec<&thunderstore::Package> = vec![];
        let mut queue = vec![key.to_owned()];
        while let Some(next) = queue.pop() {
            let main = plan.is_empty();
            if plan.iter().any(|p| p.full_name == next) || (!main && inst.mods.iter().any(|m| m.key == next)) {
                continue;
            }
            let Some(package) = thunderstore::find(&catalog, &next) else {
                bail!("« {next} » est nécessaire mais absent du catalogue Schedule I de Thunderstore");
            };
            // Certains mods déclarent les deux variantes d'une bibliothèque ; une seule sert ici.
            if !main && package.other_backend(backend) {
                continue;
            }
            plan.push(package);
            queue.extend(package.latest().dependencies.iter().map(|d| thunderstore::dep_key(d).to_owned()).filter(|d| d != MELONLOADER));
        }

        let game = self.store.game_dir(&inst.id);
        let mut done = vec![];
        // Dépendances d'abord : une coupure ne laisse pas un mod sans ce dont il a besoin.
        for package in plan.into_iter().rev() {
            let version = package.latest();
            let file = format!("{}-{}.zip", package.full_name, version.version_number);
            let archive = self.store.cache().join(safe_name(&file)?);
            self.net.download(&version.download_url, &archive, &Checksum::None, &package.title(), on).await?;
            let extracted = self.replace_files(inst, &package.full_name, || extract(&archive, &game, backend));
            let _ = fs::remove_file(&archive);
            let files = extracted.with_context(|| format!("Installation de {}", package.title()))?;
            let entry = InstalledMod {
                key: package.full_name.clone(),
                source: Source::Thunderstore,
                kind: Kind::Mod,
                name: package.title(),
                version: version.version_number.clone(),
                icon: Some(version.icon.clone()).filter(|i| !i.is_empty()),
                url: Some(package.package_url.clone()),
                files,
                enabled: true,
                auto: package.full_name != key,
                deps: version.dependencies.iter().map(|d| thunderstore::dep_key(d).to_owned()).collect(),
            };
            done.push(entry.name.clone());
            self.register(inst, entry)?;
        }
        done.reverse();
        Ok(done)
    }

    async fn install_modrinth(&self, inst: &mut Instance, key: &str, kind: Kind, on: OnProgress<'_>) -> Result<Vec<String>> {
        let plan = modrinth::plan(&self.net, inst, key, kind).await?;
        let game = self.store.game_dir(&inst.id);
        let mut done = vec![];
        for item in plan.into_iter().rev() {
            let file = item.version.file()?;
            let kind = item.project.kind();
            let rel = format!("{}/{}", kind.folder(), safe_name(&file.filename)?);
            let staged = self.store.cache().join(format!("mr-{}", item.version.id));
            self.net.download(&file.url, &staged, &Checksum::Sha512(file.hashes.sha512.clone()), &item.project.title, on).await?;
            let files = self.replace_files(inst, &item.project.id, || {
                let dest = game.join(&rel);
                fs::create_dir_all(dest.parent().unwrap_or(&game))?;
                fs::copy(&staged, &dest)?;
                Ok(vec![rel.clone()])
            });
            let _ = fs::remove_file(&staged);
            let entry = InstalledMod {
                key: item.project.id.clone(),
                source: Source::Modrinth,
                kind,
                name: item.project.title.clone(),
                version: item.version.version_number.clone(),
                icon: item.project.icon_url.clone().filter(|i| !i.is_empty()),
                url: Some(item.project.url()),
                files: files.with_context(|| format!("Installation de {}", item.project.title))?,
                enabled: true,
                auto: item.auto,
                deps: item.deps,
            };
            done.push(entry.name.clone());
            self.register(inst, entry)?;
        }
        done.reverse();
        Ok(done)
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
                self.toggle_files(&inst.id, old, false)?;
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
            let (kind, folder) = match (inst.game, ext.as_str()) {
                (Game::Schedule1, "dll") => (Kind::Mod, "Mods"),
                (Game::Schedule1, "zip") => (Kind::Mod, ""),
                (Game::Minecraft, "jar") => (Kind::Mod, Kind::Mod.folder()),
                (Game::Minecraft, "zip") => {
                    let kind = pack_kind(path)?;
                    (kind, kind.folder())
                }
                (Game::Schedule1, _) => bail!("« {name} » n'est pas pris en charge. Ajoute un fichier .zip ou .dll ; décompresse d'abord les .rar et .7z."),
                (Game::Minecraft, _) => bail!("« {name} » n'est pas pris en charge. Ajoute un fichier .jar ou .zip."),
            };
            let mut entry = local_mod(&name, kind, vec![], true);
            entry.files = self.replace_files(&inst, &entry.key, || {
                if folder.is_empty() {
                    return extract(path, &game, inst.backend.unwrap_or(Backend::Il2cpp));
                }
                let dest = game.join(folder).join(&name);
                if dest != *path {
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
        let m = inst.mods.iter_mut().find(|m| m.key == key).context("Ce mod n'est plus installé")?;
        self.toggle_files(id, m, enabled)?;
        self.store.save(&inst)?;
        Ok(inst)
    }

    fn toggle_files(&self, id: &str, m: &mut InstalledMod, enabled: bool) -> Result<()> {
        let game = self.store.game_dir(id);
        for f in m.files.iter().filter(|f| [".dll", ".jar", ".zip"].iter().any(|e| f.to_lowercase().ends_with(e))) {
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
            // Dossiers propres au mod devenus vides ; les dossiers de base restent.
            let mut dir = rel.parent();
            while let Some(d) = dir.filter(|d| d.components().count() > 1) {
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
        if inst.game == Game::Schedule1 {
            let catalog = self.catalog().await?;
            return Ok(inst
                .mods
                .iter()
                .filter(|m| m.source == Source::Thunderstore)
                .filter_map(|m| {
                    let latest = &thunderstore::find(&catalog, &m.key)?.latest().version_number;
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

    // ---- Lancement ----

    /// Lance l'environnement. Pour Schedule I, renvoie le processus du jeu, à suivre jusqu'à sa fin.
    pub async fn play(&self, id: &str) -> Result<Option<tokio::process::Child>> {
        let _guard = self.writing.lock().await;
        self.ensure_stopped(id)?;
        let mut inst = self.store.load(id)?;
        let game = self.store.game_dir(id);
        let child = match inst.game {
            Game::Schedule1 => {
                let steam_game = self.schedule_dir().context("Schedule I est introuvable. Indique son dossier dans les réglages.")?;
                schedule::mirror(&steam_game, &game)?;
                inst.backend = Some(schedule::backend(&game));
                steam::ensure_running().await?;
                let child = schedule::spawn(&game)?;
                self.running.lock().unwrap().insert(id.to_owned());
                Some(child)
            }
            Game::Minecraft => {
                minecraft::upsert_profile(&self.minecraft_dir, &inst, &game)?;
                minecraft::open_launcher()?;
                None
            }
        };
        inst.last_played = Some(chrono::Utc::now());
        self.store.save(&inst)?;
        Ok(child)
    }

    pub fn stopped(&self, id: &str) {
        self.running.lock().unwrap().remove(id);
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

/// Extrait une archive de mod Schedule I et renvoie les fichiers posés.
fn extract(archive: &Path, game: &Path, backend: Backend) -> Result<Vec<String>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?).context("Archive illisible")?;
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index_raw(i).map(|e| e.name().to_owned())).collect::<Result<_, _>>()?;
    let plan = thunderstore::layout(&names, backend).map_err(anyhow::Error::msg)?;
    let mut owned = vec![];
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
        if target == Target::Owned {
            owned.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(path: &Path, files: &[&str]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for f in files {
            z.start_file(*f, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(f.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn setup(tmp: &Path) -> (Launcher, String) {
        let launcher = Launcher::new(tmp.join("data"), tmp.join("mc")).unwrap();
        let inst = Instance {
            id: "test".into(),
            name: "Test".into(),
            game: Game::Schedule1,
            loader: Loader::MelonLoader,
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
}
