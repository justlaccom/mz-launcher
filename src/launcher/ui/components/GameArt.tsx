import { useState } from 'react'
import { GAMES, type Game } from '../api'

/** Le logo officiel du jeu. Hors ligne, sa première lettre le remplace. */
export function GameLogo({ game, className = '' }: { game: Game; className?: string }) {
  const [failed, setFailed] = useState(false)
  if (failed) return <span aria-hidden="true" className={`grid shrink-0 place-items-center rounded bg-hover font-semibold text-soft ${className}`}>{GAMES[game].name.slice(0, 1)}</span>
  return <img src={GAMES[game].logo} alt="" draggable={false} loading="lazy" onError={() => setFailed(true)} className={`shrink-0 rounded object-contain ${className}`} />
}

/** L'affiche du jeu, ou son logo quand elle manque. */
export function GameCover({ game, className = '' }: { game: Game; className?: string }) {
  const { cover } = GAMES[game]
  const [failed, setFailed] = useState(false)
  return (
    <span aria-hidden="true" className={`grid shrink-0 place-items-center overflow-hidden rounded bg-raised ${className}`}>
      {cover && !failed ? (
        <img src={cover} alt="" draggable={false} loading="lazy" onError={() => setFailed(true)} className="size-full object-cover" />
      ) : (
        <GameLogo game={game} className="size-14" />
      )}
    </span>
  )
}
