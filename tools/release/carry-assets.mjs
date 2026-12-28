#!/usr/bin/env node
// Keeps earlier builds' files on the website, so a game left open in a tab keeps its art after a deploy.
//
// Vite names every built file by its content (assets/<name>-<hash>.<ext>), and Cloudflare Pages serves only the files
// of the newest deployment. A tab opened before a deploy still runs the old code, which loads art, fonts and code
// chunks lazily by their old names; without this step those addresses answer 404 and the player sees broken images
// (2026-11-22: the WebP switch renamed every picture, and an open game lost its late-era art and city sprites).
//
// Usage: node tools/release/carry-assets.mjs <dist> [--from <site>] [--fallback <site>] [--crawl <site>]...
//          [--from-dir <dir>]... [--keep-days N]
//   --from <site>    the live site. Its asset-history.json lists every file it serves and the day each was last
//                    used by a deployed build; each file used within --keep-days (default 3, covering open tabs)
//                    plus every file referenced by a kept <dist>/v/<id>/index.html page (written by keep-builds.mjs)
//                    that this build lacks is downloaded into <dist>/assets. A site with no history yet is crawled
//                    instead (see --crawl).
//   --fallback <site> an older deployment to ask for a file that a kept v/<id>/ page needs and the live site has already
//                    lost. It never replaces a file, and one that cannot be reached is a warning, not a failed deploy.
//   --crawl <site>   also carry every file a deployment's pages point to, found by reading its index.html, scripts
//                    and styles (for example an older deployment's own address, https://<id>.<project>.pages.dev).
//   --from-dir <dir> also copy the images and fonts of another local build (<dir>/assets), for a build that is gone
//                    from the site: content-hashed names make an older commit's build give the same files.
// It then writes <dist>/asset-history.json for the next deploy. Hashed names never collide, so a carried file can
// never replace one of this build's. Files are only added; nothing in the build changes.
import { readdirSync, readFileSync, writeFileSync, existsSync, mkdirSync, copyFileSync } from 'node:fs';
import { join, resolve, extname } from 'node:path';
import { refsIn, resolveRef } from './check-dist-refs-lib.mjs';

const DAY = 86_400_000;
const args = process.argv.slice(2);
const dist = resolve(args.shift() ?? '');
let from = null;
const crawls = [];
let fallback = null;
const dirs = [];
let keepDays = 3;
while (args.length) {
  const a = args.shift();
  if (a === '--from') from = args.shift();
  else if (a === '--crawl') crawls.push(args.shift());
  else if (a === '--fallback') fallback = args.shift();
  else if (a === '--from-dir') dirs.push(resolve(args.shift()));
  else if (a === '--keep-days') keepDays = Number(args.shift());
  else { console.error(`carry-assets: unknown argument ${a}`); process.exit(2); }
}
if (!existsSync(join(dist, 'index.html'))) { console.error(`carry-assets: ${dist} is not a built site`); process.exit(2); }
if (!Number.isFinite(keepDays) || keepDays < 1) { console.error('carry-assets: --keep-days must be 1 or more'); process.exit(2); }

const today = new Date().toISOString().slice(0, 10);
const site = (s) => s.replace(/\/+$/, '') + '/';
const ok = (name) => /^assets\/[A-Za-z0-9_.-]+$/.test(name);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const RETRY_ATTEMPTS = 4;
/** Downloads at once. */
const PARALLEL = 16;

/** Fetch a URL and its full body. Returns null only on HTTP 404; fails immediately on other non-429 4xx; throws if retries are exhausted. */
async function get(url) {
  let lastError;
  for (let attempt = 0; attempt < RETRY_ATTEMPTS; attempt++) {
    let permanent = false;
    try {
      const res = await fetch(url, { redirect: 'follow' });
      if (res.ok) {
        const buffer = Buffer.from(await res.arrayBuffer());
        return { buffer, type: res.headers.get('content-type') ?? '' };
      }
      await res.arrayBuffer().catch(() => {});
      // Pages answers an unknown address with 404; only 429 and 5xx are transient.
      if (res.status === 404) return null;
      lastError = new Error(`HTTP ${res.status} for ${url}`);
      if (res.status !== 429 && res.status < 500) permanent = true;
    } catch (err) {
      lastError = err;
    }
    if (permanent) throw lastError;
    if (attempt + 1 < RETRY_ATTEMPTS) await sleep(150 * (1 << attempt));
  }
  throw lastError ?? new Error(`failed to fetch ${url}`);
}

