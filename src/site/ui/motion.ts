import { useEffect, useRef } from 'react'

const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches

/**
 * Suit le défilement et écrit l'avancement, de 0 à 1, dans la variable CSS `--p` de l'élément.
 * Sans JavaScript ou avec les animations réduites, `--p` garde sa valeur finale, fixée dans le CSS.
 */
export function useScroll<T extends HTMLElement>(progress: (box: DOMRect, height: number) => number, onChange?: (p: number) => void) {
  const ref = useRef<T>(null)
  const latest = useRef({ progress, onChange })
  latest.current = { progress, onChange }
  useEffect(() => {
    const element = ref.current
    if (!element || still()) return
    let frame = 0
    const update = () => {
      frame = 0
      const p = Math.min(1, Math.max(0, latest.current.progress(element.getBoundingClientRect(), innerHeight)))
      element.style.setProperty('--p', p.toFixed(4))
      latest.current.onChange?.(p)
    }
    const ask = () => (frame ||= requestAnimationFrame(update))
    update()
    addEventListener('scroll', ask, { passive: true })
    addEventListener('resize', ask)
    return () => {
      cancelAnimationFrame(frame)
      removeEventListener('scroll', ask)
      removeEventListener('resize', ask)
    }
  }, [])
  return ref
}

/** Pose `data-seen` la première fois que l'élément est bien visible. */
export function useSeen<T extends HTMLElement>(threshold = 0.4) {
  const ref = useRef<T>(null)
  useEffect(() => {
    const element = ref.current
    if (!element) return
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return
      element.dataset.seen = ''
      observer.disconnect()
    }, { threshold })
    observer.observe(element)
    return () => observer.disconnect()
  }, [threshold])
  return ref
}

/** Applique un changement avec la transition de page du navigateur, quand elle existe. */
export function withTransition(change: () => void) {
  if (still() || !document.startViewTransition) change()
  else document.startViewTransition(change)
}
