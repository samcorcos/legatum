// Serves the web build (app/dist) to the desktop app's window from the legatum://app/ scheme (main.cjs). Plain Node,
// no Electron, so test/serve.test.cjs checks it directly. It does what the website's host does and nothing more:
// the file at the path (a folder's index.html), the right content type, byte ranges for films and music, and 404
// for anything else, never a file outside the build.
const fs = require('node:fs');
const path = require('node:path');
const { Readable } = require('node:stream');

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.webmanifest': 'application/manifest+json',
  '.wasm': 'application/wasm', '.txt': 'text/plain; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.ico': 'image/x-icon', '.woff2': 'font/woff2',
  '.woff': 'font/woff', '.ogg': 'audio/ogg', '.mp3': 'audio/mpeg', '.wav': 'audio/wav', '.m4a': 'audio/mp4',
  '.mp4': 'video/mp4', '.webm': 'video/webm',
};

// The website's Content-Security-Policy (app/hosted/_headers), for a page with no website around it: scripts, art,
// sound and films come only from the app's own files; the page may still reach the online services over https/wss.
const CSP = [
  "default-src 'self'", "script-src 'self' 'wasm-unsafe-eval'", "style-src 'self' 'unsafe-inline'", "img-src 'self' data: blob:",
  "font-src 'self' data:", "media-src 'self' blob:", "connect-src 'self' https: wss:", "object-src 'none'", "base-uri 'self'",
  "form-action 'none'", "frame-ancestors 'none'",
].join('; ');

/** The file a request path names inside root, or null when it would leave root. */
function resolveFile(root, pathname) {
  let rel;
  try { rel = decodeURIComponent(pathname); } catch { return null; }
  if (rel.includes('\0')) return null;
  if (rel.endsWith('/')) rel += 'index.html';
  const base = path.resolve(root);
  const file = path.resolve(base, `.${path.posix.normalize(`/${rel}`)}`);
  return file === base || file.startsWith(base + path.sep) ? file : null;
}

/** The byte range a Range header asks for in a file of `size` bytes: [start, end] inclusive, null for the whole file,
 * or 'unsatisfiable'. One range only, as media elements ask. */
function parseRange(header, size) {
  if (!header) return null;
  const m = /^bytes=(\d*)-(\d*)$/.exec(header.trim());
  if (!m || (m[1] === '' && m[2] === '')) return null;
  let start;
  let end;
  if (m[1] === '') { start = Math.max(0, size - Number(m[2])); end = size - 1; }
  else { start = Number(m[1]); end = m[2] === '' ? size - 1 : Math.min(Number(m[2]), size - 1); }
  if (start > end || start >= size) return 'unsatisfiable';
  return [start, end];
}

function notFound() {
  return new Response('There is nothing at this address.', { status: 404, headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}

/** The answer to a GET or HEAD for `pathname`, from the build at `root`. */
async function serve(root, pathname, { method = 'GET', range } = {}) {
  const file = resolveFile(root, pathname);
  if (!file) return notFound();
  let stat;
  try { stat = await fs.promises.stat(file); } catch { return notFound(); }
  if (!stat.isFile()) return notFound();
  const headers = {
    'Content-Type': TYPES[path.extname(file).toLowerCase()] ?? 'application/octet-stream',
    'Accept-Ranges': 'bytes',
    'X-Content-Type-Options': 'nosniff',
    'Cache-Control': 'no-cache',
  };
  if (headers['Content-Type'].startsWith('text/html')) headers['Content-Security-Policy'] = CSP;
  const wanted = parseRange(range, stat.size);
  if (wanted === 'unsatisfiable') return new Response(null, { status: 416, headers: { ...headers, 'Content-Range': `bytes */${stat.size}` } });
  const [start, end] = wanted ?? [0, stat.size - 1];
  const length = stat.size === 0 ? 0 : end - start + 1;
  const out = { ...headers, 'Content-Length': String(length), ...(wanted ? { 'Content-Range': `bytes ${start}-${end}/${stat.size}` } : {}) };
  const body = method === 'HEAD' || length === 0 ? null : Readable.toWeb(fs.createReadStream(file, { start, end }));
  return new Response(body, { status: wanted ? 206 : 200, headers: out });
}

module.exports = { serve, resolveFile, parseRange, CSP, TYPES };