/** Every assets/ file a deployment's pages point to, by reading index.html and following scripts and styles. */
async function crawl(base) {
  const seen = new Set();
  const queue = ['index.html'];
  while (queue.length) {
    const path = queue.shift();
    const got = await get(base + path);
    if (!got) { if (path === 'index.html') throw new Error(`no index.html at ${base}`); continue; }
    const text = got.buffer.toString('utf8');
    const dir = path.includes('/') ? path.slice(0, path.lastIndexOf('/') + 1) : '';
    for (const raw of refsIn(text, extname(path))) {
      if (/^(?:[a-z][a-z0-9+.-]*:|\/\/|#|%)/i.test(raw)) continue;
      const ref = resolveRef(raw, dir);
      if (!ok(ref) || seen.has(ref)) continue;
      seen.add(ref);
      if (/\.(m?js|css)$/.test(ref)) queue.push(ref);
    }
  }
  return seen;
}

/** A file from the live site, or null when it is not there (Pages can answer a lost address with a page). */
async function fetchLive(base, name) {
  const got = await get(base + name);
  return !got || got.type.startsWith('text/html') ? null : got.buffer;
}

const TYPES = {
  js: /javascript/, mjs: /javascript/, css: /^text\/css/, wasm: /^application\/wasm/,
  png: /^image\//, webp: /^image\//, jpg: /^image\//, jpeg: /^image\//, svg: /^image\//, gif: /^image\//,
  woff: /font/, woff2: /font/, ttf: /font/, otf: /font/,
};
const restored = { files: 0, bytes: 0 };

/** A file the live site has lost, from the --fallback deployment, or null. */
async function fetchLost(name) {
  if (!fallback) return null;
  let got;
  try {
    got = await get(site(fallback) + name);
  } catch (e) {
    // Restoring old files is a bonus: a source that fails is not asked again and the deploy goes on.
    if (fallback) console.warn(`carry-assets: stopped asking ${fallback} for lost files: ${e.message}`);
    fallback = null;
    return null;
  }
  if (!got || got.type.startsWith('text/html')) return null;
  if (!(TYPES[extname(name).slice(1).toLowerCase()] ?? /./).test(got.type)) {
    console.warn(`carry-assets: the fallback sent ${name} as "${got.type}"; not used`);
    return null;
  }
  restored.files++;
  restored.bytes += got.buffer.length;
  return got.buffer;
}

async function download(base, names, lost = async () => null) {
  let carried = 0;
  const failed = [];
  const list = [...names];
  await Promise.all(Array.from({ length: PARALLEL }, async () => {
    while (list.length) {
      const name = list.shift();
      const target = join(dist, name);
      if (existsSync(target)) continue;
      const body = await fetchLive(base, name) ?? await lost(name);
      if (!body) { failed.push(name); continue; }
      writeFileSync(target, body);
      carried++;
    }
  }));
  return { carried, failed };
}

/** Carry every assets/ file referenced by kept builds' <dist>/v/<id>/index.html pages, fetching missing files from base. */
async function crawlKeptBuilds(base, prior) {
  const vDir = join(dist, 'v');
  if (!existsSync(vDir)) return { carried: 0, referenced: 0, failed: [] };
  const seen = new Set();
  const codeQueue = [];
  const assetQueue = new Set();
  const failed = [];
  let carried = 0;

  const oldLinks = new Map();
  const enqueueRefs = (text, ext, dir, source) => {
    for (const raw of refsIn(text, ext)) {
      if (/^(?:[a-z][a-z0-9+.-]*:|\/\/|#|%)/i.test(raw)) continue;
      const ref = resolveRef(raw, dir);
      if (!ok(ref)) continue;
      if (source) {
        if (!oldLinks.has(ref)) oldLinks.set(ref, new Set());
        oldLinks.get(ref).add(source);
      }
      if (seen.has(ref)) continue;
      seen.add(ref);
      if (/\.(m?js|css)$/.test(ref)) codeQueue.push(ref);
      else assetQueue.add(ref);
    }
  };

  for (const entry of readdirSync(vDir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const page = join(vDir, entry.name, 'index.html');
    if (!existsSync(page)) continue;
    // Kept pages have <base href="../../">, so relative refs resolve from the site root.
    enqueueRefs(readFileSync(page, 'utf8'), '.html', '');
  }

  // Scripts and styles come from the live site in batches, because one at a time took about two minutes a deploy. Each
  // batch is read in queue order, so the files found do not depend on which download ends first. The fallback is asked
  // one file at a time, because its first failure stops all later requests to it.
  while (codeQueue.length) {
    const batch = codeQueue.splice(0, PARALLEL);
    const live = await Promise.all(batch.map((ref) => existsSync(join(dist, ref)) ? null : fetchLive(base, ref)));
    for (const [i, ref] of batch.entries()) {
      const target = join(dist, ref);
      if (!existsSync(target)) {
        const body = live[i] ?? await fetchLost(ref);
        if (!body) { failed.push(ref); continue; }
        writeFileSync(target, body);
        carried++;
      }
      if (!history.has(ref)) history.set(ref, prior?.[ref] ?? today);
      enqueueRefs(readFileSync(target, 'utf8'), extname(ref), 'assets/', ownFiles.includes(ref.slice(7)) ? null : ref);
    }
  }

  const dl = await download(base, assetQueue, fetchLost);
  carried += dl.carried;
  failed.push(...dl.failed);
  const failedSet = new Set(dl.failed);
  for (const ref of assetQueue) {
    if (!failedSet.has(ref) && !history.has(ref)) history.set(ref, prior?.[ref] ?? today);
  }
  // An earlier deployment may already have dropped a dependency. Record only
  // failed fetches and their older referrers, never a blanket filename exception.
  for (const ref of failed) {
    for (const source of oldLinks.get(ref) ?? []) unavailable.push([source, ref]);
  }
  return { carried, referenced: seen.size, failed };
}

mkdirSync(join(dist, 'assets'), { recursive: true });
const ownFiles = readdirSync(join(dist, 'assets'));
/** assets/<file> -> the last day a deployed build used it. */
const history = new Map();
const unavailable = [];

if (from) {
  const base = site(from);
  const got = await get(base + 'asset-history.json');
  let prior = null;
  if (got) {
    try { prior = JSON.parse(got.buffer.toString('utf8')).files ?? null; } catch { prior = null; }
  }
  if (prior) {
    const cutoff = Date.now() - keepDays * DAY;
    const keep = Object.entries(prior).filter(([n, d]) => ok(n) && Date.parse(d) >= cutoff && !ownFiles.includes(n.slice(7)));
    for (const [n, d] of keep) history.set(n, d);
    const { carried, failed } = await download(base, keep.map(([n]) => n));
    console.log(`carry-assets: ${carried} files carried from ${from} (${keep.length} used in the last ${keepDays} days)`);
    for (const n of failed) history.delete(n);
    if (failed.length) console.warn(`carry-assets: ${failed.length} listed files were not on ${from}, e.g. ${failed[0]}`);
  } else {
    console.log(`carry-assets: ${from} has no asset-history.json yet; carrying what its pages point to`);
    crawls.unshift(from);
  }
  const kept = await crawlKeptBuilds(base, prior);
  if (restored.files) console.log(`carry-assets: ${restored.files} lost files restored from a fallback (${restored.bytes} bytes)`);
  if (kept.carried || kept.failed.length) {
    console.log(`carry-assets: ${kept.carried} additional files carried for kept v/<id>/ builds (${kept.referenced} referenced)`);
    if (kept.failed.length) console.warn(`carry-assets: ${kept.failed.length} files referenced by kept builds were missing on ${from}, e.g. ${kept.failed[0]}`);
  }
}

for (const c of crawls) {
  const base = site(c);
  let names;
  try {
    names = await crawl(base);
  } catch (e) {
    // A site that does not exist yet (a first deploy) has nothing to carry; any other failure stops the deploy.
    if (c === from && /no index\.html/.test(String(e))) { console.log(`carry-assets: nothing at ${c} yet`); continue; }
    throw e;
  }
  const { carried, failed } = await download(base, names);
  for (const n of names) if (!failed.includes(n) && !history.has(n)) history.set(n, today);
  console.log(`carry-assets: ${carried} files carried from ${c} (${names.size} referenced)`);
  if (failed.length) console.warn(`carry-assets: ${failed.length} referenced files were missing on ${c}, e.g. ${failed[0]}`);
}

for (const d of dirs) {
  let carried = 0;
  for (const f of readdirSync(join(d, 'assets'))) {
    if (!/\.(png|webp|jpe?g|svg|gif|woff2?|ttf|otf)$/i.test(f) || existsSync(join(dist, 'assets', f))) continue;
    copyFileSync(join(d, 'assets', f), join(dist, 'assets', f));
    carried++;
    if (!history.has(`assets/${f}`)) history.set(`assets/${f}`, today);
  }
  console.log(`carry-assets: ${carried} images and fonts carried from ${d}`);
}

// The date is the last day a deployed build itself used the file, so a file leaves the site --keep-days days after the
// last build that needed it, not --keep-days days after it first shipped. This build's own files are dated today; carried
// files keep their date. Read this build's files before anything is carried in.
for (const f of ownFiles) history.set(`assets/${f}`, today);
const files = Object.fromEntries([...history].filter(([n]) => existsSync(join(dist, n))).sort(([a], [b]) => (a < b ? -1 : 1)));
// Cloudflare Pages takes at most 20,000 files a deployment.
const total = Object.keys(files).length;
if (total > 18_000) { console.error(`carry-assets: ${total} files is near Cloudflare Pages' 20,000 limit; deploy with a smaller --keep-days`); process.exit(1); }
writeFileSync(join(dist, 'asset-history.json'), JSON.stringify({ note: 'Written by tools/release/carry-assets.mjs: every file this site serves under assets/ and the last day a deployed build used it.', files, unavailable }, null, 1) + '\n');
console.log(`carry-assets: ${Object.keys(files).length} files in asset-history.json`);
