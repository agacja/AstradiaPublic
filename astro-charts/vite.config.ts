import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { nodePolyfills } from 'vite-plugin-node-polyfills'

// https://vite.dev/config/
export default defineConfig({
  build: { sourcemap: false },
  // The page has one entry. Left to pick by itself, the dev server takes every
  // .html in the project for an entry when it scans for the packages to
  // prepare. One is server-rust/data/privacy.html, which the boundary below
  // refuses, so every cold start logged that refusal and gave the scan up.
  optimizeDeps: { entries: ['index.html'] },
  server: {
    // Dev-only: use the same native Rust API as production.
    proxy: { '/api': 'http://127.0.0.1:8090' },
  },
  plugins: [
    {
      name: 'private-scoring-boundary',
      enforce: 'pre',
      resolveId(source, importer) {
        if (importer && !importer.includes('/node_modules/') && (source.startsWith('.') || source.startsWith('/')) && /(?:^|\/)(?:server|server-rust|rust-native|scripts)(?:\/|$)/.test(source)) {
          this.error('Server implementation and research data (scripts/) must never be imported into the browser bundle');
        }
        return null;
      },
      generateBundle(_options, bundle) {
        for (const item of Object.values(bundle)) {
          if (item.type === 'chunk' && Object.keys(item.modules).some(id => /\/(?:server|server-rust|rust-native|scripts)\//.test(id) && !id.includes('/node_modules/'))) {
            this.error('Private server module or research data reached the browser build');
          }
        }
      },
    },
    react(),
    tailwindcss(),
    nodePolyfills({
      // Enable Buffer polyfill for Alchemy SDK OAuth
      globals: {
        Buffer: true,
        global: true,
        process: true,
      },
    }),
  ],
})
