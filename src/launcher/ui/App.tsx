import { listen } from '@tauri-apps/api/event'
import { openUrl } from '@tauri-apps/plugin-opener'
import { Settings, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { api, type AppState, type Progress } from './api'
import { CreateDialog } from './components/CreateDialog'
import { InstancePage } from './components/InstancePage'
import { IconButton } from './components/kit'
import { SettingsDialog } from './components/SettingsDialog'
import { Shelf } from './components/Shelf'

type Toast = { id: number; text: string; error: boolean }
let toastId = 0

export function App() {
  const [state, setState] = useState<AppState | null>(null)
  const [fatal, setFatal] = useState('')
  const [current, setCurrent] = useState<string | null>(null)
  const [dialog, setDialog] = useState<'create' | 'settings' | null>(null)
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

  if (fatal) return <p role="alert" className="grid h-full place-content-center p-8 text-center">Mz Launcher n'a pas pu lire ses données. {fatal}</p>
  if (!state) return null
  const instance = state.instances.find((i) => i.id === current)

  return (
    <div className="h-full">
        {instance ? (
          <InstancePage key={instance.id} initial={instance} state={state} tasks={tasks} setTask={setTask} notify={notify} refresh={refresh} onBack={() => setCurrent(null)} />
        ) : (
          <Shelf instances={state.instances} running={state.running} onOpen={setCurrent} onCreate={() => { setTask('create'); setDialog('create') }}>
            {release && (
              <button type="button" onClick={() => openUrl('https://github.com/justlaccom/mz-launcher/releases/latest')} className="text-sm font-bold text-violet-ink underline">
                Télécharger la version {release}
              </button>
            )}
            <IconButton label="Réglages" onClick={() => setDialog('settings')}><Settings size={20} /></IconButton>
          </Shelf>
        )}

      {dialog === 'create' && (
        <CreateDialog
          state={state}
          progress={tasks.create}
          onClose={() => setDialog(null)}
          onSettings={() => setDialog('settings')}
          onCreated={async (i) => {
            await refresh()
            setDialog(null)
            setCurrent(i.id)
          }}
        />
      )}
      {dialog === 'settings' && <SettingsDialog state={state} onClose={() => setDialog(null)} refresh={refresh} />}

      <div aria-live="polite" className="pointer-events-none fixed inset-x-0 bottom-5 z-50 flex flex-col items-center gap-2 px-6">
        {toasts.map((t) => (
          <div key={t.id} className={`pop pointer-events-auto flex max-w-xl items-start gap-3 rounded-xl py-2.5 pr-2 pl-4 text-sm font-medium text-white shadow-lg ring-1 ring-white/15 ${t.error ? 'bg-[#8c1d43]' : 'bg-[#241e42]'}`}>
            <span className="py-1 select-text">{t.text}</span>
            <button type="button" aria-label="Fermer" onClick={() => dismiss(t.id)} className="grid size-7 shrink-0 place-items-center rounded-md hover:bg-white/15"><X size={15} /></button>
          </div>
        ))}
      </div>
    </div>
  )
}
