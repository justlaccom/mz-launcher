import { open, save } from '@tauri-apps/plugin-dialog'
import { api, some, type Instance, type Share } from './api'
import { t, tn } from './i18n'

type Notify = (text: string, error?: boolean) => void
const filters = () => [{ name: t('Environnement Mz Launcher'), extensions: ['mz'] }]

/** Enregistre l'environnement dans un fichier à envoyer. */
export async function shareInstance(i: Instance, notify: Notify) {
  try {
    const path = await save({ defaultPath: `${i.name.replace(/[<>:"/\\|?*]/g, '').replace(/[. ]+$/, '') || t('Environnement')}.mz`, filters: filters() })
    if (!path) return
    const left = await api.share(i.id, path)
    notify(t("Fichier enregistré. Envoie-le à tes amis : ils l'ouvrent avec « Importer » sur l'accueil."))
    if (left.length) notify(tn(left.length, '{0} mod ajouté à la main, à envoyer à part : {1}', '{0} mods ajoutés à la main, à envoyer à part : {1}', some(left)), true)
  } catch (e) {
    notify(String(e), true)
  }
}

export type OpenedShare = { path: string; share: Share }

/** Choisit un fichier reçu et lit son contenu. */
export async function pickShare(notify: Notify): Promise<OpenedShare | null> {
  try {
    const path = await open({ filters: filters() })
    return path ? { path, share: await api.readShare(path) } : null
  } catch (e) {
    notify(String(e), true)
    return null
  }
}
