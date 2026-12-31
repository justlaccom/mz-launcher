import { Copy, FolderOpen, MonitorDown, Share2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { api, GAMES, LOADERS, type Instance } from '../api'
import { t } from '../i18n'
import { shareInstance } from '../share'
import { Button, Dialog, field } from './kit'
import { MinecraftSettings } from './MinecraftSettings'
import { Row } from './Row'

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
      notify(t('Nom enregistré'))
      onRenamed()
    } catch (err) {
      notify(String(err), true)
    }
  }

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-8">
      <Row title={t('Nom')}>
        <form onSubmit={rename} className="flex max-w-md gap-2">
          <input aria-label={t("Nom de l'environnement")} value={name} maxLength={40} onChange={(e) => setName(e.target.value)} className={field} />
          <Button type="submit" disabled={!name.trim() || name.trim() === instance.name}>{t('Enregistrer')}</Button>
        </form>
      </Row>
      <Row title={t('Jeu')}>
        {GAMES[instance.game].name} {instance.game_version}
        {instance.game === 'schedule1' && instance.backend && <span className="text-soft"> ({t('version {0}', instance.backend === 'mono' ? 'Mono' : 'IL2CPP')})</span>}
      </Row>
      <Row title={t('Chargeur de mods')}>{LOADERS[instance.loader]} {instance.loader_version}</Row>
      {minecraft && <MinecraftSettings instance={instance} notify={notify} />}
      <Row title={t('Dossier')} help={minecraft ? t('Mods, réglages et mondes de cet environnement.') : t('Mods et réglages de cet environnement.')}>
        <Button onClick={() => api.openFolder(instance.id).catch((e) => notify(String(e), true))}><FolderOpen size={14} /> {t('Ouvrir le dossier')}</Button>
      </Row>
      <Row title={t('Copie')} help={t('Un second environnement avec les mêmes mods et réglages, pour essayer sans risque.')}>
        <Button disabled={locked} onClick={onDuplicate}><Copy size={14} /> {t('Dupliquer')}</Button>
      </Row>
      <Row title={t('Raccourci')} help={t('Une icône sur le Bureau, avec le logo du jeu, qui ouvre Mz Launcher sur cet environnement.')}>
        <Button onClick={onShortcut}><MonitorDown size={14} /> {t('Créer un raccourci sur le Bureau')}</Button>
      </Row>
      <Row title={t('Partage')} help={t("Un fichier avec la liste des mods et leurs versions, pour qu'un ami ait les mêmes. Les réglages des mods n'y sont pas.")}>
        <Button onClick={() => shareInstance(instance, notify)}><Share2 size={14} /> {t("Partager l'environnement")}</Button>
      </Row>
      <Row title={t('Suppression')} help={minecraft ? t('Efface aussi les mondes de cet environnement.') : t('Le jeu installé par Steam et tes sauvegardes ne sont pas concernés.')}>
        <Button look="danger" disabled={locked} onClick={() => setConfirming(true)}>{t("Supprimer l'environnement")}</Button>
      </Row>
      {confirming && <Delete instance={instance} onClose={() => setConfirming(false)} onDone={() => { notify(t('« {0} » supprimé', instance.name)); onDeleted() }} />}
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
    <Dialog title={t('Supprimer « {0} » ?', instance.name)} onClose={onClose} busy={busy}>
      <p className="text-soft">
        {instance.game === 'minecraft'
          ? t("Ses mods, ses réglages et ses mondes seront effacés définitivement. Copie d'abord le dossier « saves » si tu veux garder un monde.")
          : t('Ses mods et leurs réglages seront effacés définitivement. Le jeu installé par Steam et tes sauvegardes ne sont pas concernés.')}
      </p>
      {error && <p role="alert" className="mt-3 text-alert">{error}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <Button onClick={onClose} disabled={busy}>{t('Annuler')}</Button>
        <Button look="danger" onClick={confirm} disabled={busy}>{busy ? t('Suppression') : t('Supprimer')}</Button>
      </div>
    </Dialog>
  )
}
