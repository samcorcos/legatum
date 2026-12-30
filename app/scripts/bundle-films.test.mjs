// tools/release/bundle-films.mjs packs every cinematic into the desktop app's build (issue 2268), checked against the
// manifest's size and SHA-256. Here a local server stands in for the cinematics host.
import { createHash } from 'node:crypto';
import { execFile } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { bundledPath, bundleFilms } from '../../tools/release/bundle-films.mjs';
import realManifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };

const tool = resolve(__dirname, '../../tools/release/bundle-films.mjs');
const env = { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' };
const sha = (text) => createHash('sha256').update(text).digest('hex');

function film(id, text) {
  return [id, { url: `https://cinematics.example/${id}/${sha(text)}.mp4`, sha256: sha(text), bytes: Buffer.byteLength(text), durationSeconds: 1 }];
}

const MANIFEST = { version: 1, baseUrl: 'https://cinematics.example', films: Object.fromEntries([film('classical', 'film one'), film('unit/archer', 'film two'), film('first-contact/rome', 'film three')]) };

let servers = [];
afterEach(async () => { await Promise.all(servers.map((s) => new Promise((r) => s.close(r)))); servers = []; });

/** Serves `files` (path -> body); records every path asked for. */
async function host(files) {
  const asked = [];
  const server = createServer((req, res) => {
    asked.push(req.url);
    const body = files[req.url];
    if (body === undefined) { res.writeHead(404).end(); return; }
    res.writeHead(200, { 'Content-Type': 'video/mp4' }).end(body);
  });
  servers.push(server);
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  return { base: `http://127.0.0.1:${server.address().port}`, asked };
}

const served = (manifest, body = (id) => ({ classical: 'film one', 'unit/archer': 'film two', 'first-contact/rome': 'film three' })[id]) =>
  Object.fromEntries(Object.entries(manifest.films).map(([id, f]) => [new URL(f.url).pathname, body(id)]));

function dist() {
  const dir = mkdtempSync(join(tmpdir(), 'bundle-films-'));
  writeFileSync(join(dir, 'index.html'), '<!doctype html>');
  return dir;
}

describe('bundle-films', () => {
  it('keeps each film at cinematics/<id>/<sha256>.mp4, the path the app plays', () => {
    const [id, f] = film('wonders/petra', 'x');
    expect(bundledPath(f.url)).toBe(`cinematics/${id}/${f.sha256}.mp4`);
    // Every real film has a path of its own.
    const paths = Object.values(realManifest.films).map((f) => bundledPath(f.url));
    expect(new Set(paths).size).toBe(paths.length);
  });

  it('downloads every film, checks it, and skips the ones already there on a rerun', async () => {
    const out = dist();
    const { base, asked } = await host(served(MANIFEST));
    expect(await bundleFilms(out, MANIFEST, { base })).toMatchObject({ fetched: 3, kept: 0, count: 3 });
    for (const [, f] of Object.entries(MANIFEST.films)) expect(sha(readFileSync(join(out, bundledPath(f.url))))).toBe(f.sha256);
    expect(readFileSync(join(out, 'cinematics/unit/archer', `${sha('film two')}.mp4`), 'utf8')).toBe('film two');
    asked.length = 0;
    expect(await bundleFilms(out, MANIFEST, { base })).toMatchObject({ fetched: 0, kept: 3 });
    expect(asked).toEqual([]);
  });

  it('fails on a film whose bytes do not match the manifest, leaving no file under its name', async () => {
    const out = dist();
    const { base } = await host(served(MANIFEST, (id) => (id === 'classical' ? 'film ONE' : ({ 'unit/archer': 'film two', 'first-contact/rome': 'film three' })[id])));
    await expect(bundleFilms(out, MANIFEST, { base })).rejects.toThrow(/classical.*SHA-256 does not match/);
    expect(existsSync(join(out, bundledPath(MANIFEST.films.classical.url)))).toBe(false);
  }, 20_000);

  it('fails on a missing film, and the command exits 1', async () => {
    const out = dist();
    const files = served(MANIFEST);
    delete files[new URL(MANIFEST.films['unit/archer'].url).pathname];
    const { base } = await host(files);
    const manifestFile = join(out, 'manifest.json');
    writeFileSync(manifestFile, JSON.stringify(MANIFEST));
    const result = await new Promise((ok) => execFile(process.execPath, [tool, out, '--base', base, '--manifest', manifestFile], { env }, (error, stdout, stderr) => ok({ code: error?.code ?? 0, stderr })));
    expect(result.code).toBe(1);
    expect(result.stderr).toMatch(/unit\/archer.*HTTP 404/);
  }, 20_000);

  it('refuses a folder that is not a built site', async () => {
    const empty = mkdtempSync(join(tmpdir(), 'bundle-films-'));
    mkdirSync(join(empty, 'x'));
    const code = await new Promise((ok) => execFile(process.execPath, [tool, empty], { env }, (error) => ok(error?.code ?? 0)));
    expect(code).toBe(2);
  });
});
