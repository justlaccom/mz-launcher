import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { Boxes, Download, Gamepad2, Info, Play, Plus } from 'lucide-react'
import { useState, type ReactNode } from 'react'
import { api, GAMES, isReady, LOADERS, matches, sortedGames, type AppState, type Game } from '../api'
import { t, tn } from '../i18n'
import { cannotPlay, instanceMenu, type InstanceActions } from '../menu'
import { GameCover, GameLogo } from './GameArt'
import { Button, LinkButton, Notice, SearchField, Table, td, th } from './kit'
import { Page, type Section } from './Page'

const REPO = 'https://github.com/justlaccom/mz-launcher'

export type HomeSection = 'environments' | 'games' | 'about'
const sections = (): Section<HomeSection>[] => [
  { id: 'environments', label: t('Environnements'), icon: Boxes },
  { id: 'games', label: t('Jeux'), icon: Gamepad2 },
  { id: 'about', label: t('À propos'), icon: Info },
]
/** Les pages de minecraft.net suivent la langue quand elle y est. */
const download = () => `https://www.minecraft.net/${document.documentElement.lang === 'fr-FR' ? 'fr-fr' : 'en-us'}/download`

type Props = {
  actions: InstanceActions
  section: HomeSection
  onSection: (s: HomeSection) => void
  onCreate: (game?: Game) => void
  onImport: () => void
  refresh: () => Promise<void>
}

export function Home({ actions, section, onSection, onCreate, onImport, refresh }: Props) {
  const { state } = actions
  const page = {
    heading: 'Mz Launcher',
    sections: sections(),
    current: section,
    onSelect: onSection,
  }
  if (section === 'games')
    return (
      <Page {...page} title={t('Jeux')} subtitle={t('Les jeux pris en charge et leur emplacement sur ce PC.')} actions={<Button onClick={() => openUrl(`${REPO}/issues/new`)}>{t('Proposer un jeu')}</Button>}>
        <Games state={state} onCreate={onCreate} refresh={refresh} />
      </Page>
    )
  if (section === 'about')
    return (
      <Page {...page} title={t('À propos')} subtitle={t('Version {0}', state.version)}>
        <div className="max-w-xl space-y-4 p-5 text-soft">
          <p>{t("Mz Launcher est un logiciel libre, sous licence MIT. C'est un projet indépendant, sans lien avec les éditeurs des jeux, Valve, Thunderstore ou Modrinth.")}</p>
          <div className="flex gap-5">
            <LinkButton onClick={() => openUrl(REPO)}>{t('Code source')}</LinkButton>
            <LinkButton onClick={() => openUrl(`${REPO}/issues`)}>{t('Signaler un problème')}</LinkButton>
          </div>
          <label className="flex items-start gap-3 border-t border-line pt-4">
            <input type="checkbox" className="mt-1 size-4 shrink-0 accent-ink" checked={state.stats} onChange={(e) => api.setStats(e.target.checked).then(refresh).catch((err) => actions.notify(String(err), true))} />
            <span>
              <span className="block font-medium text-ink">{t('Compter les lancements')}</span>
              {t("À chaque ouverture, la version de Mz Launcher et ton système sont envoyés à stats.laccom.net, sans identifiant ni cookie. L'adresse IP n'est pas enregistrée.")}
            </span>
          </label>
        </div>
      </Page>
    )
  return (
    <Page
      {...page}
      title={t('Environnements')}
      subtitle={t("Chaque environnement a son chargeur et ses mods. Le jeu d'origine n'est jamais modifié.")}
      actions={
        <div className="flex gap-2">
          <Button onClick={onImport} title={t('Ouvrir un environnement partagé par un ami')}><Download size={14} /> {t('Importer')}</Button>
          <Button look="primary" onClick={() => onCreate()}><Plus size={15} /> {t('Nouvel environnement')}</Button>
        </div>
      }
    >
      <Environments {...actions} />
    </Page>
  )
}

