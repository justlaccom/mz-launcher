# Mz Launcher

Des environnements de mods séparés pour **99 jeux**, créés en quelques clics : Minecraft, Schedule I, Lethal Company, Valheim, Risk of Rain 2, R.E.P.O. et [tous les autres](#jeux-pris-en-charge). Le jeu d'origine n'est jamais modifié. Gratuit, open source, pour Windows 10 et 11.

**[Télécharger pour Windows](https://github.com/justlaccom/mz-launcher/releases/latest/download/MzLauncher-Setup.exe)** | [Site](https://mz.laccom.net) | [Nouveautés](CHANGELOG.md) | [Signaler un problème](https://github.com/justlaccom/mz-launcher/issues)

![Les mods d'un environnement R.E.P.O., chacun avec son interrupteur](docs/mods.png)

*English: a free, open source mod manager for Windows. Each modded setup lives in its own environment and your original game is never touched. 99 games, including Minecraft, Schedule I, Lethal Company, Valheim, Risk of Rain 2 and R.E.P.O. The app and the [website](https://mz.laccom.net/en/) are available in 16 languages.*

## En images

| Tous tes environnements | Le catalogue, sans quitter l'application |
| --- | --- |
| ![La liste des environnements, un bouton Jouer sur chacun](docs/environnements.png) | ![Le catalogue de mods, avec la case Compatibles seulement](docs/catalogue.png) |
| **Un nouvel environnement en trois choix** | **16 langues** |
| ![La fenêtre de création : le jeu, le nom, la version du chargeur](docs/nouveau.png) | ![Le menu des langues, un drapeau pour chacune](docs/langues.png) |

## Premiers pas

1. Lance `MzLauncher-Setup.exe`. L'installateur n'est pas signé : si Windows affiche un avertissement, clique sur « Informations complémentaires » puis « Exécuter quand même ».
2. Clique sur « Nouvel environnement », choisis le jeu et donne-lui un nom. Le chargeur de mods s'installe tout seul.
3. Ajoute des mods depuis l'onglet « Catalogue », puis clique sur « Jouer ».

Les jeux Steam doivent être installés sur le PC. Minecraft Java demande son launcher officiel et ton compte.

## Ce qu'il fait

| | Jeux Steam | Minecraft Java |
| --- | --- | --- |
| Chargeurs | BepInEx ou MelonLoader, selon le jeu | Fabric (avec Fabric API), NeoForge, Forge (1.12.2 et plus), Quilt |
| Installation depuis l'application | Thunderstore (packs de mods compris), GameBanana pour 20 jeux | Modrinth : mods, packs de ressources, shaders |
| Téléchargement sur le site, puis dépôt dans la fenêtre | Nexus Mods (75 jeux) | CurseForge |
| Fichiers acceptés | `.zip`, `.7z`, `.rar`, `.dll` | `.jar`, `.zip` |
| Lancement | Direct, Steam ouvert | Par le launcher officiel, avec un profil dédié |
| Sauvegardes | Communes à tous les environnements | Propres à chaque environnement |

**Les mods**

- Les dépendances s'installent toutes seules, et repartent quand plus aucun mod n'en a besoin.
- Un mod se désactive sans être supprimé.
- Le catalogue ne montre au départ que les mods compatibles. En décochant « Compatibles seulement », les autres apparaissent avec la raison, et tu choisis la version à installer : elle reste en place lors des mises à jour.
- Avec Minecraft, Iris (Oculus avec Forge) s'installe avec le premier shader. La mémoire, la taille de la fenêtre et Java se règlent par environnement.

**Les environnements**

- **Copie.** Un environnement se duplique avec ses mods et ses réglages, pour essayer sans casser ce qui marche.
- **Pourquoi ça plante.** Après la partie, le journal de BepInEx ou MelonLoader est lu et les mods en cause sont nommés. Pour Minecraft, le diagnostic se consulte à la main.
- **Raccourci.** Une icône sur le Bureau, avec le logo du jeu, lance directement le jeu de l'environnement, sans ouvrir Mz Launcher.
- **Partage.** Un petit fichier `.mz` contient la liste des mods et leurs versions, sans les mods ni les réglages. Celui qui l'ouvre télécharge les mêmes mods depuis Thunderstore, GameBanana ou Modrinth. Les mods ajoutés à la main n'y sont pas.

**L'application** cherche une nouvelle version au démarrage puis toutes les cinq minutes, et se met à jour en un clic. L'empreinte SHA-256 de l'installateur est vérifiée avant de le lancer.

## Langues

L'application est traduite en 16 langues : français, anglais, espagnol, portugais du Brésil, allemand, italien, néerlandais, polonais, turc, russe, arabe, hindi, indonésien, chinois simplifié, japonais et coréen. Elle suit la langue de Windows (anglais à défaut) et se change avec le drapeau en bas à gauche. Le site existe dans les mêmes langues, une page par langue (`src/site/ui/locales`).

La phrase française sert de clé : les traductions sont dans [`src/launcher/ui/locales`](src/launcher/ui/locales), un fichier par langue. La compilation s'arrête si une phrase manque ou si un `{0}` disparaît. Les corrections sont bienvenues.

## Statistiques

Pour savoir si le projet sert, l'application envoie à chaque ouverture sa version et le système à un serveur [Umami](https://umami.is) (stats.laccom.net), et le site compte ses visites de la même façon. Aucun cookie, aucun identifiant, aucune information sur tes jeux ou tes mods ; l'adresse IP n'est pas enregistrée. La case « Compter les lancements », dans « À propos », coupe l'envoi.

## Comment les jeux restent intacts

**Jeux Steam.** Chaque environnement contient un reflet du jeu : des liens durs vers les fichiers principaux et une jonction vers son dossier de données (`Schedule I_Data`, par exemple). Le chargeur et les mods sont installés dans ce reflet. Rien n'est écrit dans le dossier de Steam, et les mods qui s'y trouvent déjà (Vortex, installation manuelle) sont ignorés. Le reflet est refait à chaque lancement pour suivre les mises à jour du jeu.

**Minecraft.** Chaque environnement est un dossier de jeu indépendant. Le chargeur est ajouté dans `.minecraft/versions` et un profil est ajouté au launcher officiel, sans toucher aux autres. Mz Launcher ne demande jamais ton compte Microsoft.

Les environnements sont rangés dans `%LOCALAPPDATA%\MzLauncher`.

## Limites connues

- Pour chaque jeu Steam, l'installation du chargeur et d'un mod est testée avec les vrais catalogues. Le lancement n'a été essayé qu'avec Schedule I, parce qu'il faut posséder le jeu. L'application le dit au moment de créer l'environnement. [Signale](https://github.com/justlaccom/mz-launcher/issues) ce qui ne marche pas.
- Un mod retiré du catalogue par Thunderstore n'est jamais installé, même si un pack le demande. L'application te dit lesquels manquent.
- L'installateur n'est pas signé : Windows SmartScreen affiche un avertissement. L'empreinte SHA-256 est publiée avec chaque version.
- Nexus Mods et CurseForge demandent que chaque application soit enregistrée chez eux avant d'installer à la place du joueur. En attendant, les fichiers se téléchargent sur leur site.
- Les mods GameBanana n'ont pas tous la même forme : certains demandent un autre mod ou une manipulation, indiqués sur leur page.
- Minecraft se lance par le launcher officiel : Mojang refuse la connexion aux applications qu'il n'a pas approuvées.
- Un mod trop ancien pour la version actuelle du jeu peut s'installer sans fonctionner.

## Code repris

La lecture des archives `.rar` utilise [rar-reader](https://github.com/centrevilletech/rar-reader), porté depuis libarchive (licence BSD à 2 clauses, © Tim Kientzle, Andres Mejia et Grzegorz Antoniak).

## Jeux pris en charge

Minecraft Java, et ces jeux Steam :

10 Million Pixels, 20 Minutes Till Dawn, 9 Kings, A Gentlemen's Dispute, Across the Obelisk, Against the Storm, Ale & Tale Tavern, Among Us, ATLYSS, Atomicrops, Bad North, Big Walk, Bomb Rush Cyberfunk, Bopl Battle, Burglin' Gnomes, Casualties: Unknown, Chrono Ark, CloverPit, Content Warning, Core Keeper, Crab Game, CRACK, Crashout Crew, Cult of the Lamb, Dice Kingdoms, Distance, Dyson Sphere Program, Easy Delivery Co, Enter the Gungeon, Erenshor, FATE: Reawakened, For The King, Gamble With Your Friends, Gladio Mori, Graveyard Keeper 2, Hollow Knight: Silksong, House of Legacy, How to Fish, Human Fall Flat, Inscryption, Last Train Outta' Wormtown, Lethal Company, Lethal League Blaze, Lost Skies, Lucky Shot, Lycans, Mage Arena, Magicraft, Megabonk, Monster Train 2, Muck, Mycopunk, Old Market Simulator, On-Together, Ostranauts, Outward, Outward Definitive Edition, PEAK, Peglin, Potion Craft, R.E.P.O., Receiver 2, Risk of Rain 2, Roadside Research, Rogue Tower, ROUNDS, Sailwind, Schedule I, Shift At Midnight, Skul: The Hero Slayer, Slip & Skid, Sons of the Forest, Space Cat Digger, Stacklands, STAGE TOUR, Stick Fight: The Game, Stolen Realm, Stonewards, STRAFTAT, SULFUR, Sunkenland, Super Battle Golf, Super Fantasy Kingdom, Supermarket Together, TaleSpire, TCG Card Shop Simulator, Techtonica, The Spell Brigade, Totally Accurate Battle Simulator (TABS), Touhou: Lost Branch of Legend, Trombone Champ, Ultimate Chicken Horse, V Rising, Valheim, White Knuckle, Wizard of Legend, Wrestling Empire, YAPYAP.

Pour en ajouter un, il suffit d'une ligne dans `src/shared/games.json`, si le jeu utilise Unity et que son catalogue est sur Thunderstore.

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
| `src/shared` | Liste des jeux, couleurs et logo, communs au launcher et au site |
| `src/site` | Site mz.laccom.net |

Pour essayer une version sans toucher à tes vrais dossiers, définis `MZ_DATA_DIR`, `MZ_MINECRAFT_DIR` et `MZ_DESKTOP_DIR` avant de lancer l'application.

Pour publier une version, décris-la dans `CHANGELOG.md`, change le numéro dans `src/launcher/Cargo.toml` et `src/launcher/src-tauri/tauri.conf.json`, puis pousse un tag `v1.2.3` : GitHub Actions compile et publie l'installateur.

## Licence

[MIT](LICENSE). Projet indépendant, sans lien avec les éditeurs des jeux, Valve, Thunderstore, Modrinth, GameBanana, Nexus Mods ou CurseForge. Les mods appartiennent à leurs auteurs.
