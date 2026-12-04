import { defineConfig } from 'vite';

export default defineConfig({
  build: { outDir: 'dist', target: 'es2022' },
  // Uusi käännös kopioi sovelluksen mukana tulevan tieverkon uudelleen.
  define: { __BUILD_ID__: JSON.stringify(process.env.GITHUB_SHA ?? String(Date.now())) },
  // MapLibren työsäie tuo jaetun moduulin suhteellisella polulla, joten sitä ei esikäsitellä.
  optimizeDeps: { exclude: ['maplibre-gl'] },
  worker: { format: 'es' },
});
