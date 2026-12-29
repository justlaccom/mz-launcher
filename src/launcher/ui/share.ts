import { open, save } from '@tauri-apps/plugin-dialog'
import { api, plural, some, type Instance, type Share } from './api'

type Notify = (text: string, error?: boolean) => void
const filters = [{ name: 'Environnement Mz Launcher', extensions: ['mz'] }]

/** Enregistre l'environnement dans un fichier à envoyer. */
export async function shareInstance(i: Instance, notify: Notify) {
  try {
    const path = await save({ defaultPath: `${i.name.replace(/[<>:"/\\|?*]/g, '').replace(/[. ]+$/, '') || 'Environnement'}.mz`, filters })
    if (!path) return
    const left = await api.share(i.id, path)
    notify(`Fichier enregistré. Envoie-le à tes amis : ils l'ouvrent avec « Importer » sur l'accueil.`)
    if (left.length) notify(`${plural(left.length, 'mod')} ajouté${left.length > 1 ? 's' : ''} à la main, à envoyer à part : ${some(left)}`, true)
  } catch (e) {
    notify(String(e), true)
  }
}

export type OpenedShare = { path: string; share: Share }

/** Choisit un fichier reçu et lit son contenu. */
export async function pickShare(notify: Notify): Promise<OpenedShare | null> {
  try {
    const path = await open({ filters })
    return path ? { path, share: await api.readShare(path) } : null
  } catch (e) {
    notify(String(e), true)
    return null
  }
}
