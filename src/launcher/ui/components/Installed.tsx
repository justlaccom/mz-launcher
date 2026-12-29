import { openUrl } from '@tauri-apps/plugin-opener'
import { ExternalLink, FilePlus2, RefreshCw, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { KINDS, type InstalledMod, type Instance, type Kind, type Progress } from '../api'
import { Button, Dialog, IconButton, ModIcon, Switch } from './kit'

type Props = {
  instance: Instance
  updates: Record<string, string>
  tasks: Record<string, Progress | undefined>
  locked: boolean
  onUpdate: (mods: InstalledMod[]) => void
  onToggle: (mod: InstalledMod, enabled: boolean) => void
  onRemove: (mod: InstalledMod) => void
  onImport: () => void
  onCatalog: () => void
}

export function Installed({ instance, updates, tasks, locked, onUpdate, onToggle, onRemove, onImport, onCatalog }: Props) {
  const [removing, setRemoving] = useState<InstalledMod | null>(null)
  const { mods } = instance
  const outdated = mods.filter((m) => updates[m.key])
  const usedBy = (m: InstalledMod) => mods.filter((o) => o.deps.includes(m.key))
  const updating = outdated.some((m) => tasks[m.key])

  if (!mods.length)
    return (
      <div className="grid flex-1 place-content-center justify-items-center gap-4 pb-16 text-center">
        <p className="max-w-sm text-soft">
          Cet environnement est prêt, sans aucun mod. Choisis-en dans le catalogue, ou dépose ici un fichier {instance.game === 'minecraft' ? '.jar ou .zip' : '.zip ou .dll'}.
        </p>
        <div className="flex gap-3">
          <Button look="primary" onClick={onCatalog}>Ouvrir le catalogue</Button>
          <Button onClick={onImport} disabled={locked}><FilePlus2 size={16} /> Choisir un fichier</Button>
        </div>
      </div>
    )

  const kinds = (Object.keys(KINDS) as Kind[]).filter((k) => mods.some((m) => m.kind === k))
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap gap-3 pb-4">
        <Button onClick={onImport} disabled={locked}><FilePlus2 size={16} /> Ajouter un fichier</Button>
        {outdated.length > 0 && (
          <Button look="primary" onClick={() => onUpdate(outdated)} disabled={locked || updating}>
            <RefreshCw size={16} /> {updating ? 'Mise à jour en cours' : outdated.length > 1 ? `Mettre à jour les ${outdated.length} mods` : 'Mettre à jour 1 mod'}
          </Button>
        )}
      </div>
      <div className="-mr-4 min-h-0 flex-1 overflow-y-auto pr-4 pb-8">
        {kinds.map((kind) => (
          <section key={kind} className="mb-6">
            {kinds.length > 1 && <h3 className="mb-1 font-bold">{KINDS[kind]}</h3>}
            <ul className="divide-y divide-edge/60">
              {mods.filter((m) => m.kind === kind).sort((a, b) => a.name.localeCompare(b.name)).map((m) => (
                <li key={m.key} className="flex items-center gap-4 py-3">
                  <div className={`flex min-w-0 flex-1 items-center gap-4 ${m.enabled ? '' : 'opacity-55'}`}>
                    <ModIcon src={m.icon} name={m.name} />
                    <div className="min-w-0">
                      <p className="truncate font-bold">{m.name}</p>
                      <p className="truncate text-sm text-soft">
                        {m.source === 'local' ? 'Fichier ajouté à la main' : `Version ${m.version}`}
                        {updates[m.key] && <span className="font-bold text-violet-ink">, {updates[m.key]} disponible</span>}
                        {m.auto && usedBy(m).length > 0 && `, nécessaire à ${usedBy(m).map((o) => o.name).join(', ')}`}
                      </p>
                    </div>
                  </div>
                  {updates[m.key] && (
                    <Button onClick={() => onUpdate([m])} disabled={!!tasks[m.key] || locked}>{tasks[m.key] ? 'En cours' : 'Mettre à jour'}</Button>
                  )}
                  {m.url && <IconButton label={`Voir la page de ${m.name}`} onClick={() => openUrl(m.url!)}><ExternalLink size={16} /></IconButton>}
                  <IconButton label={`Retirer ${m.name}`} disabled={locked} onClick={() => (m.source === 'local' || usedBy(m).length ? setRemoving(m) : onRemove(m))}><Trash2 size={16} /></IconButton>
                  <Switch label={`Activer ${m.name}`} checked={m.enabled} disabled={locked} onChange={(v) => onToggle(m, v)} />
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
      {removing && (
        <Dialog title={`Retirer ${removing.name} ?`} onClose={() => setRemoving(null)}>
          <p className="mb-6 text-soft">
            {usedBy(removing).length > 0 && `${usedBy(removing).map((o) => o.name).join(', ')} en a besoin et risque de ne plus fonctionner. `}
            {removing.source === 'local' && "Ce fichier ne vient pas du catalogue : garde l'original si tu veux le remettre plus tard."}
          </p>
          <div className="flex justify-end gap-3">
            <Button onClick={() => setRemoving(null)}>Annuler</Button>
            <Button look="danger" onClick={() => { onRemove(removing); setRemoving(null) }}>Retirer</Button>
          </div>
        </Dialog>
      )}
    </div>
  )
}