function Environments(actions: InstanceActions) {
  const { state, starting, onOpen, onPlay } = actions
  if (!state.instances.length)
    return <p className="m-auto max-w-sm pb-16 text-center text-soft">{t("Aucun environnement pour l'instant. Crées-en un : le chargeur de mods s'installe tout seul, il ne te reste qu'à choisir tes mods. Un ami t'a envoyé le sien ? Ouvre son fichier avec « Importer ».")}</p>
  return (
    <Table
      head={
        <tr>
          <th className={`${th} w-[72px]`}><span className="sr-only">Logo</span></th>
          <th className={th}>{t('Nom')}</th>
          <th className={th}>{t('Jeu')}</th>
          <th className={th}>{t('Chargeur')}</th>
          <th className={`${th} text-end`}>{t('Mods')}</th>
          <th className={`${th} w-32`}><span className="sr-only">{t('Actions')}</span></th>
        </tr>
      }
    >
      {state.instances.map((i) => {
        const running = state.running.includes(i.id)
        const noLauncher = i.game === 'minecraft' && !state.minecraft_launcher
        return (
          <tr key={i.id} onContextMenu={(e) => instanceMenu(e, i, actions)} className="relative transition-colors duration-100 hover:bg-raised/60">
            <td className={`${td} ps-5`}><GameLogo game={i.game} className="size-9" /></td>
            <td className={`${td} font-semibold`}>
              <button type="button" onClick={() => onOpen(i.id)} className="block max-w-72 truncate after:absolute after:inset-0">{i.name}</button>
            </td>
            <td className={`${td} text-soft`}>{GAMES[i.game].name} {i.game_version}</td>
            <td className={`${td} text-soft`}>{LOADERS[i.loader]} {i.loader_version}</td>
            <td className={`${td} text-end text-soft tabular-nums`}>{i.mods.length}</td>
            <td className={`${td} pe-5 text-end`}>
              <Button className="relative z-10" onClick={() => onPlay(i)} disabled={cannotPlay(i, actions)} title={noLauncher ? t('Il faut le launcher officiel de Minecraft.') : undefined}>
                <Play size={13} fill="currentColor" /> {running ? t('En cours') : starting === i.id ? t('Démarrage') : t('Jouer')}
              </Button>
            </td>
          </tr>
        )
      })}
    </Table>
  )
}

type GamesProps = Pick<Props, 'onCreate' | 'refresh'> & { state: AppState }

function Games({ state, onCreate, refresh }: GamesProps) {
  const [query, setQuery] = useState('')
  const found = sortedGames(state).filter((g) => matches(g, query))
  // Un jeu désinstallé reste en haut tant qu'il a un environnement : il faut pouvoir indiquer son dossier.
  const here = found.filter((g) => g === 'minecraft' || isReady(state, g) || state.instances.some((i) => i.game === g))
  const others = found.filter((g) => !here.includes(g))
  const title = 'px-5 pt-5 pb-1 font-semibold'
  return (
    <>
      <div className="border-b border-line px-5 py-3">
        <SearchField placeholder={t('Chercher un jeu')} value={query} onChange={setQuery} />
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {here.map((g) => (GAMES[g].steam ? <SteamGame key={g} game={g} state={state} onCreate={onCreate} refresh={refresh} /> : <Minecraft key={g} state={state} onCreate={onCreate} />))}
        {others.length > 0 && (
          <section aria-label={t('Autres jeux')} className="pb-5">
            <h2 className={title}>{tn(others.length, '{0} autre jeu pris en charge', '{0} autres jeux pris en charge')}</h2>
            <p className="px-5 text-soft">{t('Ils apparaissent en haut dès que Steam les a installés. Si le tien est ailleurs, indique son dossier.')}</p>
            <ul className="mt-3 grid grid-cols-[repeat(auto-fill,minmax(19rem,1fr))] gap-x-2 px-3">
              {others.map((g) => <OtherGame key={g} game={g} refresh={refresh} />)}
            </ul>
          </section>
        )}
        {!found.length && <p className="p-10 text-center text-soft">{t('Aucun jeu ne correspond.')} <LinkButton onClick={() => openUrl(`${REPO}/issues/new`)}>{t('Le proposer sur GitHub')}</LinkButton></p>}
      </div>
    </>
  )
}

