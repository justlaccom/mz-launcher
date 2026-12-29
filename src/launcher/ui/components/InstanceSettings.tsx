import { Copy, FolderOpen, MonitorDown, Share2 } from 'lucide-react'
import { useState, type FormEvent, type ReactNode } from 'react'
import { api, GAMES, LOADERS, type Instance } from '../api'
import { shareInstance } from '../share'
import { Button, Dialog, field } from './kit'

type Props = {
  instance: Instance
  locked: boolean
  notify: (text: string, error?: boolean) => void
  onRenamed: () => void
  onDuplicate: () => void
  onShortcut: () => void
  onDeleted: () => void
}

export function InstanceSettings({ instance, locked, notify, onRenamed, onDuplicate, onShortcut, onDeleted }: Props) {
  const [name, setName] = useState(instance.name)
  const [confirming, setConfirming] = useState(false)
  const minecraft = instance.game === 'minecraft'

  async function rename(e: FormEvent) {
    e.preventDefault()
    try {
      await api.rename(instance.id, name)
      notify('Nom enregistré')
      onRenamed()
    } catch (err) {
      notify(String(err), true)
    }
  }

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-8">
      <Row title="Nom">
        <form onSubmit={rename} className="flex max-w-md gap-2">
          <input aria-label="Nom de l'environnement" value={name} maxLength={40} onChange={(e) => setName(e.target.value)} className={field} />
          <Button type="submit" disabled={!name.trim() || name.trim() === instance.name}>Enregistrer</Button>
        </form>
      </Row>
      <Row title="Jeu">
        {GAMES[instance.game].name} {instance.game_version}
        {instance.game === 'schedule1' && instance.backend && <span className="text-soft"> (version {instance.backend === 'mono' ? 'Mono' : 'IL2CPP'})</span>}
      </Row>
      <Row title="Chargeur de mods">{LOADERS[instance.loader]} {instance.loader_version}</Row>
      <Row title="Dossier" help={minecraft ? 'Mods, réglages et mondes de cet environnement.' : 'Mods et réglages de cet environnement.'}>
        <Button onClick={() => api.openFolder(instance.id).catch((e) => notify(String(e), true))}><FolderOpen size={14} /> Ouvrir le dossier</Button>
      </Row>
      <Row title="Copie" help="Un second environnement avec les mêmes mods et réglages, pour essayer sans risque.">
        <Button disabled={locked} onClick={onDuplicate}><Copy size={14} /> Dupliquer</Button>
      </Row>
      <Row title="Raccourci" help="Une icône sur le Bureau, avec le logo du jeu, qui lance directement cet environnement.">
        <Button onClick={onShortcut}><MonitorDown size={14} /> Créer un raccourci sur le Bureau</Button>
      </Row>
      <Row title="Partage" help="Un fichier avec la liste des mods et leurs versions, pour qu'un ami ait les mêmes. Les réglages des mods n'y sont pas.">
        <Button onClick={() => shareInstance(instance, notify)}><Share2 size={14} /> Partager l'environnement</Button>
      </Row>
      <Row title="Suppression" help={minecraft ? 'Efface aussi les mondes de cet environnement.' : 'Le jeu installé par Steam et tes sauvegardes ne sont pas concernés.'}>
        <Button look="danger" disabled={locked} onClick={() => setConfirming(true)}>Supprimer l'environnement</Button>
      </Row>
      {confirming && <Delete instance={instance} onClose={() => setConfirming(false)} onDone={() => { notify(`« ${instance.name} » supprimé`); onDeleted() }} />}
    </div>
  )
}

function Row({ title, help, children }: { title: string; help?: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[minmax(150px,240px)_1fr] items-center gap-6 border-b border-line py-4">
      <div>
        <h2 className="font-semibold">{title}</h2>
        {help && <p className="mt-0.5 text-xs text-soft">{help}</p>}
      </div>
      <div className="select-text">{children}</div>
    </div>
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
      {error && <p role="alert" className="mt-3 text-alert">{error}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <Button onClick={onClose} disabled={busy}>Annuler</Button>
        <Button look="danger" onClick={confirm} disabled={busy}>{busy ? 'Suppression' : 'Supprimer'}</Button>
      </div>
    </Dialog>
  )
}
