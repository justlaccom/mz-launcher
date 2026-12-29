import { StrictMode } from 'react'
import { hydrateRoot } from 'react-dom/client'
import { Page } from './Page'
import './main.css'

// Autorise les états de départ des animations : sans JavaScript, la page reste entièrement lisible.
document.documentElement.classList.add('js')

hydrateRoot(
  document.getElementById('root')!,
  <StrictMode>
    <Page />
  </StrictMode>,
)
