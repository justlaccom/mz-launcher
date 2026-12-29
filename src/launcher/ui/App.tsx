import { listen } from '@tauri-apps/api/event'
import { X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { api, type AppState, type Game, type Instance, type Progress } from './api'
import { CreateDialog } from './components/CreateDialog'
import { Home, type HomeSection } from './components/Home'
import { InstancePage } from './components/InstancePage'
import { Rail } from './components/Rail'

type Toast = { id: number; text: string; error: boolean }
let toastId = 0

export function App() {
  const [state, setState] = useState<AppState | null>(null)
  const [fatal, setFatal] = useState('')
  const [current, setCurrent] = useState<string | null>(null)
  const [section, setSection] = useState<HomeSection>('environments')
  const [creating, setCreating] = useState<{ game?: Game } | null>(null)
  const [starting, setStarting] = useState<string | null>(null)
  const [tasks, setTasks] = useState<Record<string, Progress | undefined>>({})
  const [toasts, setToasts] = useState<Toast[]>([])
  const [release, setRelease] = useState<string | null>(null)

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
    setToasts((all) => [...all.slice(-2), { id, text, error }])
    // Une erreur reste affichée jusqu'à ce qu'on la ferme.
    if (!error) setTimeout(() => dismiss(id), 6000)
  }, [dismiss])

  const setTask = useCallback((task: string, p?: Progress) => setTasks((all) => ({ ...all, [task]: p })), [])

  useEffect(() => {
    refresh()
    api.newerRelease().then(setRelease).catch(() => {})
    const stops = [
      // Seules les tâches connues sont suivies : un message tardif ne relance pas une tâche finie.
      listen<Progress>('progress', ({ payload }) => setTasks((all) => (all[payload.task] || payload.task === 'create' ? { ...all, [payload.task]: payload } : all))),
      listen('game-closed', refresh),
    ]
    return () => stops.forEach((s) => void s.then((f) => f()))
  }, [refresh])

  async function play(i: Instance) {
    setStarting(i.id)
    try {
      await api.play(i.id)
      if (i.game === 'minecraft') notify(`Le launcher officiel s'ouvre sur « ${i.name} » : clique sur Jouer. S'il était déjà ouvert, redémarre-le.`)
      else notify('Schedule I démarre. Le premier lancement prend une à deux minutes de plus.')
    } catch (e) {
      notify(String(e), true)
    }
    await refresh()
    setStarting(null)
  }

  function create(game?: Game) {
    setTask('create')
    setCreating({ game })
  }

  if (fatal) return <p role="alert" className="grid h-full place-content-center p-8 text-center">Mz Launcher n'a pas pu lire ses données. {fatal}</p>
  if (!state) return null
  const instance = state.instances.find((i) => i.id === current)

  return (
    <div className="grid h-full grid-cols-[57px_188px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)]">
      <Rail instances={state.instances} running={state.running} current={instance?.id ?? null} onHome={() => setCurrent(null)} onOpen={setCurrent} onCreate={() => create()} />
      {instance ? (
        <InstancePage key={instance.id} initial={instance} state={state} starting={starting === instance.id} tasks={tasks} setTask={setTask} notify={notify} refresh={refresh} onPlay={play} onDeleted={() => setCurrent(null)} />
      ) : (
        <Home state={state} section={section} starting={starting} release={release} onSection={setSection} onOpen={setCurrent} onCreate={create} onPlay={play} refresh={refresh} />
      )}

      {creating && (
        <CreateDialog
          state={state}
          initialGame={creating.game}
          progress={tasks.create}
          onClose={() => setCreating(null)}
          onGames={() => {
            setCreating(null)
            setCurrent(null)
            setSection('games')
          }}
          onCreated={async (i) => {
            await refresh()
            setCreating(null)
            setCurrent(i.id)
          }}
        />
      )}

      <div aria-live="polite" className="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2">
        {toasts.map((t) => (
          <div key={t.id} className={`appear pointer-events-auto flex items-start gap-2 rounded border border-line border-l-2 bg-raised py-2 pr-1.5 pl-3 shadow-xl shadow-black/40 ${t.error ? 'border-l-danger' : 'border-l-ok'}`}>
            <span className="min-w-0 flex-1 py-0.5 break-words select-text">{t.text}</span>
            <button type="button" aria-label="Fermer" onClick={() => dismiss(t.id)} className="grid size-6 shrink-0 place-items-center rounded text-soft hover:bg-hover hover:text-ink"><X size={14} /></button>
          </div>
        ))}
      </div>
    </div>
  )
}
