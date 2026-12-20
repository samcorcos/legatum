// The overlay golden page (web-overlays.cjs): a tiny Vite build of main.ts, which imports the web map's own drawing
// code from app/src. usage: (cd app && npx vite build --config ../tools/render-golden/overlays/vite.config.mjs --outDir <dir>)
import { fileURLToPath } from 'node:url';
const here = fileURLToPath(new URL('.', import.meta.url));
export default {
  root: here,
  base: './',
  logLevel: 'warn',
  define: { __BUILD_LABEL__: '""', __BUILD_DESCRIBE__: '""', __APP_VERSION__: '"0"', __RULES_VERSION__: '0', __BUILD_TIME__: '""' },
  build: { target: 'es2022', emptyOutDir: true, chunkSizeWarningLimit: 100000 },
  worker: { format: 'es' },
};
