import type { ReactNode } from 'react'

const REPO = 'https://github.com/justlaccom/mz-launcher'
const SETUP = `${REPO}/releases/latest/download/MzLauncher-Setup.exe`
const wrap = 'mx-auto max-w-6xl px-5 sm:px-8'

export function Page() {
  return (
    <>
      <header className={`${wrap} flex flex-wrap items-center gap-x-7 gap-y-2 py-5`}>
        <p className="mr-auto flex items-center gap-2.5 font-semibold">
          <img src="/logo.svg" alt="" className="size-7" /> Mz Launcher
        </p>
        <nav aria-label="Navigation" className="flex gap-6 text-sm text-soft">
          <a href="#jeux" className="hover:text-ink">Jeux</a>
          <a href="#questions" className="hover:text-ink">Questions</a>
          <a href={REPO} className="hover:text-ink">GitHub</a>
        </nav>
      </header>
      <main>
        <Hero />
        <Steps />
        <Games />
        <Questions />
      </main>
      <footer className="mt-24 border-t border-line">
        <div className={`${wrap} flex flex-wrap justify-between gap-x-10 gap-y-3 py-8 text-sm text-soft`}>
          <p className="max-w-xl">Projet indépendant, sans lien avec TVGS, Mojang, Microsoft, Valve, Thunderstore ou Modrinth. Les mods appartiennent à leurs auteurs.</p>
          <nav aria-label="Liens du projet" className="flex gap-6">
            <Link href={REPO}>Code source</Link>
            <Link href={`${REPO}/issues`}>Signaler un problème</Link>
          </nav>
        </div>
      </footer>
    </>
  )
}

function Hero() {
  return (
    <section className={`${wrap} pt-12 sm:pt-20`}>
      <h1 className="max-w-4xl text-[clamp(2.1rem,5vw,3.6rem)] leading-[1.08] font-semibold tracking-[-0.025em] text-balance">Des mods pour Schedule&nbsp;I et Minecraft, sans toucher à ton jeu</h1>
      <p className="mt-5 max-w-xl text-lg text-soft">Chaque environnement a son chargeur, ses mods et ses réglages. Tu en crées autant que tu veux, ils ne se mélangent jamais.</p>
      <div className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-4">
        <a href={SETUP} className="rounded bg-ink px-5 py-3 font-semibold text-ground transition-colors hover:bg-white">Télécharger pour Windows</a>
        <p className="text-sm text-soft">Gratuit et open source, sous licence MIT</p>
      </div>
      <Shot src="/mods.png" alt="La liste des mods installés dans un environnement Schedule I" className="mt-14" eager />
    </section>
  )
}

function Shot({ src, alt, className = '', eager }: { src: string; alt: string; className?: string; eager?: boolean }) {
  return <img src={src} width={1180} height={740} alt={alt} loading={eager ? 'eager' : 'lazy'} className={`h-auto w-full rounded-md border border-line ${className}`} />
}

const STEPS = [
  ['Crée un environnement', 'Choisis le jeu et la version. Le chargeur de mods est téléchargé et réglé pour toi.'],
  ['Ajoute des mods', 'Cherche dans le catalogue et installe en un clic. Les mods dont ils dépendent suivent automatiquement.'],
  ['Joue', 'Lance l\'environnement de ton choix. Les autres et ton jeu d\'origine ne bougent pas.'],
]

function Steps() {
  return (
    <section className={`${wrap} grid items-center gap-x-14 gap-y-10 pt-28 lg:grid-cols-[1fr_1.6fr]`}>
      <div>
        <h2 className="text-3xl leading-tight font-semibold tracking-[-0.015em]">Prêt en trois étapes</h2>
        <ol className="mt-8 space-y-6">
          {STEPS.map(([title, text], i) => (
            <li key={title}>
              <h3 className="font-semibold">{i + 1}. {title}</h3>
              <p className="mt-1 text-soft">{text}</p>
            </li>
          ))}
        </ol>
      </div>
      <Shot src="/catalogue.png" alt="Le catalogue de mods d'un environnement dans Mz Launcher" />
    </section>
  )
}

