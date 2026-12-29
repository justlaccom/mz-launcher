import { House, Plus } from 'lucide-react'
import type { ReactNode } from 'react'
import { detail, type Instance } from '../api'
import { GameArt } from './GameArt'

const initials = (name: string) => {
  const words = name.split(/[\s_-]+/).filter(Boolean)
  return (words.length > 1 ? words[0][0] + words[1][0] : name.slice(0, 2)).toUpperCase()
}

type Props = { instances: Instance[]; running: string[]; current: string | null; onHome: () => void; onOpen: (id: string) => void; onCreate: () => void }

export function Rail({ instances, running, current, onHome, onOpen, onCreate }: Props) {
  return (
    <nav aria-label="Environnements" className="flex min-h-0 flex-col items-center gap-2 overflow-y-auto border-r border-line/70 py-2 [scrollbar-width:none]">
      <Tile label="Accueil" active={!current} onClick={onHome}><House size={18} /></Tile>
      {instances.map((i) => (
        <Tile key={i.id} label={`${i.name} (${detail(i)})${running.includes(i.id) ? ', en cours de jeu' : ''}`} active={current === i.id} onClick={() => onOpen(i.id)}>
          <GameArt icon game={i.game} className="absolute inset-0 size-full rounded-[5px]" />
          <span className="absolute inset-x-0 bottom-0 rounded-b-[5px] bg-black/75 text-center text-[10px] leading-4 font-semibold">{initials(i.name)}</span>
          {running.includes(i.id) && <span className="absolute -top-1 -right-1 size-3 rounded-full border-2 border-ground bg-[#4cc27e]" />}
        </Tile>
      ))}
      <Tile label="Nouvel environnement" onClick={onCreate}><Plus size={18} /></Tile>
    </nav>
  )
}

function Tile({ label, active, onClick, children }: { label: string; active?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-current={active ? 'page' : undefined}
      onClick={onClick}
      className={`relative grid size-10 shrink-0 place-items-center rounded-md text-soft ring-offset-2 ring-offset-ground transition-shadow duration-100 hover:text-ink ${active ? 'text-ink ring-2 ring-ink' : 'hover:ring-1 hover:ring-soft'}`}
    >
      {children}
    </button>
  )
}
