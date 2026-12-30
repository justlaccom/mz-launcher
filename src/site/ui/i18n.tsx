/**
 * Comme dans l'application, la phrase française sert de clé et `locales/` donne ses traductions.
 * Chaque langue a sa page, écrite à la compilation : la langue ne change pas en cours de route.
 */
import type { ReactNode } from 'react'
import { localeOf, type Lang } from '../../shared/languages'

export type Messages = Record<string, string | Partial<Record<Intl.LDMLPluralRule, string>>>

export let lang: Lang = 'fr'
export let locale = localeOf('fr')
let table: Messages = {}
let rules = new Intl.PluralRules(locale)

export function setLanguage(next: Lang, messages: Messages) {
  lang = next
  table = messages
  locale = localeOf(next)
  rules = new Intl.PluralRules(locale)
}

/** La page dans cette langue : le français à la racine, les autres dans leur dossier. */
export const pathOf = (code: Lang) => (code === 'fr' ? '/' : `/${code}/`)

const fill = (text: string, values: (string | number)[]) => text.replace(/\{(\d+)\}/g, (_, i) => String(values[Number(i)] ?? ''))

/** `{0}`, `{1}`… sont remplacés par les valeurs données. */
export function t(key: string, ...values: (string | number)[]) {
  const found = table[key]
  return fill(typeof found === 'string' ? found : key, values)
}

/** Selon le nombre `n`, qui prend la place de `{0}`. La forme plurielle sert de clé. */
export function tn(n: number, one: string, many: string, ...values: (string | number)[]) {
  const found = table[many]
  const text = typeof found === 'object' ? (found[rules.select(n)] ?? found.other ?? many) : n > 1 ? many : one
  return fill(text, [n.toLocaleString(locale), ...values])
}

/** Un lien au milieu d'une phrase : « Sinon, <a>dis-le sur GitHub</a>. » */
export function rich(text: string, link: (inner: string) => ReactNode) {
  const [before, inner, after] = text.split(/<\/?a>/)
  return <>{before}{link(inner)}{after}</>
}
