import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

const path = (p: string) => fileURLToPath(new URL(p, import.meta.url))

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // `shared` est hors de ce dossier : React doit y être résolu depuis nos dépendances.
  resolve: { alias: { '@shared': path('../shared'), react: path('./node_modules/react') } },
  build: { target: 'es2022' },
})
