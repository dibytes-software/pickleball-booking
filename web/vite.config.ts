import { fileURLToPath } from 'node:url'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  // the content policy has no room for fonts or scripts inside data: addresses
  build: { assetsInlineLimit: 0 },
  server: { proxy: { '/api': process.env.API ?? 'http://localhost:8080' } },
  test: { include: ['src/**/*.test.ts'] },
})
