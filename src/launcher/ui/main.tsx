import { StrictMode, useSyncExternalStore } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App'
import { lang, subscribe } from './i18n'
import './main.css'

/** Changer de langue redessine toute l'application, sans rien perdre de l'écran ouvert. */
function Root() {
  useSyncExternalStore(subscribe, () => lang)
  return <App />
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
)
