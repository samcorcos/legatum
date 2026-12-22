// The effects golden page (web-marks.cjs --effects): the marks page's build with this folder's main.ts.
// usage: (cd app && npx vite build --config ../tools/render-golden/effects/vite.config.mjs --outDir <dir>)
import { fileURLToPath } from 'node:url';
import marks from '../marks/vite.config.mjs';
export default { ...marks, root: fileURLToPath(new URL('.', import.meta.url)) };
