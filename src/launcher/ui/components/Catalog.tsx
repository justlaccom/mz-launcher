import { openUrl } from '@tauri-apps/plugin-opener'
import { Check, ExternalLink } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, KINDS, plural, type Instance, type Kind, type Progress, type SearchItem, type Sort } from '../api'
import { showMenu } from '../menu'
import { Button, field, IconButton, ModIcon, Notice, SearchField, Segmented, Table, td, th } from './kit'

const compact = new Intl.NumberFormat('fr-FR', { notation: 'compact', maximumFractionDigits: 1 })
const day = (iso: string) => {
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString('fr-FR')
}

type Props = { instance: Instance; taskOf: (key: string) => Progress | undefined; locked: boolean; onInstall: (item: { key: string; name: string }, kind: Kind) => void }

export function Catalog({ instance, taskOf, locked, onInstall }: Props) {
  const [query, setQuery] = useState('')
  const [kind, setKind] = useState<Kind>('mod')
  const [sort, setSort] = useState<Sort>('downloads')
  const [items, setItems] = useState<SearchItem[]>([])
  const [total, setTotal] = useState<number | null>(null)
  const [error, setError] = useState('')
  const [more, setMore] = useState(false)
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    let current = true
    setTotal(null)
    setMore(false)
    const timer = setTimeout(async () => {
      try {
        const page = await api.search(instance.id, query, kind, sort, 0)
        if (!current) return
        setItems(page.items)
        setTotal(page.total)
        setError('')
      } catch (e) {
        if (current) setError(String(e))
      }
    }, query ? 250 : 0)
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [instance.id, query, kind, sort, attempt])

  async function loadMore() {
    setMore(true)
    try {
      const page = await api.search(instance.id, query, kind, sort, items.length)
      setItems((old) => [...old, ...page.items.filter((n) => !old.some((o) => o.key === n.key))])
    } catch (e) {
      setError(String(e))
    }
    setMore(false)
  }

  const needsIris = kind === 'shader' && !instance.mods.some((m) => /iris|oculus|optifine/i.test(m.name))

  function search(text: string) {
    setQuery(text)
    if (text && !query) setSort('relevance')
  }

  return (
    <>
      <div className="flex flex-wrap items-center gap-2 px-5 pt-3 pb-1">
        {instance.game === 'minecraft' && <Segmented label="Type de contenu" value={kind} options={Object.entries(KINDS) as [Kind, string][]} onChange={setKind} />}
        <SearchField value={query} onChange={search} placeholder="Rechercher un mod" />
        <label>
          <span className="sr-only">Trier par</span>
          <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} className={field}>
            <option value="relevance">Pertinence</option>
            <option value="downloads">Les plus téléchargés</option>
            <option value="updated">Mis à jour récemment</option>
          </select>
        </label>
      </div>
      {needsIris && <Notice className="mx-5 my-2">Les shaders ont besoin d'un mod comme Iris pour fonctionner. Cherche « Iris » dans les mods et installe-le.</Notice>}
      {error ? (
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
              <th className={`${th} text-right`}>Téléchargements</th>
              <th className={`${th} max-[960px]:hidden`}>Mis à jour</th>
              <th className={th}><span className="sr-only">Actions</span></th>
            </tr>
          }
        >
          {items.map((item) => {
            const installed = instance.mods.some((m) => m.key === item.key)
            const task = taskOf(item.key)
            return (
              <tr
                key={item.key}
                onContextMenu={(e) => showMenu(e, [
                  { text: installed ? 'Déjà installé' : 'Installer', run: () => onInstall(item, kind), off: installed || !!task || locked },
                  { text: 'Voir la page du mod', run: () => openUrl(item.url) },
                  { text: `Chercher les mods de ${item.author}`, run: () => search(item.author) },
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
                    {installed ? (
                      <span className="flex w-24 items-center justify-center gap-1.5 text-soft"><Check size={14} className="text-[#4cc27e]" /> Installé</span>
                    ) : (
                      <Button onClick={() => onInstall(item, kind)} disabled={!!task || locked} className="w-24 !px-0">
                        {task ? (task.ratio !== null ? `${Math.round(task.ratio * 100)} %` : 'En cours') : 'Installer'}
                      </Button>
                    )}
                  </div>
                </td>
              </tr>
            )
          })}
          {total !== null && items.length < total && (
            <tr>
              <td colSpan={4} className="py-4 text-center">
                <Button onClick={loadMore} disabled={more}>{more ? 'Chargement' : `Afficher plus (${plural(total - items.length, 'restant')})`}</Button>
              </td>
            </tr>
          )}
        </Table>
      )}
    </>
  )
}
