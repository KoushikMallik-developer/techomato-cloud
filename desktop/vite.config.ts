import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { readFileSync } from 'node:fs'

// In a plain browser (no Tauri), /api is proxied to a dev Core on loopback.
export default defineConfig({
  plugins: [react()],
  // the release workflow writes the tag's version into package.json
  define: { __APP_VERSION__: JSON.stringify(JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')).version) },
  clearScreen: false,
  // React + Fluent UI shared by every page; loaded from local disk by Tauri, so one larger chunk is fine
  build: { chunkSizeWarningLimit: 800 },
  server: { port: 5173, strictPort: true, proxy: { '/api': 'http://127.0.0.1:7878' } },
})
