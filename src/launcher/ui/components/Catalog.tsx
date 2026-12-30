import { openUrl } from '@tauri-apps/plugin-opener'
import { Check, ExternalLink, FilePlus2 } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, GAMES, KINDS, plural, type Instance, type Kind, type ModFile, type Progress, type SearchItem, type Sort } from '../api'
import { showMenu } from '../menu'
import { Button, Dialog, field, IconButton, ModIcon, Notice, SearchField, Segmented, Table, td, th } from './kit'

const compact = new Intl.NumberFormat('fr-FR', { notation: 'compact', maximumFractionDigits: 1 })
const day = (iso: string) => {
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString('fr-FR')
}
const weight = (bytes: number) => (bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1e3))} Ko` : `${compact.format(bytes / 1e6)} Mo`)

type Source = 'thunderstore' | 'gamebanana' | 'nexus' | 'modrinth' | 'curseforge'

/** Les endroits où trouver des mods pour ce jeu, le catalogue principal en premier. */
function sources(game: string): [Source, string][] {
  if (game === 'minecraft') return [['modrinth', 'Modrinth'], ['curseforge', 'CurseForge']]
  const info = GAMES[game]
  return [
    ['thunderstore', 'Thunderstore'],
    ...(info.gamebanana ? [['gamebanana', 'GameBanana'] as [Source, string]] : []),
    ...(info.nexus ? [['nexus', 'Nexus Mods'] as [Source, string]] : []),
  ]
}

const CURSEFORGE: Record<Kind, string> = { mod: 'mc-mods', resourcepack: 'texture-packs', shader: 'shaders' }

type Item = { key: string; name: string }
type Props = {
  instance: Instance
  taskOf: (key: string) => Progress | undefined
  locked: boolean
  notify: (text: string, error?: boolean) => void
  onImport: () => void
  onInstall: (item: Item, kind: Kind, file?: number) => void
}

export function Catalog({ instance, taskOf, locked, notify, onImport, onInstall }: Props) {
  const choices = sources(instance.game)
  const [source, setSource] = useState<Source>(choices[0][0])
  const [query, setQuery] = useState('')
  const [kind, setKind] = useState<Kind>('mod')
  const [sort, setSort] = useState<Sort>('downloads')
  const [items, setItems] = useState<SearchItem[]>([])
  const [total, setTotal] = useState<number | null>(null)
  const [next, setNext] = useState(0)
  const [error, setError] = useState('')
  const [more, setMore] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [files, setFiles] = useState<{ item: Item; files: ModFile[] } | null>(null)
  const external = source === 'nexus' || source === 'curseforge'
  const gamebanana = source === 'gamebanana'

  useEffect(() => {
    if (external) return
    let current = true
    setTotal(null)
    setMore(false)
    const timer = setTimeout(async () => {
      try {
        const page = await api.search(instance.id, query, kind, sort, 0, gamebanana)
        if (!current) return
        setItems(page.items)
        setTotal(page.total)
        setNext(page.next)
        setError('')
      } catch (e) {
        if (current) setError(String(e))
      }
    }, query ? 250 : 0)
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [instance.id, query, kind, sort, attempt, external, gamebanana])

  async function loadMore() {
    setMore(true)
    try {
      const page = await api.search(instance.id, query, kind, sort, next, gamebanana)
      setItems((old) => [...old, ...page.items.filter((n) => !old.some((o) => o.key === n.key))])
      setNext(page.next)
    } catch (e) {
      setError(String(e))
    }
    setMore(false)
  }

  /** Les fichiers d'un mod GameBanana déjà installés : sa clé, ou celle-ci suivie du fichier. */
  const installedFrom = (key: string) => instance.mods.filter((m) => m.key === key || (m.key.startsWith('gamebanana.') && m.key.startsWith(`${key}.`)))

  /** Un mod GameBanana peut proposer plusieurs fichiers : le joueur choisit. */
  async function install(item: Item) {
    if (!gamebanana) return onInstall(item, kind)
    try {
      const list = await api.gamebananaFiles(instance.id, item.key)
      if (list.length === 1 && !installedFrom(item.key).length) onInstall(item, kind, list[0].id)
      else if (list.length === 1) notify(`${item.name} est déjà installé.`)
      else if (list.length) setFiles({ item, files: list })
      else notify(`GameBanana n'a aucun fichier à installer pour ${item.name}.`, true)
    } catch (e) {
      notify(String(e), true)
    }
  }

  function choose(value: Source) {
    setSource(value)
    setItems([])
    setTotal(null)
    setError('')
    setSort('downloads')
  }

  const needsIris = kind === 'shader' && !instance.mods.some((m) => /iris|oculus|optifine/i.test(m.name))

  function search(text: string) {
    setQuery(text)
    if (text && !query) setSort('relevance')
  }

  return (
    <>
      <div className="flex flex-wrap items-center gap-2 px-5 pt-3 pb-1">
        {choices.length > 1 && <Segmented label="Source des mods" value={source} options={choices} onChange={choose} />}
        {instance.game === 'minecraft' && <Segmented label="Type de contenu" value={kind} options={Object.entries(KINDS) as [Kind, string][]} onChange={setKind} />}
        {!external && (
          <>
            <SearchField value={query} onChange={search} placeholder="Rechercher un mod" />
            <label>
              <span className="sr-only">Trier par</span>
              <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} className={field}>
                <option value="relevance">{gamebanana ? 'Les plus aimés' : 'Pertinence'}</option>
                <option value="downloads">Les plus téléchargés</option>
                <option value="updated">Mis à jour récemment</option>
              </select>
            </label>
          </>
        )}
      </div>
      {needsIris && <p className="px-5 pt-1 text-xs text-soft">{instance.loader === 'forge' ? 'Oculus' : 'Iris'}, qui affiche les shaders, s'installe avec le premier.</p>}
      {gamebanana && <Notice className="mx-5 my-2">Les mods GameBanana sont rangés au mieux : certains demandent un autre mod ou une manipulation, indiqués sur leur page.</Notice>}
      {external ? (
        <Elsewhere instance={instance} source={source} kind={kind} locked={locked} onImport={onImport} />
      ) : error ? (
        <div role="alert" className="m-auto max-w-md pb-16 text-center">
          <p className="mb-4 text-soft select-text">{error}</p>
          <Button onClick={() => { setError(''); setAttempt((n) => n + 1) }}>Réessayer</Button>
        </div>
      ) : total === 0 ? (
        <p className="m-auto pb-16 text-soft">Aucun résultat{query && ` pour « ${query} »`}. Essaie un autre mot, en anglais de préférence.</p>
      ) : total === null && !items.length ? (
        <p role="status" className="m-auto pb-16 text-soft">Lecture du catalogue. La première fois, cela peut prendre quelques secondes.</p>
      ) : (
        <Table
          busy={total === null}
          head={
            <tr>
              <th className={th}>Nom</th>
              <th className={`${th} text-right`}>{gamebanana ? "J'aime" : 'Téléchargements'}</th>
              <th className={`${th} max-[960px]:hidden`}>Mis à jour</th>
              <th className={th}><span className="sr-only">Actions</span></th>
            </tr>
          }
        >
          {items.map((item) => {
            const installed = installedFrom(item.key).length > 0
            const task = taskOf(item.key)
            return (
              <tr
                key={item.key}
                onContextMenu={(e) => showMenu(e, [
                  { text: !installed ? 'Installer' : gamebanana ? 'Ajouter un autre fichier' : 'Déjà installé', run: () => install(item), off: (installed && !gamebanana) || !!task || locked },
                  { text: 'Voir la page du mod', run: () => openUrl(item.url) },
                  ...(gamebanana ? [] : [{ text: `Chercher les mods de ${item.author}`, run: () => search(item.author) }]),
                ])}
                className="transition-colors duration-100 hover:bg-raised/60">
                <td className={`${td} w-full max-w-0`}>
                  <div className="flex items-center gap-3">
                    <ModIcon src={item.icon} name={item.name} className="size-10" />
                    <div className="min-w-0">
                      <p className="truncate"><span className="font-semibold">{item.name}</span> <span className="ml-1 text-xs text-soft">{item.author}</span></p>
                      <p className="truncate text-soft" title={item.description}>{item.description}</p>
                      {item.other_backend && <p className="text-xs text-alert">Prévu pour la version {instance.backend === 'mono' ? 'IL2CPP' : 'Mono'} du jeu</p>}
                    </div>
                  </div>
                </td>
                <td className={`${td} text-right whitespace-nowrap text-soft tabular-nums`}>{compact.format(item.downloads)}</td>
                <td className={`${td} whitespace-nowrap text-soft tabular-nums max-[960px]:hidden`}>{day(item.updated)}</td>
                <td className={td}>
                  <div className="flex items-center justify-end gap-1">
                    <IconButton label={`Voir la page de ${item.name}`} onClick={() => openUrl(item.url)}><ExternalLink size={14} /></IconButton>
                    {installed && gamebanana && !task ? (
                      <Button look="quiet" onClick={() => install(item)} disabled={locked} title="Ajouter un autre fichier de ce mod" className="w-24 !px-0 !font-normal">
                        <Check size={14} className="text-[#4cc27e]" /> Installé
                      </Button>
                    ) : installed && !gamebanana ? (
                      <span className="flex w-24 items-center justify-center gap-1.5 text-soft"><Check size={14} className="text-[#4cc27e]" /> Installé</span>
                    ) : (
                      <Button onClick={() => install(item)} disabled={!!task || locked} className="w-24 !px-0">
                        {task ? (task.ratio !== null ? `${Math.round(task.ratio * 100)} %` : 'En cours') : 'Installer'}
                      </Button>
                    )}
                  </div>
                </td>
              </tr>
            )
          })}
          {total !== null && next < total && (
            <tr>
              <td colSpan={4} className="py-4 text-center">
                <Button onClick={loadMore} disabled={more}>{more ? 'Chargement' : `Afficher plus (${plural(total - next, 'restant')})`}</Button>
              </td>
            </tr>
          )}
        </Table>
      )}
      {files && (
        <Dialog title={`Quel fichier de ${files.item.name} ?`} onClose={() => setFiles(null)} wide>
          <ul>
            {files.files.map((file) => (
              <li key={file.id} className="flex items-center gap-4 border-b border-line py-3 last:border-0">
                <div className="min-w-0 flex-1">
                  <p className="font-semibold break-all">{file.name}</p>
                  <p className="text-xs text-soft">
                    {file.description && `${file.description}. `}
                    {weight(file.size)}, ajouté le {day(file.date)}
                  </p>
                </div>
                {instance.mods.some((m) => m.file === file.id) ? (
                  <span className="flex items-center gap-1.5 text-soft"><Check size={14} className="text-[#4cc27e]" /> Installé</span>
                ) : (
                  <Button onClick={() => { onInstall(files.item, kind, file.id); setFiles(null) }} disabled={locked}>Installer</Button>
                )}
              </li>
            ))}
          </ul>
        </Dialog>
      )}
    </>
  )
}

