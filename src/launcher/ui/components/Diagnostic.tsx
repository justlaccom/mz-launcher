import { FileText, RefreshCw } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { api, type Diagnosis, type InstalledMod, type Instance } from '../api'
import { say, t, tn } from '../i18n'
import { Button, Notice } from './kit'

type Props = {
  instance: Instance
  running: boolean
  notify: (text: string, error?: boolean) => void
  onToggle: (mod: InstalledMod, enabled: boolean) => void
}

export function Diagnostic({ instance, running, notify, onToggle }: Props) {
  const [report, setReport] = useState<Diagnosis | null>(null)
  const { id } = instance

  const read = useCallback(() => {
    api.diagnose(id).then(setReport).catch((e) => notify(String(e), true))
  }, [id, notify])

  // Relu à la fin de chaque partie.
  useEffect(read, [read, running])

  if (!report) return null
  const { suspects, exit } = report
  const minecraft = instance.game === 'minecraft'
  const mod = (key: string) => instance.mods.find((m) => m.key === key)
  const closedFast = !!exit && !running && (exit.seconds < 60 || (!exit.success && exit.seconds < 180))
  const toDisable = suspects.filter((s) => s.failed).map((s) => mod(s.key)).filter((m): m is InstalledMod => !!m?.enabled)

  if (!report.played)
    return <p className="m-auto max-w-sm pb-16 text-center text-soft">{t("Lance d'abord le jeu avec cet environnement. Le diagnostic lit ensuite ce que {0} a écrit pendant la partie.", minecraft ? 'Minecraft' : t('le chargeur de mods'))}</p>

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-5 pt-4 pb-8">
      {running && <Notice className="mb-4">{t('La partie est en cours. Le diagnostic est relu quand le jeu se ferme.')}</Notice>}
      {closedFast && (
        <Notice className="mb-4">
          {tn(exit.seconds, "Le jeu s'est fermé après {0} seconde.", "Le jeu s'est fermé après {0} secondes.")} {t("Si ce n'est pas toi qui l'as fermé, désactive les mods ajoutés récemment.")}
        </Notice>
      )}
      {!report.analyzed ? (
        <p className="text-soft">
          {minecraft
            ? t('Aucun journal pour la dernière partie : clique sur Jouer dans le launcher officiel, puis relis le diagnostic.')
            : t("Le chargeur de mods n'a rien écrit à la dernière partie : il n'a pas démarré. Vérifie que ton antivirus n'a rien bloqué dans le dossier de cet environnement.")}
        </p>
      ) : (
        <>
          {!suspects.length && !report.other_errors && !report.samples.length && <p className="text-soft">{t('Aucune erreur dans le journal de la dernière partie.')}</p>}
          {suspects.length > 0 && (
            <ul>
              {suspects.map((s) => {
                const current = mod(s.key)
                return (
                  <li key={s.key} className="flex items-start gap-4 border-b border-line py-3.5 first:pt-0">
                    <div className="min-w-0 flex-1">
                      <h2 className="font-semibold">
                        {s.name}
                        <span className={`ms-2 font-normal ${s.failed ? 'text-alert' : 'text-warn'}`}>
                          {s.failed ? t("ne s'est pas chargé") : tn(s.errors, '{0} erreur', '{0} erreurs')}
                        </span>
                      </h2>
                      <p className="mt-0.5 font-mono text-xs break-words text-soft select-text">{say(s.reason)}</p>
                    </div>
                    {current ? (
                      <Button disabled={running} onClick={() => onToggle(current, !current.enabled)}>{current.enabled ? t('Désactiver') : t('Réactiver')}</Button>
                    ) : (
                      <span className="text-soft">{t('Retiré')}</span>
                    )}
                  </li>
                )
              })}
            </ul>
          )}
          {(report.other_errors > 0 || report.samples.length > 0) && (
            <details className="mt-4">
              <summary className="cursor-pointer font-semibold">
                {report.other_errors ? tn(report.other_errors, '{0} erreur sans mod identifié', '{0} erreurs sans mod identifié') : t('Autres messages du chargeur')}
              </summary>
              <ul className="mt-2 space-y-1 font-mono text-xs break-words text-soft select-text">
                {report.samples.map((line, i) => <li key={i} dir="ltr">{say(line)}</li>)}
              </ul>
            </details>
          )}
          {suspects.some((s) => !s.failed) && <p className="mt-4 text-xs text-soft">{t("Des erreurs n'empêchent pas toujours un mod de fonctionner : désactive-le seulement si quelque chose ne va pas en jeu.")}</p>}
        </>
      )}
      <div className="mt-5 flex flex-wrap gap-2">
        {toDisable.length > 1 && <Button look="primary" disabled={running} onClick={() => toDisable.forEach((m) => onToggle(m, false))}>{tn(toDisable.length, 'Désactiver {0} mod non chargé', 'Désactiver les {0} mods non chargés')}</Button>}
        {report.analyzed && <Button onClick={() => api.openLog(id).catch((e) => notify(String(e), true))}><FileText size={14} /> {t('Ouvrir le journal')}</Button>}
        <Button onClick={read}><RefreshCw size={14} /> {t('Relire')}</Button>
      </div>
    </div>
  )
}
