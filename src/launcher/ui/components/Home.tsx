import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { Boxes, Gamepad2, Info, Play, Plus } from 'lucide-react'
import { useState } from 'react'
import { api, GAMES, LOADERS, type AppState, type Game, type Instance } from '../api'
import { GameArt } from './GameArt'
import { Button, LinkButton, Notice, Table, td, th } from './kit'
import { Page, type Section } from './Page'

const REPO = 'https://github.com/justlaccom/mz-launcher'

export type HomeSection = 'environments' | 'games' | 'about'
const SECTIONS: Section<HomeSection>[] = [
  { id: 'environments', label: 'Environnements', icon: Boxes },
  { id: 'games', label: 'Jeux', icon: Gamepad2 },
  { id: 'about', label: 'À propos', icon: Info },
]

type Props = {
  state: AppState
  section: HomeSection
  starting: string | null
  release: string | null
  onSection: (s: HomeSection) => void
  onOpen: (id: string) => void
  onCreate: (game?: Game) => void
  onPlay: (i: Instance) => void
  refresh: () => Promise<void>
}

export function Home({ state, section, release, onSection, onCreate, ...props }: Props) {
  const page = {
    heading: 'Mz Launcher',
    sections: SECTIONS,
    current: section,
    onSelect: onSection,
    footer: release && <Button className="w-full" onClick={() => openUrl(`${REPO}/releases/latest`)}>Télécharger la {release}</Button>,
  }
  if (section === 'games')
    return (
      <Page {...page} title="Jeux" subtitle="Les jeux pris en charge et leur emplacement sur ce PC." actions={<Button onClick={() => openUrl(`${REPO}/issues/new`)}>Proposer un jeu</Button>}>
        <Games state={state} onCreate={onCreate} refresh={props.refresh} />
      </Page>
    )
  if (section === 'about')
    return (
      <Page {...page} title="À propos" subtitle={`Version ${state.version}`}>
        <div className="max-w-xl space-y-4 p-5 text-soft">
          <p>Mz Launcher est un logiciel libre, sous licence MIT. C'est un projet indépendant, sans lien avec TVGS, Mojang, Microsoft, Valve, Thunderstore ou Modrinth.</p>
          <div className="flex gap-5">
            <LinkButton onClick={() => openUrl(REPO)}>Code source</LinkButton>
            <LinkButton onClick={() => openUrl(`${REPO}/issues`)}>Signaler un problème</LinkButton>
          </div>
        </div>
      </Page>
    )
  return (
    <Page
      {...page}
      title="Environnements"
      subtitle="Chaque environnement a son chargeur et ses mods. Le jeu d'origine n'est jamais modifié."
      actions={<Button look="primary" onClick={() => onCreate()}><Plus size={15} /> Nouvel environnement</Button>}
    >
      <Environments state={state} {...props} />
    </Page>
  )
}

