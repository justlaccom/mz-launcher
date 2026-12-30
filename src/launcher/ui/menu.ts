// Les menus de l'application : clic droit, listes déroulantes et langue. Ils sont dessinés par `components/Menu.tsx`.
import { readText } from '@tauri-apps/plugin-clipboard-manager'
import { ClipboardPaste, Copy, CopyPlus, FolderOpen, Monitor, Package, PackagePlus, Play, Scissors, Settings, Share2, TextSelect, type LucideIcon } from 'lucide-react'
import { useSyncExternalStore, type MouseEvent as ReactMouseEvent, type ReactNode } from 'react'
import { api, type AppState, type Instance } from './api'
import { t } from './i18n'
import { shareInstance } from './share'

export type Item = {
  text: string
  run: () => void
  off?: boolean
  /** Défini pour un choix parmi plusieurs : coché sur celui en cours. */
  checked?: boolean
  icon?: LucideIcon
  /** Devant le texte : un drapeau. */
  lead?: ReactNode
  /** Le raccourci clavier. */
  hint?: string
  danger?: boolean
  lang?: string
}
/** `false` : entrée absente. `'-'` : séparateur. */
export type Entry = Item | '-' | false

export type OpenMenu = {
  key: number
  items: (Item | '-')[]
  /** Au curseur, ou contre le bouton qui l'a ouvert. */
  at: { x: number; y: number } | HTMLElement
  /** La fenêtre ou le volet par-dessus lequel le dessiner : hors de lui, il serait caché ou inerte. */
  layer: Element
  /** Ce qui avait le focus, pour le lui rendre. */
  from: HTMLElement | null
  /** Une liste déroulante : les options d'un champ. */
  list?: boolean
  label?: string
}

let current: OpenMenu | null = null
let count = 0
const listeners = new Set<() => void>()
const set = (menu: OpenMenu | null) => {
  current = menu
  listeners.forEach((f) => f())
}

export const useMenu = () =>
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    () => current,
  )

export const closeMenu = () => current && set(null)

function open(target: Element, at: OpenMenu['at'], entries: Entry[], options?: Pick<OpenMenu, 'list' | 'label'>) {
  // Le bouton qui a ouvert le menu le referme.
  if (current && at instanceof HTMLElement && current.at === at) return set(null)
  set({
    key: ++count,
    items: entries.filter((x) => x !== false),
    at,
    layer: target.closest('dialog, [popover]:not([data-menu])') ?? document.body,
    from: current?.from ?? (document.activeElement as HTMLElement | null),
    ...options,
  })
}

type Click = MouseEvent | ReactMouseEvent

/** Ouvre un menu à l'endroit du clic, à la place de celui du navigateur intégré. */
export function showMenu(e: Click, entries: Entry[]) {
  e.preventDefault()
  e.stopPropagation()
  open(e.target as Element, { x: e.clientX, y: e.clientY }, entries)
}

/** Ouvre un menu contre un bouton. */
export const dropMenu = (anchor: HTMLElement, entries: Entry[], options?: Pick<OpenMenu, 'list' | 'label'>) => open(anchor, anchor, entries, options)

/** Ailleurs que sur un élément qui a son propre menu : l'édition du texte, ou rien. */
export function defaultMenu(e: MouseEvent) {
  e.preventDefault()
  closeMenu()
  const target = e.target as Element
  const field = target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && /^(text|search|number|url|email)$/.test(target.type)) ? target : null
  const selection = window.getSelection()?.toString() ?? ''
  if (!field) {
    if (selection) showMenu(e, [{ text: t('Copier'), icon: Copy, hint: 'Ctrl+C', run: () => void navigator.clipboard.writeText(selection) }])
    return
  }
  // Un champ numérique ne dit pas ce qui est sélectionné.
  const empty = field.selectionStart !== null && field.selectionStart === field.selectionEnd
  const locked = field.readOnly || field.disabled
  field.focus()
  showMenu(e, [
    { text: t('Couper'), icon: Scissors, hint: 'Ctrl+X', off: empty || locked, run: () => void document.execCommand('cut') },
    { text: t('Copier'), icon: Copy, hint: 'Ctrl+C', off: empty, run: () => void document.execCommand('copy') },
    {
      text: t('Coller'),
      icon: ClipboardPaste,
      hint: 'Ctrl+V',
      off: locked,
      run: () => void readText().then((text) => {
        field.focus()
        document.execCommand('insertText', false, text)
      }).catch(() => {}), // Le presse-papiers ne contient pas de texte.
    },
    '-',
    { text: t('Tout sélectionner'), icon: TextSelect, hint: 'Ctrl+A', off: !field.value, run: () => field.select() },
  ])
}

export type Tab = 'mods' | 'catalog' | 'diagnostic' | 'settings'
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
    { text: actions.state.running.includes(i.id) ? t('En cours de jeu') : t('Jouer'), icon: Play, run: () => actions.onPlay(i), off: cannotPlay(i, actions) },
    '-',
    { text: t('Ouvrir'), icon: Package, run: () => actions.onOpen(i.id) },
    { text: t('Ajouter des mods'), icon: PackagePlus, run: () => actions.onOpen(i.id, 'catalog') },
    { text: t('Ouvrir le dossier'), icon: FolderOpen, run: () => api.openFolder(i.id).catch((err) => actions.notify(String(err), true)) },
    { text: t('Partager'), icon: Share2, run: () => shareInstance(i, actions.notify) },
    { text: t('Dupliquer'), icon: CopyPlus, run: () => actions.onDuplicate(i), off: actions.state.running.includes(i.id) },
    { text: t('Créer un raccourci sur le Bureau'), icon: Monitor, run: () => actions.onShortcut(i) },
    '-',
    { text: t('Renommer ou supprimer'), icon: Settings, run: () => actions.onOpen(i.id, 'settings') },
  ])