const FACTS: [string, string, string][] = [
  ['Chargeurs', 'MelonLoader, dans la version que tu veux', 'Fabric, NeoForge, Forge ou Quilt'],
  ['Catalogue', 'Mods de Thunderstore', 'Mods, packs de ressources et shaders de Modrinth'],
  ['Fichiers acceptés', '.zip et .dll', '.jar et .zip'],
  ['Compatibilité', 'Repère si ton jeu est en IL2CPP ou en Mono et choisit la bonne variante de chaque mod', 'Ne propose que ce qui marche avec ta version et ton chargeur'],
  ['Isolation', 'Travaille sur un reflet du jeu : rien n\'est écrit dans le dossier de Steam', 'Un dossier de jeu séparé par environnement'],
  ['Sauvegardes', 'Communes à tous les environnements', 'Des mondes propres à chaque environnement'],
  ['Lancement', 'Direct, avec Steam ouvert', 'Par le launcher officiel, avec ton compte'],
]

function Games() {
  return (
    <section id="jeux" className={`${wrap} scroll-mt-6 pt-28`}>
      <h2 className="text-3xl leading-tight font-semibold tracking-[-0.015em]">Les jeux pris en charge</h2>
      <table className="mt-8 w-full border-collapse text-left max-sm:block">
        <thead className="max-sm:hidden">
          <tr className="border-b border-line">
            <th className="w-1/5 py-3 pr-6"><span className="sr-only">Critère</span></th>
            <th className="w-2/5 py-3 pr-6 font-semibold">Schedule I</th>
            <th className="w-2/5 py-3 font-semibold">Minecraft Java</th>
          </tr>
        </thead>
        <tbody className="max-sm:block">
          {FACTS.map(([title, schedule, minecraft]) => (
            <tr key={title} className="border-b border-line align-top max-sm:block max-sm:py-4">
              <th scope="row" className="py-3.5 pr-6 font-semibold max-sm:block max-sm:py-0">{title}</th>
              <td className="py-3.5 pr-6 text-soft max-sm:block max-sm:py-0 max-sm:pt-1.5"><span className="text-ink sm:hidden">Schedule I : </span>{schedule}</td>
              <td className="py-3.5 text-soft max-sm:block max-sm:py-0 max-sm:pt-1.5"><span className="text-ink sm:hidden">Minecraft : </span>{minecraft}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-6 text-soft">Il manque ton jeu ? <Link href={`${REPO}/issues/new`}>Propose-le sur GitHub</Link></p>
    </section>
  )
}

function Questions() {
  return (
    <section id="questions" className={`${wrap} grid scroll-mt-6 gap-x-14 gap-y-8 pt-28 lg:grid-cols-[1fr_1.9fr]`}>
      <h2 className="text-3xl leading-tight font-semibold tracking-[-0.015em]">Questions fréquentes</h2>
      <div className="border-t border-line">
        <Question q="Windows affiche un avertissement au moment d'installer. C'est normal ?">
          Oui. L'installateur n'est pas signé par un certificat payant, donc Windows ne connaît pas son éditeur. Clique sur « Informations complémentaires », puis « Exécuter quand même ». Le code est public et l'empreinte SHA-256 du fichier est publiée avec chaque version.
        </Question>
        <Question q="J'utilise déjà Vortex. Est-ce que tout va se mélanger ?">
          Non. Les mods déjà placés dans le dossier de Schedule I sont ignorés par Mz Launcher, et ceux de Mz Launcher ne sont jamais copiés dans ce dossier.
        </Question>
        <Question q="Et mes sauvegardes ?">
          Schedule I range ses sauvegardes dans un dossier Windows commun : tu les retrouves dans tous tes environnements. Fais-en une copie avant d'essayer un gros mod. Côté Minecraft, chaque environnement a ses propres mondes.
        </Question>
        <Question q="Faut-il posséder les jeux ?">
          Oui. Schedule I doit être installé avec Steam, et Minecraft Java se lance avec ton compte dans le launcher officiel.
        </Question>
      </div>
    </section>
  )
}

function Question({ q, children }: { q: string; children: ReactNode }) {
  return (
    <details className="group border-b border-line">
      <summary className="flex list-none items-start justify-between gap-6 py-4 font-semibold">
        {q}
        <svg viewBox="0 0 16 16" aria-hidden="true" className="mt-1.5 size-3.5 shrink-0 text-soft transition-transform duration-150 group-open:rotate-180"><path d="m3 6 5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.8" /></svg>
      </summary>
      <p className="max-w-[65ch] pb-5 text-soft">{children}</p>
    </details>
  )
}

function Link({ href, children }: { href: string; children: ReactNode }) {
  return <a href={href} className="font-semibold text-accent hover:underline">{children}</a>
}
