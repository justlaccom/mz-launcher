import { useEffect, useState } from 'react'
import { COVERS } from './games'
import { Download, Link, REPO, Title, wrap } from './kit'
import { Demo } from './sections/Demo'
import { Games } from './sections/Games'
import { Hero } from './sections/Hero'
import { Layers } from './sections/Layers'
import { Questions } from './sections/Questions'
import { Share } from './sections/Share'
import { Window } from './sections/Window'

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
            <Title className="max-w-[16ch] sm:text-[clamp(3rem,6vw,5rem)]">Ta prochaine partie moddée commence ici</Title>
            <Download className="mt-10" />
            <p className="mt-5 text-soft">Windows 10 et 11. Code ouvert, sous licence MIT.</p>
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
          <p className="max-w-xl">Projet indépendant, sans lien avec les éditeurs des jeux, Valve, Thunderstore ou Modrinth. Les affiches et les mods appartiennent à leurs auteurs.</p>
          <nav aria-label="Liens du projet" className="flex gap-6">
            <Link href={REPO}>Code source</Link>
            <Link href={`${REPO}/issues`}>Signaler un problème</Link>
          </nav>
        </div>
      </footer>
    </>
  )
}

/** L'en-tête prend un fond dès qu'on défile, et le bouton de téléchargement quand celui de l'accueil n'est plus visible. */
function Header() {
  const [past, setPast] = useState(false)
  const [moved, setMoved] = useState(false)
  useEffect(() => {
    const update = () => setMoved(scrollY > 24)
    update()
    addEventListener('scroll', update, { passive: true })
    return () => removeEventListener('scroll', update)
  }, [])
  useEffect(() => {
    const button = document.getElementById('telecharger')
    if (!button) return
    const observer = new IntersectionObserver(([e]) => setPast(!e.isIntersecting && e.boundingClientRect.top < 0))
    observer.observe(button)
    return () => observer.disconnect()
  }, [])
  const link = 'transition-colors hover:text-ink'
  return (
    <header data-moved={moved || undefined} data-past={past || undefined} className="site-header fixed inset-x-0 top-0 z-30">
      <div className={`${wrap} flex h-16 items-center gap-x-7`}>
        <a href="#" className="mr-auto flex items-center gap-2.5 font-semibold whitespace-nowrap"><img src="/logo.svg" alt="" className="size-7" /> Mz Launcher</a>
        <nav aria-label="Navigation" className="flex gap-6 text-soft">
          <a href="#principe" className={`${link} max-md:hidden`}>Principe</a>
          <a href="#jeux" className={`${link} max-sm:hidden`}>Jeux</a>
          <a href="#questions" className={`${link} max-md:hidden`}>Questions</a>
          <a href={REPO} className={`${link} max-sm:hidden`}>GitHub</a>
        </nav>
        <Download className="header-download !px-4 !py-2 text-sm" inert={!past}>Télécharger</Download>
      </div>
    </header>
  )
}
