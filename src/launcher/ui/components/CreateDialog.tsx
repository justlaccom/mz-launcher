import { useEffect, useState, type FormEvent } from 'react'
import { api, GAMES, LOADERS, type AppState, type Game, type Instance, type Loader, type Progress } from '../api'
import { GameArt } from './GameArt'
import { Button, Dialog, field, LinkButton, Notice, ProgressBar, Segmented } from './kit'

const MC_LOADERS: Loader[] = ['fabric', 'neoforge', 'forge', 'quilt']
const TASK = 'create'

type Props = { state: AppState; initialGame?: Game; progress?: Progress; onClose: () => void; onCreated: (i: Instance) => void; onGames: () => void }

export function CreateDialog({ state, initialGame, progress, onClose, onCreated, onGames }: Props) {
  const [game, setGame] = useState<Game>(initialGame ?? (state.schedule_dir ? 'schedule1' : 'minecraft'))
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

  const title = 'mb-1.5 block font-semibold'
  return (
    <Dialog title="Nouvel environnement" onClose={onClose} busy={busy} wide>
      <form onSubmit={submit}>
        <fieldset disabled={busy} className="flex min-w-0 flex-col gap-4">
          <div>
            <p className={title}>Jeu</p>
            <div role="radiogroup" aria-label="Jeu" className="grid grid-cols-2 gap-2">
              {(Object.keys(GAMES) as Game[]).map((g) => (
                <button key={g} type="button" role="radio" aria-checked={game === g} onClick={() => setGame(g)} className={`flex items-center gap-3 rounded border p-2 text-left font-semibold transition-colors duration-100 ${game === g ? 'border-ink bg-raised' : 'border-line text-soft hover:border-soft hover:text-ink'}`}>
                  <GameArt icon game={g} className="size-12 rounded" />
                  {GAMES[g].name}
                </button>
              ))}
            </div>
          </div>
          <label className="block">
            <span className={title}>Nom</span>
            <input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={fallback} maxLength={40} className={field} />
          </label>
          {game === 'minecraft' && (
            <div>
              <p className={title}>Chargeur de mods</p>
              <Segmented label="Chargeur de mods" value={mcLoader} options={MC_LOADERS.map((l) => [l, LOADERS[l]])} onChange={setMcLoader} />
            </div>
          )}
          <label className="block">
            <span className={title}>{game === 'minecraft' ? 'Version de Minecraft' : 'Version de MelonLoader'}</span>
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
            <Notice>
              Schedule I n'a pas été trouvé dans tes bibliothèques Steam. <LinkButton onClick={onGames}>Indiquer son dossier</LinkButton>
            </Notice>
          )}
          {error && <p role="alert" className="text-alert select-text">{error}</p>}
          <div className="mt-1 flex min-h-9 items-center justify-end gap-2">
            {busy ? (
              <div className="flex-1"><ProgressBar progress={progress} /></div>
            ) : (
              <>
                <Button onClick={onClose}>Annuler</Button>
                <Button look="primary" type="submit" disabled={!version || missingGame}>Créer l'environnement</Button>
              </>
            )}
          </div>
        </fieldset>
      </form>
    </Dialog>
  )
}
