import { CodeXml } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { COVERS, GAMES } from '../games'
import { lang, t } from '../i18n'
import { Download, wrap } from '../kit'

const COLUMNS = 7
const ROWS = 6
const wall = Array.from({ length: COLUMNS }, (_, c) => Array.from({ length: ROWS }, (_, r) => COVERS[(r * COLUMNS + c) % COVERS.length]))

export function Hero() {
  const ref = useRef<HTMLElement>(null)
  // Chaque mot arrive à son tour. Le chinois et le japonais les notent ici d'un espace, sans en afficher.
  const words = t('Modde tes jeux sans toucher à l’original').split(' ')
  const space = lang === 'zh' || lang === 'ja' ? '' : ' '

  // Le mur suit légèrement la souris. Au doigt, il n'y a rien à suivre.
  useEffect(() => {
    const hero = ref.current
    if (!hero || !matchMedia('(hover: hover) and (prefers-reduced-motion: no-preference)').matches) return
    const move = (e: PointerEvent) => {
      hero.style.setProperty('--mx', (e.clientX / innerWidth - 0.5).toFixed(3))
      hero.style.setProperty('--my', (e.clientY / innerHeight - 0.5).toFixed(3))
    }
    hero.addEventListener('pointermove', move)
    return () => hero.removeEventListener('pointermove', move)
  }, [])

  return (
    <section ref={ref} className="hero relative flex min-h-[min(100svh,60rem)] items-end overflow-hidden">
      <div className="wall" aria-hidden="true">
        <div className="wall-plane">
          {wall.map((covers, c) => (
            <div key={c} className="wall-column" style={{ animationDuration: `${70 + ((c * 13) % 40)}s`, animationDirection: c % 2 ? 'reverse' : 'normal' }}>
              {[...covers, ...covers].map((src, i) => <img key={i} src={src} alt="" width={360} height={480} decoding="async" draggable={false} />)}
            </div>
          ))}
        </div>
      </div>
      <div className={`${wrap} relative pt-32 pb-16 sm:pb-24`}>
        <h1 className="display max-w-[12ch] text-[clamp(2.75rem,8vw,6.5rem)] leading-[0.94]">
          {words.map((word, i) => <span key={i}><span className="word" style={{ animationDelay: `${i * 55}ms` }}>{word}</span>{space}</span>)}
        </h1>
        <div className="hero-rest">
          <p className="mt-7 max-w-[46ch] text-lg text-soft sm:text-xl">{t('Un environnement pour jouer entre amis, un autre en solo, un troisième pour tes essais. Mz Launcher les garde séparés, pour {0} jeux.', GAMES.length)}</p>
          <div className="mt-9 flex flex-wrap items-center gap-x-6 gap-y-4">
            <Download id="telecharger" />
            <p className="flex items-center gap-2.5 text-soft"><CodeXml aria-hidden="true" className="size-5" /> {t('Gratuit et open source')}</p>
          </div>
        </div>
      </div>
    </section>
  )
}
