import { ChevronDown, Search, X } from 'lucide-react'
import { useEffect, useRef, type ButtonHTMLAttributes, type ReactNode } from 'react'
import type { Progress } from '../api'
import { say, t } from '../i18n'
import { dropMenu, useMenu } from '../menu'

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { look?: 'primary' | 'plain' | 'quiet' | 'danger' }

const LOOKS = {
  primary: 'bg-ink text-ground hover:bg-white',
  plain: 'bg-raised text-ink hover:bg-hover',
  danger: 'bg-danger text-white hover:bg-[#b5333f]',
  quiet: 'text-soft hover:bg-raised hover:text-ink',
}

export function Button({ look = 'plain', className = '', ...props }: ButtonProps) {
  return (
    <button
      type="button"
      className={`inline-flex h-8 items-center justify-center gap-2 rounded px-3 font-semibold whitespace-nowrap transition-colors duration-100 disabled:cursor-default disabled:opacity-45 ${LOOKS[look]} ${className}`}
      {...props}
    />
  )
}

export function LinkButton(props: ButtonHTMLAttributes<HTMLButtonElement>) {
  return <button type="button" className="font-semibold text-accent hover:underline" {...props} />
}

export function Notice({ className = '', children }: { className?: string; children: ReactNode }) {
  return <p className={`rounded border-s-2 border-warn bg-raised px-3 py-2 ${className}`}>{children}</p>
}

/** Tableau dont l'en-tête reste visible au défilement. */
export function Table({ head, children, busy }: { head: ReactNode; children: ReactNode; busy?: boolean }) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <table className="w-full border-separate border-spacing-0">
        <thead className="sticky top-0 z-20 bg-panel">{head}</thead>
        <tbody aria-busy={busy} className={`transition-opacity ${busy ? 'opacity-50' : ''}`}>{children}</tbody>
      </table>
    </div>
  )
}
export const th = 'border-b border-line px-3 py-2 text-start text-xs font-semibold text-soft first:ps-5 last:pe-5'
export const td = 'border-b border-line/60 px-3 py-2 first:ps-5 last:pe-5'

export function IconButton({ label, className = '', ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={`grid size-8 shrink-0 place-items-center rounded text-soft transition-colors duration-100 hover:bg-hover hover:text-ink disabled:opacity-40 ${className}`}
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
      className={`appear m-auto max-h-[92vh] w-full overflow-y-auto rounded-md border border-line bg-panel p-5 text-ink backdrop:bg-black/60 ${wide ? 'max-w-xl' : 'max-w-md'}`}
    >
      <div className="mb-4 flex items-start justify-between gap-4">
        <h2 className="text-base font-semibold">{title}</h2>
        <IconButton label={t('Fermer')} onClick={onClose} disabled={busy} className="-mt-1 -me-2">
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
      <div className="mb-1.5 flex justify-between gap-3">
        <span className="truncate">{progress ? say(progress.label) : t('Démarrage')}</span>
        {ratio !== null && <span className="tabular-nums">{Math.round(ratio * 100)} %</span>}
      </div>
      <div className="h-1.5 overflow-hidden rounded-full bg-raised">
        {ratio === null ? (
          <div className="sweep h-full w-1/3 rounded-full bg-accent" />
        ) : (
          <div className="h-full rounded-full bg-accent transition-[width] duration-150" style={{ width: `${ratio * 100}%` }} />
        )}
      </div>
    </div>
  )
}

export function Segmented<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex flex-wrap overflow-hidden rounded border border-line">
      {options.map(([id, text]) => (
        <button
          key={id}
          type="button"
          role="radio"
          aria-checked={value === id}
          onClick={() => onChange(id)}
          className={`h-[30px] border-e border-line px-3 font-medium transition-colors duration-100 last:border-e-0 focus-visible:-outline-offset-2 ${value === id ? 'bg-hover text-ink' : 'text-soft hover:bg-raised hover:text-ink'}`}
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
      className={`relative block h-[18px] w-8 shrink-0 rounded-full transition-colors duration-150 disabled:opacity-50 ${checked ? 'bg-ok' : 'bg-[#4b4e55]'}`}
    >
      <span className={`absolute top-0.5 start-0.5 size-3.5 rounded-full bg-white transition-transform duration-150 ${checked ? 'translate-x-3.5 rtl:-translate-x-3.5' : ''}`} />
    </button>
  )
}

export function ModIcon({ src, name, className = 'size-8' }: { src: string | null; name: string; className?: string }) {
  if (!src)
    return (
      <span aria-hidden="true" className={`grid shrink-0 place-items-center rounded bg-hover font-semibold text-soft ${className}`}>
        {name.slice(0, 1).toUpperCase()}
      </span>
    )
  return <img src={src} alt="" loading="lazy" className={`shrink-0 rounded bg-raised object-cover ${className}`} />
}

export const field = 'h-8 w-full rounded border border-line bg-ground px-2.5 text-ink placeholder:text-soft hover:border-[#484b52] focus:border-accent focus:outline-none'

/** Une liste déroulante, à la place de celle de Windows. */
export function Select<T extends string>({ label, value, options, onChange, disabled, placeholder, className = '' }: { label: string; value: T; options: [T, string][]; onChange: (v: T) => void; disabled?: boolean; placeholder?: string; className?: string }) {
  const ref = useRef<HTMLButtonElement>(null)
  const open = useMenu()?.at === ref.current && !!ref.current
  const shown = options.find(([id]) => id === value)?.[1] ?? placeholder ?? ''
  const drop = () => dropMenu(ref.current!, options.map(([id, text]) => ({ text, checked: id === value, run: () => onChange(id) })), { list: true, label })
  return (
    <button
      ref={ref}
      type="button"
      aria-haspopup="listbox"
      aria-expanded={open}
      aria-label={`${label} : ${shown}`}
      disabled={disabled}
      onClick={drop}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
        e.preventDefault()
        drop()
      }}
      className={`${field} flex items-center justify-between gap-3 text-start disabled:opacity-50 ${open ? '!border-accent' : ''} ${className}`}
    >
      <span className="truncate">{shown}</span>
      <ChevronDown aria-hidden="true" size={15} className={`shrink-0 text-soft transition-transform duration-150 ${open ? 'rotate-180' : ''}`} />
    </button>
  )
}

export function SearchField({ value, placeholder, onChange, autoFocus }: { value: string; placeholder: string; onChange: (v: string) => void; autoFocus?: boolean }) {
  return (
    <label className="relative block min-w-44 flex-1">
      <span className="sr-only">{placeholder}</span>
      <Search size={14} className="absolute top-1/2 start-2.5 -translate-y-1/2 text-soft" />
      <input type="search" autoFocus={autoFocus} value={value} onChange={(e) => onChange(e.target.value)} placeholder={placeholder} className={`${field} ps-8`} />
    </label>
  )
}
