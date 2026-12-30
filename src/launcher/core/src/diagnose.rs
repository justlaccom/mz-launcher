//! Pourquoi le jeu plante : lit le journal du chargeur et désigne les mods en cause.
//!
//! Deux niveaux : un mod qui n'a pas pu se charger (dépendance absente, incompatibilité), et un mod qui a signalé des
//! erreurs pendant la partie. Le second n'empêche pas forcément de jouer.

use std::path::Path;

use serde::Serialize;

use crate::model::{InstalledMod, Loader};

/// Les échecs de chargement arrivent au démarrage : le début d'un journal géant suffit.
const MAX_LOG: usize = 8 * 1024 * 1024;

#[derive(Debug, Default, Serialize)]
pub struct Findings {
    /// Mods installés mis en cause : ceux qui ne se sont pas chargés d'abord.
    pub suspects: Vec<Suspect>,
    /// Erreurs qu'aucun mod installé n'explique.
    pub other_errors: usize,
    pub samples: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Suspect {
    pub key: String,
    pub name: String,
    pub enabled: bool,
    /// Le mod n'a pas pu se charger.
    pub failed: bool,
    pub errors: usize,
    /// La ligne du journal qui le met en cause.
    pub reason: String,
}

pub fn read_log(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut raw = vec![];
    std::fs::File::open(path)?.take(MAX_LOG as u64).read_to_end(&mut raw)?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// Minuscules et chiffres seulement : « More_Company » et « MoreCompany » désignent le même mod.
fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Les noms sous lesquels un mod peut apparaître dans un journal.
fn aliases(m: &InstalledMod) -> Vec<String> {
    let mut all = vec![plain(&m.name)];
    if let Some((_, name)) = m.key.split_once('-') {
        all.push(plain(name));
    }
    for file in &m.files {
        let name = file.rsplit('/').next().unwrap_or(file);
        let lower = name.to_lowercase();
        if !lower.ends_with(".dll") && !lower.ends_with(".jar") {
            continue;
        }
        let stem = &name[..name.len() - 4];
        all.push(plain(stem));
        // « S1API.Il2Cpp.MelonLoader.dll » signe ses messages « S1API ».
        if let Some((first, _)) = stem.split_once(['.', '-']) {
            all.push(plain(first));
        }
    }
    const GENERIC: [&str; 12] =
        ["com", "net", "org", "mod", "mods", "the", "fabric", "forge", "neoforge", "unity", "melonloader", "bepinex"];
    all.retain(|a| a.len() >= 3 && !GENERIC.contains(&a.as_str()));
    all.sort();
    all.dedup();
    all
}

/// Retire l'heure (« [12:00:00.000] ») et coupe les lignes interminables.
fn short(line: &str) -> String {
    let line = line.trim();
    let line = match line.strip_prefix('[').and_then(|l| l.split_once("] ")) {
        Some((time, rest)) if time.contains(':') && time.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => line,
    };
    let mut out: String = line.chars().take(220).collect();
    if out.len() < line.len() {
        out.push('…');
    }
    out
}

/// Début d'un nouveau message ; les lignes suivantes (piles d'appels) lui appartiennent.
fn starts_record(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else { return false };
    rest.starts_with(|c: char| c.is_ascii_digit())
        || ["Info", "Error", "Warning", "Message", "Fatal", "Debug"].iter().any(|l| rest.starts_with(l))
}

fn is_error(line: &str) -> bool {
    line.starts_with("[Error") || line.starts_with("[Fatal") || ["[ERROR]", "/ERROR]", "/FATAL]"].iter().any(|t| line.contains(t))
}

/// Le texte entre deux apostrophes ou deux crochets, à partir de `start`.
fn between(line: &str, start: &str, end: char) -> Option<String> {
    let from = line.find(start)? + start.len();
    let to = line[from..].find(end)? + from;
    Some(line[from..to].to_owned())
}

/// « MoreCompany 1.7.0 » → « MoreCompany ».
fn without_version(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((head, last)) if last.starts_with(|c: char| c.is_ascii_digit() || c == 'v') => head,
        _ => name,
    }
}

/// Un mod que le chargeur dit ne pas avoir pu charger, et la raison.
struct Failure {
    line: usize,
    who: String,
    reason: String,
}

fn failures(lines: &[&str], loader: Loader) -> Vec<Failure> {
    let mut found = vec![];
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        match loader {
            Loader::MelonLoader => {
                // Blocs « - 'X' is missing the following dependencies: » suivis d'une liste.
                for (marker, clash) in
                    [("' is missing the following dependencies", false), ("' is incompatible with the following", true)]
                {
                    if !trimmed.contains(marker) {
                        continue;
                    }
                    let Some(who) = between(trimmed, "'", '\'') else { continue };
                    let list: Vec<String> = lines[i + 1..]
                        .iter()
                        .map(|l| l.trim())
                        .take_while(|l| l.starts_with("- '") && !l.contains("' is "))
                        .filter_map(|l| between(l, "'", '\''))
                        .collect();
                    let list = list.join(", ");
                    let reason = if clash { tr!("Incompatible avec : {0}", list) } else { tr!("Il manque : {0}", list) };
                    found.push(Failure { line: i, who, reason });
                }
                // « - 'X' is incompatible: » : la raison est à la ligne suivante.
                if trimmed.ends_with("' is incompatible:") {
                    if let Some(who) = between(trimmed, "'", '\'') {
                        let why = lines.get(i + 1).map_or("", |l| l.trim().trim_start_matches("- "));
                        found.push(Failure { line: i, who, reason: short(why) });
                    }
                }
                if ["Failed to load Melon", "Failed to register "].iter().any(|m| trimmed.contains(m)) {
                    // « … from 'C:\…\Mods\X.dll': … » : on retient le nom du fichier.
                    let path = between(trimmed, "'", '\'').unwrap_or_default();
                    let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
                    let who = file.strip_suffix(".dll").unwrap_or(file).to_owned();
                    found.push(Failure { line: i, who, reason: short(trimmed) });
                }
            }
            Loader::BepInEx => {
                // Un doublon plus ancien ou un greffon prévu pour un autre programme ne sont pas des pannes.
                let skipped = trimmed.contains("Skipping [") && !trimmed.contains("newer version") && !trimmed.contains("process filters");
                if skipped || trimmed.contains("Could not load [") || trimmed.contains("Error loading [") {
                    let Some(name) = between(trimmed, "[", ']').and_then(|_| {
                        // Le premier crochet est celui du niveau : on cherche le suivant.
                        let after = trimmed.split_once(']')?.1;
                        between(after, "[", ']')
                    }) else {
                        continue;
                    };
                    found.push(Failure { line: i, who: without_version(&name).to_owned(), reason: short(trimmed.split_once(']').map_or(trimmed, |x| x.1)) });
                }
            }
            _ => {
                // Fabric et Quilt : « - Mod 'Nom' (id) 1.0 requires …, which is missing! »
                if trimmed.contains("Mod '") && ["requires", "is incompatible", "breaks", "conflicts"].iter().any(|m| trimmed.contains(m)) {
                    if let Some(who) = between(trimmed, "Mod '", '\'') {
                        found.push(Failure { line: i, who, reason: short(trimmed.trim_start_matches("- ")) });
                    }
                }
                // Forge et NeoForge : « Mod ID: 'x', Requested by: 'y', … »
                if let Some(who) = between(trimmed, "Requested by: '", '\'') {
                    let needed = between(trimmed, "Mod ID: '", '\'').unwrap_or_default();
                    found.push(Failure { line: i, who, reason: tr!("Il manque : {0}", needed) });
                }
            }
        }
    }
    found
}

