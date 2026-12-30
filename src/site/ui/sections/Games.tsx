import { ChevronDown, Search } from 'lucide-react'
import { useState } from 'react'
import { flushSync } from 'react-dom'
import { GAMES, matches, type Game } from '../games'
import { rich, t, tn } from '../i18n'
import { Link, REPO, Title, wrap } from '../kit'
import { withTransition } from '../motion'

const FIRST = 18

export function Games() {
  const [query, setQuery] = useState('')
  const [all, setAll] = useState(false)
  const found = GAMES.filter((g) => matches(g, query))
  const shown = all || query ? found : found.slice(0, FIRST)
  const change = (update: () => void) => withTransition(() => flushSync(update))

  return (
    <section id="jeux" className={`${wrap} scroll-mt-20 pt-32 sm:pt-44`}>
      <div className="flex flex-wrap items-end justify-between gap-x-12 gap-y-6">
        <Title className="max-w-[16ch]">{tn(GAMES.length, '{0} jeu, une seule application', '{0} jeux, une seule application')}</Title>
        <label className="relative block w-full sm:w-80">
          <span className="mb-2 block font-semibold">{t('Le tien est-il dans la liste ?')}</span>
          <Search aria-hidden="true" className="pointer-events-none absolute bottom-3.5 start-4 size-5 text-soft" />
          <input type="search" onChange={(e) => { const value = e.target.value; change(() => setQuery(value)) }} placeholder={t('Chercher un jeu')} className="h-12 w-full rounded-md border border-line bg-panel pe-4 ps-12 placeholder:text-soft hover:border-soft focus:border-accent focus:outline-none" />
        </label>
      </div>
      <p role="status" className="sr-only">{query && tn(found.length, '{0} jeu trouvé', '{0} jeux trouvés')}</p>
      <ul className="mt-12 grid grid-cols-3 gap-x-3 gap-y-6 sm:grid-cols-4 sm:gap-x-5 sm:gap-y-8 lg:grid-cols-6">
        {shown.map((g) => <Card key={g.id} game={g} />)}
      </ul>
      {!found.length && <p className="py-16 text-center text-lg text-soft">{rich(t('Pas encore. <a>Propose-le sur GitHub</a>'), (text) => <Link href={`${REPO}/issues/new`}>{text}</Link>)}</p>}
      {!all && !query && (
        <button type="button" onClick={() => change(() => setAll(true))} className="mt-10 flex h-12 w-full items-center justify-center gap-2.5 rounded-md border border-line font-semibold transition-colors hover:border-soft hover:bg-panel">
          {tn(GAMES.length, 'Voir le jeu', 'Voir les {0} jeux')} <ChevronDown aria-hidden="true" className="size-5" />
        </button>
      )}
    </section>
  )
}

function Card({ game }: { game: Game }) {
  return (
    <li style={{ viewTransitionName: `jeu-${game.id}` }}>
      <a href={game.mods} className="card block" title={t('Voir les mods de {0}', game.name)}>
        <span className="cover">
          {game.cover ? <img src={game.cover} alt="" width={360} height={480} loading="lazy" decoding="async" /> : <span className="blocks">{game.name}</span>}
        </span>
        <span className="mt-2.5 block text-sm leading-tight font-semibold sm:text-base">{game.name}</span>
        <span className="mt-0.5 block text-xs text-soft sm:text-sm">{game.id === 'minecraft' ? t('Quatre chargeurs au choix') : game.loader}</span>
      </a>
    </li>
  )
}
