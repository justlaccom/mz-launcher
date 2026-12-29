import { Cartridge } from '@shared/Cartridge'
import type { GameId } from '@shared/pixelArt'
import { useState, type ReactNode } from 'react'

const REPO = 'https://github.com/justlaccom/mz-launcher'
const SETUP = `${REPO}/releases/latest/download/MzLauncher-Setup.exe`

const DEMO: Record<GameId, { label: string; name: string; detail: string }> = {
  schedule1: { label: 'Schedule I', name: 'Soirée entre potes', detail: 'Schedule I, MelonLoader' },
  minecraft: { label: 'Minecraft', name: 'Survie technique', detail: 'Minecraft, Fabric' },
}

export function Page() {
  return (
    <>
      <Hero />
      <main>
        <Steps />
        <Games />
        <Questions />
      </main>
      <footer className="mx-auto max-w-6xl px-6 py-12 text-sm text-soft">
        <div className="flex flex-wrap justify-between gap-x-10 gap-y-3 border-t-2 border-edge pt-6">
          <p className="max-w-xl">Projet indépendant, sans lien avec TVGS, Mojang, Microsoft, Thunderstore ou Modrinth. Les mods appartiennent à leurs auteurs.</p>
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
  const [game, setGame] = useState<GameId>('schedule1')
  const [name, setName] = useState('')
  const demo = DEMO[game]
  return (
    <header className="overflow-hidden">
      <div className="mx-auto max-w-6xl px-6">
        <p className="flex items-center gap-3 pt-6 font-display text-lg">
          <img src="/logo.svg" alt="" className="size-9" /> Mz Launcher
        </p>
        <div className="grid items-end gap-x-12 gap-y-10 pt-10 md:grid-cols-[1.25fr_1fr] md:pt-14">
          <div className="md:pb-16">
            <h1 className="font-display text-[clamp(2.3rem,5.6vw,4.4rem)] leading-[1.06] text-balance">Installe des mods sans casser ton jeu</h1>
            <p className="mt-6 max-w-md text-lg text-soft">
              Mz Launcher crée des environnements séparés pour Schedule I et Minecraft. Tu choisis un jeu, tu ajoutes des mods, tu joues.
            </p>
            <div className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-4">
              <a href={SETUP} className="rounded-xl bg-violet px-6 py-3.5 font-bold text-white shadow-[0_4px_0_var(--violet-deep)] active:translate-y-1 active:shadow-none">
                Télécharger pour Windows
              </a>
              <Link href={REPO}>Voir le code sur GitHub</Link>
            </div>
          </div>
          <div className="mx-auto -mb-[clamp(2.4rem,6.5vw,4.4rem)] w-[min(74vw,340px)]">
            <Cartridge key={game} game={game} name={name.trim() || demo.name} detail={demo.detail} className="insert" />
          </div>
        </div>
      </div>
      <div className="relative z-10 border-t-[14px] border-[#241e42] bg-raised shadow-[0_6px_0_var(--edge)]">
        <div className="mx-auto flex max-w-6xl flex-wrap items-end gap-x-8 gap-y-5 px-6 py-7">
          <fieldset>
            <legend className="mb-2 text-sm font-bold">Choisis un jeu</legend>
            <div className="flex gap-3">
              {(Object.keys(DEMO) as GameId[]).map((g) => (
                <button
                  key={g}
                  type="button"
                  aria-pressed={game === g}
                  onClick={() => setGame(g)}
                  className={`rounded-full px-5 py-2.5 text-sm font-bold transition-[transform,box-shadow] duration-100 ${
                    game === g ? 'translate-y-[3px] bg-violet text-white' : 'bg-[#b9b0e6] text-ink shadow-[0_3px_0_#8d82c4]'
                  }`}
                >
                  {DEMO[g].label}
                </button>
              ))}
            </div>
          </fieldset>
          <label className="min-w-56 flex-1 md:max-w-sm">
            <span className="mb-2 block text-sm font-bold">Donne un nom à ton environnement</span>
            <input
              value={name}
              maxLength={40}
              placeholder={demo.name}
              onChange={(e) => setName(e.target.value)}
              className="w-full rounded-lg border-2 border-edge bg-shell px-3 py-2 placeholder:text-soft focus:border-violet focus:outline-none"
            />
          </label>
        </div>
      </div>
    </header>
  )
}

const STEPS = [
  ['Crée un environnement', 'Choisis le jeu et la version. Le chargeur de mods est téléchargé et réglé pour toi.'],
  ['Ajoute des mods', 'Cherche dans le catalogue et installe en un clic. Les mods nécessaires au fonctionnement des autres suivent automatiquement.'],
  ['Joue', 'Lance la cartouche de ton choix. Les autres environnements et ton jeu d\'origine ne bougent pas.'],
]

function Steps() {
  return (
    <section className="mx-auto max-w-6xl px-6 pt-24">
      <h2 className="font-display text-3xl sm:text-4xl">De zéro à moddé en trois étapes</h2>
      <div className="mt-10 grid items-center gap-10 lg:grid-cols-[1fr_1.7fr]">
        <ol className="space-y-7">
          {STEPS.map(([title, text], i) => (
            <li key={title} className="grid grid-cols-[2.5rem_1fr] gap-x-3">
              <span aria-hidden="true" className="font-display text-3xl leading-none text-violet">{i + 1}</span>
              <div>
                <h3 className="text-lg font-bold">{title}</h3>
                <p className="mt-1 text-soft">{text}</p>
              </div>
            </li>
          ))}
        </ol>
        <img
          src="/catalogue.png"
          width={1120}
          height={740}
          alt="Le catalogue de mods d'un environnement Schedule I dans Mz Launcher"
          className="h-auto w-full rounded-xl border-[6px] border-[#8f8aa3]"
        />
      </div>
    </section>
  )
}

function Games() {
  return (
    <section className="mx-auto max-w-6xl px-6 pt-28">
      <h2 className="font-display text-3xl sm:text-4xl">Ce que le launcher fait pour chaque jeu</h2>
      <div className="mt-10 grid gap-x-14 gap-y-12 md:grid-cols-2">
        <Facts
          title="Schedule I"
          items={[
            'Installe MelonLoader dans la version que tu veux.',
            'Propose le catalogue de Thunderstore, et accepte aussi les fichiers .zip et .dll.',
            'Repère si ton jeu est en IL2CPP ou en Mono et installe la bonne variante de chaque mod.',
            'Travaille sur un reflet du jeu : rien n\'est écrit dans le dossier de Steam, et les mises à jour sont suivies toutes seules.',
          ]}
        />
        <Facts
          title="Minecraft"
          items={[
            'Installe Fabric, NeoForge, Forge ou Quilt, avec la version conseillée.',
            'Propose les mods, packs de ressources et shaders de Modrinth compatibles avec ta version.',
            'Garde des mondes et des réglages propres à chaque environnement.',
            'Ajoute un profil au launcher officiel : tu te connectes chez Mojang, jamais chez nous.',
          ]}
        />
      </div>
    </section>
  )
}

function Facts({ title, items }: { title: string; items: string[] }) {
  return (
    <div>
      <h3 className="font-display text-2xl">{title}</h3>
      <ul className="mt-4 divide-y-2 divide-edge/70 border-y-2 border-edge/70">
        {items.map((t) => (
          <li key={t} className="py-3.5">{t}</li>
        ))}
      </ul>
    </div>
  )
}

function Questions() {
  return (
    <section className="mx-auto max-w-3xl px-6 pt-28">
      <h2 className="font-display text-3xl sm:text-4xl">Questions fréquentes</h2>
      <div className="mt-8 divide-y-2 divide-edge/70 border-y-2 border-edge/70">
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
    <details className="group">
      <summary className="flex list-none items-start justify-between gap-6 py-4 text-lg font-bold">
        {q}
        <span aria-hidden="true" className="mt-1.5 size-4 shrink-0 bg-violet transition-transform duration-150 [clip-path:polygon(38%_0,62%_0,62%_38%,100%_38%,100%_62%,62%_62%,62%_100%,38%_100%,38%_62%,0_62%,0_38%,38%_38%)] group-open:rotate-45" />
      </summary>
      <p className="max-w-[65ch] pb-5 text-soft">{children}</p>
    </details>
  )
}

function Link({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a href={href} className="font-bold text-violet-ink underline decoration-2 underline-offset-4 hover:text-ink">
      {children}
    </a>
  )
}
