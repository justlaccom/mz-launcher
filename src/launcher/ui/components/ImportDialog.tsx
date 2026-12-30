import { useState, type FormEvent } from 'react'
import { api, GAMES, isReady, LOADERS, type AppState, type Instance, type Progress } from '../api'
import { t, tn } from '../i18n'
import type { OpenedShare } from '../share'
import { GameLogo } from './GameArt'
import { Button, Dialog, field, LinkButton, Notice, ProgressBar } from './kit'

type Props = {
  state: AppState
  opened: OpenedShare
  progress?: Progress
  onClose: () => void
  onCreated: (i: Instance, missing: string[], changed: string[]) => void
  onGames: () => void
}

/** Montre ce que contient un fichier reçu avant de recréer l'environnement. */
export function ImportDialog({ state, opened: { path, share }, progress, onClose, onCreated, onGames }: Props) {
  const [name, setName] = useState(share.name)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const missingGame = !!GAMES[share.game].steam && !isReady(state, share.game)
  // Les dépendances suivent d'elles-mêmes : seuls les mods choisis sont listés.
  const chosen = share.mods.filter((m) => !m.auto)
  const extra = share.mods.length - chosen.length

  async function submit(e: FormEvent) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      const { instance, missing, changed } = await api.importShare(path, name.trim(), 'create')
      onCreated(instance, missing, changed)
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }

  return (
    <Dialog title={t('Importer un environnement')} onClose={onClose} busy={busy} wide>
      <form onSubmit={submit}>
        <fieldset disabled={busy} className="flex min-w-0 flex-col gap-4">
          <div className="flex items-center gap-3">
            <GameLogo game={share.game} className="size-10" />
            <div className="min-w-0">
              <p className="font-semibold">{GAMES[share.game].name} {share.game_version}</p>
              <p className="truncate text-soft">{LOADERS[share.loader]} {share.loader_version}</p>
            </div>
          </div>
          <label className="block">
            <span className="mb-1.5 block font-semibold">{t('Nom')}</span>
            <input autoFocus value={name} onChange={(e) => setName(e.target.value)} maxLength={40} className={field} />
          </label>
          {share.mods.length > 0 ? (
            <div>
              <p className="mb-1.5 font-semibold">{tn(chosen.length, '{0} mod', '{0} mods')}{extra > 0 && <span className="font-normal text-soft">, {tn(extra, 'avec {0} dépendance', 'avec {0} dépendances')}</span>}</p>
              <ul className="max-h-52 overflow-y-auto rounded border border-line">
                {chosen.map((m) => (
                  <li key={m.key} className="flex justify-between gap-4 border-b border-line/60 px-3 py-1.5 last:border-b-0">
                    <span className="truncate">{m.name}{!m.enabled && <span className="text-soft"> ({t('désactivé')})</span>}</span>
                    <span className="max-w-40 shrink-0 truncate text-soft tabular-nums">{m.version}</span>
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            <p className="text-soft">{t('Cet environnement ne contient aucun mod.')}</p>
          )}
          {missingGame && (
            <Notice>
              {t("{0} n'a pas été trouvé dans tes bibliothèques Steam.", GAMES[share.game].name)} <LinkButton onClick={onGames}>{t('Indiquer son dossier')}</LinkButton>
            </Notice>
          )}
          {error && <p role="alert" className="text-alert select-text">{error}</p>}
          <div className="mt-1 flex min-h-9 items-center justify-end gap-2">
            {busy ? (
              <div className="flex-1"><ProgressBar progress={progress} /></div>
            ) : (
              <>
                <Button onClick={onClose}>{t('Annuler')}</Button>
                <Button look="primary" type="submit" disabled={!name.trim() || missingGame}>{t("Créer l'environnement")}</Button>
              </>
            )}
          </div>
        </fieldset>
      </form>
    </Dialog>
  )
}
