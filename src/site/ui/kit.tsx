import type { AnchorHTMLAttributes, ReactNode } from 'react'
import { icon, type Mod } from './games'
import { t } from './i18n'

export const REPO = 'https://github.com/justlaccom/mz-launcher'
export const SETUP = `${REPO}/releases/latest/download/MzLauncher-Setup.exe`
export const wrap = 'mx-auto w-full max-w-7xl px-5 sm:px-8'

export function Download({ className = '', children = t('Télécharger pour Windows'), ...props }: AnchorHTMLAttributes<HTMLAnchorElement>) {
  return (
    <a href={SETUP} className={`download inline-flex items-center gap-3 rounded-md bg-ink px-6 py-3.5 font-semibold text-ground ${className}`} {...props}>
      <svg viewBox="0 0 16 16" aria-hidden="true" className="size-4 overflow-visible">
        <path className="arrow" d="M8 1.500v8.500M4.200 6.500 8 10.300l3.800-3.800" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
        <path d="M2 14.300h12" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
      </svg>
      {children}
    </a>
  )
}

export function ModIcon({ mod, className = 'size-10' }: { mod: Mod; className?: string }) {
  return <img src={icon(mod)} alt="" width={256} height={256} loading="lazy" decoding="async" className={`shrink-0 rounded-md object-cover ${className}`} />
}

export function Title({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <h2 className={`display text-[clamp(2rem,4.2vw,3.5rem)] leading-[1.02] text-balance ${className}`}>{children}</h2>
}

export function Link({ href, children }: { href: string; children: ReactNode }) {
  return <a href={href} className="font-semibold text-accent underline decoration-accent/35 underline-offset-4 transition-colors hover:decoration-accent">{children}</a>
}
