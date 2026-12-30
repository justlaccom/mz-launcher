import type { ReactNode } from 'react'

/** Ligne d'un écran de réglages : son nom et son explication à gauche, le contrôle à droite. */
export function Row({ title, help, children }: { title: string; help?: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[minmax(150px,240px)_1fr] items-center gap-6 border-b border-line py-4">
      <div>
        {title && <h2 className="font-semibold">{title}</h2>}
        {help && <p className="mt-0.5 text-xs text-soft">{help}</p>}
      </div>
      <div className="select-text">{children}</div>
    </div>
  )
}
