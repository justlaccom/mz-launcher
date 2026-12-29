# Mz Launcher

Des environnements de mods séparés pour **Schedule I** et **Minecraft**, créés en quelques clics. Gratuit, open source, pour Windows 10 et 11.

[Télécharger](https://github.com/justlaccom/mz-launcher/releases/latest/download/MzLauncher-Setup.exe) | [Site](https://mz.laccom.net)

![Le catalogue de mods d'un environnement](docs/catalogue.png)

*English: a Windows mod launcher that keeps each modded setup of Schedule I and Minecraft in its own isolated environment. The interface is in French; contributions to translate it are welcome.*

## Ce qu'il fait

| | Schedule I | Minecraft Java |
| --- | --- | --- |
| Chargeurs | MelonLoader | Fabric, NeoForge, Forge (1.12.2 et plus), Quilt |
| Catalogue | Thunderstore | Modrinth : mods, packs de ressources, shaders |
| Fichiers acceptés | `.zip`, `.dll` | `.jar`, `.zip` |
| Lancement | Direct, Steam ouvert | Par le launcher officiel, avec un profil dédié |
| Sauvegardes | Communes à tous les environnements | Propres à chaque environnement |

Les dépendances sont installées automatiquement, et retirées quand plus aucun mod n'en a besoin. Un mod peut être désactivé sans être supprimé.

## Comment les jeux restent intacts

**Schedule I.** Chaque environnement contient un reflet du jeu : des liens durs vers les fichiers principaux et une jonction vers `Schedule I_Data`. MelonLoader et les mods sont installés dans ce reflet. Rien n'est écrit dans le dossier de Steam, et les mods qui s'y trouvent déjà (Vortex, installation manuelle) sont ignorés. Le reflet est refait à chaque lancement pour suivre les mises à jour du jeu.

**Minecraft.** Chaque environnement est un dossier de jeu indépendant. Le chargeur est ajouté dans `.minecraft/versions` et un profil est ajouté au launcher officiel, sans toucher aux autres. Mz Launcher ne demande jamais ton compte Microsoft.

Les environnements sont rangés dans `%LOCALAPPDATA%\MzLauncher`.

## Limites connues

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

# Site, sur http://localhost:7316
docker compose -f docker-compose.yml -f docker-compose.dev.yml up -d --build site
```

| Dossier | Contenu |
| --- | --- |
| `src/launcher/core` | Cœur en Rust : jeux, chargeurs, catalogues, installation des mods |
| `src/launcher/src-tauri` | Fenêtre et commandes Tauri |
| `src/launcher/ui` | Interface React et Tailwind CSS |
| `src/shared` | Cartouche, couleurs et logo, communs au launcher et au site |
| `src/site` | Site mz.laccom.net |

Pour essayer une version sans toucher à tes vrais dossiers, définis `MZ_DATA_DIR` et `MZ_MINECRAFT_DIR` avant de lancer l'application.

Pour publier une version, change le numéro dans `src/launcher/Cargo.toml` et `src/launcher/src-tauri/tauri.conf.json`, puis pousse un tag `v1.2.3` : GitHub Actions compile et publie l'installateur.

## Licence

[MIT](LICENSE). Projet indépendant, sans lien avec TVGS, Mojang, Microsoft, Thunderstore ou Modrinth. Les mods appartiennent à leurs auteurs.
