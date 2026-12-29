import { X } from 'lucide-react'
import { useEffect, useRef, type ButtonHTMLAttributes, type ReactNode } from 'react'
import type { Progress } from '../api'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { look?: 'primary' | 'plain' | 'quiet' | 'danger' }

const LOOKS = {
  primary: 'bg-violet text-white shadow-[0_3px_0_var(--violet-deep)] active:translate-y-[3px] active:shadow-none',
  plain: 'bg-raised text-ink shadow-[0_3px_0_var(--edge)] active:translate-y-[3px] active:shadow-none',
  danger: 'bg-[#a32650] text-white shadow-[0_3px_0_#6d1433] active:translate-y-[3px] active:shadow-none',
  quiet: 'text-violet-ink hover:bg-raised',
}

export function Button({ look = 'plain', className = '', ...props }: ButtonProps) {
  return (
    <button
      type="button"
      className={`inline-flex items-center justify-center gap-2 rounded-lg px-4 py-2 text-sm font-bold transition-[transform,box-shadow,background-color] duration-100 disabled:pointer-events-none disabled:opacity-50 ${LOOKS[look]} ${className}`}
      {...props}
    />
  )
}

export function IconButton({ label, className = '', ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={`grid size-9 shrink-0 place-items-center rounded-lg text-soft hover:bg-sunken hover:text-ink disabled:opacity-40 ${className}`}
      {...props}
    />
  )
}

export function Dialog({ title, onClose, busy, wide, children }: { title: string; onClose: () => void; busy?: boolean; wide?: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    ref.current?.showModal()
  }, [])
  return (
    <dialog
      ref={ref}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault()
        if (!busy) onClose()
      }}
      className={`pop m-auto max-h-[92vh] w-full overflow-y-auto rounded-2xl bg-shell p-6 text-ink backdrop:bg-[#17132b]/60 ${wide ? 'max-w-3xl' : 'max-w-md'}`}
    >
      <div className="mb-5 flex items-start justify-between gap-4">
        <h2 className="font-display text-xl leading-tight">{title}</h2>
        <IconButton label="Fermer" onClick={onClose} disabled={busy} className="-mt-1 -mr-2">
          <X size={18} />
        </IconButton>
      </div>
      {children}
    </dialog>
  )
}

export function ProgressBar({ progress }: { progress?: Progress }) {
  const ratio = progress?.ratio ?? null
  return (
    <div role="status">
      <div className="mb-1.5 flex justify-between gap-3 text-sm">
        <span className="truncate">{progress?.label ?? 'Démarrage'}</span>
        {ratio !== null && <span className="tabular-nums">{Math.round(ratio * 100)} %</span>}
      </div>
      <div className="h-2 overflow-hidden rounded-full bg-sunken">
        {ratio === null ? (
          <div className="sweep h-full w-1/3 rounded-full bg-violet" />
        ) : (
          <div className="h-full rounded-full bg-violet transition-[width] duration-150" style={{ width: `${ratio * 100}%` }} />
        )}
      </div>
    </div>
  )
}

export function Segmented<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex flex-wrap gap-1 rounded-xl bg-sunken p-1">
      {options.map(([id, text]) => (
        <button
          key={id}
          type="button"
          role="radio"
          aria-checked={value === id}
          onClick={() => onChange(id)}
          className={`rounded-lg px-3 py-1.5 text-sm font-bold ${value === id ? 'bg-raised text-ink shadow-[0_1px_0_var(--edge)]' : 'text-soft hover:text-ink'}`}
        >
          {text}
        </button>
      ))}
    </div>
  )
}

export function Switch({ checked, label, onChange, disabled }: { checked: boolean; label: string; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-6 w-11 shrink-0 rounded-full transition-colors duration-150 disabled:opacity-50 ${checked ? 'bg-violet' : 'bg-edge'}`}
    >
      <span className={`absolute top-1 left-1 size-4 rounded-full bg-white transition-transform duration-150 ${checked ? 'translate-x-5' : ''}`} />
    </button>
  )
}

export function ModIcon({ src, name }: { src: string | null; name: string }) {
  if (!src)
    return (
      <span aria-hidden="true" className="grid size-12 shrink-0 place-items-center rounded-lg bg-sunken font-display text-lg text-soft">
        {name.slice(0, 1).toUpperCase()}
      </span>
    )
  return <img src={src} alt="" loading="lazy" className="size-12 shrink-0 rounded-lg bg-sunken object-cover" />
}

export const field = 'w-full rounded-lg border-2 border-edge bg-raised px-3 py-2 text-sm text-ink placeholder:text-soft focus:border-violet focus:outline-none'
