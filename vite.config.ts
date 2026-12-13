import { resolve } from 'node:path'
import { defineConfig } from 'vite'

export default defineConfig({
  root: 'src/renderer',
  base: './',
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    outDir: resolve(import.meta.dirname, 'out'),
    emptyOutDir: true,
    target: ['es2022', 'safari16'],
    rollupOptions: {
      input: { panel: resolve(import.meta.dirname, 'src/renderer/panel/index.html') }
    }
  }
})
