import { useState } from 'react'
import { GAMES, type Game } from '../api'

const STEAM = 'https://shared.steamstatic.com/store_item_assets/steam/apps'

/** L'illustration officielle du jeu quand Steam la fournit, sinon un dessin neutre. `icon` resserre le cadre. */
export function GameArt({ game, icon, className = '' }: { game: Game; icon?: boolean; className?: string }) {
  const { steam, focus } = GAMES[game]
  const [failed, setFailed] = useState(false)
  if (steam && !failed)
    return (
      <span className={`block overflow-hidden bg-raised ${className}`} aria-hidden="true">
        <img
          src={`${STEAM}/${steam}/library_600x900.jpg`}
          alt=""
          draggable={false}
          onError={() => setFailed(true)}
          className="size-full object-cover"
          style={icon ? { transform: 'scale(2.4)', transformOrigin: focus, objectPosition: focus } : undefined}
        />
      </span>
    )
  return (
    <span className={`grid place-items-center bg-[#23301f] ${className}`} aria-hidden="true">
      <svg viewBox="0 0 48 52" className="w-3/5">
        <path d="M24 2 46 14 24 26 2 14Z" fill="#6fae4a" />
        <path d="M2 14 24 26v24L2 38Z" fill="#7a5638" />
        <path d="M46 14 24 26v24l22-12Z" fill="#5d412a" />
        <path d="M2 14 24 26v6L2 20Zm44 0L24 26v6l22-12Z" fill="#558a37" />
      </svg>
    </span>
  )
}