function Environments({ state, starting, onOpen, onPlay }: Pick<Props, 'state' | 'starting' | 'onOpen' | 'onPlay'>) {
  if (!state.instances.length)
    return <p className="m-auto max-w-sm pb-16 text-center text-soft">Aucun environnement pour l'instant. Crées-en un : le chargeur de mods s'installe tout seul, il ne te reste qu'à choisir tes mods.</p>
  return (
    <Table
      head={
        <tr>
          <th className={`${th} w-14`}><span className="sr-only">Illustration</span></th>
          <th className={th}>Nom</th>
          <th className={th}>Jeu</th>
          <th className={th}>Chargeur</th>
          <th className={`${th} text-right`}>Mods</th>
          <th className={`${th} w-32`}><span className="sr-only">Actions</span></th>
        </tr>
      }
    >
      {state.instances.map((i) => {
        const running = state.running.includes(i.id)
        const noLauncher = i.game === 'minecraft' && !state.minecraft_launcher
        return (
          <tr key={i.id} className="relative transition-colors duration-100 hover:bg-raised/60">
            <td className={`${td} pl-5`}><GameArt icon game={i.game} className="size-10 rounded" /></td>
            <td className={`${td} font-semibold`}>
              <button type="button" onClick={() => onOpen(i.id)} className="block max-w-72 truncate after:absolute after:inset-0">{i.name}</button>
            </td>
            <td className={`${td} text-soft`}>{GAMES[i.game].name} {i.game === 'minecraft' && i.game_version}</td>
            <td className={`${td} text-soft`}>{LOADERS[i.loader]} {i.loader_version}</td>
            <td className={`${td} text-right text-soft tabular-nums`}>{i.mods.length}</td>
            <td className={`${td} pr-5 text-right`}>
              <Button className="relative z-10" onClick={() => onPlay(i)} disabled={running || starting === i.id || noLauncher} title={noLauncher ? 'Il faut le launcher officiel de Minecraft.' : undefined}>
                <Play size={13} fill="currentColor" /> {running ? 'En cours' : starting === i.id ? 'Démarrage' : 'Jouer'}
              </Button>
            </td>
          </tr>
        )
      })}
    </Table>
  )
}

function Games({ state, onCreate, refresh }: Pick<Props, 'state' | 'onCreate' | 'refresh'>) {
  const [error, setError] = useState('')
  async function change(dir: string | null) {
    try {
      await api.setScheduleDir(dir)
      setError('')
      await refresh()
    } catch (e) {
      setError(String(e))
    }
  }
  const row = 'flex gap-5 border-b border-line p-5'
  const art = 'h-36 w-24 shrink-0 rounded'
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <section className={row}>
        <GameArt game="schedule1" className={art} />
        <div className="min-w-0 flex-1">
          <h2 className="text-base font-semibold">Schedule I</h2>
          <p className="mt-0.5 text-soft">Chargeur MelonLoader, mods de Thunderstore.</p>
          <p className="mt-3 break-all select-text">{state.schedule_dir?.replaceAll('/', '\\') ?? 'Introuvable dans tes bibliothèques Steam. Choisis le dossier qui contient « Schedule I.exe ».'}</p>
          {error && <p role="alert" className="mt-2 text-alert">{error}</p>}
          <div className="mt-4 flex flex-wrap gap-2">
            <Button look={state.schedule_dir ? 'primary' : 'plain'} disabled={!state.schedule_dir} onClick={() => onCreate('schedule1')}>Créer un environnement</Button>
            <Button onClick={async () => { const dir = await open({ directory: true }); if (dir) change(dir) }}>Choisir un dossier</Button>
            <Button look="quiet" onClick={() => change(null)}>Détecter avec Steam</Button>
          </div>
        </div>
      </section>
      <section className={row}>
        <GameArt game="minecraft" className={art} />
        <div className="min-w-0 flex-1">
          <h2 className="text-base font-semibold">Minecraft Java</h2>
          <p className="mt-0.5 text-soft">Chargeurs Fabric, NeoForge, Forge et Quilt, mods, packs de ressources et shaders de Modrinth.</p>
          <p className="mt-3">{state.minecraft_launcher ? 'Les parties se lancent depuis le launcher officiel, avec ton compte.' : 'Launcher officiel introuvable. Il est nécessaire pour jouer.'}</p>
          <div className="mt-4 flex flex-wrap gap-2">
            <Button look="primary" onClick={() => onCreate('minecraft')}>Créer un environnement</Button>
            {!state.minecraft_launcher && <Button onClick={() => openUrl('https://www.minecraft.net/fr-fr/download')}>Télécharger le launcher officiel</Button>}
          </div>
        </div>
      </section>
      {!state.schedule_dir && state.instances.some((i) => i.game === 'schedule1') && <Notice className="m-5">Tes environnements Schedule I ne pourront pas démarrer tant que le jeu est introuvable.</Notice>}
    </div>
  )
}
