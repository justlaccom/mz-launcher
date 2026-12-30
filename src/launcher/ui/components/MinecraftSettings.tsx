import { open } from '@tauri-apps/plugin-dialog'
import { useEffect, useState, type FormEvent } from 'react'
import { api, type Instance, type MinecraftSettings as Settings } from '../api'
import { Button, field, LinkButton } from './kit'
import { Row } from './Row'

const gigabytes = (mb: number) => `${(mb / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 2 })} Go`
const toSize = (text: string) => (text.trim() ? Math.round(Number(text)) : null)

/** Réglages du profil que Mz Launcher écrit dans le launcher officiel. */
export function MinecraftSettings({ instance, notify }: { instance: Instance; notify: (text: string, error?: boolean) => void }) {
  const [settings, setSettings] = useState<Settings | null>(null)
  const [max, setMax] = useState(0)
  const [changed, setChanged] = useState(false)

  useEffect(() => {
    let current = true
    api.minecraftSettings(instance.id).then(({ max_memory, ...read }) => {
      if (!current) return
      setSettings(read)
      setMax(max_memory)
    }).catch((e) => notify(String(e), true))
    return () => void (current = false)
  }, [instance.id, notify])

  if (!settings) return null
  const update = (change: Partial<Settings>) => {
    setSettings({ ...settings, ...change })
    setChanged(true)
  }
  // Par paliers de 512 Mo ; une valeur plus fine écrite ailleurs reste affichée telle quelle.
  const top = Math.max(1024, Math.floor(max / 512) * 512, settings.memory)

  async function save(e: FormEvent) {
    e.preventDefault()
    if (!settings) return
    try {
      await api.setMinecraftSettings(instance.id, settings)
      setChanged(false)
      notify('Réglages enregistrés, pris en compte au prochain lancement')
    } catch (err) {
      notify(String(err), true)
    }
  }

  async function chooseJava() {
    const path = await open({ filters: [{ name: 'javaw.exe', extensions: ['exe'] }] })
    if (path) update({ java_path: path })
  }

  return (
    <form onSubmit={save}>
      <Row title="Mémoire" help={`Ce que Minecraft peut utiliser, sur les ${Math.round(max / 1024)} Go de ce PC. 4 à 8 Go suffisent à la plupart des packs de mods.`}>
        <div className="flex max-w-md items-center gap-3">
          <input type="range" aria-label="Mémoire" min={1024} max={top} step={512} value={settings.memory} onChange={(e) => update({ memory: Number(e.target.value) })} className="min-w-0 flex-1 accent-accent" />
          <output className="w-16 text-right font-semibold tabular-nums">{gigabytes(settings.memory)}</output>
        </div>
      </Row>
      <Row title="Fenêtre" help="Laisser vide pour la taille de Minecraft.">
        <div className="flex items-center gap-2">
          <input type="number" aria-label="Largeur en pixels" placeholder="Largeur" min={320} max={7680} value={settings.width ?? ''} onChange={(e) => update({ width: toSize(e.target.value) })} className={`${field} !w-28`} />
          <span className="text-soft">×</span>
          <input type="number" aria-label="Hauteur en pixels" placeholder="Hauteur" min={240} max={4320} value={settings.height ?? ''} onChange={(e) => update({ height: toSize(e.target.value) })} className={`${field} !w-28`} />
        </div>
      </Row>
      <Row title="Arguments Java" help="Pour les joueurs avertis. La mémoire se règle au-dessus.">
        <input aria-label="Arguments Java" value={settings.java_args} maxLength={500} spellCheck={false} onChange={(e) => update({ java_args: e.target.value })} className={`${field} max-w-md`} />
      </Row>
      <Row title="Java" help="Celui du launcher officiel convient presque toujours.">
        <p className="mb-2 break-all">{settings.java_path ?? 'Fourni par le launcher officiel'}</p>
        <div className="flex items-center gap-3">
          <Button onClick={chooseJava}>Choisir un autre Java</Button>
          {settings.java_path && <LinkButton onClick={() => update({ java_path: null })}>Revenir à celui du launcher</LinkButton>}
        </div>
      </Row>
      <Row title="" help="Ces réglages remplacent ceux du launcher officiel pour cet environnement. S'il est ouvert, ferme-le.">
        <Button type="submit" look="primary" disabled={!changed}>Enregistrer les réglages</Button>
      </Row>
    </form>
  )
}
