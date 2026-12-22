// The minimap golden page (web-minimap.cjs): a tiny Vite build of main.ts, which imports the web's own minimap drawing
// from app/src. The engine's WASM package is stubbed: the drawing needs none of it.
// usage: (cd app && npx vite build --config ../tools/render-golden/minimap/vite.config.mjs --outDir <dir>)
import { fileURLToPath } from 'node:url';
const here = fileURLToPath(new URL('.', import.meta.url));
const noEngine = {
  name: 'no-engine',
  resolveId(source) { return /\/wasm-pkg\/legatum\.js$/.test(source) ? '\0no-engine' : null; },
  load(id) { return id === '\0no-engine' ? 'export class Game {}\nexport function explore_step() {}\nexport default async function init() {}\n' : null; },
};
export default {
  root: here,
  base: './',
  logLevel: 'warn',
  define: { __BUILD_LABEL__: '""', __BUILD_DESCRIBE__: '""', __APP_VERSION__: '"0"', __RULES_VERSION__: '0', __BUILD_TIME__: '""' },
  build: { target: 'es2022', emptyOutDir: true, chunkSizeWarningLimit: 100000 },
  worker: { format: 'es', plugins: () => [noEngine] },
  plugins: [noEngine],
};
