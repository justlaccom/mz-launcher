// Vérifie que chaque phrase de l'application ou du site est traduite dans toutes les langues de `ui/locales`.
// À lancer depuis le dossier du projet ; `node ../shared/locales.check.mjs --list` affiche les phrases à traduire.
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const root = process.cwd()
// Le site n'a pas de code Rust.
const files = (dir, ext) =>
  !existsSync(join(root, dir)) ? [] : readdirSync(join(root, dir), { withFileTypes: true, recursive: true })
    .filter((f) => f.isFile() && ext.test(f.name) && f.name !== 'tr.rs')
    .map((f) => readFileSync(join(f.parentPath, f.name), 'utf8'))

const STRING = `(?:'((?:\\\\.|[^'\\\\])*)'|"((?:\\\\.|[^"\\\\])*)")`
const unescape = (text) => text.replace(/\\(.)/g, '$1')

/** Phrase → vrai si elle a des formes plurielles. */
const keys = new Map()
for (const source of files('ui', /\.tsx?$/)) {
  for (const m of source.matchAll(new RegExp(`\\bt\\(\\s*${STRING}`, 'g'))) keys.set(unescape(m[1] ?? m[2]), false)
  for (const m of source.matchAll(new RegExp(`\\btn\\([^'"]*?${STRING},\\s*${STRING}`, 'g'))) keys.set(unescape(m[3] ?? m[4]), true)
}
for (const source of [...files('core/src', /\.rs$/), ...files('src-tauri/src', /\.rs$/)])
  for (const m of source.matchAll(/\btr!\(\s*"((?:\\.|[^"\\])*)"/g)) keys.set(unescape(m[1]), false)

if (process.argv.includes('--list')) {
  let i = 0
  for (const [key, plural] of keys) console.log(`${++i}${plural ? ' P' : ''} ${key}`)
  process.exit(0)
}

const holes = (text) => [...new Set(text.match(/\{\d+\}|<\/?a>/g) ?? [])].sort().join()
const problems = []
for (const file of readdirSync(join(root, 'ui/locales'))) {
  const code = file.replace('.json', '')
  const table = JSON.parse(readFileSync(join(root, 'ui/locales', file), 'utf8'))
  const rules = new Intl.PluralRules(code)
  // Les formes que prennent les nombres entiers dans cette langue.
  const forms = new Set(['other', ...Array.from({ length: 201 }, (_, n) => rules.select(n))])
  for (const [key, plural] of keys) {
    const value = table[key]
    if (value === undefined) problems.push(`${code} : manque « ${key} »`)
    else if (plural) {
      const lacking = [...forms].filter((form) => !value[form])
      if (lacking.length) problems.push(`${code} : formes ${lacking.join(', ')} de « ${key} »`)
      else if (holes(value.other) !== holes(key) || Object.values(value).some((v) => holes(v).split(',').some((h) => h && !key.includes(h))))
        problems.push(`${code} : valeurs de « ${key} »`)
    } else if (typeof value !== 'string' || holes(value) !== holes(key)) problems.push(`${code} : valeurs de « ${key} »`)
  }
  for (const key of Object.keys(table)) if (!keys.has(key)) problems.push(`${code} : en trop « ${key} »`)
}

if (problems.length) {
  console.error(`Traductions incomplètes (${problems.length}) :\n${problems.slice(0, 40).join('\n')}`)
  process.exit(1)
}
console.log(`${keys.size} phrases traduites.`)
