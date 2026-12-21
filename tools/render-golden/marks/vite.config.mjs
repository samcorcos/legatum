// The marks golden page (web-marks.cjs): a tiny Vite build of main.ts, which imports the web map's own drawing code
// from app/src. render.ts keeps `drawSelection` to itself, so this build alone exports it (the shipped app is
// unchanged). The engine's WASM package is stubbed: the marks need none of it, and a fresh checkout has not built it.
// usage: (cd app && npx vite build --config ../tools/render-golden/marks/vite.config.mjs --outDir <dir>)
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
  plugins: [noEngine, {
    name: 'export-draw-selection',
    transform(code, id) {
      if (id.replace(/\\/g, '/').endsWith('/app/src/map/render.ts')) return code + '\nexport { drawSelection };\n';
      return null;
    },
  }],
};
