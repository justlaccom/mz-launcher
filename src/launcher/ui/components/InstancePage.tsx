import { Cartridge } from '@shared/Cartridge'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { ArrowLeft, FolderOpen, Pencil, Play, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react'
import { api, detail, plural, type AppState, type InstalledMod, type Instance, type Kind, type Progress } from '../api'
import { Catalog } from './Catalog'
import { Installed } from './Installed'
import { Button, Dialog, field } from './kit'

type Props = {
  initial: Instance
  state: AppState
  tasks: Record<string, Progress | undefined>
  setTask: (task: string, p?: Progress) => void
  notify: (text: string, error?: boolean) => void
  refresh: () => Promise<void>
  onBack: () => void
}

export function InstancePage({ initial, state, tasks, setTask, notify, refresh, onBack }: Props) {
  const [instance, setInstance] = useState(initial)
  const [tab, setTab] = useState<'installed' | 'catalog'>(initial.mods.length ? 'installed' : 'catalog')
  const [updates, setUpdates] = useState<Record<string, string>>({})
  const [starting, setStarting] = useState(false)
  const [dropping, setDropping] = useState(false)
  const [dialog, setDialog] = useState<'rename' | 'delete' | null>(null)
  const { id } = instance
  const running = state.running.includes(id)
  const locked = running || starting

  const reload = useCallback(async () => {
    try {
      setInstance(await api.open(id))
    } catch (e) {
      notify(String(e), true)
    }
    refresh()
  }, [id, notify, refresh])

  useEffect(() => {
    reload()
    // Hors ligne, l'absence de vérification des mises à jour ne doit pas gêner.
    api.updates(id).then((list) => setUpdates(Object.fromEntries(list.map((u) => [u.key, u.version])))).catch(() => {})
  }, [id, reload])

  const importFiles = useCallback(async (paths: string[]) => {
    if (!paths.length) return
    try {
      const names = await api.importFiles(id, paths)
      notify(`${names.join(', ')} ajouté`)
      setTab('installed')
    } catch (e) {
      notify(String(e), true)
    }
    reload()
  }, [id, notify, reload])

  // L'abonnement au glisser-déposer reste unique ; il lit toujours la dernière fonction.
  const onDrop = useRef(importFiles)
  onDrop.current = importFiles
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDropping(payload.type === 'enter' || payload.type === 'over')
      if (payload.type === 'drop') onDrop.current(payload.paths)
    })
    return () => void stop.then((f) => f())
  }, [])

  async function install(item: { key: string; name: string }, kind: Kind, verb = 'installé') {
    setTask(item.key, { task: item.key, label: item.name, ratio: null })
    try {
      const names = await api.install(id, item.key, kind, item.key)
      const extra = names.length - 1
      notify(extra ? `${item.name} ${verb}, avec ${plural(extra, 'dépendance')}` : `${item.name} ${verb}`)
      setUpdates(({ [item.key]: _, ...rest }) => rest)
    } catch (e) {
      notify(String(e), true)
    }
    setTask(item.key)
    await reload()
  }

  async function updateAll(mods: InstalledMod[]) {
    for (const m of mods) await install(m, m.kind, 'mis à jour')
  }

  async function toggle(m: InstalledMod, enabled: boolean) {
    try {
      setInstance(await api.setEnabled(id, m.key, enabled))
    } catch (e) {
      notify(String(e), true)
    }
  }

  async function removeMod(m: InstalledMod) {
    try {
      const names = await api.removeMod(id, m.key)
      notify(names.length > 1 ? `${m.name} retiré, avec ${plural(names.length - 1, 'dépendance')}` : `${m.name} retiré`)
    } catch (e) {
      notify(String(e), true)
    }
    reload()
  }

  async function play() {
    setStarting(true)
    try {
      await api.play(id)
      if (instance.game === 'minecraft') notify(`Le launcher officiel s'ouvre sur « ${instance.name} » : clique sur Jouer. S'il était déjà ouvert, redémarre-le.`)
      else notify('Schedule I démarre. Le premier lancement prend une à deux minutes de plus.')
      // Laisse la cartouche finir de s'insérer quand le launcher officiel prend le relais.
      if (instance.game === 'minecraft') await new Promise((r) => setTimeout(r, 900))
    } catch (e) {
      notify(String(e), true)
    }
    await refresh()
    setStarting(false)
  }

  async function pickFiles() {
    const extensions = instance.game === 'minecraft' ? ['jar', 'zip'] : ['zip', 'dll']
    const paths = await open({ multiple: true, filters: [{ name: 'Mods', extensions }] })
    if (paths) importFiles(paths)
  }

  const noLauncher = instance.game === 'minecraft' && !state.minecraft_launcher

  return (
    <main className="grid h-full min-h-0 grid-cols-[248px_1fr] gap-8 px-8 pt-5">
      <aside className="flex min-h-0 flex-col overflow-y-auto pb-6">
        <Button look="quiet" onClick={onBack} className="mb-2 -ml-3 self-start !px-3">
          <ArrowLeft size={16} /> Environnements
        </Button>
        <div className="shrink-0 overflow-hidden px-4 pt-1">
          <div className="slot-cartridge" data-inserted={locked}>
            <Cartridge game={instance.game} name={instance.name} detail={detail(instance)} seed={id} />
          </div>
        </div>
        <div className="relative z-10 shrink-0 rounded-t-md rounded-b-2xl border-t-8 border-[#17132b]/70 bg-raised p-4 shadow-[0_4px_0_var(--edge)]">
          <Button look="primary" onClick={play} disabled={locked || noLauncher} className="w-full !py-3 !text-base">
            <Play size={18} fill="currentColor" /> {running ? 'En cours de jeu' : starting ? 'Démarrage' : 'Jouer'}
          </Button>
        </div>
        {noLauncher && (
          <p className="mt-4 text-sm text-soft">
            Pour jouer, il faut le launcher officiel de Minecraft.{' '}
            <button type="button" className="font-bold text-violet-ink underline" onClick={() => openUrl('https://www.minecraft.net/fr-fr/download')}>
              Le télécharger
            </button>
          </p>
        )}
        <div className="mt-4 flex flex-col items-start">
          <Button look="quiet" className="!px-3" onClick={() => api.openFolder(id).catch((e) => notify(String(e), true))}><FolderOpen size={16} /> Ouvrir le dossier</Button>
          <Button look="quiet" className="!px-3" onClick={() => setDialog('rename')}><Pencil size={16} /> Renommer</Button>
          <Button look="quiet" className="!px-3 !text-alert" disabled={locked} onClick={() => setDialog('delete')}><Trash2 size={16} /> Supprimer</Button>
        </div>
      </aside>

      <section className="relative flex min-h-0 min-w-0 flex-col">
        <div role="tablist" className="mb-4 flex gap-6 border-b-2 border-edge">
          {([['installed', instance.mods.length ? `Installés (${instance.mods.length})` : 'Installés'], ['catalog', 'Catalogue']] as const).map(([key, text]) => (
            <button key={key} type="button" role="tab" aria-selected={tab === key} onClick={() => setTab(key)} className={`-mb-0.5 border-b-4 pt-2 pb-2 font-display text-lg ${tab === key ? 'border-violet' : 'border-transparent text-soft hover:text-ink'}`}>
              {text}
            </button>
          ))}
        </div>
        {running && <p className="mb-3 rounded-lg bg-raised p-3 text-sm">Ferme le jeu pour modifier les mods de cet environnement.</p>}
        {tab === 'installed' ? (
          <Installed instance={instance} updates={updates} tasks={tasks} locked={locked} onUpdate={updateAll} onToggle={toggle} onRemove={removeMod} onImport={pickFiles} onCatalog={() => setTab('catalog')} />
        ) : (
          <Catalog instance={instance} tasks={tasks} locked={locked} onInstall={install} />
        )}
        {dropping && <div className="absolute inset-0 z-20 grid place-content-center rounded-2xl border-4 border-dashed border-violet bg-shell/90 font-display text-2xl">Dépose tes mods ici</div>}
      </section>

      {dialog === 'rename' && <Rename instance={instance} onClose={() => setDialog(null)} onDone={() => { setDialog(null); reload() }} />}
      {dialog === 'delete' && <Delete instance={instance} onClose={() => setDialog(null)} onDone={() => { notify(`« ${instance.name} » supprimé`); refresh(); onBack() }} />}
    </main>
  )
}

