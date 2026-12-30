import { openUrl } from '@tauri-apps/plugin-opener'
import { Check, ChevronDown, Download, ExternalLink, FilePlus2, History, Search } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, GAMES, kinds, type Instance, type Kind, type Progress, type SearchItem, type Sort } from '../api'
import { say, t, tn } from '../i18n'
import { showMenu } from '../menu'
import { Button, IconButton, ModIcon, Notice, SearchField, Segmented, Select, Table, td, th } from './kit'
import { compact, day, VersionDialog } from './Versions'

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
  onInstall: (item: Item, kind: Kind, version?: string) => void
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
  const [choosing, setChoosing] = useState<SearchItem | null>(null)
  const [compatible, setCompatible] = useState(true)
  const external = source === 'nexus' || source === 'curseforge'
  const gamebanana = source === 'gamebanana'

  useEffect(() => {
    if (external) return
    let current = true
    setTotal(null)
    setMore(false)
    const timer = setTimeout(async () => {
      try {
        const page = await api.search(instance.id, query, kind, sort, 0, gamebanana, compatible)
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
  }, [instance.id, query, kind, sort, attempt, external, gamebanana, compatible])

  async function loadMore() {
    setMore(true)
    try {
      const page = await api.search(instance.id, query, kind, sort, next, gamebanana, compatible)
      setItems((old) => [...old, ...page.items.filter((n) => !old.some((o) => o.key === n.key))])
      setNext(page.next)
    } catch (e) {
      setError(String(e))
    }
    setMore(false)
  }

  /** Les fichiers d'un mod GameBanana déjà installés : sa clé, ou celle-ci suivie du fichier. */
  const installedFrom = (key: string) => instance.mods.filter((m) => m.key === key || (m.key.startsWith('gamebanana.') && m.key.startsWith(`${key}.`)))

  /** La dernière version qui convient s'installe en un clic ; sinon, le joueur choisit. */
  async function install(item: SearchItem) {
    if (source === 'thunderstore') return item.warning ? setChoosing(item) : onInstall(item, kind)
    try {
      const list = await api.versions(instance.id, item.key, kind)
      const fit = list.filter((v) => !v.warning && !v.old)
      if (source === 'modrinth') return fit.length ? onInstall(item, kind) : setChoosing(item)
      // GameBanana : plusieurs fichiers se complètent souvent, on demande lequel.
      if (fit.length === 1 && !installedFrom(item.key).length) onInstall(item, kind, fit[0].id)
      else if (list.length) setChoosing(item)
      else notify(t("GameBanana n'a aucun fichier à installer pour {0}.", item.name), true)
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
        {choices.length > 1 && <Segmented label={t('Source des mods')} value={source} options={choices} onChange={choose} />}
        {instance.game === 'minecraft' && <Segmented label={t('Type de contenu')} value={kind} options={kinds()} onChange={setKind} />}
        {!external && (
          <>
            <SearchField value={query} onChange={search} placeholder={t('Rechercher un mod')} />
            <Select
              label={t('Trier par')}
              value={sort}
              onChange={setSort}
              className="!w-auto"
              options={[
                ['relevance', gamebanana ? t('Les plus aimés') : t('Pertinence')],
                ['downloads', t('Les plus téléchargés')],
                ['updated', t('Mis à jour récemment')],
              ]}
            />
            {!gamebanana && (
              <label className="flex items-center gap-2 text-soft">
                <input type="checkbox" checked={compatible} onChange={(e) => setCompatible(e.target.checked)} className="size-4 accent-[var(--color-accent)]" />
                {t('Compatibles seulement')}
              </label>
            )}
          </>
        )}
      </div>
      {needsIris && <p className="px-5 pt-1 text-xs text-soft">{t("{0}, qui affiche les shaders, s'installe avec le premier.", instance.loader === 'forge' ? 'Oculus' : 'Iris')}</p>}
      {gamebanana && <Notice className="mx-5 my-2">{t('Les mods GameBanana sont rangés au mieux : certains demandent un autre mod ou une manipulation, indiqués sur leur page.')}</Notice>}
      {external ? (
        <Elsewhere instance={instance} source={source} kind={kind} locked={locked} onImport={onImport} />
      ) : error ? (
        <div role="alert" className="m-auto max-w-md pb-16 text-center">
          <p className="mb-4 text-soft select-text">{error}</p>
          <Button onClick={() => { setError(''); setAttempt((n) => n + 1) }}>{t('Réessayer')}</Button>
        </div>
      ) : total === 0 ? (
        <p className="m-auto max-w-md px-5 pb-16 text-center text-soft">
          {query ? t('Aucun résultat pour « {0} ».', query) : t('Aucun résultat.')} {t('Essaie un autre mot, en anglais de préférence.')}
          {compatible && !gamebanana && ` ${t('Ou décoche « Compatibles seulement ».')}`}
        </p>
      ) : total === null && !items.length ? (
        <p role="status" className="m-auto pb-16 text-soft">{t('Lecture du catalogue. La première fois, cela peut prendre quelques secondes.')}</p>
      ) : (
        <Table
          busy={total === null}
          head={
            <tr>
              <th className={th}>{t('Nom')}</th>
              <th className={`${th} text-end`}>{gamebanana ? t("J'aime") : t('Téléchargements')}</th>
              <th className={`${th} max-[960px]:hidden`}>{t('Mis à jour')}</th>
              <th className={th}><span className="sr-only">{t('Actions')}</span></th>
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
                  { text: !installed ? t('Installer') : gamebanana ? t('Ajouter un autre fichier') : t('Déjà installé'), icon: Download, run: () => install(item), off: (installed && !gamebanana) || !!task || locked },
                  { text: t('Choisir la version'), icon: History, run: () => setChoosing(item), off: !!task || locked },
                  { text: t('Voir la page du mod'), icon: ExternalLink, run: () => openUrl(item.url) },
                  ...(gamebanana ? [] : [{ text: t('Chercher les mods de {0}', item.author), icon: Search, run: () => search(item.author) }]),
                ])}
                className="transition-colors duration-100 hover:bg-raised/60">
                <td className={`${td} w-full max-w-0`}>
                  <div className="flex items-center gap-3">
                    <ModIcon src={item.icon} name={item.name} className="size-10" />
                    <div className="min-w-0">
                      <p dir="auto" className="truncate rtl:text-right"><span className="font-semibold">{item.name}</span> <span className="ms-1 text-xs text-soft">{item.author}</span></p>
                      <p dir="auto" className="truncate text-soft rtl:text-right" title={item.description}>{item.description}</p>
                      {item.warning && <p className="truncate text-xs text-alert" title={say(item.warning)}>{say(item.warning)}</p>}
                    </div>
                  </div>
                </td>
                <td className={`${td} text-end whitespace-nowrap text-soft tabular-nums`}>{compact(item.downloads)}</td>
                <td className={`${td} whitespace-nowrap text-soft tabular-nums max-[960px]:hidden`}>{day(item.updated)}</td>
                <td className={td}>
                  <div className="flex items-center justify-end gap-1">
                    <IconButton label={t('Voir la page de {0}', item.name)} onClick={() => openUrl(item.url)}><ExternalLink size={14} /></IconButton>
                    <IconButton label={t('Choisir la version de {0}', item.name)} disabled={!!task || locked} onClick={() => setChoosing(item)}><ChevronDown size={14} /></IconButton>
                    {installed && gamebanana && !task ? (
                      <Button look="quiet" onClick={() => install(item)} disabled={locked} title={t('Ajouter un autre fichier de ce mod')} className="min-w-24 !px-2 !font-normal">
                        <Check size={14} className="text-[#4cc27e]" /> {t('Installé')}
                      </Button>
                    ) : installed && !gamebanana ? (
                      <span className="flex min-w-24 items-center justify-center gap-1.5 whitespace-nowrap text-soft"><Check size={14} className="text-[#4cc27e]" /> {t('Installé')}</span>
                    ) : (
                      <Button onClick={() => install(item)} disabled={!!task || locked} className="min-w-24 !px-2">
                        {task ? (task.ratio !== null ? `${Math.round(task.ratio * 100)} %` : t('En cours')) : t('Installer')}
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
                <Button onClick={loadMore} disabled={more}>{more ? t('Chargement') : `${t('Afficher plus')} (${tn(total - next, '{0} restant', '{0} restants')})`}</Button>
              </td>
            </tr>
          )}
        </Table>
      )}
      {choosing && (
        <VersionDialog
          instance={instance}
          item={choosing}
          kind={kind}
          locked={locked}
          onChoose={(version) => { onInstall(choosing, kind, version); setChoosing(null) }}
          onClose={() => setChoosing(null)}
        />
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
      <p className="mb-2 text-base font-semibold">{t('Les mods {0} se téléchargent sur leur site', site)}</p>
      <p className="mb-4 text-soft">
        {nexus
          ? t('Télécharge le fichier avec « Manual Download », puis ajoute-le ici ou dépose-le dans cette fenêtre. Un compte Nexus Mods gratuit est demandé.')
          : t('Choisis un fichier pour {0}, puis ajoute-le ici ou dépose-le dans cette fenêtre. Les mods dont il dépend sont à télécharger aussi.', instance.game_version)}
      </p>
      <div className="flex justify-center gap-2">
        <Button look="primary" onClick={() => openUrl(url)}><ExternalLink size={14} /> {t('Ouvrir {0}', site)}</Button>
        <Button onClick={onImport} disabled={locked}><FilePlus2 size={14} /> {t('Ajouter le fichier')}</Button>
      </div>
    </div>
  )
}
