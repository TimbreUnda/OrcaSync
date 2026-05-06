import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Vite config tuned for Tauri (https://v2.tauri.app/start/frontend/vite/)
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: '127.0.0.1',
  },
  envPrefix: ['VITE_', 'TAURI_'],
  build: {
    target: 'es2022',
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    minify: !process.env.TAURI_ENV_DEBUG,
  },
})
