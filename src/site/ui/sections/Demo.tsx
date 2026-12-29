import { Boxes, Download, Link2, Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { Mod } from '../games'
import { ModIcon, Title, wrap } from '../kit'

/** De vrais mods de R.E.P.O. et ce dont ils ont besoin. */
const CHOICES: { name: Mod; about: string; needs: Mod[] }[] = [
  { name: 'MoreUpgrades', about: 'De nouvelles améliorations à acheter', needs: ['KeybindLib', 'REPOLib', 'TextUpgradesUIScale'] },
  { name: 'MoreHead', about: 'Des accessoires pour ton robot', needs: ['MenuLib'] },
  { name: 'REPOConfig', about: 'Les réglages des mods, dans le jeu', needs: ['MenuLib'] },
]
const ALL: Mod[] = ['KeybindLib', 'MenuLib', 'MoreHead', 'MoreUpgrades', 'REPOConfig', 'REPOLib', 'TextUpgradesUIScale']

export function Demo() {
  const [chosen, setChosen] = useState<string[]>([])
  const [loading, setLoading] = useState<string[]>([])
  const wanted = CHOICES.filter((c) => chosen.includes(c.name))
  const users = (name: Mod) => wanted.filter((c) => c.needs.includes(name)).map((c) => c.name)
  const count = ALL.filter((name) => chosen.includes(name) || users(name).length).length

  function toggle(name: string) {
    if (chosen.includes(name)) return setChosen((all) => all.filter((n) => n !== name))
    setLoading((all) => [...all, name])
    setTimeout(() => {
      setLoading((all) => all.filter((n) => n !== name))
      setChosen((all) => [...all, name])
    }, 700)
  }

  return (
    <section className={`${wrap} pt-32 sm:pt-44`}>
      <div className="flex flex-wrap items-end justify-between gap-x-12 gap-y-4">
        <Title className="max-w-[15ch]">Installe un mod, juste ici</Title>
        <p className="max-w-[44ch] text-lg text-soft">Les bibliothèques arrivent toutes seules, et repartent quand plus aucun mod n'en a besoin. L'application fait pareil.</p>
      </div>
      <div className="mt-12 grid overflow-hidden rounded-lg border border-line bg-panel md:grid-cols-2">
        <ul aria-label="Catalogue d'essai" className="border-line max-md:border-b md:border-r">
          {CHOICES.map(({ name, about }) => {
            const [on, busy] = [chosen.includes(name), loading.includes(name)]
            return (
              <li key={name} className="flex items-center gap-4 border-b border-line/60 p-5 last:border-b-0">
                <ModIcon mod={name} className="size-14" />
                <div className="min-w-0 flex-1">
                  <h3 className="font-semibold">{name}</h3>
                  <p className="text-soft">{about}</p>
                </div>
                <button type="button" onClick={() => toggle(name)} disabled={busy} aria-label={`${on ? 'Retirer' : 'Installer'} ${name}`} data-busy={busy || undefined} className={`install relative h-10 w-32 shrink-0 overflow-hidden rounded font-semibold transition-colors ${on ? 'bg-raised text-soft hover:text-ink' : 'bg-ink text-ground hover:bg-white'}`}>
                  <span className="relative flex items-center justify-center gap-2">{on ? <Trash2 aria-hidden="true" className="size-4" /> : <Download aria-hidden="true" className="size-4" />}{on ? 'Retirer' : 'Installer'}</span>
                </button>
              </li>
            )
          })}
        </ul>
        <div className="min-h-[30rem] bg-ground/50 p-5">
          <p className="flex items-center gap-2.5 font-semibold"><Boxes aria-hidden="true" className="size-5 text-accent" /> Mon environnement</p>
          <p role="status" className="text-soft">{count ? `${count} ${count > 1 ? 'mods installés' : 'mod installé'}` : 'Aucun mod pour l\'instant'}</p>
          <ul className="mt-4">
            {ALL.map((name) => {
              const by = users(name)
              const on = chosen.includes(name) || by.length > 0
              return (
                <li key={name} className="row" data-on={on || undefined} inert={!on}>
                  <div className="overflow-hidden">
                    <div className="flex items-center gap-3 border-t border-line/60 py-2.5">
                      <ModIcon mod={name} className="size-8" />
                      <span className="mr-auto font-semibold">{name}</span>
                      <span className="text-right text-sm text-soft">{by.length > 0 && <><Link2 aria-hidden="true" className="mr-1.5 inline size-4 align-[-0.2em]" />Nécessaire à {by.join(' et ')}</>}</span>
                    </div>
                  </div>
                </li>
              )
            })}
          </ul>
        </div>
      </div>
    </section>
  )
}
