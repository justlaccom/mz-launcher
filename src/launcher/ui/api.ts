import { invoke } from '@tauri-apps/api/core'
import steamGames from '../../shared/games.json'
import { say, t } from './i18n'

/** Identifiant d'un jeu : « minecraft », ou un jeu Steam de `shared/games.json`. */
export type Game = string
export type Loader = 'melonloader' | 'bepinex' | 'fabric' | 'quilt' | 'neoforge' | 'forge'
export type Kind = 'mod' | 'resourcepack' | 'shader'
export type Sort = 'relevance' | 'downloads' | 'updated'

export type InstalledMod = {
  key: string
  /** Fichier choisi sur GameBanana. */
  file?: number
  /** Installé malgré cette incompatibilité annoncée. */
  warning?: string
  /** Version choisie à la main : les mises à jour la laissent. */
  pinned?: boolean
  source: 'thunderstore' | 'gamebanana' | 'modrinth' | 'local'
  kind: Kind
  name: string
  version: string
  icon: string | null
  url: string | null
  enabled: boolean
  auto: boolean
  deps: string[]
}

export type Instance = {
  id: string
  name: string
  game: Game
  loader: Loader
  loader_version: string
  game_version: string
  backend: 'il2cpp' | 'mono' | null
  mods: InstalledMod[]
}

export type AppState = {
  instances: Instance[]
  running: string[]
  /** Jeux Steam trouvés sur ce PC, avec leur dossier. */
  game_dirs: Partial<Record<Game, string>>
  minecraft_launcher: boolean
  version: string
  /** Les ouvertures de l'application sont comptées. */
  stats: boolean
}

/** Environnement partagé dans un fichier. */
export type Share = Pick<Instance, 'name' | 'game' | 'loader' | 'loader_version' | 'game_version'> & {
  mods: { key: string; name: string; version: string; enabled: boolean; auto: boolean }[]
}
export type Release = { version: string; notes: string }

export type SearchItem = {
  key: string
  name: string
  author: string
  description: string
  icon: string | null
  downloads: number
  updated: string
  url: string
  /** Pourquoi ce mod risque de ne pas fonctionner ici. */
  warning: string | null
}

/** Une version d'un mod proposée au choix. */
export type ModVersion = { id: string; name: string; details: string; date: string; size: number; warning: string | null; old: boolean }

export type Installed = { names: string[]; missing: string[]; notes: string[] }

export type MinecraftSettings = {
  /** En Mo. */
  memory: number
  width: number | null
  height: number | null
  java_args: string
  java_path: string | null
}

export type Diagnosis = {
  analyzed: boolean
  played: boolean
  exit: { seconds: number; success: boolean } | null
  suspects: { key: string; name: string; enabled: boolean; failed: boolean; errors: number; reason: string }[]
  other_errors: number
  samples: string[]
}

export type Progress = { task: string; label: string; ratio: number | null }
export type NewInstance = { name: string; game: Game; loader: Loader; game_version: string; loader_version: string }

/** Les erreurs de Rust arrivent traduites. */
const call = <T,>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(command, args).catch((e) => Promise.reject(say(String(e))))

