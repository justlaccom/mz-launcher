import { useMemo } from 'react'
import { ART, pixelArt, type GameId } from './pixelArt'

type Props = { game: GameId; name: string; detail: string; seed?: string; className?: string }

const NOTCHES = [92, 108, 124, 140, 156]

/** Un environnement, sous la forme d'une cartouche de jeu. L'illustration dépend de `seed`. */
export function Cartridge({ game, name, detail, seed, className = '' }: Props) {
  const pixels = useMemo(() => pixelArt(game, seed ?? name), [game, seed, name])
  return (
    <div className={`@container relative aspect-[240/264] select-none ${className}`}>
      <svg viewBox="0 0 240 264" className="absolute inset-0 size-full" aria-hidden="true">
        <path d="M16 2h208a14 14 0 0 1 14 14v232a8 8 0 0 1-8 8h-24v6H34v-6H10a8 8 0 0 1-8-8V16A14 14 0 0 1 16 2Z" fill="#8f8aa3" />
        <path d="M16 2h208a14 14 0 0 1 14 14v226a8 8 0 0 1-8 8H10a8 8 0 0 1-8-8V16A14 14 0 0 1 16 2Z" fill="#b9b5c8" />
        <path d="M16 2h208a14 14 0 0 1 14 14v3a14 14 0 0 0-14-14H16A14 14 0 0 0 2 19v-3A14 14 0 0 1 16 2Z" fill="#dcd9e6" />
        {NOTCHES.map((y) => (
          <g key={y} fill="#8f8aa3">
            <rect x="2" y={y} width="14" height="7" />
            <rect x="224" y={y} width="14" height="7" />
          </g>
        ))}
        <rect x="24" y="20" width="192" height="196" rx="9" fill="#8f8aa3" />
        <path d="M108 226h24l-12 13z" fill="#8f8aa3" />
      </svg>
      <div className="absolute inset-x-[11.2%] top-[9%] flex h-[71.5%] flex-col overflow-hidden rounded-[4cqw] bg-[#f3f1f8] text-[#241e42]">
        <svg viewBox={`0 0 ${ART.width} ${ART.height}`} shapeRendering="crispEdges" className="w-full shrink-0" aria-hidden="true">
          {pixels.map((p, i) => (
            <rect key={i} x={p.x} y={p.y} width={p.w} height={p.h} fill={p.fill} />
          ))}
        </svg>
        <div className="flex min-h-0 flex-1 flex-col justify-between px-[5cqw] py-[3.2cqw]">
          <p className="line-clamp-2 font-display text-[8cqw] leading-[1.12] text-balance [overflow-wrap:anywhere]">{name}</p>
          <p className="truncate text-[4.7cqw] font-medium text-[#544d70]">{detail}</p>
        </div>
      </div>
    </div>
  )
}
