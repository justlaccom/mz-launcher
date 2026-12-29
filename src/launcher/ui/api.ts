import { invoke } from '@tauri-apps/api/core'

export type Game = 'schedule1' | 'minecraft'
export type Loader = 'melonloader' | 'fabric' | 'quilt' | 'neoforge' | 'forge'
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
  schedule_dir: string | null
  minecraft_launcher: boolean
  version: string
}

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
  melonloaderVersions: () => invoke<string[]>('melonloader_versions'),
  minecraftVersions: (loader: Loader) => invoke<string[]>('minecraft_versions', { loader }),
  create: (value: NewInstance, task: string) => invoke<Instance>('create_instance', { new: value, task }),
  open: (id: string) => invoke<Instance>('open_instance', { id }),
  rename: (id: string, name: string) => invoke<Instance>('rename_instance', { id, name }),
  remove: (id: string) => invoke<void>('delete_instance', { id }),
  search: (id: string, query: string, kind: Kind, sort: Sort, offset: number) =>
    invoke<{ total: number; items: SearchItem[] }>('search_mods', { id, query, kind, sort, offset }),
  install: (id: string, key: string, kind: Kind, task: string) => invoke<string[]>('install_mod', { id, key, kind, task }),
  importFiles: (id: string, paths: string[]) => invoke<string[]>('import_files', { id, paths }),
  setEnabled: (id: string, key: string, enabled: boolean) => invoke<Instance>('set_enabled', { id, key, enabled }),
  removeMod: (id: string, key: string) => invoke<string[]>('remove_mod', { id, key }),
  updates: (id: string) => invoke<{ key: string; version: string }[]>('check_updates', { id }),
  play: (id: string) => invoke<void>('play', { id }),
  openFolder: (id: string) => invoke<void>('open_folder', { id }),
  setScheduleDir: (dir: string | null) => invoke<void>('set_schedule_dir', { dir }),
  newerRelease: () => invoke<string | null>('newer_release'),
}

export const LOADERS: Record<Loader, string> = {
  melonloader: 'MelonLoader',
  fabric: 'Fabric',
  quilt: 'Quilt',
  neoforge: 'NeoForge',
  forge: 'Forge',
}
/** `steam` : identifiant Steam, qui donne l'illustration du jeu. `focus` : le point à cadrer dans les petites icônes. */
export const GAMES: Record<Game, { name: string; steam?: number; focus?: string }> = {
  schedule1: { name: 'Schedule I', steam: 3164500, focus: '92% 14%' },
  minecraft: { name: 'Minecraft' },
}
export const KINDS: Record<Kind, string> = { mod: 'Mods', resourcepack: 'Packs de ressources', shader: 'Shaders' }

export const detail = (i: Pick<Instance, 'game' | 'game_version' | 'loader'>) =>
  i.game === 'minecraft' ? `Minecraft ${i.game_version}, ${LOADERS[i.loader]}` : `Schedule I, ${LOADERS[i.loader]}`

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('fr-FR')} ${n > 1 ? many : one}`
