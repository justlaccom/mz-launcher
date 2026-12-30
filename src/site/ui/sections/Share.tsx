import { FileDown, Monitor } from 'lucide-react'
import { useSeen } from '../motion'
import { version, type Mod } from '../games'
import { t } from '../i18n'
import { ModIcon, Title, wrap } from '../kit'

const MODS: Mod[] = ['MoreHead', 'MoreUpgrades', 'REPOConfig', 'MorePlayers']

export function Share() {
  const ref = useSeen<HTMLDivElement>(0.6)
  return (
    <section className={`${wrap} grid items-center gap-x-16 gap-y-12 pt-32 sm:pt-44 lg:grid-cols-[1fr_1.35fr]`}>
      <div>
        <Title>{t('Un fichier, et tes amis ont les mêmes mods')}</Title>
        <p className="mt-6 max-w-[46ch] text-lg text-soft">{t('Partage un environnement en deux clics. Le fichier ne contient que la liste des mods et leurs versions exactes : chez ton ami, Mz Launcher télécharge le reste depuis les catalogues officiels.')}</p>
      </div>
      <div ref={ref} className="share" aria-hidden="true">
        <Pc name={t('Chez toi')} />
        <div className="route"><span className="file"><FileDown className="size-4" /><bdi>{t('Soirée')}.mz</bdi></span></div>
        <Pc name={t('Chez ton ami')} arriving />
      </div>
    </section>
  )
}

function Pc({ name, arriving }: { name: string; arriving?: boolean }) {
  return (
    <div className={`rounded-lg border border-line bg-panel p-4 sm:p-5 ${arriving ? 'arriving' : ''}`}>
      <p className="flex items-center gap-2.5 font-semibold"><Monitor className="size-5 text-accent" />{name}</p>
      <ul className="mt-3 text-sm text-soft">
        {MODS.map((mod, i) => <li key={mod} className="flex items-center gap-2.5 border-t border-line/60 py-2 whitespace-nowrap" style={{ transitionDelay: `${1250 + i * 130}ms` }}><ModIcon mod={mod} className="size-7" /><span className="text-ink">{mod}</span><span className="ms-auto tabular-nums max-xl:hidden">{version(mod)}</span></li>)}
      </ul>
    </div>
  )
}
