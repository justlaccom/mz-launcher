import { FileText, RefreshCw } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { api, plural, type Diagnosis, type InstalledMod, type Instance } from '../api'
import { Button, Notice } from './kit'

type Props = {
  instance: Instance
  running: boolean
  notify: (text: string, error?: boolean) => void
  onToggle: (mod: InstalledMod, enabled: boolean) => void
  onHistory: () => void
}

export function Diagnostic({ instance, running, notify, onToggle, onHistory }: Props) {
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
    return <p className="m-auto max-w-sm pb-16 text-center text-soft">Lance d'abord le jeu avec cet environnement. Le diagnostic lit ensuite ce que {minecraft ? 'Minecraft' : 'le chargeur de mods'} a écrit pendant la partie.</p>

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-5 pt-4 pb-8">
      {running && <Notice className="mb-4">La partie est en cours. Le diagnostic est relu quand le jeu se ferme.</Notice>}
      {closedFast && (
        <Notice className="mb-4">
          Le jeu s'est fermé après {plural(exit.seconds, 'seconde')}. Si ce n'est pas toi qui l'as fermé, désactive les mods ajoutés récemment ou{' '}
          <button type="button" onClick={onHistory} className="font-semibold text-accent hover:underline">reviens en arrière</button>.
        </Notice>
      )}
      {!report.analyzed ? (
        <p className="text-soft">
          {minecraft
            ? "Aucun journal pour la dernière partie : clique sur Jouer dans le launcher officiel, puis relis le diagnostic."
            : "Le chargeur de mods n'a rien écrit à la dernière partie : il n'a pas démarré. Vérifie que ton antivirus n'a rien bloqué dans le dossier de cet environnement."}
        </p>
      ) : (
        <>
          {!suspects.length && !report.other_errors && !report.samples.length && <p className="text-soft">Aucune erreur dans le journal de la dernière partie.</p>}
          {suspects.length > 0 && (
            <ul>
              {suspects.map((s) => {
                const current = mod(s.key)
                return (
                  <li key={s.key} className="flex items-start gap-4 border-b border-line py-3.5 first:pt-0">
                    <div className="min-w-0 flex-1">
                      <h2 className="font-semibold">
                        {s.name}
                        <span className={`ml-2 font-normal ${s.failed ? 'text-alert' : 'text-warn'}`}>
                          {s.failed ? "ne s'est pas chargé" : plural(s.errors, 'erreur')}
                        </span>
                      </h2>
                      <p className="mt-0.5 font-mono text-xs break-words text-soft select-text">{s.reason}</p>
                    </div>
                    {current ? (
                      <Button disabled={running} onClick={() => onToggle(current, !current.enabled)}>{current.enabled ? 'Désactiver' : 'Réactiver'}</Button>
                    ) : (
                      <span className="text-soft">Retiré</span>
                    )}
                  </li>
                )
              })}
            </ul>
          )}
          {(report.other_errors > 0 || report.samples.length > 0) && (
            <details className="mt-4">
              <summary className="cursor-pointer font-semibold">
                {report.other_errors ? `${plural(report.other_errors, 'erreur')} sans mod identifié` : 'Autres messages du chargeur'}
              </summary>
              <ul className="mt-2 space-y-1 font-mono text-xs break-words text-soft select-text">
                {report.samples.map((line, i) => <li key={i}>{line}</li>)}
              </ul>
            </details>
          )}
          {suspects.some((s) => !s.failed) && <p className="mt-4 text-xs text-soft">Des erreurs n'empêchent pas toujours un mod de fonctionner : désactive-le seulement si quelque chose ne va pas en jeu.</p>}
        </>
      )}
      <div className="mt-5 flex flex-wrap gap-2">
        {toDisable.length > 1 && <Button look="primary" disabled={running} onClick={() => toDisable.forEach((m) => onToggle(m, false))}>Désactiver les {toDisable.length} mods non chargés</Button>}
        {report.analyzed && <Button onClick={() => api.openLog(id).catch((e) => notify(String(e), true))}><FileText size={14} /> Ouvrir le journal</Button>}
        <Button onClick={read}><RefreshCw size={14} /> Relire</Button>
      </div>
    </div>
  )
}
