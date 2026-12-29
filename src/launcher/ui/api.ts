import { invoke } from '@tauri-apps/api/core'

export type Game = 'schedule1' | 'minecraft' | 'lethalcompany' | 'repo' | 'peak' | 'valheim' | 'contentwarning'
export type Loader = 'melonloader' | 'bepinex' | 'fabric' | 'quilt' | 'neoforge' | 'forge'
export type Kind = 'mod' | 'resourcepack' | 'shader'
export type Sort = 'relevance' | 'downloads' | 'updated'

export type InstalledMod = {
  key: string
  source: 'thunderstore' | 'modrinth' | 'local'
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
  other_backend: boolean
}

export type Progress = { task: string; label: string; ratio: number | null }
export type NewInstance = { name: string; game: Game; loader: Loader; game_version: string; loader_version: string }

export const api = {
  state: () => invoke<AppState>('app_state'),
  loaderVersions: (game: Game) => invoke<string[]>('loader_versions', { game }),
  minecraftVersions: (loader: Loader) => invoke<string[]>('minecraft_versions', { loader }),
  create: (value: NewInstance, task: string) => invoke<Instance>('create_instance', { new: value, task }),
  open: (id: string) => invoke<Instance>('open_instance', { id }),
  rename: (id: string, name: string) => invoke<Instance>('rename_instance', { id, name }),
  remove: (id: string) => invoke<void>('delete_instance', { id }),
  search: (id: string, query: string, kind: Kind, sort: Sort, offset: number) =>
    invoke<{ total: number; items: SearchItem[] }>('search_mods', { id, query, kind, sort, offset }),
  install: (id: string, key: string, kind: Kind, task: string) => invoke<{ names: string[]; missing: string[] }>('install_mod', { id, key, kind, task }),
  importFiles: (id: string, paths: string[]) => invoke<string[]>('import_files', { id, paths }),
  setEnabled: (id: string, key: string, enabled: boolean) => invoke<Instance>('set_enabled', { id, key, enabled }),
  removeMod: (id: string, key: string) => invoke<string[]>('remove_mod', { id, key }),
  updates: (id: string) => invoke<{ key: string; version: string }[]>('check_updates', { id }),
  play: (id: string) => invoke<void>('play', { id }),
  openFolder: (id: string) => invoke<void>('open_folder', { id }),
  setGameDir: (game: Game, dir: string | null) => invoke<void>('set_game_dir', { game, dir }),
  share: (id: string, path: string) => invoke<string[]>('share_instance', { id, path }),
  readShare: (path: string) => invoke<Share>('read_share', { path }),
  importShare: (path: string, name: string, task: string) =>
    invoke<{ instance: Instance; missing: string[]; changed: string[] }>('import_share', { path, name, task }),
  newerRelease: () => invoke<Release | null>('newer_release'),
  installUpdate: (task: string) => invoke<void>('install_update', { task }),
}

export const LOADERS: Record<Loader, string> = {
  melonloader: 'MelonLoader',
  bepinex: 'BepInEx',
  fabric: 'Fabric',
  quilt: 'Quilt',
  neoforge: 'NeoForge',
  forge: 'Forge',
}

/** Jeu installé par Steam : son exécutable et l'unique chargeur utilisé pour ses mods. */
type SteamGame = { exe: string; loader: Loader }
/** Logo et affiche officiels, hébergés par Thunderstore. */
const art = (name: string) => {
  const base = `https://gcdn.thunderstore.io/assets/${name}/${name}`
  return { logo: `${base}-icon-192x192.webp`, cover: `${base}-cover-360x480.webp` }
}

export const GAMES: Record<Game, { name: string; logo: string; cover?: string; steam?: SteamGame }> = {
  schedule1: { name: 'Schedule I', ...art('schedule-i'), steam: { exe: 'Schedule I.exe', loader: 'melonloader' } },
  minecraft: { name: 'Minecraft', logo: 'https://www.minecraft.net/etc.clientlibs/minecraftnet/clientlibs/clientlib-site/resources/android-icon-192x192.png' },
  lethalcompany: { name: 'Lethal Company', ...art('lethal-company'), steam: { exe: 'Lethal Company.exe', loader: 'bepinex' } },
  repo: { name: 'R.E.P.O.', ...art('repo'), steam: { exe: 'REPO.exe', loader: 'bepinex' } },
  peak: { name: 'PEAK', ...art('peak'), steam: { exe: 'PEAK.exe', loader: 'bepinex' } },
  valheim: { name: 'Valheim', ...art('valheim'), steam: { exe: 'valheim.exe', loader: 'bepinex' } },
  contentwarning: { name: 'Content Warning', ...art('content-warning'), steam: { exe: 'Content Warning.exe', loader: 'bepinex' } },
}

/** Le jeu est-il sur ce PC ? */
export const isReady = (state: AppState, game: Game) => (GAMES[game].steam ? !!state.game_dirs[game] : state.minecraft_launcher)

/** Tous les jeux, ceux de ce PC en premier. */
export const sortedGames = (state: AppState) =>
  (Object.keys(GAMES) as Game[]).sort((a, b) => Number(isReady(state, b)) - Number(isReady(state, a)))

export const KINDS: Record<Kind, string> = { mod: 'Mods', resourcepack: 'Packs de ressources', shader: 'Shaders' }

export const detail = (i: Pick<Instance, 'game' | 'game_version' | 'loader'>) =>
  `${GAMES[i.game].name}${i.game_version && ` ${i.game_version}`}, ${LOADERS[i.loader]}`

/** Les premiers noms d'une liste, puis « … » si elle est longue. */
export const some = (names: string[], max = 5) => names.slice(0, max).join(', ') + (names.length > max ? '…' : '')

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('fr-FR')} ${n > 1 ? many : one}`
