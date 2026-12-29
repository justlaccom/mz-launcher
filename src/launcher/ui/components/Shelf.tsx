import { Cartridge } from '@shared/Cartridge'
import { Plus } from 'lucide-react'
import type { ReactNode } from 'react'
import { detail, plural, type Instance } from '../api'

export function Shelf({ instances, running, onOpen, onCreate, children }: { instances: Instance[]; running: string[]; onOpen: (id: string) => void; onCreate: () => void; children: ReactNode }) {
  return (
    <main className="h-full overflow-y-auto px-8 pt-7 pb-12">
      <div className="flex items-center gap-4">
        <h1 className="mr-auto font-display text-3xl">Mes environnements</h1>
        {children}
      </div>
      {instances.length === 0 && (
        <p className="mt-2 max-w-lg text-soft">
          Un environnement réunit un jeu, son chargeur de mods et tes mods. Tu peux en avoir autant que tu veux : ils ne se mélangent jamais, et ton jeu d'origine reste intact.
        </p>
      )}
      <ul className="mt-6 grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-x-6 gap-y-8">
        {instances.map((i) => (
          <li key={i.id}>
            <button type="button" onClick={() => onOpen(i.id)} className="group block w-full rounded-2xl text-left">
              <Cartridge game={i.game} name={i.name} detail={detail(i)} seed={i.id} className="transition-transform duration-200 ease-slot group-hover:-translate-y-1.5" />
              <span className="mt-2 block text-center text-sm font-medium text-soft">{running.includes(i.id) ? 'En cours de jeu' : i.mods.length ? plural(i.mods.length, 'mod') : 'Aucun mod'}</span>
            </button>
          </li>
        ))}
        <li>
          <button
            type="button"
            onClick={onCreate}
            className="grid aspect-[240/264] w-full place-content-center justify-items-center gap-3 rounded-2xl border-[3px] border-dashed border-edge text-soft transition-colors hover:border-violet hover:text-violet-ink"
          >
            <Plus size={36} strokeWidth={2.5} />
            <span className="font-bold">Nouvel environnement</span>
          </button>
        </li>
      </ul>
    </main>
  )
}
