// Les langues de l'application et du site.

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

export const CODES = Object.keys(LANGUAGES) as Lang[]
export const isLang = (code: string | null | undefined): code is Lang => !!code && code in LANGUAGES

/** La forme complète, pour les dates, les nombres et les moteurs de recherche. Les chiffres restent les mêmes partout, comme dans les numéros de version. */
export const localeOf = (lang: Lang): string => ({ fr: 'fr-FR', pt: 'pt-BR', zh: 'zh-CN', ar: 'ar-u-nu-latn' }[lang as string] ?? lang)
