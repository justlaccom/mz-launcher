// Écrit une page par langue, déjà remplie, avec son titre et sa description : pour les moteurs de recherche
// et un affichage immédiat. Le français est à la racine, les autres langues dans leur dossier.
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createElement } from 'react'
import { renderToString } from 'react-dom/server'
import { createServer } from 'vite'

const SITE = 'https://mz.laccom.net'

const vite = await createServer({ server: { middlewareMode: true }, appType: 'custom', logLevel: 'error' })
const { CODES, localeOf } = await vite.ssrLoadModule('/../shared/languages.ts')
const { setLanguage, pathOf } = await vite.ssrLoadModule('/ui/i18n.tsx')
const { Page, meta } = await vite.ssrLoadModule('/ui/Page.tsx')
const template = await readFile('dist/index.html', 'utf8')
for (const mark of ['<html lang="fr">', '<!--head-->', '<!--page-->'])
  if (!template.includes(mark)) throw new Error(`Emplacement introuvable dans index.html : ${mark}`)

const escape = (text) => text.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
/** La version de chaque page dans les autres langues, pour les moteurs de recherche ; l'anglais pour les autres. */
const alternates = [...CODES.map((code) => [localeOf(code).replace('-u-nu-latn', ''), code]), ['x-default', 'en']].map(([language, code]) => [language, SITE + pathOf(code)])

for (const code of CODES) {
  setLanguage(code, code === 'fr' ? {} : JSON.parse(await readFile(`ui/locales/${code}.json`, 'utf8')))
  const { title, description, summary } = meta()
  const url = SITE + pathOf(code)
  const head = [
    `<title>${escape(title)}</title>`,
    `<meta name="description" content="${escape(description)}" />`,
    `<link rel="canonical" href="${url}" />`,
    ...alternates.map(([language, href]) => `<link rel="alternate" hreflang="${language}" href="${href}" />`),
    '<meta property="og:type" content="website" />',
    `<meta property="og:url" content="${url}" />`,
    '<meta property="og:title" content="Mz Launcher" />',
    `<meta property="og:description" content="${escape(summary)}" />`,
    `<meta property="og:image" content="${SITE}/apercu/${code}.webp" />`,
  ]
  const html = template
    .replace('<html lang="fr">', `<html lang="${localeOf(code).replace('-u-nu-latn', '')}" dir="${code === 'ar' ? 'rtl' : 'ltr'}" data-lang="${code}">`)
    .replace('<!--head-->', () => head.join('\n    '))
    .replace('<!--page-->', () => renderToString(createElement(Page)))
  await mkdir(`dist${pathOf(code)}`, { recursive: true })
  await writeFile(`dist${pathOf(code)}index.html`, html)
}

await writeFile('dist/sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${CODES.map((code) => `  <url>
    <loc>${SITE}${pathOf(code)}</loc>
${alternates.map(([language, href]) => `    <xhtml:link rel="alternate" hreflang="${language}" href="${href}" />`).join('\n')}
  </url>`).join('\n')}
</urlset>
`)
console.log(`${CODES.length} pages`)
await vite.close()
