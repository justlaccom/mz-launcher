# Mz Launcher

Des environnements de mods séparés pour **Schedule I**, **Minecraft**, **Lethal Company**, **R.E.P.O.**, **PEAK**, **Valheim** et **Content Warning**, créés en quelques clics. Gratuit, open source, pour Windows 10 et 11.

[Télécharger](https://github.com/justlaccom/mz-launcher/releases/latest/download/MzLauncher-Setup.exe) | [Site](https://mz.laccom.net)

![Les mods installés dans un environnement](docs/mods.png)

*English: a Windows mod launcher that keeps each modded setup of Schedule I, Minecraft, Lethal Company, R.E.P.O., PEAK, Valheim and Content Warning in its own isolated environment. The interface is in French; contributions to translate it are welcome.*

## Ce qu'il fait

| | Schedule I | Lethal Company, R.E.P.O., PEAK, Valheim, Content Warning | Minecraft Java |
| --- | --- | --- | --- |
| Chargeurs | MelonLoader | BepInEx | Fabric (avec Fabric API), NeoForge, Forge (1.12.2 et plus), Quilt |
| Catalogue | Thunderstore | Thunderstore, packs de mods compris | Modrinth : mods, packs de ressources, shaders |
| Fichiers acceptés | `.zip`, `.dll` | `.zip`, `.dll` | `.jar`, `.zip` |
| Lancement | Direct, Steam ouvert | Direct, Steam ouvert | Par le launcher officiel, avec un profil dédié |
| Sauvegardes | Communes à tous les environnements | Communes à tous les environnements | Propres à chaque environnement |

Les dépendances sont installées automatiquement, et retirées quand plus aucun mod n'en a besoin. Un mod peut être désactivé sans être supprimé.

Un environnement se partage avec un petit fichier `.mz` : il contient la liste des mods et leurs versions, mais aucun mod ni réglage. Celui qui l'ouvre télécharge les mêmes mods depuis Thunderstore ou Modrinth. Les mods ajoutés à la main n'y sont pas.

L'application cherche une nouvelle version au démarrage puis toutes les cinq minutes, et se met à jour en un clic. L'installateur vient des versions publiées ici, et son empreinte SHA-256 est vérifiée avant de le lancer.

## Comment les jeux restent intacts

**Jeux Steam.** Chaque environnement contient un reflet du jeu : des liens durs vers les fichiers principaux et une jonction vers son dossier de données (`Schedule I_Data`, par exemple). Le chargeur et les mods sont installés dans ce reflet. Rien n'est écrit dans le dossier de Steam, et les mods qui s'y trouvent déjà (Vortex, installation manuelle) sont ignorés. Le reflet est refait à chaque lancement pour suivre les mises à jour du jeu.

**Minecraft.** Chaque environnement est un dossier de jeu indépendant. Le chargeur est ajouté dans `.minecraft/versions` et un profil est ajouté au launcher officiel, sans toucher aux autres. Mz Launcher ne demande jamais ton compte Microsoft.

Les environnements sont rangés dans `%LOCALAPPDATA%\MzLauncher`.

## Limites connues

- Les cinq jeux BepInEx sont nouveaux : l'installation de leurs mods est testée avec les vrais catalogues, mais pas encore le lancement des vrais jeux. [Signale](https://github.com/justlaccom/mz-launcher/issues) ce qui ne marche pas.
- Un mod retiré du catalogue par Thunderstore n'est jamais installé, même si un pack le demande. L'application te dit lesquels manquent.
- L'installateur n'est pas signé : Windows SmartScreen affiche un avertissement. L'empreinte SHA-256 est publiée avec chaque version.
- Nexus Mods et CurseForge ne sont pas intégrés. Télécharge le fichier sur leur site, puis dépose-le dans la fenêtre.
- Un mod trop ancien pour la version actuelle du jeu peut s'installer sans fonctionner.

## Développement

Il faut seulement Docker. Rien d'autre n'est installé sur la machine.

```sh
# Installateur Windows, déposé dans ./dist
docker compose run --rm --build launcher

# Tests
docker compose build tests

# Site, sur http://localhost:5917
docker compose -f docker-compose.yml -f docker-compose.dev.yml up -d --build site
```

| Dossier | Contenu |
| --- | --- |
| `src/launcher/core` | Cœur en Rust : jeux, chargeurs, catalogues, installation des mods |
| `src/launcher/src-tauri` | Fenêtre et commandes Tauri |
| `src/launcher/ui` | Interface React et Tailwind CSS |
| `src/shared` | Couleurs et logo, communs au launcher et au site |
| `src/site` | Site mz.laccom.net |

Pour essayer une version sans toucher à tes vrais dossiers, définis `MZ_DATA_DIR` et `MZ_MINECRAFT_DIR` avant de lancer l'application.

Pour publier une version, décris-la dans `CHANGELOG.md`, change le numéro dans `src/launcher/Cargo.toml` et `src/launcher/src-tauri/tauri.conf.json`, puis pousse un tag `v1.2.3` : GitHub Actions compile et publie l'installateur.

## Licence

[MIT](LICENSE). Projet indépendant, sans lien avec les éditeurs des jeux, Valve, Thunderstore ou Modrinth. Les mods appartiennent à leurs auteurs.
