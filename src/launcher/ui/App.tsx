import { listen } from '@tauri-apps/api/event'
import { X } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { api, GAMES, some, type AppState, type Game, type Instance, type Progress, type Release } from './api'
import { CreateDialog } from './components/CreateDialog'
import { Home, type HomeSection } from './components/Home'
import { ImportDialog } from './components/ImportDialog'
import { InstancePage } from './components/InstancePage'
import { MenuHost } from './components/Menu'
import { Rail } from './components/Rail'
import { UpdateDialog } from './components/UpdateDialog'
import { say, t, tn } from './i18n'
import { defaultMenu, type OpenInstance, type Tab } from './menu'
import { pickShare, type OpenedShare } from './share'

type Toast = { id: number; text: string; error: boolean }
let toastId = 0
const UPDATE_EVERY = 5 * 60 * 1000

export function App() {
  const [state, setState] = useState<AppState | null>(null)
  const [fatal, setFatal] = useState('')
  /** `at` change pour rouvrir un onglet déjà demandé. */
  const [current, setCurrent] = useState<{ id: string; tab?: Tab; at?: number } | null>(null)
  const [requested, setRequested] = useState<string | null>(null)
  const copying = useRef(false)
  const [section, setSection] = useState<HomeSection>('environments')
  const [creating, setCreating] = useState<{ game?: Game } | null>(null)
  const [importing, setImporting] = useState<OpenedShare | null>(null)
  const [starting, setStarting] = useState<string | null>(null)
  const [tasks, setTasks] = useState<Record<string, Progress | undefined>>({})
  const [toasts, setToasts] = useState<Toast[]>([])
  const [release, setRelease] = useState<Release | null>(null)
  const [skipped, setSkipped] = useState<string | null>(null)

  const refresh = useCallback(async () => {
    try {
      setState(await api.state())
    } catch (e) {
      setFatal(String(e))
    }
  }, [])

  const dismiss = useCallback((id: number) => setToasts((all) => all.filter((t) => t.id !== id)), [])
  const notify = useCallback((text: string, error = false) => {
    const id = ++toastId
    setToasts((all) => [...all.slice(-2), { id, text: say(text), error }])
    // Une erreur reste affichée jusqu'à ce qu'on la ferme.
    if (!error) setTimeout(() => dismiss(id), 6000)
  }, [dismiss])

  const setTask = useCallback((task: string, p?: Progress) => setTasks((all) => ({ ...all, [task]: p })), [])

  useEffect(() => {
    refresh()
    // Hors ligne, la vérification échoue en silence et reprend au passage suivant.
    const check = () => api.newerRelease().then(setRelease).catch(() => {})
    check()
    const timer = setInterval(check, UPDATE_EVERY)
    const stops = [
      // Seules les tâches connues sont suivies : un message tardif ne relance pas une tâche finie.
      listen<Progress>('progress', ({ payload }) => setTasks((all) => (all[payload.task] || payload.task === 'create' ? { ...all, [payload.task]: payload } : all))),
      listen<{ id: string; trouble: boolean }>('game-closed', async ({ payload }) => {
        await refresh()
        if (!payload.trouble) return
        setCurrent({ id: payload.id, tab: 'diagnostic', at: Date.now() })
        notify(t('Un problème a été repéré pendant la partie : voici le diagnostic.'), true)
      }),
      // Un raccourci a lancé un jeu pendant que l'application était ouverte.
      listen('game-started', () => void refresh()),
      // Le lancement d'un raccourci a échoué : on le refait ici, pour dire pourquoi.
      listen('play-requested', () => void api.takeRequested().then(setRequested)),
    ]
    // Ou dès l'ouverture, si l'échec a eu lieu avant que l'interface soit prête.
    api.takeRequested().then((id) => id && setRequested(id))
    return () => {
      clearInterval(timer)
      stops.forEach((s) => void s.then((f) => f()))
    }
  }, [refresh, notify])

  useEffect(() => {
    window.addEventListener('contextmenu', defaultMenu)
    return () => window.removeEventListener('contextmenu', defaultMenu)
  }, [])

  const openInstance: OpenInstance = (id, tab) => setCurrent({ id, tab })

  async function play(i: Instance) {
    setStarting(i.id)
    try {
      await api.play(i.id)
      if (i.game === 'minecraft') notify(t("Le launcher officiel s'ouvre sur « {0} » : clique sur Jouer. S'il était déjà ouvert, redémarre-le.", i.name))
      else notify(`${t('{0} démarre.', GAMES[i.game].name)} ${i.loader === 'melonloader' ? t('Le premier lancement prend une à deux minutes de plus.') : t('Le premier lancement est un peu plus long.')}`)
    } catch (e) {
      notify(String(e), true)
    }
    await refresh()
    setStarting(null)
  }

  useEffect(() => {
    if (!requested || !state) return
    setRequested(null)
    const i = state.instances.find((x) => x.id === requested)
    if (!i) return notify(t("L'environnement de ce raccourci n'existe plus."), true)
    setCreating(null)
    setImporting(null)
    setCurrent({ id: i.id })
    if (!state.running.includes(i.id)) play(i)
  }, [requested, state])

  async function duplicate(i: Instance) {
    if (copying.current) return
    copying.current = true
    notify(t('Copie de « {0} » en cours. Avec beaucoup de mods, elle prend un moment.', i.name))
    try {
      const copy = await api.duplicate(i.id)
      await refresh()
      setCurrent({ id: copy.id })
      notify(t('« {0} » est prêt', copy.name))
    } catch (e) {
      notify(String(e), true)
    }
    copying.current = false
  }

  async function shortcut(i: Instance) {
    try {
      notify(t('Raccourci « {0} » créé sur le Bureau', await api.shortcut(i.id)))
    } catch (e) {
      notify(String(e), true)
    }
  }

  async function checkUpdate() {
    try {
      const found = await api.newerRelease()
      setRelease(found)
      setSkipped(null)
      if (!found) notify(t('Tu as la dernière version.'))
    } catch (e) {
      notify(String(e), true)
    }
  }

  function create(game?: Game) {
    setTask('create')
    setCreating({ game })
  }

  async function importShare() {
    setTask('create')
    setImporting(await pickShare(notify))
  }

  function showGames() {
    setCreating(null)
    setImporting(null)
    setCurrent(null)
    setSection('games')
  }

  if (fatal) return <p role="alert" className="grid h-full place-content-center p-8 text-center">{t("Mz Launcher n'a pas pu lire ses données.")} {fatal}</p>
  if (!state) return null
  const instance = state.instances.find((i) => i.id === current?.id)
  const actions = { state, starting, onOpen: openInstance, onPlay: play, onDuplicate: duplicate, onShortcut: shortcut, notify }

  return (
    <div className="grid h-full grid-cols-[57px_188px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)]">
      <Rail actions={actions} current={instance} onHome={() => setCurrent(null)} onCreate={create} onCheckUpdate={checkUpdate} />
      {instance ? (
        <InstancePage key={`${instance.id}/${current?.tab ?? ''}/${current?.at ?? ''}`} initial={instance} initialTab={current?.tab} state={state} starting={starting === instance.id} tasks={tasks} setTask={setTask} notify={notify} refresh={refresh} onPlay={play} onDuplicate={duplicate} onShortcut={shortcut} onDeleted={() => setCurrent(null)} />
      ) : (
        <Home actions={actions} section={section} onSection={setSection} onCreate={create} onImport={importShare} refresh={refresh} />
      )}

      {creating && (
        <CreateDialog
          state={state}
          initialGame={creating.game}
          progress={tasks.create}
          onClose={() => setCreating(null)}
          onGames={showGames}
          onCreated={async (i) => {
            await refresh()
            setCreating(null)
            openInstance(i.id)
            if (i.loader === 'fabric' && !i.mods.length) notify(t("L'environnement est prêt, mais Fabric API n'a pas pu être installée. Ajoute-la depuis le catalogue."), true)
          }}
        />
      )}

      {importing && (
        <ImportDialog
          state={state}
          opened={importing}
          progress={tasks.create}
          onClose={() => setImporting(null)}
          onGames={showGames}
          onCreated={async (i, missing, changed) => {
            await refresh()
            setImporting(null)
            openInstance(i.id)
            notify(tn(i.mods.length, '« {1} » est prêt, avec {0} mod', '« {1} » est prêt, avec {0} mods', i.name))
            if (missing.length) notify(tn(missing.length, '{0} mod de ce fichier ne peut plus être installé : {1}', '{0} mods de ce fichier ne peuvent plus être installés : {1}', some(missing)), true)
            if (changed.length) notify(t('Installé dans une autre version que celle du fichier : {0}', some(changed)), true)
          }}
        />
      )}

      {release && release.version !== skipped && (
        <UpdateDialog release={release} current={state.version} playing={state.running.length > 0} progress={tasks.update} setTask={setTask} onSkip={() => setSkipped(release.version)} />
      )}

      <MenuHost />

      <div aria-live="polite" className="pointer-events-none fixed end-4 bottom-4 z-50 flex w-80 flex-col gap-2">
        {toasts.map((toast) => (
          <div key={toast.id} className={`appear pointer-events-auto flex items-start gap-2 rounded border border-line border-s-2 bg-raised py-2 pe-1.5 ps-3 shadow-xl shadow-black/40 ${toast.error ? 'border-s-danger' : 'border-s-ok'}`}>
            <span className="min-w-0 flex-1 py-0.5 break-words select-text">{toast.text}</span>
            <button type="button" aria-label={t('Fermer')} onClick={() => dismiss(toast.id)} className="grid size-6 shrink-0 place-items-center rounded text-soft hover:bg-hover hover:text-ink"><X size={14} /></button>
          </div>
        ))}
      </div>
    </div>
  )
}
