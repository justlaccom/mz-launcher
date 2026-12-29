export type GameId = 'schedule1' | 'minecraft'
export type Pixel = { x: number; y: number; w: number; h: number; fill: string }

export const ART = { width: 32, height: 18 }

/** Générateur pseudo-aléatoire : le même environnement garde toujours la même image. */
function random(seed: string) {
  let h = 2166136261
  for (const c of seed) h = Math.imul(h ^ c.codePointAt(0)!, 16777619)
  return () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507)
    h = Math.imul(h ^ (h >>> 13), 3266489909)
    return ((h ^= h >>> 16) >>> 0) / 4294967296
  }
}

export function pixelArt(game: GameId, seed: string): Pixel[] {
  return game === 'minecraft' ? terrain(random(seed)) : town(random(seed))
}

function terrain(rnd: () => number): Pixel[] {
  const { width, height } = ART
  const out: Pixel[] = [{ x: 0, y: 0, w: width, h: height, fill: '#8cc4e6' }]
  out.push({ x: 3 + Math.floor(rnd() * 24), y: 2, w: 3, h: 3, fill: '#fbe08a' })
  for (let i = 0; i < 3; i++) out.push({ x: Math.floor(rnd() * 26), y: 1 + Math.floor(rnd() * 5), w: 4 + Math.floor(rnd() * 4), h: 1, fill: '#e8f4fb' })

  let level = 9 + Math.floor(rnd() * 3)
  let lastTree = -5
  for (let x = 0; x < width; x++) {
    const r = rnd()
    if (r < 0.22) level = Math.max(8, level - 1)
    else if (r > 0.78) level = Math.min(13, level + 1)
    out.push({ x, y: level, w: 1, h: 1, fill: '#64ad4c' })
    out.push({ x, y: level + 1, w: 1, h: 2, fill: rnd() < 0.3 ? '#7a4f34' : '#8a5a3c' })
    out.push({ x, y: level + 3, w: 1, h: height - level - 3, fill: rnd() < 0.3 ? '#74747c' : '#80808a' })
    if (rnd() < 0.18) out.push({ x, y: Math.min(height - 1, level + 4), w: 1, h: 1, fill: rnd() < 0.5 ? '#5fd3d6' : '#e2b04a' })
    if (x > 2 && x < width - 3 && x - lastTree > 6 && rnd() < 0.3) {
      lastTree = x
      out.push({ x, y: level - 3, w: 1, h: 3, fill: '#5d4028' })
      out.push({ x: x - 1, y: level - 5, w: 3, h: 2, fill: '#3b7a37' })
      out.push({ x, y: level - 6, w: 1, h: 1, fill: '#3b7a37' })
    }
  }
  return out
}

function town(rnd: () => number): Pixel[] {
  const { width, height } = ART
  const out: Pixel[] = ['#33406f', '#4f4f86', '#8a5c93', '#cf7a86'].map((fill, i) => ({ x: 0, y: i * 4, w: width, h: 6, fill }))
  out.push({ x: 4 + Math.floor(rnd() * 22), y: 2, w: 2, h: 2, fill: '#f6ecd2' })
  for (let i = 0; i < 6; i++) out.push({ x: Math.floor(rnd() * width), y: Math.floor(rnd() * 5), w: 1, h: 1, fill: '#a9b0d8' })

  for (let x = 0; x < width; ) {
    const w = 3 + Math.floor(rnd() * 4)
    const top = 5 + Math.floor(rnd() * 7)
    out.push({ x, y: top, w, h: height - top, fill: ['#232a4d', '#2b2f5a', '#1d2340'][Math.floor(rnd() * 3)] })
    if (rnd() < 0.3) out.push({ x: x + 1, y: top - 2, w: 1, h: 2, fill: '#1d2340' })
    for (let wy = top + 1; wy < height - 3; wy += 2)
      for (let wx = x + 1; wx < x + w - 1; wx += 2) if (rnd() < 0.55) out.push({ x: wx, y: wy, w: 1, h: 1, fill: rnd() < 0.8 ? '#f4c659' : '#7fd1c7' })
    x += w
  }
  out.push({ x: 0, y: height - 2, w: width, h: 2, fill: '#15182c' })
  for (let x = 1; x < width; x += 4) out.push({ x, y: height - 1, w: 2, h: 1, fill: '#8b8fae' })
  return out
}