/// Le mod qu'un message d'erreur désigne : son étiquette, son fichier, ou l'espace de noms en haut de la pile d'appels.
fn blamed(record: &[&str], mods: &[(&InstalledMod, Vec<String>)]) -> Option<usize> {
    let head = record[0];
    let owner = |name: &str| {
        let name = plain(name);
        mods.iter().position(|(_, a)| a.contains(&name))
    };
    // « [ERROR] [Nom] … » (MelonLoader) ou « [Error  :Nom] … » (BepInEx).
    let tag = match head.split_once("[ERROR] ") {
        Some((_, rest)) => rest.strip_prefix('[').and_then(|r| r.split_once(']')).map(|x| x.0),
        None if head.starts_with("[Error") || head.starts_with("[Fatal") => head.split_once(':').and_then(|x| x.1.split_once(']')).map(|x| x.0),
        None => None,
    };
    if let Some(found) = tag.and_then(|t| owner(t.trim())) {
        return Some(found);
    }
    for line in record {
        let text = line.to_lowercase().replace('\\', "/");
        let named = mods.iter().position(|(m, _)| {
            m.files.iter().any(|f| {
                let file = f.rsplit('/').next().unwrap_or(f).to_lowercase();
                (file.ends_with(".dll") || file.ends_with(".jar")) && text.contains(&format!("/{file}"))
            })
        });
        if named.is_some() {
            return named;
        }
        let frame = line.trim().strip_prefix("at ").unwrap_or_else(|| line.trim());
        // « Espace.Classe.Methode (…) » : le premier segment suffit.
        if let Some((first, rest)) = frame.split_once('.') {
            if rest.contains('(') && !first.contains(' ') {
                if let Some(found) = owner(first) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub fn analyze(log: &str, loader: Loader, installed: &[InstalledMod]) -> Findings {
    let lines: Vec<&str> = log.lines().collect();
    let mods: Vec<(&InstalledMod, Vec<String>)> = installed.iter().map(|m| (m, aliases(m))).collect();
    let mut hits: Vec<Option<Suspect>> = mods.iter().map(|_| None).collect();
    let mut out = Findings::default();
    let suspect = |m: &InstalledMod, reason: String| Suspect {
        key: m.key.clone(),
        name: m.name.clone(),
        enabled: m.enabled,
        failed: false,
        errors: 0,
        reason,
    };

    let mut unknown_failures = vec![];
    // Ces lignes sont déjà comptées : elles ne sont pas en plus des erreurs sans mod.
    let mut reported = std::collections::HashSet::new();
    for failure in failures(&lines, loader) {
        reported.insert(failure.line);
        let name = plain(&failure.who);
        match mods.iter().position(|(_, a)| a.contains(&name)) {
            Some(i) => {
                let s = hits[i].get_or_insert_with(|| suspect(mods[i].0, String::new()));
                if !s.failed {
                    (s.failed, s.reason) = (true, failure.reason);
                }
            }
            None => unknown_failures.push(format!("{} : {}", failure.who, failure.reason)),
        }
    }

    let mut unknown_errors = vec![];
    let mut at = 0;
    while at < lines.len() {
        let mut end = at + 1;
        while end < lines.len() && !starts_record(lines[end]) {
            end += 1;
        }
        let record = &lines[at..end];
        if is_error(record[0]) && !reported.contains(&at) {
            match blamed(record, &mods) {
                Some(i) => {
                    let s = hits[i].get_or_insert_with(|| suspect(mods[i].0, short(record[0])));
                    s.errors += 1;
                }
                None => {
                    out.other_errors += 1;
                    unknown_errors.push(short(record[0]));
                }
            }
        }
        at = end;
    }

    out.suspects = hits.into_iter().flatten().collect();
    out.suspects.sort_by(|a, b| (b.failed, b.errors).cmp(&(a.failed, a.errors)));
    out.samples = unknown_failures.into_iter().chain(unknown_errors).take(6).collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Source};

    fn installed(name: &str, key: &str, file: &str) -> InstalledMod {
        InstalledMod {
            file: None,
            warning: None,
            pinned: false,
            key: key.into(),
            source: Source::Thunderstore,
            kind: Kind::Mod,
            name: name.into(),
            version: "1.0.0".into(),
            icon: None,
            url: None,
            files: vec![file.into()],
            enabled: true,
            auto: false,
            deps: vec![],
        }
    }

    #[test]
    fn journal_melonloader() {
        let mods = [
            installed("Based", "ray-Based", "Mods/Based.dll"),
            installed("Personnel", "ray-Personnel", "Mods/Personnel.dll"),
            installed("Casse", "x-Casse", "Mods/Casse.dll"),
            installed("S1API Forked", "ifBars-S1API_Forked", "Mods/S1API.Il2Cpp.MelonLoader.dll"),
        ];
        let log = r"[10:30:07.966] MelonLoader v0.7.3 Open-Beta
[10:30:11.241] Melon Assembly loaded: '.\Mods\Based.dll'
[10:30:11.250] [ERROR] Failed to load Melon Assembly from 'C:\jeu\Mods\Casse.dll':
System.BadImageFormatException: Bad IL format.
[10:30:11.300] [WARNING] ------------------------------
Some Melons are missing dependencies, which you may have to install.
- 'Personnel' is missing the following dependencies:
    - 'Sideload' v1.0.0.0
------------------------------
[10:30:11.400] [ERROR] Failed to register Mod 'C:\jeu\Mods\Based.dll': Melon failed to initialize!
[10:30:13.000] [ERROR] System.NullReferenceException: Object reference not set
   at Based.Core.OnUpdate()
   at MelonLoader.MelonEvent.Invoke()
[10:30:14.000] [ERROR] [NPCAppearance] [Mugshot] Otis: capture returned no complete portrait
[10:30:15.000] [ERROR] [S1API] something went wrong
";
        let found = analyze(log, Loader::MelonLoader, &mods);
        let names: Vec<(&str, bool, usize)> = found.suspects.iter().map(|s| (s.name.as_str(), s.failed, s.errors)).collect();
        assert_eq!(names, [("Based", true, 1), ("Personnel", true, 0), ("Casse", true, 0), ("S1API Forked", false, 1)]);
        assert_eq!(crate::tr::plain(&found.suspects[1].reason), "Il manque : Sideload");
        assert_eq!(found.other_errors, 1, "{:?}", found.samples);
    }

    #[test]
    fn journal_bepinex() {
        let mods = [
            installed("MoreCompany", "notnotnotswipez-MoreCompany", "BepInEx/plugins/a/MoreCompany.dll"),
            installed("LateCompany", "anormaltwig-LateCompany", "BepInEx/plugins/b/LateCompany.dll"),
        ];
        let log = "[Info   :   BepInEx] Loading [LateCompany 1.0.0]
[Error  :   BepInEx] Could not load [LateCompany 1.0.0] because it has missing dependencies: com.lib
[Error  : Unity Log] NullReferenceException: boom
Stack trace:
MoreCompany.Patches.Start () (at <abc>:0)
[Warning:   BepInEx] Skipping [Vieux 1.0] because a newer version exists (Vieux 2.0)
[Error  :MoreCompany] plantage
";
        let found = analyze(log, Loader::BepInEx, &mods);
        let names: Vec<(&str, bool, usize)> = found.suspects.iter().map(|s| (s.name.as_str(), s.failed, s.errors)).collect();
        assert_eq!(names, [("LateCompany", true, 0), ("MoreCompany", false, 2)]);
        assert!(found.suspects[0].reason.contains("missing dependencies"));
        assert_eq!(found.other_errors, 0, "une ligne d'échec n'est pas comptée deux fois");
    }

    #[test]
    fn journal_fabric() {
        let mods = [installed("Mod Menu", "mOgUt4GM", "mods/modmenu-9.0.0.jar")];
        let log = "[12:00:00] [main/ERROR]: Incompatible mods found!
net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible
\t - Mod 'Mod Menu' (modmenu) 9.0.0 requires any version of fabric-api, which is missing!
";
        let found = analyze(log, Loader::Fabric, &mods);
        assert!(found.suspects[0].failed);
        assert!(found.suspects[0].reason.contains("fabric-api"));
    }
}
