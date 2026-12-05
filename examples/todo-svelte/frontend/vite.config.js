import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  server: {
    // vito loads scripts from here when VITE_DEV_SERVER is set to this address.
    port: 5173,
    strictPort: true,
    origin: 'http://localhost:5173',
  },
  build: {
    // vito reads dist/.vite/manifest.json to find the built files.
    manifest: true,
    rolldownOptions: {
      input: 'src/main.js',
    },
  },
})