function Rename({ instance, onClose, onDone }: { instance: Instance; onClose: () => void; onDone: () => void }) {
  const [name, setName] = useState(instance.name)
  const [error, setError] = useState('')
  async function submit(e: FormEvent) {
    e.preventDefault()
    try {
      await api.rename(instance.id, name)
      onDone()
    } catch (err) {
      setError(String(err))
    }
  }
  return (
    <Dialog title="Renommer l'environnement" onClose={onClose}>
      <form onSubmit={submit}>
        <input autoFocus aria-label="Nom" value={name} maxLength={40} onChange={(e) => setName(e.target.value)} className={field} />
        {error && <p role="alert" className="mt-2 text-sm text-alert">{error}</p>}
        <div className="mt-6 flex justify-end gap-3">
          <Button onClick={onClose}>Annuler</Button>
          <Button look="primary" type="submit" disabled={!name.trim()}>Renommer</Button>
        </div>
      </form>
    </Dialog>
  )
}

function Delete({ instance, onClose, onDone }: { instance: Instance; onClose: () => void; onDone: () => void }) {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  async function confirm() {
    setBusy(true)
    try {
      await api.remove(instance.id)
      onDone()
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }
  return (
    <Dialog title={`Supprimer « ${instance.name} » ?`} onClose={onClose} busy={busy}>
      <p className="text-soft">
        {instance.game === 'minecraft'
          ? 'Ses mods, ses réglages et ses mondes seront effacés définitivement. Copie d\'abord le dossier « saves » si tu veux garder un monde.'
          : 'Ses mods et leurs réglages seront effacés définitivement. Le jeu installé par Steam et tes sauvegardes ne sont pas concernés.'}
      </p>
      {error && <p role="alert" className="mt-3 text-sm text-alert">{error}</p>}
      <div className="mt-6 flex justify-end gap-3">
        <Button onClick={onClose} disabled={busy}>Annuler</Button>
        <Button look="danger" onClick={confirm} disabled={busy}>{busy ? 'Suppression' : 'Supprimer'}</Button>
      </div>
    </Dialog>
  )
}
