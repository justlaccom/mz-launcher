import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { FilePlus2, Package, Play, RefreshCw, Search, Settings2, Stethoscope } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { api, detail, some, type AppState, type InstalledMod, type Instance, type Kind, type Progress } from '../api'
import { say, t, tn } from '../i18n'
import type { Tab } from '../menu'
import { Catalog } from './Catalog'
import { Diagnostic } from './Diagnostic'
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
      const { names, notes } = await api.importFiles(id, paths)
      notify(t('Ajouté : {0}', names.join(', ')))
      notes.forEach((note) => notify(say(note), true))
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

  async function install(item: { key: string; name: string }, kind: Kind, update = false, version?: string) {
    const task = taskId(item.key)
    setTask(task, { task, label: item.name, ratio: null })
    try {
      const { names, missing, notes } = await api.install(id, item.key, kind, task, version)
      const extra = names.length - 1
      const done = update ? t('{0} mis à jour', item.name) : t('{0} installé', item.name)
      notify(extra ? `${done}, ${tn(extra, 'avec {0} dépendance', 'avec {0} dépendances')}` : done)
      if (missing.length) notify(tn(missing.length, 'Thunderstore ne propose plus {0} mod de ce pack : {1}. Le reste est installé.', 'Thunderstore ne propose plus {0} mods de ce pack : {1}. Le reste est installé.', some(missing)), true)
      notes.forEach((note) => notify(say(note), true))
      setUpdates(({ [item.key]: _, ...rest }) => rest)
    } catch (e) {
      notify(String(e), true)
    }
    setTask(task)
    await reload()
  }

  async function update(list: InstalledMod[]) {
    for (const m of list) await install(m, m.kind, true)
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
      const done = t('{0} retiré', m.name)
      notify(names.length > 1 ? `${done}, ${tn(names.length - 1, 'avec {0} dépendance', 'avec {0} dépendances')}` : done)
    } catch (e) {
      notify(String(e), true)
    }
    reload()
  }

  async function pickFiles() {
    const extensions = instance.game === 'minecraft' ? ['jar', 'zip'] : ['zip', '7z', 'rar', 'dll']
    const paths = await open({ multiple: true, filters: [{ name: 'Mods', extensions }] })
    if (paths) importFiles(paths)
  }

  const noLauncher = instance.game === 'minecraft' && !state.minecraft_launcher
  const outdated = mods.filter((m) => updates[m.key])
  const updating = outdated.some((m) => taskOf(m.key))

  const sections: Section<Tab>[] = [
    { id: 'mods', label: t('Mods'), icon: Package, count: mods.length },
    { id: 'catalog', label: t('Catalogue'), icon: Search },
    { id: 'diagnostic', label: t('Diagnostic'), icon: Stethoscope },
    { id: 'settings', label: t('Paramètres'), icon: Settings2 },
  ]
  const titles: Record<Tab, [string, string]> = {
    mods: [t('Mods'), detail(instance)],
    catalog: [t('Catalogue'), t('Les mods pour cet environnement, source par source.')],
    diagnostic: [t('Pourquoi ça plante'), t('Ce que dit le journal de la dernière partie.')],
    settings: [t('Paramètres'), detail(instance)],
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
              {t('Il faut le launcher officiel de Minecraft.')} <LinkButton onClick={() => openUrl('https://www.minecraft.net/download')}>{t('Le télécharger')}</LinkButton>
            </p>
          )}
          <Button look="primary" onClick={() => onPlay(instance)} disabled={locked || noLauncher} className="!h-10 w-full text-sm">
            <Play size={14} fill="currentColor" /> {running ? t('En cours de jeu') : starting ? t('Démarrage') : t('Jouer')}
          </Button>
        </>
      }
      actions={
        tab === 'mods' && mods.length > 0 && (
          <div className="flex gap-2">
            {outdated.length > 0 && (
              <Button onClick={() => update(outdated)} disabled={locked || updating}>
                <RefreshCw size={14} className="text-warn" /> {updating ? t('Mise à jour en cours') : t('Tout mettre à jour ({0})', outdated.length)}
              </Button>
            )}
            <Button onClick={pickFiles} disabled={locked}><FilePlus2 size={14} /> {t('Ajouter un fichier')}</Button>
          </div>
        )
      }
    >
      {running && tab !== 'settings' && <Notice className="mx-5 mt-4">{t('Ferme le jeu pour modifier les mods de cet environnement.')}</Notice>}
      {tab === 'mods' && <Installed instance={instance} updates={updates} taskOf={taskOf} locked={locked} onUpdate={(m) => update([m])} onToggle={toggle} onRemove={removeMod} onImport={pickFiles} onCatalog={() => setTab('catalog')} onVersion={(m, version) => install(m, m.kind, false, version)} />}
      {tab === 'catalog' && <Catalog instance={instance} taskOf={taskOf} locked={locked} notify={notify} onImport={pickFiles} onInstall={(item, kind, version) => install(item, kind, false, version)} />}
      {tab === 'diagnostic' && <Diagnostic instance={instance} running={running} notify={notify} onToggle={toggle} />}
      {tab === 'settings' && <InstanceSettings instance={instance} locked={locked} notify={notify} onRenamed={reload} onDuplicate={() => onDuplicate(instance)} onShortcut={() => onShortcut(instance)} onDeleted={() => { refresh(); onDeleted() }} />}
      {dropping && <div className="absolute inset-2 z-30 grid place-content-center rounded border-2 border-dashed border-accent bg-panel/95 text-base font-semibold">{t('Dépose tes mods ici')}</div>}
    </Page>
  )
}
