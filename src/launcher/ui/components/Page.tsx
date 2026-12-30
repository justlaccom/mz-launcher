import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'

export type Section<T extends string> = { id: T; label: string; icon: LucideIcon; count?: number }

type Props<T extends string> = {
  heading: string
  sections: Section<T>[]
  current: T
  onSelect: (id: T) => void
  footer?: ReactNode
  title: string
  subtitle?: ReactNode
  actions?: ReactNode
  children: ReactNode
}

/** Menu latéral et panneau principal, communs à l'accueil et aux environnements. */
export function Page<T extends string>({ heading, sections, current, onSelect, footer, title, subtitle, actions, children }: Props<T>) {
  return (
    <>
      <aside className="flex min-h-0 flex-col px-2 pb-2">
        <p dir="auto" className="truncate px-2.5 pt-3.5 pb-3 text-sm font-semibold rtl:text-right" title={heading}>{heading}</p>
        <nav className="flex flex-col gap-0.5">
          {sections.map(({ id, label, icon: Icon, count }) => (
            <button
              key={id}
              type="button"
              aria-current={current === id ? 'page' : undefined}
              onClick={() => onSelect(id)}
              className={`flex h-9 items-center gap-3 rounded px-2.5 font-medium transition-colors duration-100 ${current === id ? 'bg-raised text-ink' : 'text-soft hover:bg-panel hover:text-ink'}`}
            >
              <Icon size={15} />
              <span className="flex-1 text-start">{label}</span>
              {!!count && <span className="text-xs text-soft tabular-nums">{count}</span>}
            </button>
          ))}
        </nav>
        {footer && <div className="mt-auto pt-3">{footer}</div>}
      </aside>
      <main className="relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-ss-md bg-panel">
        <header className="flex min-h-16 shrink-0 items-center gap-4 border-b border-line px-5 py-3">
          <div className="min-w-0 flex-1">
            <h1 className="truncate text-lg leading-tight font-semibold">{title}</h1>
            {subtitle && <p className="mt-0.5 truncate text-soft">{subtitle}</p>}
          </div>
          {actions}
        </header>
        {children}
      </main>
    </>
  )
}
