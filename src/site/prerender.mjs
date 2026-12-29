// Écrit le contenu de la page dans index.html, pour les moteurs de recherche et un affichage immédiat.
import { readFile, writeFile } from 'node:fs/promises'
import { createElement } from 'react'
import { renderToString } from 'react-dom/server'
import { createServer } from 'vite'

const vite = await createServer({ server: { middlewareMode: true }, appType: 'custom', logLevel: 'error' })
const { Page } = await vite.ssrLoadModule('/ui/Page.tsx')
const file = 'dist/index.html'
const html = await readFile(file, 'utf8')
if (!html.includes('<!--page-->')) throw new Error('Emplacement de la page introuvable dans index.html')
await writeFile(file, html.replace('<!--page-->', () => renderToString(createElement(Page))))
await vite.close()
