import { Check } from 'lucide-react'
import { useEffect, useState } from 'react'
import { api, type Instance, type Kind, type ModVersion } from '../api'
import { locale, say, t } from '../i18n'
import { Button, Dialog, Notice, SearchField } from './kit'

export const compact = (n: number) => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(n)
export const day = (iso: string) => {
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString(locale)
}
const weight = (bytes: number) => (bytes < 1e6 ? t('{0} Ko', Math.max(1, Math.round(bytes / 1e3))) : t('{0} Mo', compact(bytes / 1e6)))

/** Un mod peut avoir des centaines de versions : elles s'affichent par paquets. */
const STEP = 30

type Props = {
  instance: Instance
  item: { key: string; name: string; warning?: string | null }
  kind: Kind
  locked: boolean
  onChoose: (version: string) => void
  onClose: () => void
}

export function VersionDialog({ instance, item, kind, locked, onChoose, onClose }: Props) {
  const [versions, setVersions] = useState<ModVersion[] | null>(null)
  const [error, setError] = useState('')
  const [filter, setFilter] = useState('')
  const [shown, setShown] = useState(STEP)
  const gamebanana = item.key.startsWith('gamebanana.')

  useEffect(() => {
    let current = true
    api.versions(instance.id, item.key, kind).then((list) => current && setVersions(list), (e) => current && setError(String(e)))
    return () => void (current = false)
  }, [instance.id, item.key, kind])

  const installed = (v: ModVersion) =>
    gamebanana ? instance.mods.some((m) => m.file === Number(v.id)) : instance.mods.some((m) => m.key === item.key && m.version === v.name)
  const words = filter.toLowerCase().split(' ').filter(Boolean)
  const found = (versions ?? []).filter((v) => words.every((w) => `${v.name} ${say(v.details)}`.toLowerCase().includes(w)))
  // Une incompatibilité commune à toutes les versions est dite une fois, en tête.
  const unsuited = !!versions?.length && versions.every((v) => v.warning)
  const shared = unsuited && versions.every((v) => v.warning === versions[0].warning) ? versions[0].warning : null

  return (
    <Dialog title={t('Version de {0}', item.name)} onClose={onClose} wide>
      {unsuited && (
        <Notice className="mb-3">
          {shared ? `${say(shared)}. ` : `${t("Aucune version n'est prévue pour cet environnement.")} `}
          {t("Le mod risque de ne pas fonctionner, ou d'empêcher le jeu de démarrer. Tu peux quand même l'installer.")}
        </Notice>
      )}
      {error ? (
        <p role="alert" className="text-soft select-text">{error}</p>
      ) : !versions ? (
        <p role="status" className="text-soft">{t('Lecture des versions.')}</p>
      ) : !versions.length ? (
        <p className="text-soft">{t('Aucune version à installer.')}</p>
      ) : (
        <>
          {versions.length > 10 && <div className="mb-2 flex"><SearchField value={filter} onChange={(v) => { setFilter(v); setShown(STEP) }} placeholder={t('Filtrer : numéro, chargeur, version du jeu')} autoFocus /></div>}
          <ul>
            {found.slice(0, shown).map((v) => (
              <li key={v.id} className="flex items-center gap-4 border-b border-line py-3 last:border-0">
                <div className="min-w-0 flex-1">
                  <p className="font-semibold break-all">{say(v.name)}</p>
                  <p className="text-xs text-soft">
                    {[v.old && t('Ancien fichier'), say(v.details), v.size > 0 && weight(v.size), day(v.date)].filter(Boolean).join(', ')}
                  </p>
                  {v.warning && !shared && <p className="text-xs text-alert">{say(v.warning)}</p>}
                </div>
                {installed(v) && <span className="flex items-center gap-1.5 text-xs text-soft"><Check size={14} className="text-[#4cc27e]" /> {t('Installée')}</span>}
                {!(gamebanana && installed(v)) && (
                  <Button onClick={() => onChoose(v.id)} disabled={locked}>{v.warning ? t('Installer quand même') : t('Installer')}</Button>
                )}
              </li>
            ))}
          </ul>
          {!found.length && <p className="py-4 text-center text-soft">{t('Aucune version ne correspond à « {0} ».', filter)}</p>}
          {found.length > shown && (
            <div className="pt-3 text-center">
              <Button onClick={() => setShown((n) => n + STEP)}>{t('Afficher plus')}</Button>
            </div>
          )}
        </>
      )}
    </Dialog>
  )
}
