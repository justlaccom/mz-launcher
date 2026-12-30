// Le choix de la langue, avec son drapeau. Des images, car Windows n'affiche pas les drapeaux écrits en émoji.
import { BR, CN, DE, ES, FR, GB, ID, IN, IT, JP, KR, NL, PL, RU, SA, TR } from 'country-flag-icons/react/3x2'
import { Check, ChevronDown, X } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { CODES, isLang, LANGUAGES, localeOf, type Lang } from '../../shared/languages'
import { lang, pathOf } from './i18n'

const FLAGS: Record<Lang, typeof FR> = { fr: FR, en: GB, es: ES, pt: BR, de: DE, it: IT, nl: NL, pl: PL, tr: TR, ru: RU, ar: SA, hi: IN, id: ID, zh: CN, ja: JP, ko: KR }

export function Flag({ code, className = 'w-[1.375rem]' }: { code: Lang; className?: string }) {
  const Picture = FLAGS[code]
  return <Picture aria-hidden="true" className={`aspect-3/2 shrink-0 rounded-[3px] ring-1 ring-white/15 ${className}`} />
}

const STORED = 'langue'
const remember = (code: Lang) => localStorage.setItem(STORED, code)

/** Un menu fait de vrais liens : les moteurs de recherche les suivent, et il s'ouvre sans JavaScript. */
export function Languages() {
  const ref = useRef<HTMLDetailsElement>(null)
  useEffect(() => {
    const close = (e: Event) => {
      const menu = ref.current!
      if (!menu.open) return
      if (e instanceof KeyboardEvent) {
        if (e.key !== 'Escape') return
        menu.querySelector('summary')!.focus()
      } else if (menu.contains(e.target as Node)) return
      menu.open = false
    }
    addEventListener('pointerdown', close)
    addEventListener('keydown', close)
    return () => {
      removeEventListener('pointerdown', close)
      removeEventListener('keydown', close)
    }
  }, [])
  return (
    <details ref={ref} className="languages group/languages relative ms-1 max-sm:static">
      <summary aria-label={`Langue / Language : ${LANGUAGES[lang]}`} title={LANGUAGES[lang]} className="flex h-10 list-none items-center gap-1.5 rounded-md px-2.5 transition-colors hover:bg-raised group-open/languages:bg-raised max-sm:h-[3.25rem]">
        <Flag code={lang} className="w-6" />
        <ChevronDown aria-hidden="true" className="size-4 text-soft transition-transform duration-200 group-open/languages:rotate-180 max-sm:hidden" />
      </summary>
      {/* Sur un téléphone, il prend la largeur de l'écran, centré sous la barre. */}
      <div className="menu absolute end-0 top-[calc(100%+0.75rem)] grid whitespace-normal max-sm:inset-x-0 max-sm:mx-[calc((100%-100vw)/2+0.75rem)] max-sm:!w-auto max-h-[min(34rem,calc(100svh-7rem))] w-[min(25rem,calc(100vw-2rem))] grid-cols-2 gap-x-1 overflow-y-auto rounded-lg border border-white/[0.07] bg-menu p-1.5 text-sm font-medium shadow-[0_16px_40px_-4px_rgb(0_0_0/0.7)]">
        {CODES.map((code) => (
          <a
            key={code}
            href={pathOf(code)}
            hrefLang={localeOf(code)}
            lang={code}
            aria-current={code === lang ? 'true' : undefined}
            onClick={(e) => {
              remember(code)
              // On reste au même endroit de la page.
              e.currentTarget.hash = location.hash
            }}
            className="group/entry flex items-center gap-2.5 rounded-[5px] px-2 py-2 hover:bg-pick hover:text-white focus-visible:-outline-offset-2 aria-[current]:bg-raised aria-[current]:hover:bg-pick"
          >
            <Flag code={code} />
            <span className="min-w-0 flex-1 leading-tight">{LANGUAGES[code]}</span>
            {code === lang && <Check aria-hidden="true" strokeWidth={3} className="size-4 shrink-0 text-accent group-hover/entry:text-white" />}
          </a>
        ))}
      </div>
    </details>
  )
}

/** « Voir le site en français » et « Fermer », chacun dans sa langue : la proposition s'affiche avant que ses textes soient chargés. */
const OFFERS: Record<Lang, [string, string]> = {
  fr: ['Voir le site en français', 'Fermer'],
  en: ['View this site in English', 'Close'],
  es: ['Ver el sitio en español', 'Cerrar'],
  pt: ['Ver o site em português', 'Fechar'],
  de: ['Seite auf Deutsch ansehen', 'Schließen'],
  it: ['Visualizza il sito in italiano', 'Chiudi'],
  nl: ['Bekijk de site in het Nederlands', 'Sluiten'],
  pl: ['Zobacz stronę po polsku', 'Zamknij'],
  tr: ['Siteyi Türkçe görüntüle', 'Kapat'],
  ru: ['Открыть сайт на русском', 'Закрыть'],
  ar: ['عرض الموقع بالعربية', 'إغلاق'],
  hi: ['साइट हिन्दी में देखें', 'बंद करें'],
  id: ['Lihat situs dalam Bahasa Indonesia', 'Tutup'],
  zh: ['用简体中文浏览本站', '关闭'],
  ja: ['このサイトを日本語で見る', '閉じる'],
  ko: ['한국어로 사이트 보기', '닫기'],
}

/**
 * Propose la langue du visiteur quand la page est dans une autre, sans l'y envoyer d'office :
 * un moteur de recherche doit pouvoir lire chaque page.
 */
export function Suggestion() {
  const [code, setCode] = useState<Lang>()
  useEffect(() => {
    const saved = localStorage.getItem(STORED)
    const wanted = isLang(saved) ? saved : navigator.languages.map((l) => l.slice(0, 2).toLowerCase()).find(isLang)
    if (wanted && wanted !== lang) setCode(wanted)
  }, [])
  if (!code) return null
  const [offer, close] = OFFERS[code]
  return (
    <div lang={code} dir={code === 'ar' ? 'rtl' : 'ltr'} className="suggestion fixed inset-x-3 bottom-3 z-40 mx-auto flex w-fit max-w-[calc(100%-1.5rem)] items-center gap-1 rounded-lg border border-white/10 bg-menu p-1.5 font-semibold shadow-[0_16px_40px_-4px_rgb(0_0_0/0.7)]">
      <a href={pathOf(code)} onClick={() => remember(code)} className="flex min-w-0 items-center gap-3 rounded-md px-3 py-2 hover:bg-raised">
        <Flag code={code} className="w-6" />
        <span>{offer}</span>
      </a>
      <button type="button" aria-label={close} onClick={() => { remember(lang); setCode(undefined) }} className="grid size-9 shrink-0 place-items-center rounded-md text-soft hover:bg-raised hover:text-ink">
        <X aria-hidden="true" className="size-4" />
      </button>
    </div>
  )
}
