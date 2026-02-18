// vite.config.ts — Vite build configuration for the blockchain dashboard.
//
// Key settings:
//   - @tailwindcss/vite plugin for Tailwind CSS
//   - Proxy: API calls to /api/* are forwarded to the Go node on port 8080
//            WebSocket connections to /api/ws are also proxied
// This avoids CORS issues during development.

import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'

export default defineConfig({
  plugins: [
    react(),
    tailwindcss(),
  ],
  server: {
    port: 3000,
    proxy: {
      '/api': {
        target: 'http://localhost:8080',
        changeOrigin: true,
        // WebSocket proxying for /api/ws
        ws: true,
      },
    },
  },
})
