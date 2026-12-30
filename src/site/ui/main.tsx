import { StrictMode } from 'react'
import { hydrateRoot } from 'react-dom/client'
import { isLang } from '../../shared/languages'
import { setLanguage, type Messages } from './i18n'
import { Page } from './Page'
import './main.css'

// Autorise les états de départ des animations : sans JavaScript, la page reste entièrement lisible.
document.documentElement.classList.add('js')

// La page est déjà écrite dans sa langue : on ne charge que les textes de celle-là, avant de la reprendre en main.
const tables = import.meta.glob<Messages>('./locales/*.json', { import: 'default' })
const code = document.documentElement.dataset.lang
if (isLang(code) && code !== 'fr') setLanguage(code, await tables[`./locales/${code}.json`]())

hydrateRoot(
  document.getElementById('root')!,
  <StrictMode>
    <Page />
  </StrictMode>,
)
