import list from '../../shared/games.json'
import mods from './mods.json'

export type Game = { id: string; name: string; cover?: string; loader: string; mods: string }

const LOADERS: Record<string, string> = { melonloader: 'MelonLoader', bepinex: 'BepInEx' }

const steam: Game[] = list.map((g) => ({
  id: g.id,
  name: g.name,
  cover: `/covers/${g.community}.webp`,
  loader: LOADERS[g.loader],
  mods: `https://thunderstore.io/c/${g.community}/`,
}))

/** Même ordre que dans l'application : ses deux premiers jeux, puis du plus au moins fourni en mods. */
export const GAMES: Game[] = [
  steam[0],
  { id: 'minecraft', name: 'Minecraft', loader: 'Quatre chargeurs au choix', mods: 'https://modrinth.com/mods' },
  ...steam.slice(1),
]

/** Une affiche par jeu : les deux éditions d'Outward partagent la leur. */
export const COVERS = [...new Set(steam.map((g) => g.cover!))]

export type Mod = keyof typeof mods
export const icon = (mod: Mod) => `/icons/${mods[mod]}.png`
/** « 1.4.6 » pour « YMC_MHZ-MoreHead-1.4.6 ». */
export const version = (mod: Mod) => mods[mod].split('-').at(-1)!

const plain = (text: string) => text.normalize('NFD').toLowerCase().replace(/[^a-z0-9]/g, '')
/** « repo » trouve « R.E.P.O. ». */
export const matches = (game: Game, query: string) => plain(game.name).includes(plain(query))
