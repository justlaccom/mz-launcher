import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { FilePlus2, History as Back, Package, Play, RefreshCw, Search, Settings2, Stethoscope } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { api, detail, plural, some, type AppState, type InstalledMod, type Instance, type Kind, type Progress } from '../api'
import type { Tab } from '../menu'
import { Catalog } from './Catalog'
import { Diagnostic } from './Diagnostic'
import { History } from './History'
import { Installed } from './Installed'
import { InstanceSettings } from './InstanceSettings'
import { Button, LinkButton, Notice } from './kit'
import { Page, type Section } from './Page'

type Props = {
  initial: Instance
  initialTab?: Tab
  state: AppState
  starting: boolean
  tasks: Record<string, Progress | undefined>
  setTask: (task: string, p?: Progress) => void
  notify: (text: string, error?: boolean) => void
  refresh: () => Promise<void>
  onPlay: (i: Instance) => void
  onDuplicate: (i: Instance) => void
  onShortcut: (i: Instance) => void
  onDeleted: () => void
}

export function InstancePage({ initial, initialTab, state, starting, tasks, setTask, notify, refresh, onPlay, onDuplicate, onShortcut, onDeleted }: Props) {
  const [instance, setInstance] = useState(initial)
  const [tab, setTab] = useState<Tab>(initialTab ?? (initial.mods.length ? 'mods' : 'catalog'))
  const [updates, setUpdates] = useState<Record<string, string>>({})
  const [dropping, setDropping] = useState(false)
  const { id, mods } = instance
  const running = state.running.includes(id)
  const locked = running || starting
  // Le même mod peut s'installer dans deux environnements à la fois : la tâche porte donc les deux noms.
  const taskId = (key: string) => `${id}/${key}`
  const taskOf = (key: string) => tasks[taskId(key)]

  const reload = useCallback(async () => {
    try {
      setInstance(await api.open(id))
    } catch (e) {
      notify(String(e), true)
    }
    refresh()
  }, [id, notify, refresh])

  useEffect(() => {
    reload()
    // Hors ligne, l'absence de vérification des mises à jour ne doit pas gêner.
    api.updates(id).then((list) => setUpdates(Object.fromEntries(list.map((u) => [u.key, u.version])))).catch(() => {})
  }, [id, reload])

  const importFiles = useCallback(async (paths: string[]) => {
    if (!paths.length) return
    try {
      const names = await api.importFiles(id, paths)
      notify(`${names.join(', ')} ajouté`)
      setTab('mods')
    } catch (e) {
      notify(String(e), true)
    }
    reload()
  }, [id, notify, reload])

  // L'abonnement au glisser-déposer reste unique ; il lit toujours la dernière fonction.
  const onDrop = useRef(importFiles)
  onDrop.current = importFiles
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDropping(payload.type === 'enter' || payload.type === 'over')
      if (payload.type === 'drop') onDrop.current(payload.paths)
    })
    return () => void stop.then((f) => f())
  }, [])

  async function install(item: { key: string; name: string }, kind: Kind, verb = 'installé', checkpoint = true) {
    const task = taskId(item.key)
    setTask(task, { task, label: item.name, ratio: null })
    try {
      const { names, missing } = await api.install(id, item.key, kind, task, checkpoint)
      const extra = names.length - 1
      notify(extra ? `${item.name} ${verb}, avec ${plural(extra, 'dépendance')}` : `${item.name} ${verb}`)
      if (missing.length) notify(`Thunderstore ne propose plus ${plural(missing.length, 'mod')} de ce pack : ${some(missing)}. Le reste est installé.`, true)
      setUpdates(({ [item.key]: _, ...rest }) => rest)
    } catch (e) {
      notify(String(e), true)
    }
    setTask(task)
    await reload()
  }

  async function update(list: InstalledMod[]) {
    // Un seul retour en arrière pour tout le lot.
    for (const [i, m] of list.entries()) await install(m, m.kind, 'mis à jour', i === 0)
  }

  async function toggle(m: InstalledMod, enabled: boolean) {
    try {
      setInstance(await api.setEnabled(id, m.key, enabled))
    } catch (e) {
      notify(String(e), true)
    }
  }

  async function removeMod(m: InstalledMod) {
    try {
      const names = await api.removeMod(id, m.key)
      notify(names.length > 1 ? `${m.name} retiré, avec ${plural(names.length - 1, 'dépendance')}` : `${m.name} retiré`)
    } catch (e) {
      notify(String(e), true)
    }
    reload()
  }

  async function pickFiles() {
    const extensions = instance.game === 'minecraft' ? ['jar', 'zip'] : ['zip', 'dll']
    const paths = await open({ multiple: true, filters: [{ name: 'Mods', extensions }] })
    if (paths) importFiles(paths)
  }

  const noLauncher = instance.game === 'minecraft' && !state.minecraft_launcher
  const outdated = mods.filter((m) => updates[m.key])
  const updating = outdated.some((m) => taskOf(m.key))

  const sections: Section<Tab>[] = [
    { id: 'mods', label: 'Mods', icon: Package, count: mods.length },
    { id: 'catalog', label: 'Catalogue', icon: Search },
    { id: 'history', label: 'Historique', icon: Back },
    { id: 'diagnostic', label: 'Diagnostic', icon: Stethoscope },
    { id: 'settings', label: 'Paramètres', icon: Settings2 },
  ]
  const source = instance.game === 'minecraft' ? 'Modrinth' : 'Thunderstore'
  const titles: Record<Tab, [string, string]> = {
    mods: ['Mods', detail(instance)],
    catalog: ['Catalogue', `Le contenu de ${source} compatible avec cet environnement.`],
    history: ['Historique', 'La liste des mods avant chaque changement. Les réglages des mods ne changent pas.'],
    diagnostic: ['Pourquoi ça plante', 'Ce que dit le journal de la dernière partie.'],
    settings: ['Paramètres', detail(instance)],
  }

  return (
    <Page
      heading={instance.name}
      sections={sections}
      current={tab}
      onSelect={setTab}
      title={titles[tab][0]}
      subtitle={titles[tab][1]}
      footer={
        <>
          {noLauncher && (
            <p className="mb-3 px-1 text-soft">
              Il faut le launcher officiel de Minecraft pour jouer. <LinkButton onClick={() => openUrl('https://www.minecraft.net/fr-fr/download')}>Le télécharger</LinkButton>
            </p>
          )}
          <Button look="primary" onClick={() => onPlay(instance)} disabled={locked || noLauncher} className="!h-10 w-full text-sm">
            <Play size={14} fill="currentColor" /> {running ? 'En cours de jeu' : starting ? 'Démarrage' : 'Jouer'}
          </Button>
        </>
      }
      actions={
        tab === 'mods' && mods.length > 0 && (
          <div className="flex gap-2">
            {outdated.length > 0 && (
              <Button onClick={() => update(outdated)} disabled={locked || updating}>
                <RefreshCw size={14} className="text-warn" /> {updating ? 'Mise à jour en cours' : `Tout mettre à jour (${outdated.length})`}
              </Button>
            )}
            <Button onClick={pickFiles} disabled={locked}><FilePlus2 size={14} /> Ajouter un fichier</Button>
          </div>
        )
      }
    >
      {running && tab !== 'settings' && <Notice className="mx-5 mt-4">Ferme le jeu pour modifier les mods de cet environnement.</Notice>}
      {tab === 'mods' && <Installed instance={instance} updates={updates} taskOf={taskOf} locked={locked} onUpdate={(m) => update([m])} onToggle={toggle} onRemove={removeMod} onImport={pickFiles} onCatalog={() => setTab('catalog')} />}
      {tab === 'catalog' && <Catalog instance={instance} taskOf={taskOf} locked={locked} onInstall={install} />}
      {tab === 'history' && <History instance={instance} locked={locked} notify={notify} onRestored={(i) => { setInstance(i); setUpdates({}); reload() }} />}
      {tab === 'diagnostic' && <Diagnostic instance={instance} running={running} notify={notify} onToggle={toggle} onHistory={() => setTab('history')} />}
      {tab === 'settings' && <InstanceSettings instance={instance} locked={locked} notify={notify} onRenamed={reload} onDuplicate={() => onDuplicate(instance)} onShortcut={() => onShortcut(instance)} onDeleted={() => { refresh(); onDeleted() }} />}
      {dropping && <div className="absolute inset-2 z-30 grid place-content-center rounded border-2 border-dashed border-accent bg-panel/95 text-base font-semibold">Dépose tes mods ici</div>}
    </Page>
  )
}
