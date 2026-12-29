import { useEffect, useState, type FormEvent } from 'react'
import { api, GAMES, isReady, LOADERS, sortedGames, type AppState, type Game, type Instance, type Loader, type Progress } from '../api'
import { GameLogo } from './GameArt'
import { Button, Dialog, field, LinkButton, Notice, ProgressBar, Segmented } from './kit'

const MC_LOADERS: Loader[] = ['fabric', 'neoforge', 'forge', 'quilt']
const TASK = 'create'

type Props = { state: AppState; initialGame?: Game; progress?: Progress; onClose: () => void; onCreated: (i: Instance) => void; onGames: () => void }

export function CreateDialog({ state, initialGame, progress, onClose, onCreated, onGames }: Props) {
  // Seulement ce qui est jouable ici : la liste complète est dans « Jeux ».
  const games = sortedGames(state).filter((g) => isReady(state, g) || g === 'minecraft' || g === initialGame)
  const [game, setGame] = useState<Game>(initialGame ?? games[0])
  const [name, setName] = useState('')
  const [mcLoader, setMcLoader] = useState<Loader>('fabric')
  const [versions, setVersions] = useState<string[]>([])
  const [version, setVersion] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const { name: gameName, steam } = GAMES[game]
  const loader = steam?.loader ?? mcLoader

  useEffect(() => {
    let current = true
    setVersions([])
    setError('')
    const load = GAMES[game].steam ? api.loaderVersions(game) : api.minecraftVersions(loader)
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
  }, [game, loader])

  const fallback = `Mon ${gameName}`.slice(0, 40).trim()
  const missingGame = !!steam && !isReady(state, game)

  async function submit(e: FormEvent) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      onCreated(await api.create({ name: name.trim() || fallback, game, loader, game_version: steam ? '' : version, loader_version: steam ? version : '' }, TASK))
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
            <div role="radiogroup" aria-label="Jeu" className="grid max-h-60 grid-cols-3 gap-2 overflow-y-auto">
              {games.map((g) => (
                <button key={g} type="button" role="radio" aria-checked={game === g} onClick={() => setGame(g)} className={`flex min-w-0 items-center gap-2.5 rounded border p-2 text-left font-semibold transition-colors duration-100 ${game === g ? 'border-ink bg-raised' : 'border-line text-soft hover:border-soft hover:text-ink'}`}>
                  <GameLogo game={g} className="size-8" />
                  <span className="min-w-0 leading-tight">{GAMES[g].name}</span>
                </button>
              ))}
            </div>
            <p className="mt-2 text-soft">Les jeux trouvés sur ce PC. Le tien n'y est pas ? <LinkButton onClick={onGames}>Voir tous les jeux</LinkButton></p>
          </div>
          <label className="block">
            <span className={title}>Nom</span>
            <input autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder={fallback} maxLength={40} className={field} />
          </label>
          {!steam && (
            <div>
              <p className={title}>Chargeur de mods</p>
              <Segmented label="Chargeur de mods" value={mcLoader} options={MC_LOADERS.map((l) => [l, LOADERS[l]])} onChange={setMcLoader} />
              {loader === 'fabric' && <p className="mt-1.5 text-soft">Fabric API, nécessaire à presque tous les mods Fabric, est installée avec.</p>}
            </div>
          )}
          <label className="block">
            <span className={title}>{steam ? `Version de ${LOADERS[loader]}` : 'Version de Minecraft'}</span>
            <select value={version} onChange={(e) => setVersion(e.target.value)} disabled={!versions.length} className={field}>
              {!versions.length && <option value="">{error ? 'Versions indisponibles' : 'Chargement des versions'}</option>}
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
              {gameName} n'a pas été trouvé dans tes bibliothèques Steam. <LinkButton onClick={onGames}>Indiquer son dossier</LinkButton>
            </Notice>
          )}
          {steam && !steam.tested && !missingGame && <p className="text-soft">L'installation des mods est vérifiée pour ce jeu, mais nous n'avons pas pu le lancer nous-mêmes.</p>}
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
