import { StrictMode } from 'react'
import { hydrateRoot } from 'react-dom/client'
import { Page } from './Page'
import './main.css'

hydrateRoot(
  document.getElementById('root')!,
  <StrictMode>
    <Page />
  </StrictMode>,
)
