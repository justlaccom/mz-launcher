/**
 * Les textes sont écrits en français dans le code : la phrase sert de clé, et `locales/` donne ses traductions.
 * `locales.check.mjs` refuse la compilation s'il en manque une.
 */
import ar from './locales/ar.json'
import de from './locales/de.json'
import en from './locales/en.json'
import es from './locales/es.json'
import hi from './locales/hi.json'
import id from './locales/id.json'
import it from './locales/it.json'
import ja from './locales/ja.json'
import ko from './locales/ko.json'
import nl from './locales/nl.json'
import pl from './locales/pl.json'
import pt from './locales/pt.json'
import ru from './locales/ru.json'
import tr from './locales/tr.json'
import zh from './locales/zh.json'

/** Chaque langue sous son propre nom. */
export const LANGUAGES = {
  fr: 'Français',
  en: 'English',
  es: 'Español',
  pt: 'Português (Brasil)',
  de: 'Deutsch',
  it: 'Italiano',
  nl: 'Nederlands',
  pl: 'Polski',
  tr: 'Türkçe',
  ru: 'Русский',
  ar: 'العربية',
  hi: 'हिन्दी',
  id: 'Bahasa Indonesia',
  zh: '简体中文',
  ja: '日本語',
  ko: '한국어',
}
export type Lang = keyof typeof LANGUAGES

type Entry = string | Partial<Record<Intl.LDMLPluralRule, string>>
const TABLES: Record<Exclude<Lang, 'fr'>, Record<string, Entry>> = { ar, de, en, es, hi, id, it, ja, ko, nl, pl, pt, ru, tr, zh }

const STORED = 'langue'
const isLang = (code: string | null): code is Lang => !!code && code in LANGUAGES

/** La langue choisie, sinon la première de Windows que l'application connaît, sinon l'anglais. */
function detect(): Lang {
  const saved = localStorage.getItem(STORED)
  if (isLang(saved)) return saved
  return navigator.languages.map((code) => code.slice(0, 2).toLowerCase()).find(isLang) ?? 'en'
}

export let lang: Lang
/** Pour les dates et les nombres. Les chiffres restent les mêmes partout, comme dans les numéros de version. */
export let locale: string
let rules: Intl.PluralRules
const listeners = new Set<() => void>()

function apply(next: Lang) {
  lang = next
  locale = { fr: 'fr-FR', pt: 'pt-BR', zh: 'zh-CN', ar: 'ar-u-nu-latn' }[next as string] ?? next
  rules = new Intl.PluralRules(locale)
  document.documentElement.lang = locale
  document.documentElement.dir = next === 'ar' ? 'rtl' : 'ltr'
}
apply(detect())

export function setLanguage(next: Lang) {
  localStorage.setItem(STORED, next)
  apply(next)
  listeners.forEach((f) => f())
}

export function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

const fill = (text: string, values: (string | number)[]) => text.replace(/\{(\d+)\}/g, (_, i) => String(values[Number(i)] ?? ''))
const entry = (key: string) => (lang === 'fr' ? undefined : TABLES[lang][key])

/** `{0}`, `{1}`… sont remplacés par les valeurs données. */
export function t(key: string, ...values: (string | number)[]) {
  const found = entry(key)
  return fill(typeof found === 'string' ? found : key, values)
}

/** Selon le nombre `n`, qui prend la place de `{0}`. La forme plurielle sert de clé. */
export function tn(n: number, one: string, many: string, ...values: (string | number)[]) {
  const found = entry(many)
  const text = typeof found === 'object' ? (found[rules.select(n)] ?? found.other ?? many) : n > 1 ? many : one
  return fill(text, [n.toLocaleString(locale), ...values])
}

/**
 * Traduit les messages venus de Rust, où qu'ils soient dans un texte :
 * U+0002, la phrase française, puis chaque valeur précédée de U+001F, et U+0003. Une valeur peut elle-même en contenir.
 */
export function say(text: string): string {
  if (!text.includes('\u0002')) return text
  let at = 0
  function read(inside: boolean): string[] {
    const parts = ['']
    while (at < text.length) {
      const c = text[at++]
      if (c === '\u0002') {
        const [key, ...values] = read(true)
        parts[parts.length - 1] += t(key, ...values)
      } else if (inside && c === '\u001f') parts.push('')
      else if (inside && c === '\u0003') return parts
      else parts[parts.length - 1] += c
    }
    return parts
  }
  return read(false)[0]
}
