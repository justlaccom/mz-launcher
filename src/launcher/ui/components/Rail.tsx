import { House, Play, Plus } from 'lucide-react'
import { useRef, type ButtonHTMLAttributes } from 'react'
import { GAMES, isReady, LOADERS, sortedGames, type Game, type Instance } from '../api'
import { CODES } from '../../../shared/languages'
import { LANGUAGES, lang, setLanguage, t, tn } from '../i18n'
import { cannotPlay, dropMenu, instanceMenu, showMenu, type InstanceActions } from '../menu'
import { Flag } from './Flag'
import { GameLogo } from './GameArt'

type Props = {
  actions: InstanceActions
  current: Instance | undefined
  onHome: () => void
  onCreate: (game?: Game) => void
  onCheckUpdate: () => void
}

export function Rail({ actions, current, onHome, onCreate, onCheckUpdate }: Props) {
  const { state } = actions
  // Les jeux de ce PC, et ceux qui ont déjà un environnement même si le jeu n'est plus installé.
  const games = sortedGames(state).filter((g) => isReady(state, g) || state.instances.some((i) => i.game === g))
  return (
    <nav aria-label={t('Jeux')} className="flex min-h-0 flex-col items-center border-e border-line/70">
      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-2 overflow-y-auto py-2 [scrollbar-width:none]">
        <Tile label={t('Accueil')} active={!current} onClick={onHome}><House size={18} /></Tile>
        {games.map((g) => <GameTile key={g} game={g} actions={actions} current={current} onCreate={onCreate} />)}
        <Tile label={t('Nouvel environnement')} onClick={() => onCreate()}><Plus size={18} /></Tile>
      </div>
      <Tile label={`Langue / Language : ${LANGUAGES[lang]}`} aria-haspopup="menu" onClick={(e) => dropMenu(e.currentTarget, CODES.map((code) => ({ text: LANGUAGES[code], lang: code, lead: <Flag lang={code} />, checked: code === lang, run: () => setLanguage(code) })), { label: 'Langue / Language' })}>
        <Flag lang={lang} className="w-6" />
      </Tile>
      <button type="button" onClick={onCheckUpdate} title={t('Chercher une mise à jour')} aria-label={`${t('Version {0}', state.version)}. ${t('Chercher une mise à jour')}`} className="w-full py-2 text-center text-[11px] text-soft tabular-nums hover:text-ink">
        {state.version}
      </button>
    </nav>
  )
}

/** Un jeu, et la liste de ses environnements qui s'ouvre au clic. */
function GameTile({ game, actions, current, onCreate }: Pick<Props, 'actions' | 'current' | 'onCreate'> & { game: Game }) {
  const { state, onOpen, onPlay } = actions
  const menu = useRef<HTMLDivElement>(null)
  const id = `profils-${game}`
  const mine = state.instances.filter((i) => i.game === game)
  const running = mine.some((i) => state.running.includes(i.id))
  const item = 'group flex w-full items-center gap-3 rounded-[5px] px-2.5 py-2 text-start hover:bg-pick hover:text-white focus-visible:-outline-offset-2'

  // Le menu natif gère la fermeture et le clavier ; il reste à le placer à côté de l'icône, vers le haut ou vers le bas.
  function place(e: React.MouseEvent<HTMLButtonElement>) {
    const { top, bottom, left, right } = e.currentTarget.getBoundingClientRect()
    const up = top > window.innerHeight / 2
    // À droite de l'icône, ou à sa gauche quand l'écriture va de droite à gauche.
    const rtl = document.documentElement.dir === 'rtl'
    Object.assign(menu.current!.style, {
      left: rtl ? 'auto' : `${right + 12}px`,
      right: rtl ? `${window.innerWidth - left + 12}px` : 'auto',
      top: up ? 'auto' : `${top}px`,
      bottom: up ? `${window.innerHeight - bottom}px` : 'auto',
      maxHeight: `${(up ? bottom : window.innerHeight - top) - 8}px`,
    })
  }

  return (
    <>
      <Tile label={`${t('{0} : choisir un environnement', GAMES[game].name)}${running ? ` (${t('En cours de jeu')})` : ''}`} active={current?.game === game} popoverTarget={id} onClick={place} onContextMenu={(e) => showMenu(e, [
        ...mine.map((i) => ({ text: t('Jouer à {0}', i.name), icon: Play, run: () => onPlay(i), off: cannotPlay(i, actions) })),
        mine.length > 0 && '-',
        { text: t('Nouvel environnement'), icon: Plus, run: () => onCreate(game) },
      ])}>
        <GameLogo game={game} className="size-9" />
        {running && <Running className="absolute -top-1 -end-1 border-2 border-ground" />}
      </Tile>
      <div ref={menu} id={id} popover="auto" aria-label={GAMES[game].name} className="menu fixed m-0 w-72 overflow-y-auto rounded-lg border border-white/[0.07] bg-menu p-1.5 text-ink shadow-[0_12px_32px_-4px_rgb(0_0_0/0.6)]">
        <p className="px-2.5 pt-1.5 pb-2 font-semibold">{GAMES[game].name}</p>
        {mine.map((i) => (
          <button key={i.id} type="button" popoverTarget={id} popoverTargetAction="hide" onClick={() => onOpen(i.id)} onContextMenu={(e) => instanceMenu(e, i, actions)} aria-current={current?.id === i.id ? 'page' : undefined} className={`${item} ${current?.id === i.id ? 'bg-raised' : ''}`}>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-medium">{i.name}</span>
              <span className="block truncate text-xs text-soft group-hover:text-white/80">{i.game_version && `${i.game_version}, `}{LOADERS[i.loader]}, {tn(i.mods.length, '{0} mod', '{0} mods')}</span>
            </span>
            {state.running.includes(i.id) && <><Running /><span className="sr-only">{t('En cours de jeu')}</span></>}
          </button>
        ))}
        <button type="button" popoverTarget={id} popoverTargetAction="hide" onClick={() => onCreate(game)} className={`${item} text-soft`}>
          <Plus size={15} /> {t('Nouvel environnement')}
        </button>
      </div>
    </>
  )
}

const Running = ({ className = '' }: { className?: string }) => <span aria-hidden="true" className={`size-3 shrink-0 rounded-full bg-[#4cc27e] ${className}`} />

function Tile({ label, active, ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string; active?: boolean }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-current={active ? 'page' : undefined}
      className={`relative grid size-10 shrink-0 place-items-center rounded-md text-soft ring-offset-2 ring-offset-ground transition-shadow duration-100 hover:text-ink ${active ? 'text-ink ring-2 ring-ink' : 'hover:ring-1 hover:ring-soft'}`}
      {...props}
    />
  )
}
