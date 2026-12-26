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

function dirPrefix(base) {
  return base.endsWith(path.sep) ? base : base + path.sep;
}

/** The file a request path names inside root, or null when it would leave root. */
function resolveFile(root, pathname) {
  if (typeof pathname !== 'string') return null;
  let rel;
  try { rel = decodeURIComponent(pathname); } catch { return null; }
  if (rel.includes('\0') || rel.includes('\\')) return null;
  if (rel.endsWith('/')) rel += 'index.html';
  const base = path.resolve(root);
  const file = path.resolve(base, `.${path.posix.normalize(`/${rel}`)}`);
  return file === base || file.startsWith(dirPrefix(base)) ? file : null;
}

/** The byte range a Range header asks for in a file of `size` bytes: [start, end] inclusive, null for the whole file,
 * or 'unsatisfiable'. One range only, as media elements ask. */
function parseRange(header, size) {
  if (typeof header !== 'string' || !header) return null;
  const m = /^bytes=(\d*)-(\d*)$/.exec(header.trim());
  if (!m || (m[1] === '' && m[2] === '')) return null;
  if (!Number.isSafeInteger(size) || size <= 0) return 'unsatisfiable';
  let start;
  let end;
  if (m[1] === '') {
    const suffix = Number(m[2]);
    if (suffix === 0) return 'unsatisfiable';
    start = Number.isSafeInteger(suffix) ? Math.max(0, size - suffix) : 0;
    end = size - 1;
  } else {
    start = Number(m[1]);
    if (!Number.isSafeInteger(start) || start >= size) return 'unsatisfiable';
    if (m[2] === '') end = size - 1;
    else {
      const parsedEnd = Number(m[2]);
      end = Number.isSafeInteger(parsedEnd) ? Math.min(parsedEnd, size - 1) : size - 1;
    }
  }
  if (start > end || start >= size) return 'unsatisfiable';
  return [start, end];
}

/** Canonical https URL with no embedded credentials, safe to pass to shell.openExternal, else null. */
function safeExternalUrl(url) {
  if (typeof url !== 'string') return null;
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== 'https:' || !parsed.hostname || parsed.username || parsed.password) return null;
    return parsed.href;
  } catch {
    return null;
  }
}

/** True when `url` is a clean URL on the app's own scheme and host (no credentials). */
function isAppUrl(url, origin) {
  if (typeof url !== 'string' || typeof origin !== 'string') return false;
  try {
    const parsed = new URL(url);
    const expected = new URL(origin);
    return (
      parsed.protocol === expected.protocol &&
      parsed.host === expected.host &&
      !parsed.username &&
      !parsed.password &&
      (parsed.pathname === '' || parsed.pathname.startsWith('/'))
    );
  } catch {
    return false;
  }
}

/** True when a permission check/request comes from the app's own origin. */
function isAllowedPermissionOrigin(requestingOrigin, webContentsUrl, origin) {
  const candidate = typeof requestingOrigin === 'string' && requestingOrigin.trim() ? requestingOrigin.trim() : webContentsUrl;
  return isAppUrl(candidate, origin);
}

function notFound() {
  return new Response('There is nothing at this address.', { status: 404, headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}

/** The answer to a GET or HEAD for `pathname`, from the build at `root`. */
async function serve(root, pathname, { method = 'GET', range } = {}) {
  const upper = typeof method === 'string' ? method.toUpperCase() : '';
  if (upper !== 'GET' && upper !== 'HEAD') {
    return new Response(null, { status: 405, headers: { Allow: 'GET, HEAD' } });
  }
  const file = resolveFile(root, pathname);
  if (!file) return notFound();
  let realBase;
  let realFile;
  try {
    [realBase, realFile] = await Promise.all([fs.promises.realpath(root), fs.promises.realpath(file)]);
  } catch {
    return notFound();
  }
  if (!realFile.startsWith(dirPrefix(realBase))) return notFound();
  let stat;
  try { stat = await fs.promises.stat(realFile); } catch { return notFound(); }
  if (!stat.isFile()) return notFound();
  const headers = {
    'Content-Type': TYPES[path.extname(realFile).toLowerCase()] ?? 'application/octet-stream',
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
  const body = upper === 'HEAD' || length === 0 ? null : Readable.toWeb(fs.createReadStream(realFile, { start, end }));
  return new Response(body, { status: wanted ? 206 : 200, headers: out });
}

module.exports = { serve, resolveFile, parseRange, safeExternalUrl, isAppUrl, isAllowedPermissionOrigin, CSP, TYPES };