/** Enregistre le dossier d'un jeu, choisi à la main ou retrouvé par Steam. */
function useGameDir(game: Game, refresh: () => Promise<void>) {
  const [error, setError] = useState('')
  async function change(to: string | null) {
    try {
      await api.setGameDir(game, to)
      setError('')
      await refresh()
    } catch (e) {
      setError(String(e))
    }
  }
  async function choose() {
    const to = await open({ directory: true })
    if (to) await change(to)
  }
  return { error, choose, detect: () => change(null) }
}

function OtherGame({ game, refresh }: { game: Game; refresh: () => Promise<void> }) {
  const { error, choose } = useGameDir(game, refresh)
  return (
    <li className="rounded px-2 py-1.5 transition-colors duration-100 hover:bg-raised/60">
      <div className="flex items-center gap-3">
        <GameLogo game={game} className="size-8" />
        <span className="min-w-0 flex-1 leading-tight">{GAMES[game].name}</span>
        <Button look="quiet" onClick={choose} aria-label={`${t('Choisir son dossier')} : ${GAMES[game].name}`}>{t('Choisir son dossier')}</Button>
      </div>
      {error && <p role="alert" className="mt-1 text-alert">{error}</p>}
    </li>
  )
}

function GameRow({ game, summary, children }: { game: Game; summary: string; children: ReactNode }) {
  return (
    <section className="flex gap-5 border-b border-line p-5">
      <GameCover game={game} className="h-[120px] w-[90px]" />
      <div className="min-w-0 flex-1">
        <h2 className="text-base font-semibold">{GAMES[game].name}</h2>
        <p className="mt-0.5 text-soft">{summary}</p>
        {children}
      </div>
    </section>
  )
}

function SteamGame({ game, state, onCreate, refresh }: GamesProps & { game: Game }) {
  const { error, choose, detect } = useGameDir(game, refresh)
  const { exe, loader, tested } = GAMES[game].steam!
  const dir = state.game_dirs[game]
  return (
    <GameRow game={game} summary={t('Chargeur {0}, mods de Thunderstore.', LOADERS[loader])}>
      <p className="mt-2.5 break-all select-text">{dir ? <bdi dir="ltr">{dir.replaceAll('/', '\\')}</bdi> : t("Introuvable dans tes bibliothèques Steam. S'il est installé ailleurs, choisis le dossier qui contient « {0} ».", exe)}</p>
      {!dir && state.instances.some((i) => i.game === game) && <Notice className="mt-2.5">{t('Tes environnements {0} ne pourront pas démarrer tant que le jeu est introuvable.', GAMES[game].name)}</Notice>}
      {dir && !tested && <p className="mt-1 text-soft">{t("Installation des mods vérifiée, mais nous n'avons pas pu lancer ce jeu nous-mêmes.")} <LinkButton onClick={() => openUrl(`${REPO}/issues`)}>{t('Signaler un problème')}</LinkButton></p>}
      {error && <p role="alert" className="mt-2 text-alert">{error}</p>}
      <div className="mt-3 flex flex-wrap gap-2">
        {dir && <Button look="primary" onClick={() => onCreate(game)}>{t('Créer un environnement')}</Button>}
        <Button onClick={choose}>{t('Choisir un dossier')}</Button>
        <Button look="quiet" onClick={detect}>{t('Détecter avec Steam')}</Button>
      </div>
    </GameRow>
  )
}

function Minecraft({ state, onCreate }: Omit<GamesProps, 'refresh'>) {
  return (
    <GameRow game="minecraft" summary={t('Édition Java. Chargeurs Fabric, NeoForge, Forge et Quilt ; mods, packs de ressources et shaders de Modrinth.')}>
      <p className="mt-2.5">{state.minecraft_launcher ? t('Les parties se lancent depuis le launcher officiel, avec ton compte.') : t('Launcher officiel introuvable. Il est nécessaire pour jouer.')}</p>
      <div className="mt-3 flex flex-wrap gap-2">
        <Button look="primary" onClick={() => onCreate('minecraft')}>{t('Créer un environnement')}</Button>
        {!state.minecraft_launcher && <Button onClick={() => openUrl(download())}>{t('Télécharger le launcher officiel')}</Button>}
      </div>
    </GameRow>
  )
}
