import { Cartridge } from '@shared/Cartridge'
import { useEffect, useState, type FormEvent } from 'react'
import { api, detail, GAMES, LOADERS, type AppState, type Game, type Instance, type Loader, type Progress } from '../api'
import { Button, Dialog, field, ProgressBar, Segmented } from './kit'

const MC_LOADERS: Loader[] = ['fabric', 'neoforge', 'forge', 'quilt']
const TASK = 'create'

export function CreateDialog({ state, progress, onClose, onCreated, onSettings }: { state: AppState; progress?: Progress; onClose: () => void; onCreated: (i: Instance) => void; onSettings: () => void }) {
  const [game, setGame] = useState<Game>(state.schedule_dir ? 'schedule1' : 'minecraft')
  const [name, setName] = useState('')
  const [mcLoader, setMcLoader] = useState<Loader>('fabric')
  const [versions, setVersions] = useState<string[]>([])
  const [version, setVersion] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const loader: Loader = game === 'schedule1' ? 'melonloader' : mcLoader

  useEffect(() => {
    let current = true
    setVersions([])
    setError('')
    const load = loader === 'melonloader' ? api.melonloaderVersions() : api.minecraftVersions(loader)
    load
      .then((list) => {
        if (!current) return
        setVersions(list)
        setVersion((v) => (list.includes(v) ? v : (list[0] ?? '')))
      })
      .catch((e) => current && setError(String(e)))
    return () => {
      current = false
    }
  }, [loader])

  const fallback = game === 'schedule1' ? 'Mon Schedule I' : 'Mon Minecraft'
  const missingGame = game === 'schedule1' && !state.schedule_dir

  async function submit(e: FormEvent) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      const isMc = game === 'minecraft'
      onCreated(await api.create({ name: name.trim() || fallback, game, loader, game_version: isMc ? version : '', loader_version: isMc ? '' : version }, TASK))
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }

  return (
    <Dialog title="Nouvel environnement" onClose={onClose} busy={busy} wide>
      <form onSubmit={submit} className="grid gap-8 sm:grid-cols-[220px_1fr]">
        <Cartridge game={game} name={name.trim() || fallback} detail={detail({ game, loader, game_version: version })} className="hidden self-start sm:block" />
        <fieldset disabled={busy} className="flex min-w-0 flex-col gap-5">
          <div>
            <p className="mb-1.5 text-sm font-bold">Jeu</p>
            <Segmented label="Jeu" value={game} options={Object.entries(GAMES) as [Game, string][]} onChange={setGame} />
          </div>
          <label className="block">
            <span className="mb-1.5 block text-sm font-bold">Nom</span>
            <input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={fallback} maxLength={40} className={field} />
          </label>
          {game === 'minecraft' && (
            <div>
              <p className="mb-1.5 text-sm font-bold">Chargeur de mods</p>
              <Segmented label="Chargeur de mods" value={mcLoader} options={MC_LOADERS.map((l) => [l, LOADERS[l]])} onChange={setMcLoader} />
            </div>
          )}
          <label className="block">
            <span className="mb-1.5 block text-sm font-bold">{game === 'minecraft' ? 'Version de Minecraft' : 'Version de MelonLoader'}</span>
            <select value={version} onChange={(e) => setVersion(e.target.value)} disabled={!versions.length} className={field}>
              {!versions.length && <option value="">Chargement des versions</option>}
              {versions.map((v, i) => (
                <option key={v} value={v}>
                  {v}
                  {i === 0 && ' (la plus récente)'}
                </option>
              ))}
            </select>
          </label>
          {missingGame && (
            <p className="rounded-lg bg-raised p-3 text-sm">
              Schedule I n'a pas été trouvé dans tes bibliothèques Steam.{' '}
              <button type="button" onClick={onSettings} className="font-bold text-violet-ink underline">
                Indiquer son dossier
              </button>
            </p>
          )}
          {error && (
            <p role="alert" className="text-sm font-medium text-alert select-text">
              {error}
            </p>
          )}
          <div className="mt-auto min-h-11">
            {busy ? (
              <ProgressBar progress={progress} />
            ) : (
              <Button look="primary" type="submit" disabled={!version || missingGame} className="w-full">
                Créer l'environnement
              </Button>
            )}
          </div>
        </fieldset>
      </form>
    </Dialog>
  )
}
