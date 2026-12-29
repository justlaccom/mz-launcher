import { LogicalPosition } from '@tauri-apps/api/dpi'
import { Menu } from '@tauri-apps/api/menu'
import type { MouseEvent as ReactMouseEvent } from 'react'
import { api, type AppState, type Instance } from './api'
import { shareInstance } from './share'

/** `false` : entrée absente. `'-'` : séparateur. */
type Entry = { text: string; run: () => void; off?: boolean } | '-' | false
type Click = MouseEvent | ReactMouseEvent
type MenuItems = NonNullable<NonNullable<Parameters<typeof Menu.new>[0]>['items']>

let last: Menu | undefined

async function popup(e: Click, items: MenuItems) {
  const at = new LogicalPosition(e.clientX, e.clientY)
  // Le menu précédent n'est libéré qu'ici : son action peut arriver juste après sa fermeture.
  await last?.close()
  last = await Menu.new({ items })
  await last.popup(at)
}

/** Ouvre un menu Windows à l'endroit du clic, à la place de celui du navigateur intégré. */
export function showMenu(e: Click, entries: Entry[]) {
  e.preventDefault()
  e.stopPropagation()
  void popup(e, entries.filter((x) => x !== false).map((x) =>
    // « & » souligne la lettre suivante dans un menu Windows : on le double.
    x === '-' ? { item: 'Separator' as const } : { text: x.text.replaceAll('&', '&&'), enabled: !x.off, action: x.run }))
}

/** Ailleurs que sur un élément qui a son propre menu : l'édition du texte, ou rien. */
export function defaultMenu(e: MouseEvent) {
  e.preventDefault()
  const field = e.target instanceof HTMLInputElement
  if (!field && !window.getSelection()?.toString()) return
  void popup(e, [
    ...(field ? [{ item: 'Cut' as const, text: 'Couper' }] : []),
    { item: 'Copy' as const, text: 'Copier' },
    ...(field ? [{ item: 'Paste' as const, text: 'Coller' }, { item: 'Separator' as const }, { item: 'SelectAll' as const, text: 'Tout sélectionner' }] : []),
  ])
}

export type Tab = 'mods' | 'catalog' | 'history' | 'diagnostic' | 'settings'
export type OpenInstance = (id: string, tab?: Tab) => void
export type InstanceActions = {
  state: AppState
  starting: string | null
  onOpen: OpenInstance
  onPlay: (i: Instance) => void
  onDuplicate: (i: Instance) => void
  onShortcut: (i: Instance) => void
  notify: (text: string, error?: boolean) => void
}

/** Déjà lancé, en train de démarrer, ou launcher officiel absent. */
export const cannotPlay = (i: Instance, { state, starting }: Pick<InstanceActions, 'state' | 'starting'>) =>
  state.running.includes(i.id) || starting === i.id || (i.game === 'minecraft' && !state.minecraft_launcher)

export const instanceMenu = (e: Click, i: Instance, actions: InstanceActions) =>
  showMenu(e, [
    { text: actions.state.running.includes(i.id) ? 'En cours de jeu' : 'Jouer', run: () => actions.onPlay(i), off: cannotPlay(i, actions) },
    '-',
    { text: 'Ouvrir', run: () => actions.onOpen(i.id) },
    { text: 'Ajouter des mods', run: () => actions.onOpen(i.id, 'catalog') },
    { text: 'Ouvrir le dossier', run: () => api.openFolder(i.id).catch((err) => actions.notify(String(err), true)) },
    { text: 'Partager', run: () => shareInstance(i, actions.notify) },
    { text: 'Dupliquer', run: () => actions.onDuplicate(i), off: actions.state.running.includes(i.id) },
    { text: 'Créer un raccourci sur le Bureau', run: () => actions.onShortcut(i) },
    '-',
    { text: 'Renommer ou supprimer', run: () => actions.onOpen(i.id, 'settings') },
  ])
