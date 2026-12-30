import { Check } from 'lucide-react'
import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { createPortal } from 'react-dom'
import { closeMenu, useMenu, type Item, type OpenMenu } from '../menu'

export function MenuHost() {
  const menu = useMenu()
  return menu && createPortal(<Menu key={menu.key} menu={menu} />, menu.layer)
}

/** Marge gardée avec les bords de la fenêtre. */
const EDGE = 8
const between = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max))

/** À côté du curseur ou du bouton, en restant dans la fenêtre. */
function place(element: HTMLElement, { at, list }: OpenMenu) {
  const width = document.documentElement.clientWidth
  const height = window.innerHeight
  const rtl = document.documentElement.dir === 'rtl'
  let x: number
  let y: number
  let up = false
  if (at instanceof HTMLElement) {
    const button = at.getBoundingClientRect()
    if (list) element.style.minWidth = `${button.width}px`
    const below = height - button.bottom - EDGE - 4
    const above = button.top - EDGE - 4
    up = element.scrollHeight > below && above > below
    element.style.maxHeight = `${Math.min(up ? above : below, list ? 320 : height)}px`
    x = rtl ? button.right - element.offsetWidth : button.left
    y = up ? button.top - element.offsetHeight - 4 : button.bottom + 4
  } else {
    element.style.maxHeight = `${height - 2 * EDGE}px`
    const { offsetWidth: w, offsetHeight: h } = element
    x = rtl ? at.x - w : at.x
    if (x + w > width - EDGE) x = at.x - w
    if (x < EDGE) x = at.x
    up = at.y + h > height - EDGE
    y = up ? at.y - h : at.y
  }
  element.style.left = `${between(x, EDGE, width - element.offsetWidth - EDGE)}px`
  element.style.top = `${between(y, EDGE, height - element.offsetHeight - EDGE)}px`
  // L'apparition part du coin le plus proche du clic.
  element.style.transformOrigin = `${up ? 'bottom' : 'top'} ${rtl ? 'right' : 'left'}`
}

function Menu({ menu }: { menu: OpenMenu }) {
  const { items, at, from, list, label } = menu
  const ref = useRef<HTMLDivElement>(null)
  const id = useId()
  const usable = items.flatMap((x, i) => (x !== '-' && !x.off ? [i] : []))
  const [active, setActive] = useState(() => (list ? items.findIndex((x) => x !== '-' && x.checked) : -1))
  const typed = useRef({ text: '', at: 0 })

  useLayoutEffect(() => {
    const element = ref.current!
    element.showPopover()
    place(element, menu)
    element.focus({ preventScroll: true })
    element.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'center' })
  }, [])

  useEffect(() => {
    const element = ref.current!
    const outside = (e: Event) => {
      const target = e.target as Node
      if (!element.contains(target) && !(e.type === 'pointerdown' && at instanceof HTMLElement && at.contains(target))) closeMenu()
    }
    window.addEventListener('pointerdown', outside, true)
    window.addEventListener('scroll', outside, true)
    window.addEventListener('resize', closeMenu)
    window.addEventListener('blur', closeMenu)
    return () => {
      window.removeEventListener('pointerdown', outside, true)
      window.removeEventListener('scroll', outside, true)
      window.removeEventListener('resize', closeMenu)
      window.removeEventListener('blur', closeMenu)
    }
  }, [at])

  function leave() {
    closeMenu()
    from?.focus({ preventScroll: true })
  }

  function choose(item: Item) {
    leave()
    item.run()
  }

  function go(index: number) {
    setActive(index)
    document.getElementById(`${id}-${index}`)?.scrollIntoView({ block: 'nearest' })
  }

  /** La suivante dans la direction donnée, en faisant le tour. */
  function step(by: 1 | -1) {
    const next = by > 0 ? usable.find((i) => i > active) : usable.findLast((i) => i < active)
    go(next ?? usable[by > 0 ? 0 : usable.length - 1])
  }

  /** Les premières lettres tapées mènent à l'entrée : « 1.20 » dans une liste de versions. */
  function seek(letter: string, now: number) {
    const text = (now - typed.current.at > 700 ? '' : typed.current.text) + letter.toLowerCase()
    typed.current = { text, at: now }
    const found = usable.find((i) => (items[i] as Item).text.toLowerCase().startsWith(text))
    if (found !== undefined) go(found)
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return
    if (e.key === 'ArrowDown') step(1)
    else if (e.key === 'ArrowUp') step(-1)
    else if (e.key === 'Home') go(usable[0])
    else if (e.key === 'End') go(usable[usable.length - 1])
    else if (e.key === 'Enter' || e.key === ' ') {
      if (usable.includes(active)) choose(items[active] as Item)
    } else if (e.key === 'Escape' || e.key === 'Tab') leave()
    else if (e.key.length === 1) seek(e.key, e.timeStamp)
    else return
    // Échap ferme le menu, pas la fenêtre qui le porte.
    e.preventDefault()
    e.stopPropagation()
  }

  return (
    <div
      ref={ref}
      data-menu
      popover="manual"
      role={list ? 'listbox' : 'menu'}
      aria-label={label}
      aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
      tabIndex={-1}
      onKeyDown={onKeyDown}
      onMouseDown={(e) => e.preventDefault()}
      onContextMenu={(e) => {
        e.preventDefault()
        e.stopPropagation()
      }}
      onPointerLeave={() => setActive(-1)}
      className="menu fixed inset-auto m-0 min-w-52 max-w-80 overflow-y-auto rounded-lg border border-white/[0.07] bg-menu p-1.5 font-medium text-ink shadow-[0_12px_32px_-4px_rgb(0_0_0/0.6)] outline-none"
    >
      {items.map((item, i) => {
        if (item === '-') return <div key={i} role="separator" className="mx-2 my-1 h-px bg-white/[0.08]" />
        const on = i === active
        const Icon = item.icon
        const quiet = on ? 'text-white' : 'text-soft'
        return (
          <div
            key={i}
            id={`${id}-${i}`}
            role={list ? 'option' : item.checked === undefined ? 'menuitem' : 'menuitemradio'}
            aria-selected={list ? !!item.checked : undefined}
            aria-checked={!list && item.checked !== undefined ? item.checked : undefined}
            aria-disabled={item.off || undefined}
            onPointerMove={() => setActive(item.off ? -1 : i)}
            onClick={() => !item.off && choose(item)}
            className={`flex min-h-8 items-center gap-2.5 rounded-[5px] px-2 py-1.5 leading-tight ${item.off ? 'cursor-default opacity-40' : 'cursor-pointer'} ${on ? (item.danger ? 'bg-danger text-white' : 'bg-pick text-white') : item.danger ? 'text-alert' : ''}`}
          >
            {item.lead}
            <span lang={item.lang} className="min-w-0 flex-1 truncate">{item.text}</span>
            {item.hint && <span dir="ltr" className={`ms-4 text-xs tabular-nums ${quiet}`}>{item.hint}</span>}
            {Icon && <Icon aria-hidden="true" size={15} className={`ms-3 shrink-0 ${item.danger && !on ? '' : quiet}`} />}
            {item.checked !== undefined && <Check aria-hidden="true" size={15} strokeWidth={3} className={`ms-3 shrink-0 ${item.checked ? (on ? 'text-white' : 'text-accent') : 'invisible'}`} />}
          </div>
        )
      })}
    </div>
  )
}
