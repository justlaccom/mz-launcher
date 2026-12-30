// Des images, car Windows n'affiche pas les drapeaux écrits en émoji.
import { BR, CN, DE, ES, FR, GB, ID, IN, IT, JP, KR, NL, PL, RU, SA, TR } from 'country-flag-icons/react/3x2'
import type { Lang } from '../i18n'

const FLAGS: Record<Lang, typeof FR> = { fr: FR, en: GB, es: ES, pt: BR, de: DE, it: IT, nl: NL, pl: PL, tr: TR, ru: RU, ar: SA, hi: IN, id: ID, zh: CN, ja: JP, ko: KR }

export function Flag({ lang, className = 'w-[1.375rem]' }: { lang: Lang; className?: string }) {
  const Picture = FLAGS[lang]
  return <Picture aria-hidden="true" className={`aspect-3/2 shrink-0 rounded-[3px] ring-1 ring-white/15 ${className}`} />
}
