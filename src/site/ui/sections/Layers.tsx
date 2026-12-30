import { Boxes, PackagePlus, Play, type LucideIcon } from 'lucide-react'
import { useState, type CSSProperties } from 'react'
import { useScroll } from '../motion'
import type { Mod } from '../games'
import { lang, t } from '../i18n'
import { ModIcon, Title, wrap } from '../kit'

const steps = (): [LucideIcon, string, string][] => [
  [Boxes, t('Crée un environnement'), t("Choisis ton jeu. Mz Launcher en fait un reflet et y installe le chargeur de mods. Dans le dossier de Steam, rien n'est écrit.")],
  [PackagePlus, t('Ajoute tes mods'), t('Installe-les en un clic depuis le catalogue. Les mods dont ils ont besoin arrivent avec eux.')],
  [Play, t('Joue, et recommence'), t("Fais un autre environnement pour d'autres mods. Chacun reste de son côté, et ton jeu d'origine n'a pas bougé.")],
]

/** Les couches posées sur le jeu : hauteur, moment où elles arrivent (de 0 à 1), et nom. */
const PLATES: { z: number; at: number; mod: Mod; name: string }[] = [
  { z: 1, at: 0.06, mod: 'BepInEx', name: 'BepInEx' },
  { z: 2, at: 0.3, mod: 'MenuLib', name: 'MenuLib' },
  { z: 3, at: 0.4, mod: 'MoreHead', name: 'MoreHead' },
  { z: 4, at: 0.5, mod: 'REPOConfig', name: 'REPOConfig' },
]
const OTHERS: Mod[] = ['BepInEx', 'REPOLib', 'Wesleys Enemies', 'MorePlayers']
const at = (z: number, start: number) => ({ '--z': z, '--t': start }) as CSSProperties

export function Layers() {
  const [step, setStep] = useState(0)
  // Le schéma garde son sens ; seules ses étiquettes suivent celui de la langue.
  const textDir = lang === 'ar' ? 'rtl' : 'ltr'
  const ref = useScroll<HTMLElement>(
    (box, height) => -box.top / (box.height - height),
    (p) => setStep(p < 0.26 ? 0 : p < 0.66 ? 1 : 2),
  )
  return (
    <section ref={ref} id="principe" className="layers">
      <div className="layers-view">
        <div className={`${wrap} layers-grid`}>
          <div>
            <Title>{t('Tes mods se posent par-dessus')}</Title>
            <ol className="mt-8 space-y-6 sm:mt-10 sm:space-y-8">
              {steps().map(([Icon, title, text], i) => (
                <li key={title} className="step flex gap-4" data-on={i === step || undefined}>
                  <Icon aria-hidden="true" className="mt-0.5 size-6 shrink-0 text-accent" />
                  <div>
                    <h3 className="text-lg font-semibold sm:text-xl">{i + 1}. {title}</h3>
                    <p className="mt-1.5 max-w-[46ch] text-soft">{text}</p>
                  </div>
                </li>
              ))}
            </ol>
          </div>
          <div className="stack" dir="ltr" aria-hidden="true">
            <div className="scene">
              <div className="plate original"><img src="/covers/repo.webp" alt="" /></div>
              <div className="environment first">
                {PLATES.map((p) => <div key={p.name} className="plate" style={at(p.z, p.at)}><ModIcon mod={p.mod} className="w-3/5" /></div>)}
              </div>
              <div className="environment second">
                {OTHERS.map((mod, i) => <div key={mod} className="plate" style={at(i + 1, 0.74 + i * 0.03)}><ModIcon mod={mod} className="w-3/5" /></div>)}
              </div>
            </div>
            <p dir={textDir} className="tag" style={{ '--z': -0.45 } as CSSProperties}>{t('R.E.P.O., ton jeu')}</p>
            {PLATES.map((p) => <p key={p.name} dir={textDir} className="tag passing" style={at(p.z, p.at)}>{p.mod === 'BepInEx' ? t('BepInEx, le chargeur') : p.name}</p>)}
            <p dir={textDir} className="tag late" style={at(2.1, 0.84)}>{t('Deux environnements')}</p>
          </div>
        </div>
      </div>
    </section>
  )
}
