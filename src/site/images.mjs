// Télécharge les affiches des jeux et les icônes des mods montrés, hébergées par Thunderstore, pour les servir avec le site.
// Elles ne sont pas dans le dépôt, et les visiteurs n'appellent aucun autre serveur.
import { mkdir, readFile, writeFile } from 'node:fs/promises'

const read = async (path) => JSON.parse(await readFile(path, 'utf8'))
const games = [...new Set((await read('../shared/games.json')).map((g) => g.community))]
const mods = Object.values(await read('ui/mods.json'))
const queue = [
  ...games.map((name) => [`https://gcdn.thunderstore.io/assets/${name}/${name}-cover-360x480.webp`, `public/covers/${name}.webp`]),
  ...mods.map((name) => [`https://ccdn.thunderstore.io/live/repository/icons/${name}.png`, `public/icons/${name}.png`]),
]
const total = queue.length
await mkdir('public/covers', { recursive: true })
await mkdir('public/icons', { recursive: true })

async function download([url, path]) {
  for (let attempt = 1; ; attempt++) {
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(20_000) })
      if (!response.ok || !response.headers.get('content-type')?.startsWith('image/')) throw new Error(`réponse ${response.status}`)
      return await writeFile(path, Buffer.from(await response.arrayBuffer()))
    } catch (error) {
      if (attempt === 4) throw new Error(`${url} : ${error.message}`)
      await new Promise((resolve) => setTimeout(resolve, attempt * 1000))
    }
  }
}

await Promise.all(Array.from({ length: 8 }, async () => {
  for (let item = queue.shift(); item; item = queue.shift()) await download(item)
}))
console.log(`${total} images`)
