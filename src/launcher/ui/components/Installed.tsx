import { openUrl } from '@tauri-apps/plugin-opener'
import { ArrowDown, ArrowUp, ExternalLink, FilePlus2, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { type InstalledMod, type Instance, type Kind, type Progress } from '../api'
import { showMenu } from '../menu'
import { Button, Dialog, IconButton, ModIcon, SearchField, Switch, Table, td, th } from './kit'
import { VersionDialog } from './Versions'

type Props = {
  instance: Instance
  updates: Record<string, string>
  taskOf: (key: string) => Progress | undefined
  locked: boolean
  onUpdate: (mod: InstalledMod) => void
  onToggle: (mod: InstalledMod, enabled: boolean) => void
  onRemove: (mod: InstalledMod) => void
  onImport: () => void
  onCatalog: () => void
  onVersion: (mod: InstalledMod, version: string) => void
}

type Column = 'enabled' | 'name' | 'kind'
const KIND: Record<Kind, string> = { mod: 'Mod', resourcepack: 'Pack de ressources', shader: 'Shader' }
const SOURCE = { thunderstore: 'Thunderstore', gamebanana: 'GameBanana', modrinth: 'Modrinth', local: 'Fichier' }

const compare: Record<Column, (a: InstalledMod, b: InstalledMod) => number> = {
  enabled: (a, b) => Number(b.enabled) - Number(a.enabled),
  name: () => 0,
  kind: (a, b) => KIND[a.kind].localeCompare(KIND[b.kind]),
}

export function Installed({ instance, updates, taskOf, locked, onUpdate, onToggle, onRemove, onImport, onCatalog, onVersion }: Props) {
  const [removing, setRemoving] = useState<InstalledMod | null>(null)
  const [choosing, setChoosing] = useState<InstalledMod | null>(null)
  const [filter, setFilter] = useState('')
  const [sort, setSort] = useState<{ by: Column; down: boolean }>({ by: 'name', down: false })
  const { mods } = instance
  const minecraft = instance.game === 'minecraft'
  const usedBy = (m: InstalledMod) => mods.filter((o) => o.deps.includes(m.key))
  // On confirme seulement si retirer ce mod peut casser autre chose ou perdre un fichier.
  const remove = (m: InstalledMod) => (m.source === 'local' || usedBy(m).length ? setRemoving(m) : onRemove(m))

  if (!mods.length)
    return (
      <div className="m-auto flex max-w-sm flex-col items-center gap-4 pb-16 text-center">
        <p className="text-soft">Aucun mod installé. Choisis-en dans le catalogue, ou dépose ici un fichier {minecraft ? '.jar ou .zip' : '.zip, .7z, .rar ou .dll'}.</p>
        <div className="flex gap-2">
          <Button look="primary" onClick={onCatalog}>Ouvrir le catalogue</Button>
          <Button onClick={onImport} disabled={locked}><FilePlus2 size={14} /> Choisir un fichier</Button>
        </div>
      </div>
    )

  const shown = mods
    .filter((m) => m.name.toLowerCase().includes(filter.trim().toLowerCase()))
    .sort((a, b) => (compare[sort.by](a, b) || a.name.localeCompare(b.name)) * (sort.down ? -1 : 1))

  const heading = (by: Column, text: string, className = '') => {
    const active = sort.by === by
    const Arrow = sort.down ? ArrowUp : ArrowDown
    return (
      <th className={`${th} ${className}`} aria-sort={active ? (sort.down ? 'descending' : 'ascending') : undefined}>
        <button type="button" onClick={() => setSort({ by, down: active && !sort.down })} className="inline-flex items-center gap-1 hover:text-ink">
          {text} {active && <Arrow size={12} />}
        </button>
      </th>
    )
  }

  return (
    <>
      <div className="flex px-5 pt-3 pb-1"><SearchField value={filter} onChange={setFilter} placeholder="Filtrer les mods installés" /></div>
      <Table
        head={
          <tr>
            {heading('enabled', 'Actif', 'w-20')}
            {heading('name', 'Nom')}
            {minecraft && heading('kind', 'Type')}
            <th className={th}>Version</th>
            <th className={th}>Source</th>
            <th className={`${th} w-24`}><span className="sr-only">Actions</span></th>
          </tr>
        }
      >
        {shown.map((m) => (
          <tr
            key={m.key}
            onContextMenu={(e) => showMenu(e, [
              !!updates[m.key] && { text: `Passer à ${updates[m.key]}`, run: () => onUpdate(m), off: locked || !!taskOf(m.key) },
              { text: m.enabled ? 'Désactiver' : 'Activer', run: () => onToggle(m, !m.enabled), off: locked },
              m.source !== 'local' && { text: 'Changer de version', run: () => setChoosing(m), off: locked || !!taskOf(m.key) },
              !!m.url && { text: 'Voir la page du mod', run: () => openUrl(m.url!) },
              '-',
              { text: 'Retirer', run: () => remove(m), off: locked },
            ])}
            className="transition-colors duration-100 hover:bg-raised/60"
          >
            <td className={td}><Switch label={`Activer ${m.name}`} checked={m.enabled} disabled={locked} onChange={(v) => onToggle(m, v)} /></td>
            <td className={`${td} w-full max-w-0`}>
              <div className={`flex items-center gap-3 ${m.enabled ? '' : 'opacity-55'}`}>
                <ModIcon src={m.icon} name={m.name} />
                <div className="min-w-0">
                  <p className="truncate font-semibold">{m.name}</p>
                  {m.warning && <p className="truncate text-xs text-alert" title={m.warning}>{m.warning}</p>}
                  {m.auto && usedBy(m).length > 0 && <p className="truncate text-xs text-soft">Nécessaire à {usedBy(m).map((o) => o.name).join(', ')}</p>}
                </div>
              </div>
            </td>
            {minecraft && <td className={`${td} whitespace-nowrap text-soft`}>{KIND[m.kind]}</td>}
            <td className={`${td} whitespace-nowrap text-soft tabular-nums`}>
              {updates[m.key] ? (
                <Button onClick={() => onUpdate(m)} disabled={!!taskOf(m.key) || locked} title={`Version installée : ${m.version}`} className="!h-7 !px-2 text-warn">
                  {taskOf(m.key) ? 'Mise à jour' : `Passer à ${updates[m.key]}`}
                </Button>
              ) : (
                m.source !== 'local' && (
                  <button type="button" onClick={() => setChoosing(m)} disabled={locked || !!taskOf(m.key)} title={`Changer de version${m.pinned ? ' (version choisie, les mises à jour la laissent)' : ''}`} className="block max-w-36 truncate hover:text-ink">
                    {m.version}
                  </button>
                )
              )}
            </td>
            <td className={`${td} text-soft`}>{SOURCE[m.source]}</td>
            <td className={td}>
              <div className="flex justify-end">
                {m.url && <IconButton label={`Voir la page de ${m.name}`} onClick={() => openUrl(m.url!)}><ExternalLink size={14} /></IconButton>}
                <IconButton label={`Retirer ${m.name}`} disabled={locked} onClick={() => remove(m)}><Trash2 size={14} /></IconButton>
              </div>
            </td>
          </tr>
        ))}
        {!shown.length && <tr><td colSpan={6} className="py-10 text-center text-soft">Aucun mod installé ne correspond à « {filter} ».</td></tr>}
      </Table>
      {choosing && (
        <VersionDialog
          instance={instance}
          item={{ key: choosing.key, name: choosing.name, warning: choosing.warning }}
          kind={choosing.kind}
          locked={locked}
          onChoose={(version) => { onVersion(choosing, version); setChoosing(null) }}
          onClose={() => setChoosing(null)}
        />
      )}
      {removing && (
        <Dialog title={`Retirer ${removing.name} ?`} onClose={() => setRemoving(null)}>
          <p className="mb-5 text-soft">
            {usedBy(removing).length > 0 && `${usedBy(removing).map((o) => o.name).join(', ')} en a besoin et risque de ne plus fonctionner. `}
            {removing.source === 'local' && "Ce fichier ne vient pas du catalogue : garde l'original si tu veux le remettre plus tard."}
          </p>
          <div className="flex justify-end gap-2">
            <Button onClick={() => setRemoving(null)}>Annuler</Button>
            <Button look="danger" onClick={() => { onRemove(removing); setRemoving(null) }}>Retirer</Button>
          </div>
        </Dialog>
      )}
    </>
  )
}
