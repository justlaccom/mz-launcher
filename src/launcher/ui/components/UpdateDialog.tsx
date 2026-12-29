import { openUrl } from '@tauri-apps/plugin-opener'
import { useEffect, useRef, useState } from 'react'
import { api, type Progress, type Release } from '../api'
import { Button, LinkButton, Notice, ProgressBar } from './kit'

export const UPDATE_TASK = 'update'

type Props = { release: Release; current: string; playing: boolean; progress?: Progress; setTask: (task: string, p?: Progress) => void; onSkip: () => void }

/** Les lignes « - … » des notes de version publiées sur GitHub. */
const changes = (notes: string) => notes.split('\n').flatMap((l) => l.match(/^\s*[-*] (.+)/)?.[1].replace(/[*`]/g, '').trim() || [])

/** Fenêtre obligatoire : elle ne se ferme pas. Seul un échec de la mise à jour permet de continuer sans elle. */
export function UpdateDialog({ release: { version, notes }, current, playing, progress, setTask, onSkip }: Props) {
  const ref = useRef<HTMLDialogElement>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  useEffect(() => ref.current?.showModal(), [])
  const news = changes(notes)

  async function update() {
    setBusy(true)
    setError('')
    setTask(UPDATE_TASK, { task: UPDATE_TASK, label: 'Mz Launcher', ratio: null })
    try {
      // En cas de réussite, l'application se ferme ici et se rouvre à jour.
      await api.installUpdate(UPDATE_TASK)
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
    setTask(UPDATE_TASK)
  }

  return (
    <dialog
      ref={ref}
      aria-labelledby="maj"
      onCancel={(e) => e.preventDefault()}
      // Un second appui sur Échap ferme quand même la fenêtre : on la rouvre.
      onClose={() => ref.current?.showModal()}
      className="appear m-auto w-full max-w-lg rounded-md border border-line bg-panel p-8 text-ink backdrop:bg-black/80"
    >
      <h2 id="maj" className="text-2xl leading-tight font-semibold">Mets à jour pour continuer</h2>
      <p className="mt-3 text-sm text-soft">La version {version} de Mz Launcher est sortie, tu as la {current}. L'application se ferme, s'installe et se rouvre toute seule. Tes environnements et tes mods ne changent pas.</p>
      {news.length > 0 && (
        <div className="mt-5 text-sm">
          <h3 className="font-semibold">Nouveautés</h3>
          <ul className="mt-2 max-h-48 list-disc space-y-1.5 overflow-y-auto pl-5 marker:text-soft">
            {news.map((line) => <li key={line}>{line}</li>)}
          </ul>
        </div>
      )}
      {playing && <Notice className="mt-5">Un jeu est ouvert. Ferme-le pour lancer la mise à jour.</Notice>}
      {error && <p role="alert" className="mt-5 text-alert select-text">{error}</p>}
      <div className="mt-7">
        {busy ? (
          <ProgressBar progress={progress} />
        ) : (
          <Button autoFocus look="primary" onClick={update} disabled={playing} className="!h-11 w-full text-sm">{error ? 'Réessayer' : 'Mettre à jour'}</Button>
        )}
      </div>
      {error && !busy && (
        <div className="mt-4 flex justify-between gap-4">
          <LinkButton onClick={() => openUrl('https://github.com/justlaccom/mz-launcher/releases/latest')}>Télécharger à la main</LinkButton>
          <LinkButton onClick={onSkip}>Continuer sans mettre à jour</LinkButton>
        </div>
      )}
    </dialog>
  )
}
