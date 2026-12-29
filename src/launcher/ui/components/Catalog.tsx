import { openUrl } from '@tauri-apps/plugin-opener'
import { Check, Download, ExternalLink, Search } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, KINDS, plural, type Instance, type Kind, type Progress, type SearchItem, type Sort } from '../api'
import { Button, field, IconButton, ModIcon, Segmented } from './kit'

const compact = new Intl.NumberFormat('fr-FR', { notation: 'compact', maximumFractionDigits: 1 })

type Props = { instance: Instance; tasks: Record<string, Progress | undefined>; locked: boolean; onInstall: (item: { key: string; name: string }, kind: Kind) => void }

export function Catalog({ instance, tasks, locked, onInstall }: Props) {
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

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-3 pb-4">
        {instance.game === 'minecraft' && <Segmented label="Type de contenu" value={kind} options={Object.entries(KINDS) as [Kind, string][]} onChange={setKind} />}
        <label className="relative min-w-48 flex-1">
          <span className="sr-only">Rechercher</span>
          <Search size={16} className="absolute top-1/2 left-3 -translate-y-1/2 text-soft" />
          <input type="search" value={query} onChange={(e) => { setQuery(e.target.value); if (e.target.value && !query) setSort('relevance') }} placeholder="Rechercher" className={`${field} pl-9`} />
        </label>
        <label>
          <span className="sr-only">Trier par</span>
          <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} className={field}>
            <option value="relevance">Pertinence</option>
            <option value="downloads">Les plus téléchargés</option>
            <option value="updated">Mis à jour récemment</option>
          </select>
        </label>
      </div>

      <div className="-mr-4 min-h-0 flex-1 overflow-y-auto pr-4 pb-8">
        {needsIris && <p className="mb-3 rounded-lg bg-raised p-3 text-sm">Les shaders ont besoin d'un mod comme Iris pour fonctionner. Cherche « Iris » dans les mods et installe-le.</p>}
        {error ? (
          <div role="alert" className="py-10 text-center">
            <p className="mb-4 text-soft select-text">{error}</p>
            <Button onClick={() => { setError(''); setAttempt((n) => n + 1) }}>Réessayer</Button>
          </div>
        ) : total === 0 ? (
          <p className="py-10 text-center text-soft">Aucun résultat{query && ` pour « ${query} »`}. Essaie un autre mot, en anglais de préférence.</p>
        ) : (
          <ul className={`divide-y divide-edge/60 transition-opacity ${total === null ? 'opacity-50' : ''}`} aria-busy={total === null}>
            {items.map((item) => {
              const installed = instance.mods.some((m) => m.key === item.key)
              const task = tasks[item.key]
              return (
                <li key={item.key} className="flex items-center gap-4 py-3">
                  <ModIcon src={item.icon} name={item.name} />
                  <div className="min-w-0 flex-1">
                    <p className="flex items-baseline gap-2">
                      <span className="truncate font-bold">{item.name}</span>
                      <span className="shrink-0 text-xs text-soft">par {item.author}</span>
                    </p>
                    <p className="line-clamp-1 text-sm text-soft">{item.description}</p>
                    <p className="text-xs text-soft">
                      {compact.format(item.downloads)} téléchargements
                      {item.other_backend && <span className="ml-3 font-bold text-alert">Prévu pour la version {instance.backend === 'mono' ? 'IL2CPP' : 'Mono'} du jeu</span>}
                    </p>
                  </div>
                  <IconButton label={`Voir la page de ${item.name}`} onClick={() => openUrl(item.url)}>
                    <ExternalLink size={16} />
                  </IconButton>
                  {installed ? (
                    <span className="flex w-28 items-center justify-center gap-1.5 text-sm font-bold text-soft">
                      <Check size={16} /> Installé
                    </span>
                  ) : (
                    <Button onClick={() => onInstall(item, kind)} disabled={!!task || locked} className="w-28 !px-2">
                      {task ? (task.ratio !== null ? `${Math.round(task.ratio * 100)} %` : 'En cours') : (<><Download size={16} /> Installer</>)}
                    </Button>
                  )}
                </li>
              )
            })}
          </ul>
        )}
        {total !== null && !error && items.length < total && (
          <div className="pt-5 text-center">
            <Button onClick={loadMore} disabled={more}>{more ? 'Chargement' : `Afficher plus (${plural(total - items.length, 'restant')})`}</Button>
          </div>
        )}
      </div>
    </div>
  )
}
