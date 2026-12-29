import { History as Back } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, plural, some, type InstalledMod, type Instance, type Snapshot } from '../api'
import { Button } from './kit'

type Props = { instance: Instance; locked: boolean; notify: (text: string, error?: boolean) => void; onRestored: (i: Instance) => void }

const day = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })

/** Ce que revenir à cet état changerait par rapport à la liste actuelle. */
function changes(now: InstalledMod[], then: InstalledMod[]) {
  const before = new Map(then.map((m) => [m.key, m]))
  const current = new Map(now.map((m) => [m.key, m]))
  const both = then.filter((m) => current.has(m.key))
  return [
    ['Retire', now.filter((m) => !before.has(m.key)).map((m) => m.name)],
    ['Remet', then.filter((m) => !current.has(m.key)).map((m) => m.name)],
    ['Change de version', both.filter((m) => current.get(m.key)!.version !== m.version).map((m) => `${m.name} (${current.get(m.key)!.version} → ${m.version})`)],
    ['Réactive', both.filter((m) => m.enabled && !current.get(m.key)!.enabled).map((m) => m.name)],
    ['Désactive', both.filter((m) => !m.enabled && current.get(m.key)!.enabled).map((m) => m.name)],
  ].filter(([, names]) => names.length) as [string, string[]][]
}

export function History({ instance, locked, notify, onRestored }: Props) {
  const [list, setList] = useState<Snapshot[] | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    api.history(instance.id).then(setList).catch((e) => notify(String(e), true))
  }, [instance, notify])

  async function restore(s: Snapshot) {
    setBusy(true)
    try {
      onRestored(await api.restore(instance.id, s.id))
      notify('Retour en arrière fait. La liste que tu viens de quitter est gardée en haut de cette page.')
    } catch (e) {
      notify(String(e), true)
    }
    setBusy(false)
  }

  if (!list) return null
  // Un état identique à la liste actuelle n'a rien à remettre. Un fichier ajouté à la main peut avoir changé sans changer de nom.
  const shown = list
    .map((s) => ({ s, diff: changes(instance.mods, s.mods) }))
    .filter(({ s, diff }) => diff.length || s.mods.some((m) => m.source === 'local'))
  if (!shown.length)
    return <p className="m-auto max-w-sm pb-16 text-center text-soft">Rien à annuler pour l'instant. Avant chaque ajout, mise à jour ou retrait de mod, la liste est gardée ici.</p>

  return (
    <ul className="min-h-0 flex-1 overflow-y-auto px-5 pb-8">
      {shown.map(({ s, diff }) => (
        <li key={s.id} className="flex items-start gap-4 border-b border-line py-3.5">
          <div className="min-w-0 flex-1">
            <h2 className="font-semibold">{day.format(new Date(s.date))}<span className="ml-2 font-normal text-soft">{plural(s.mods.length, 'mod')}</span></h2>
            {diff.length ? (
              diff.map(([label, names]) => (
                <p key={label} className="mt-0.5 break-words text-soft select-text">{label} : {some(names, 8)}</p>
              ))
            ) : (
              <p className="mt-0.5 text-soft">Mêmes mods et mêmes versions, avec les fichiers d'alors.</p>
            )}
          </div>
          <Button onClick={() => restore(s)} disabled={locked || busy}><Back size={14} /> Revenir ici</Button>
        </li>
      ))}
    </ul>
  )
}
