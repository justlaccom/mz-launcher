import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { useState } from 'react'
import { api, type AppState } from '../api'
import { Button, Dialog } from './kit'

export function SettingsDialog({ state, onClose, refresh }: { state: AppState; onClose: () => void; refresh: () => Promise<void> }) {
  const [error, setError] = useState('')

  async function change(dir: string | null) {
    try {
      await api.setScheduleDir(dir)
      setError('')
      await refresh()
    } catch (e) {
      setError(String(e))
    }
  }

  return (
    <Dialog title="Réglages" onClose={onClose}>
      <h3 className="font-bold">Dossier de Schedule I</h3>
      <p className="mt-1 text-sm break-all text-soft select-text">{state.schedule_dir ?? 'Introuvable. Choisis le dossier qui contient « Schedule I.exe ».'}</p>
      {error && <p role="alert" className="mt-2 text-sm text-alert">{error}</p>}
      <div className="mt-3 flex flex-wrap gap-3">
        <Button onClick={async () => { const dir = await open({ directory: true }); if (dir) change(dir) }}>Choisir un dossier</Button>
        <Button look="quiet" onClick={() => change(null)}>Détecter avec Steam</Button>
      </div>
      <div className="mt-8 border-t-2 border-edge pt-4 text-sm text-soft">
        <p>Mz Launcher {state.version}, logiciel libre sous licence MIT. Projet indépendant, sans lien avec TVGS, Mojang ou Microsoft.</p>
        <div className="mt-2 flex gap-4">
          <button type="button" className="font-bold text-violet-ink underline" onClick={() => openUrl('https://github.com/justlaccom/mz-launcher')}>Code source</button>
          <button type="button" className="font-bold text-violet-ink underline" onClick={() => openUrl('https://github.com/justlaccom/mz-launcher/issues')}>Signaler un problème</button>
        </div>
      </div>
    </Dialog>
  )
}