export const api = {
  state: () => call<AppState>('app_state'),
  loaderVersions: (game: Game) => call<string[]>('loader_versions', { game }),
  minecraftVersions: (loader: Loader) => call<string[]>('minecraft_versions', { loader }),
  create: (value: NewInstance, task: string) => call<Instance>('create_instance', { new: value, task }),
  open: (id: string) => call<Instance>('open_instance', { id }),
  rename: (id: string, name: string) => call<Instance>('rename_instance', { id, name }),
  remove: (id: string) => call<void>('delete_instance', { id }),
  search: (id: string, query: string, kind: Kind, sort: Sort, offset: number, gamebanana: boolean, compatible: boolean) =>
    call<{ total: number; next: number; items: SearchItem[] }>('search_mods', { id, query, kind, sort, offset, gamebanana, compatible }),
  install: (id: string, key: string, kind: Kind, task: string, version?: string) =>
    call<Installed>('install_mod', { id, key, kind, task, version }),
  versions: (id: string, key: string, kind: Kind) => call<ModVersion[]>('mod_versions', { id, key, kind }),
  minecraftSettings: (id: string) => call<MinecraftSettings & { max_memory: number }>('minecraft_settings', { id }),
  setMinecraftSettings: (id: string, settings: MinecraftSettings) => call<void>('set_minecraft_settings', { id, settings }),
  importFiles: (id: string, paths: string[]) => call<Installed>('import_files', { id, paths }),
  setEnabled: (id: string, key: string, enabled: boolean) => call<Instance>('set_enabled', { id, key, enabled }),
  removeMod: (id: string, key: string) => call<string[]>('remove_mod', { id, key }),
  updates: (id: string) => call<{ key: string; version: string }[]>('check_updates', { id }),
  play: (id: string) => call<void>('play', { id }),
  openFolder: (id: string) => call<void>('open_folder', { id }),
  setGameDir: (game: Game, dir: string | null) => call<void>('set_game_dir', { game, dir }),
  share: (id: string, path: string) => call<string[]>('share_instance', { id, path }),
  readShare: (path: string) => call<Share>('read_share', { path }),
  importShare: (path: string, name: string, task: string) =>
    call<{ instance: Instance; missing: string[]; changed: string[] }>('import_share', { path, name, task }),
  newerRelease: () => call<Release | null>('newer_release'),
  installUpdate: (task: string) => call<void>('install_update', { task }),
  duplicate: (id: string) => call<Instance>('duplicate_instance', { id }),
  diagnose: (id: string) => call<Diagnosis>('diagnose', { id }),
  openLog: (id: string) => call<void>('open_log', { id }),
  shortcut: (id: string) => call<string>('create_shortcut', { id }),
  takeRequested: () => call<string | null>('take_requested'),
  setStats: (enabled: boolean) => call<void>('set_stats', { enabled }),
}

export const LOADERS: Record<Loader, string> = {
  melonloader: 'MelonLoader',
  bepinex: 'BepInEx',
  fabric: 'Fabric',
  quilt: 'Quilt',
  neoforge: 'NeoForge',
  forge: 'Forge',
}

type GameInfo = {
  name: string
  logo: string
  cover?: string
  /** Jeu installé par Steam : son exécutable, l'unique chargeur utilisé pour ses mods, et si on a pu le lancer pour de vrai. */
  steam?: { exe: string; loader: Loader; tested: boolean }
  /** Numéro du jeu chez GameBanana et nom chez Nexus Mods, quand ils ont des mods. */
  gamebanana?: number
  nexus?: string
}

const fromSteam = steamGames.map((g): [Game, GameInfo] => {
  // Logo et affiche officiels, hébergés par Thunderstore.
  const base = `https://gcdn.thunderstore.io/assets/${g.community}/${g.community}`
  return [g.id, { name: g.name, logo: `${base}-icon-192x192.webp`, cover: `${base}-cover-360x480.webp`, steam: { exe: g.exe, loader: g.loader as Loader, tested: !!g.tested }, gamebanana: g.gamebanana, nexus: g.nexus }]
})

/** Du plus au moins fourni en mods, après les deux premiers jeux de l'application. */
export const GAMES: Record<Game, GameInfo> = Object.fromEntries([
  fromSteam[0],
  ['minecraft', { name: 'Minecraft', logo: 'https://www.minecraft.net/etc.clientlibs/minecraftnet/clientlibs/clientlib-site/resources/android-icon-192x192.png' }],
  ...fromSteam.slice(1),
])

/** Le jeu est-il sur ce PC ? */
export const isReady = (state: AppState, game: Game) => (GAMES[game].steam ? !!state.game_dirs[game] : state.minecraft_launcher)

/** Tous les jeux, ceux de ce PC en premier. */
export const sortedGames = (state: AppState) =>
  Object.keys(GAMES).sort((a, b) => Number(isReady(state, b)) - Number(isReady(state, a)))

/** Sans accents, majuscules ni ponctuation : « repo » trouve « R.E.P.O. ». */
const plain = (text: string) => text.normalize('NFD').toLowerCase().replace(/[^a-z0-9]/g, '')
export const matches = (game: Game, query: string) => plain(GAMES[game].name).includes(plain(query))

export const kinds = (): [Kind, string][] => [['mod', t('Mods')], ['resourcepack', t('Packs de ressources')], ['shader', t('Shaders')]]

export const detail = (i: Pick<Instance, 'game' | 'game_version' | 'loader'>) =>
  `${GAMES[i.game].name}${i.game_version && ` ${i.game_version}`}, ${LOADERS[i.loader]}`

/** Les premiers noms d'une liste, puis « … » si elle est longue. */
export const some = (names: string[], max = 5) => names.slice(0, max).join(', ') + (names.length > max ? '…' : '')