/** Les sources qui ne permettent pas d'installer depuis une autre application : on y télécharge, puis on ajoute le fichier. */
function Elsewhere({ instance, source, kind, locked, onImport }: { instance: Instance; source: Source; kind: Kind; locked: boolean; onImport: () => void }) {
  const nexus = source === 'nexus'
  const site = nexus ? 'Nexus Mods' : 'CurseForge'
  const url = nexus
    ? `https://www.nexusmods.com/${GAMES[instance.game].nexus}`
    : `https://www.curseforge.com/minecraft/search?class=${CURSEFORGE[kind]}&version=${encodeURIComponent(instance.game_version)}`
  return (
    <div className="m-auto max-w-md px-5 pb-16 text-center">
      <p className="mb-2 text-base font-semibold">Les mods {site} se téléchargent sur leur site</p>
      <p className="mb-4 text-soft">
        {nexus ? 'Télécharge le fichier avec « Manual Download »' : `Choisis un fichier pour ${instance.game_version}`}, puis ajoute-le ici ou
        dépose-le dans cette fenêtre. {nexus ? 'Un compte Nexus Mods gratuit est demandé.' : 'Les mods dont il dépend sont à télécharger aussi.'}
      </p>
      <div className="flex justify-center gap-2">
        <Button look="primary" onClick={() => openUrl(url)}><ExternalLink size={14} /> Ouvrir {site}</Button>
        <Button onClick={onImport} disabled={locked}><FilePlus2 size={14} /> Ajouter le fichier</Button>
      </div>
    </div>
  )
}
