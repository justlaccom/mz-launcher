import { Bug, CircleQuestionMark, Gamepad2, Github, Layers as LayersIcon, Monitor } from 'lucide-react'
import { useEffect, useState } from 'react'
import { COVERS, GAMES } from './games'
import { t } from './i18n'
import { Download, Link, REPO, Title, wrap } from './kit'
import { Languages, Suggestion } from './Languages'
import { Demo } from './sections/Demo'
import { Games } from './sections/Games'
import { Hero } from './sections/Hero'
import { Layers } from './sections/Layers'
import { Questions } from './sections/Questions'
import { Share } from './sections/Share'
import { Window } from './sections/Window'

/** Ce que montrent l'onglet, les moteurs de recherche et les liens partagés. */
export const meta = () => ({
  title: t("Mz Launcher : des mods pour {0} jeux, sans toucher à l'original", GAMES.length),
  description: t('Installe des mods dans des environnements séparés pour Schedule I, Minecraft, Lethal Company, R.E.P.O., Valheim, Risk of Rain 2 et {0} autres jeux. Gratuit, pour Windows.', GAMES.length - 6),
  summary: t('Des mods pour {0} jeux, dans des environnements séparés. Gratuit et open source.', GAMES.length),
})

/** Le sol de fin de page montre les affiches que le mur de l'accueil n'a pas. */
const FLOOR = COVERS.slice(42, 72)

export function Page() {
  return (
    <>
      <Header />
      <main>
        <Hero />
        <Window />
        <Layers />
        <Demo />
        <Games />
        <Share />
        <Questions />
        <section className="end relative mt-32 overflow-hidden sm:mt-44">
          <div className={`${wrap} relative z-10 flex flex-col items-center pt-10 text-center`}>
            <Title className="max-w-[16ch] sm:text-[clamp(3rem,6vw,5rem)]">{t('Ta prochaine partie moddée commence ici')}</Title>
            <Download className="mt-10" />
            <p className="mt-5 flex items-center gap-2.5 text-soft"><Monitor aria-hidden="true" className="size-[1.125rem] shrink-0" /> {t('Windows 10 et 11. Code ouvert, sous licence MIT.')}</p>
          </div>
          <div className="floor" aria-hidden="true">
            <div className="floor-plane">
              {[...FLOOR, ...FLOOR].map((src, i) => <img key={i} src={src} alt="" width={360} height={480} loading="lazy" decoding="async" draggable={false} />)}
            </div>
          </div>
        </section>
      </main>
      <footer className="border-t border-line">
        <div className={`${wrap} flex flex-wrap justify-between gap-x-10 gap-y-3 py-8 text-sm text-soft`}>
          <p className="max-w-xl">{t('Projet indépendant, sans lien avec les éditeurs des jeux, Valve, Thunderstore, Modrinth, GameBanana, Nexus Mods ou CurseForge. Les affiches et les mods appartiennent à leurs auteurs.')}</p>
          <nav aria-label={t('Liens du projet')} className="flex flex-wrap gap-6">
            <Link href={REPO}><Github aria-hidden="true" className="me-1.5 inline size-4 align-[-0.15em]" />{t('Code source')}</Link>
            <Link href={`${REPO}/issues`}><Bug aria-hidden="true" className="me-1.5 inline size-4 align-[-0.15em]" />{t('Signaler un problème')}</Link>
          </nav>
        </div>
      </footer>
      <Suggestion />
    </>
  )
}

const sections = () => [
  { id: 'principe', label: t('Principe'), Icon: LayersIcon },
  { id: 'jeux', label: t('Jeux'), Icon: Gamepad2 },
  { id: 'questions', label: t('Questions'), Icon: CircleQuestionMark },
]

/** Barre centrée : elle indique la section affichée, et s'élargit pour le bouton de téléchargement quand celui de l'accueil n'est plus visible. */
function Header() {
  const [past, setPast] = useState(false)
  const [current, setCurrent] = useState('')
  useEffect(() => {
    const button = document.getElementById('telecharger')
    if (!button) return
    const observer = new IntersectionObserver(([e]) => setPast(!e.isIntersecting && e.boundingClientRect.top < 0))
    observer.observe(button)
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    // Une section est « affichée » quand elle traverse le milieu de l'écran.
    const observer = new IntersectionObserver((entries) => {
      for (const { target, isIntersecting } of entries) setCurrent((c) => (isIntersecting ? target.id : c === target.id ? '' : c))
    }, { rootMargin: '-50% 0px -50% 0px' })
    for (const { id } of sections()) observer.observe(document.getElementById(id)!)
    return () => observer.disconnect()
  }, [])
  const link = 'group/link flex items-center rounded-md transition-colors hover:bg-raised aria-[current]:bg-raised max-sm:w-[4.5rem] max-sm:flex-col max-sm:gap-1 max-sm:py-1.5 max-sm:text-[11px] sm:gap-2 sm:px-3.5 sm:py-2'
  const picture = 'size-[1.125rem] shrink-0 text-soft transition-colors group-hover/link:text-accent group-aria-[current]/link:text-accent'
  return (
    <header data-past={past || undefined} className="site-header pointer-events-none fixed inset-x-0 top-3 z-30 flex justify-center px-3 sm:top-4">
      <div className="bar pointer-events-auto flex items-center rounded-xl border p-1.5 font-semibold whitespace-nowrap">
        <a href="#" aria-label={t('Mz Launcher, haut de la page')} className="flex items-center gap-2.5 rounded-md py-1 pe-2 ps-1.5 sm:pe-4"><img src="/logo.svg" alt="" className="size-7" /> <span className="max-sm:hidden">Mz Launcher</span></a>
        <nav aria-label={t('Navigation')} className="flex gap-0.5">
          {sections().map(({ id, label, Icon }) => <a key={id} href={`#${id}`} aria-current={current === id || undefined} className={link}><Icon aria-hidden="true" className={picture} /><span className="max-w-full text-center leading-tight max-sm:whitespace-normal">{label}</span></a>)}
          <a href={REPO} className={`${link} max-sm:hidden`}><Github aria-hidden="true" className={picture} />GitHub</a>
        </nav>
        <Languages />
        <div className="header-download" inert={!past}>
          <div><Download className="ms-2 !px-4 !py-2 text-sm">{t('Télécharger')}</Download></div>
        </div>
      </div>
    </header>
  )
}
