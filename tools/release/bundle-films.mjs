#!/usr/bin/env node
// Packs every cinematic into a built site for the iPhone app, so the app plays them with no connection (issue 2268).
// The website streams films from the cinematics host (app/src/assets/cinematics/manifest.json); the app reads the
// same file from <dist>/cinematics/<id>/<sha256>.mp4 instead (app/src/celebrate/filmManifest.ts). Each download is
// checked against the manifest's size and SHA-256, so a wrong or cut-off file fails the build instead of shipping.
// The iPhone test build (.github/workflows/ios-testflight.yml) runs it on app/dist before wrapping it; the website's
// deploy never does (Cloudflare Pages' file limit, and the website does not need to play offline).
//
// Usage: node tools/release/bundle-films.mjs <dist> [--base <url>] [--manifest <path>]
//   --base      fetch from this address instead of the manifest's baseUrl (tests use a local server)
//   --manifest  another manifest file (default: app/src/assets/cinematics/manifest.json)
// A film already in <dist> with the right hash is kept, so a rerun only fetches what is missing.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const CONCURRENCY = 4;
const ATTEMPTS = 3;

/** The path a film is kept at inside the build: the URL's path under cinematics/. */
export function bundledPath(url) {
  return `cinematics${new URL(url).pathname}`;
}

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

async function fetchFilm(url, film) {
  let last;
  for (let attempt = 1; attempt <= ATTEMPTS; attempt++) {
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(120_000) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const bytes = Buffer.from(await response.arrayBuffer());
      if (bytes.length !== film.bytes) throw new Error(`${bytes.length} bytes, the manifest says ${film.bytes}`);
      if (sha256(bytes) !== film.sha256) throw new Error('SHA-256 does not match the manifest');
      return bytes;
    } catch (error) {
      last = error;
      if (attempt < ATTEMPTS) await new Promise((r) => setTimeout(r, 1000 * attempt));
    }
  }
  throw new Error(`bundle-films: ${url}: ${last?.message ?? last}`);
}

/** Download every film of the manifest into dist. Resolves to { fetched, kept, bytes }. */
export async function bundleFilms(dist, manifest, { base } = {}) {
  const films = Object.entries(manifest.films);
  const queue = [...films];
  let fetched = 0;
  let kept = 0;
  let bytes = 0;
  const worker = async () => {
    for (let item = queue.shift(); item; item = queue.shift()) {
      const [id, film] = item;
      const out = join(dist, bundledPath(film.url));
      bytes += film.bytes;
      if (existsSync(out) && sha256(readFileSync(out)) === film.sha256) { kept++; continue; }
      const from = base ? `${base.replace(/\/+$/, '')}${new URL(film.url).pathname}` : film.url;
      const data = await fetchFilm(from, film);
      mkdirSync(dirname(out), { recursive: true });
      // Written whole, then renamed: an interrupted run never leaves a half file under the final name.
      writeFileSync(`${out}.part`, data);
      renameSync(`${out}.part`, out);
      fetched++;
      if ((fetched + kept) % 10 === 0) console.log(`bundle-films: ${fetched + kept}/${films.length} (${id})`);
    }
  };
  await Promise.all(Array.from({ length: CONCURRENCY }, worker));
  return { fetched, kept, bytes, count: films.length };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const dist = resolve(args.shift() ?? '');
  let base;
  let manifestPath = join(dirname(fileURLToPath(import.meta.url)), '../../app/src/assets/cinematics/manifest.json');
  while (args.length) {
    const a = args.shift();
    const v = args.shift();
    if (a === '--base' && v) base = v;
    else if (a === '--manifest' && v) manifestPath = resolve(v);
    else { console.error(`bundle-films: unknown argument ${a}`); process.exit(2); }
  }
  if (!existsSync(join(dist, 'index.html'))) { console.error(`bundle-films: ${dist} is not a built site`); process.exit(2); }
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  try {
    const { fetched, kept, bytes, count } = await bundleFilms(dist, manifest, { base });
    console.log(`bundle-films: ${count} films (${(bytes / 1048576).toFixed(0)} MB) in ${join(dist, 'cinematics')}: ${fetched} downloaded, ${kept} already there`);
  } catch (error) {
    console.error(String(error?.message ?? error));
    process.exit(1);
  }
}
