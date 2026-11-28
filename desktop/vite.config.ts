import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// In a plain browser (no Tauri), /api is proxied to a dev Core on loopback.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, proxy: { '/api': 'http://127.0.0.1:7878' } },
})
