// tools/release/check-dist-refs.mjs (every file the web build points to is in it) and carry-assets.mjs (earlier
// builds' files stay on the site, so an open tab keeps its art after a deploy), and check-file-count.sh.
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { promisify } from 'node:util';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { refsIn, resolveRef } from '../../tools/release/check-dist-refs-lib.mjs';

const tools = resolve(__dirname, '../../tools/release');

function site(files) {
  const dir = mkdtempSync(join(tmpdir(), 'dist-refs-'));
  mkdirSync(join(dir, 'assets'));
  for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
  return dir;
}

const check = (dir) => spawnSync(process.execPath, [join(tools, 'check-dist-refs.mjs'), dir], { encoding: 'utf8' });

describe('refsIn', () => {
  it('recognizes relative entries only in the cached preload list', () => {
    const js = `const __vite__mapDeps = (i,cache=__vite__mapDeps,d=(cache.f || (cache.f = [
      './screen.css', "../assets/page.js", "./worker.mjs", "./ignored.png"
    ]))) => i.map(i=>d[i]); const other = ["./ignored.css"]; __vite__mapDeps([0]);`;
    expect(refsIn(js, '.mjs')).toEqual(['./screen.css', '../assets/page.js', './worker.mjs']);
  });

  it('finds a lazy stylesheet in the actual relative-base Vite output', async () => {
    const root = site({
      'index.html': '<script type="module" src="./entry.js"></script>',
      'entry.js': 'window.load = () => import("./screen.js")',
      'screen.js': 'import "./screen.css"; export const screen = 1',
      'screen.css': 'main { color: red }',
    });
    try {
      const { build } = await import('vite');
      await build({ root, base: './', configFile: false, logLevel: 'silent' });
      const dist = join(root, 'dist');
      const css = readdirSync(join(dist, 'assets')).filter(f => f.endsWith('.css'));
      expect(css).toHaveLength(1);
      expect(check(dist).status).toBe(0);
      rmSync(join(dist, 'assets', css[0]));
      const result = check(dist);
      expect(result.status).toBe(1);
      expect(result.stderr).toContain(css[0]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('finds art, chunks, preloads, styles and page links', () => {
    const js = 'const a=new URL(`tank-AbC_12xy.webp`,import.meta.url).href,b=new URL("city-Q.png", import.meta.url);'
      + 'import("./lazy-X1.js");import{x}from"./dep-Y.js";const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=["assets/lazy-Z.css"])))=>i.map(i=>d[i]);const k={"./assets/units/tank.png":a};';
    expect(refsIn(js, '.js')).toEqual(['tank-AbC_12xy.webp', 'city-Q.png', './lazy-X1.js', './dep-Y.js', 'assets/lazy-Z.css']);
    expect(refsIn('a{background:url(./paper-1.webp)}b{src:url("font-2.woff2")}', '.css')).toEqual(['./paper-1.webp', 'font-2.woff2']);
    expect(refsIn('<script src="./assets/index-1.js"></script><a href="https://x.org">', '.html')).toEqual(['./assets/index-1.js', 'https://x.org']);
  });

  it('resolves from the file that names it, and "assets/" from the site root', () => {
    expect(resolveRef('tank-1.webp', 'assets/')).toBe('assets/tank-1.webp');
    expect(resolveRef('assets/lazy-Z.css', 'assets/')).toBe('assets/lazy-Z.css');
    expect(resolveRef('./assets/index-1.js', '')).toBe('assets/index-1.js');
  });
});

describe('check-dist-refs', () => {
  it('passes when every reference names a file', () => {
    const dir = site({ 'index.html': '<script src="./assets/index-1.js"></script>', 'assets/index-1.js': 'new URL(`tank-1.webp`,import.meta.url)', 'assets/tank-1.webp': 'x' });
    const r = check(dir);
    expect(r.status, r.stderr).toBe(0);
  });

  it('treats a link to a folder, such as the 404 page\'s link home, as its index.html', () => {
    const dir = site({ 'index.html': '<p>', '404.html': '<a href="/">Home</a><a href="./">Back</a>' });
    const r = check(dir);
    expect(r.status, r.stderr).toBe(0);
  });

  it('fails on a picture the build points to but does not contain (the 2026-11-22 broken art)', () => {
    const dir = site({ 'index.html': '<script src="./assets/index-1.js"></script>', 'assets/index-1.js': 'new URL(`tank-1.png`,import.meta.url)', 'assets/tank-1.webp': 'x' });
    const r = check(dir);
    expect(r.status).toBe(1);
    expect(r.stderr).toContain('assets/index-1.js -> tank-1.png');
  });
});

describe('check-file-count', () => {
  it('counts the whole site, not only assets, and says what to do above the limit', () => {
    const dir = site({ 'index.html': '', 'assets/a.js': '', 'assets/b.js': '' });
    mkdirSync(join(dir, 'v/old'), { recursive: true });
    writeFileSync(join(dir, 'v/old/index.html'), '');
    const count = (most) => spawnSync(join(tools, 'check-file-count.sh'), [dir, String(most)], { encoding: 'utf8' });
    try {
      expect(count(4).status).toBe(0);
      const over = count(3);
      expect(over.status).toBe(1);
      expect(over.stderr).toContain('holds 4 files');
      expect(over.stderr).toContain('Run the deploy again later');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe('carry-assets', () => {
  it.each([true, false])('checks expired preload dependencies when old CSS is available: %s', async (available) => {
    const preload = 'const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=["./screen.css"])))=>i.map(i=>d[i]);';
    const prior = { files: { 'assets/screen.css': '2000-01-01', 'assets/old.js': '2000-01-01' } };
    const server = createServer((req, res) => {
      if (req.url === '/asset-history.json') return res.end(JSON.stringify(prior));
      if (req.url === '/assets/old.js') return res.end(preload);
      if (available && req.url === '/assets/screen.css') return res.end('div {background: url(./paper.webp)}');
      if (req.url === '/assets/paper.webp') return res.end('paper');
      res.writeHead(404).end();
    });
    const dist = site({ 'index.html': '<script src="./assets/current.js"></script>', 'assets/current.js': 'export {}' });
    await new Promise(ok => server.listen(0, '127.0.0.1', ok));
    try {
      mkdirSync(join(dist, 'v/old'), { recursive: true });
      writeFileSync(join(dist, 'v/old/index.html'), '<base href="../../"><script src="./assets/old.js"></script>');
      await promisify(execFile)(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', `http://127.0.0.1:${server.address().port}`]);
      expect(existsSync(join(dist, 'assets/old.js'))).toBe(true);
      expect(existsSync(join(dist, 'assets/screen.css'))).toBe(available);
      expect(existsSync(join(dist, 'assets/paper.webp'))).toBe(available);
      const retained = check(dist);
      expect(retained.status).toBe(0);
      if (available) {
        rmSync(join(dist, 'assets/screen.css'));
        expect(check(dist).status).toBe(1);
      } else {
        expect(retained.stderr).toContain('assets/old.js -> ./screen.css');
        // A current chunk naming that same missing CSS must still break the build.
        writeFileSync(join(dist, 'assets/current.js'), preload);
        const current = check(dist);
        expect(current.status).toBe(1);
        expect(current.stderr).toContain('assets/current.js -> ./screen.css');
      }
    } finally {
      server.close();
      rmSync(dist, { recursive: true, force: true });
    }
  });

  describe('--fallback', () => {
    const preload = 'const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=["./screen.css"])))=>i.map(i=>d[i]);';
    const type = { js: 'application/javascript', css: 'text/css; charset=utf-8', webp: 'image/webp' };
    /** A deployment serving `files`; `hits` lists what it was asked for. A number is sent as that HTTP status.
     *  `delays` holds back an answer by that many milliseconds. */
    async function deployment(files, delays = {}) {
      const hits = [];
      const server = createServer(async (q, r) => {
        hits.push(q.url.slice(1));
        await new Promise(ok => setTimeout(ok, delays[q.url.slice(1)] ?? 0));
        const f = files[q.url.slice(1)] ?? (files['*'] || 404);
        if (typeof f === 'number') { r.statusCode = f; return r.end(); }
        r.setHeader('content-type', f.type ?? type[q.url.split('.').pop()] ?? 'application/json');
        r.end(f.body ?? f);
      });
      await new Promise(ok => server.listen(0, '127.0.0.1', ok));
      return { hits, url: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
    }
    /** Build with one kept page (old.js -> screen.css -> paper.webp) whose styles the live site has lost. */
    async function carry(fallback, own = {}, { scripts = ['old.js'], liveFiles = { 'assets/old.js': preload }, delays } = {}) {
      const live = await deployment({ 'asset-history.json': '{"files":{}}', ...liveFiles }, delays);
      const old = await deployment(fallback);
      const dist = site({ 'index.html': '<script src="./assets/current.js"></script>', 'assets/current.js': 'export {}', ...own });
      mkdirSync(join(dist, 'v/old'), { recursive: true });
      writeFileSync(join(dist, 'v/old/index.html'), '<base href="../../">' + scripts.map(s => `<script src="./assets/${s}"></script>`).join(''));
      try {
        const out = await promisify(execFile)(process.execPath,
          [join(tools, 'carry-assets.mjs'), dist, '--from', live.url, '--fallback', old.url],
          { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } });
        const read = (f) => existsSync(join(dist, 'assets', f)) ? readFileSync(join(dist, 'assets', f), 'utf8') : null;
        return { ...out, hits: old.hits, css: read('screen.css'), art: read('paper.webp'), checked: check(dist),
          history: JSON.parse(readFileSync(join(dist, 'asset-history.json'), 'utf8')) };
      } finally {
        live.close(); old.close();
        rmSync(dist, { recursive: true, force: true });
      }
    }
    const css = 'div{background:url(./paper.webp)}';

    it('restores a lost style and the art it names, and asks for nothing the live site has', async () => {
      const r = await carry({ 'assets/old.js': 'wrong', 'assets/screen.css': css, 'assets/paper.webp': 'paper' });
      expect([r.css, r.art]).toEqual([css, 'paper']);
      expect(r.hits).toEqual(['assets/screen.css', 'assets/paper.webp']);
      expect(r.stdout).toContain(`2 lost files restored from a fallback (${css.length + 5} bytes)`);
      expect(r.history.unavailable).toEqual([]);
      expect(Object.keys(r.history.files)).toContain('assets/screen.css');
      expect(r.checked.stderr).toBe('');
    });

    it('restores a lost script even when a later one makes the fallback fail before the live site has answered', async () => {
      const r = await carry(
        { 'assets/a.js': preload, 'assets/b.js': 403 }, {},
        { scripts: ['a.js', 'b.js'], liveFiles: { 'assets/screen.css': css, 'assets/paper.webp': 'paper' }, delays: { 'assets/a.js': 180 } });
      expect(r.hits).toEqual(['assets/a.js', 'assets/b.js']);
      expect([r.css, r.art]).toEqual([css, 'paper']);
      expect(Object.keys(r.history.files)).toContain('assets/a.js');
      expect(Object.keys(r.history.files)).not.toContain('assets/b.js');
      expect(r.stderr).toContain('HTTP 403');
      expect(r.stderr).toMatch(/1 files referenced by kept builds were missing on .*, e\.g\. assets\/b\.js/);
    });

    it('never replaces a file of this build', async () => {
      const r = await carry({ 'assets/screen.css': css }, { 'assets/screen.css': 'mine' });
      expect(r.css).toBe('mine');
      expect(r.hits).toEqual([]);
    });

    it.each([
      ['refuses the deployment', { '*': 403 }, 'HTTP 403'],
      ['has lost the file too', {}, 'screen.css'],
      ['answers with a page', { 'assets/screen.css': { type: 'text/html', body: '<p>' } }, 'screen.css'],
      ['sends another type of file', { 'assets/screen.css': { type: 'image/webp', body: 'x' } }, 'as "image/webp"'],
    ])('only warns when it %s', async (_, files, warning) => {
      const r = await carry(files);
      expect(r.css).toBeNull();
      expect(r.stderr).toContain(warning);
      expect(r.history.unavailable).toEqual([['assets/old.js', 'assets/screen.css']]);
      expect(r.checked.status).toBe(0);
    });
  });

  it('copies another build\'s images and fonts without replacing this build\'s files, and records them', () => {
    const dist = site({ 'index.html': '<p>', 'assets/tank-NEW.webp': 'new' });
    const old = site({ 'index.html': '<p>', 'assets/tank-OLD.png': 'old', 'assets/tank-NEW.webp': 'other', 'assets/index-OLD.js': 'js' });
    execFileSync(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from-dir', old]);
    expect(readFileSync(join(dist, 'assets/tank-OLD.png'), 'utf8')).toBe('old');
    expect(readFileSync(join(dist, 'assets/tank-NEW.webp'), 'utf8')).toBe('new');
    expect(existsSync(join(dist, 'assets/index-OLD.js'))).toBe(false);
    const history = JSON.parse(readFileSync(join(dist, 'asset-history.json'), 'utf8')).files;
    expect(Object.keys(history)).toEqual(['assets/tank-NEW.webp', 'assets/tank-OLD.png']);
  });

  it('dates a file by the last build that used it, so long-lived art stays --keep-days (default 3) after its last build', async () => {
    const day = (n) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    const prior = { files: { 'assets/tank-NEW.webp': day(40), 'assets/gone-OLD.png': day(5), 'assets/kept-RECENT.png': day(2) } };
    const server = createServer((q, r) => {
      if (q.url === '/asset-history.json') return r.end(JSON.stringify(prior));
      if (q.url === '/assets/kept-RECENT.png') { r.setHeader('content-type', 'image/png'); return r.end('png'); }
      r.statusCode = 404; r.end();
    });
    await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
    const dist = site({ 'index.html': '<p>', 'assets/tank-NEW.webp': 'new' });
    try {
      const out = await new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', `http://127.0.0.1:${server.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, stdout) => (e ? fail(e) : ok(stdout))));
      expect(out).toContain('1 files carried');
    } finally {
      server.close();
    }
    const history = JSON.parse(readFileSync(join(dist, 'asset-history.json'), 'utf8')).files;
    expect(readFileSync(join(dist, 'assets/kept-RECENT.png'), 'utf8')).toBe('png');
    expect(history['assets/tank-NEW.webp']).toBe(day(0));
    expect(history['assets/kept-RECENT.png']).toBe(day(2));
    expect(history['assets/gone-OLD.png']).toBeUndefined();
  });

  it('carries older assets referenced by kept v/<id>/index.html pages while dropping unreferenced older assets', async () => {
    const day = (n) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    const prior = {
      files: {
        'assets/index-OLD.js': day(15),
        'assets/tank-OLD.webp': day(15),
        'assets/unreferenced-OLD.js': day(15),
      },
    };
    const server = createServer((q, r) => {
      if (q.url === '/asset-history.json') return r.end(JSON.stringify(prior));
      if (q.url === '/assets/index-OLD.js') { r.setHeader('content-type', 'application/javascript'); return r.end('new URL(`tank-OLD.webp`,import.meta.url)'); }
      if (q.url === '/assets/tank-OLD.webp') { r.setHeader('content-type', 'image/webp'); return r.end('webp'); }
      if (q.url === '/assets/unreferenced-OLD.js') { r.setHeader('content-type', 'application/javascript'); return r.end('unused'); }
      r.statusCode = 404; r.end();
    });
    await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
    const dist = site({ 'index.html': '<p>', 'assets/index-NEW.js': 'new' });
    mkdirSync(join(dist, 'v/old1111'), { recursive: true });
    writeFileSync(join(dist, 'v/old1111/index.html'), '<!doctype html><html><head><base href="../../" /><script type="module" src="./assets/index-OLD.js"></script></head><body></body></html>');
    try {
      const out = await new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', `http://127.0.0.1:${server.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, stdout) => (e ? fail(e) : ok(stdout))));
      expect(out).toContain('2 additional files carried for kept v/<id>/ builds');
    } finally {
      server.close();
    }
    const history = JSON.parse(readFileSync(join(dist, 'asset-history.json'), 'utf8')).files;
    expect(readFileSync(join(dist, 'assets/index-OLD.js'), 'utf8')).toContain('tank-OLD.webp');
    expect(readFileSync(join(dist, 'assets/tank-OLD.webp'), 'utf8')).toBe('webp');
    expect(existsSync(join(dist, 'assets/unreferenced-OLD.js'))).toBe(false);
    // Original date is preserved rather than bumped to today.
    expect(history['assets/index-OLD.js']).toBe(day(15));
    expect(history['assets/tank-OLD.webp']).toBe(day(15));
    expect(history['assets/unreferenced-OLD.js']).toBeUndefined();
  });

  it('retries transient 429 and 5xx responses when carrying assets from the live site', async () => {
    const day = (n) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    const prior = { files: { 'assets/flaky-ASSET.js': day(2) } };
    let hits = 0;
    const server = createServer((q, r) => {
      if (q.url === '/asset-history.json') return r.end(JSON.stringify(prior));
      if (q.url === '/assets/flaky-ASSET.js') {
        hits++;
        if (hits === 1) { r.statusCode = 503; return r.end('busy'); }
        if (hits === 2) { r.statusCode = 429; return r.end('slow down'); }
        r.setHeader('content-type', 'application/javascript');
        return r.end('export const ok = 1;');
      }
      r.statusCode = 404; r.end();
    });
    await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
    const dist = site({ 'index.html': '<p>' });
    try {
      const out = await new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', `http://127.0.0.1:${server.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, stdout) => (e ? fail(e) : ok(stdout))));
      expect(out).toContain('1 files carried');
    } finally {
      server.close();
    }
    expect(hits).toBe(3);
    expect(readFileSync(join(dist, 'assets/flaky-ASSET.js'), 'utf8')).toBe('export const ok = 1;');
  });

  it('retries when a 200 response disconnects mid-transfer', async () => {
    const day = (n) => new Date(Date.now() - n * 86_400_000).toISOString().slice(0, 10);
    const prior = { files: { 'assets/cut-ASSET.js': day(1) } };
    let hits = 0;
    const server = createServer((q, r) => {
      if (q.url === '/asset-history.json') return r.end(JSON.stringify(prior));
      if (q.url === '/assets/cut-ASSET.js') {
        hits++;
        if (hits === 1) {
          r.writeHead(200, { 'content-type': 'application/javascript', 'content-length': '64' });
          r.write('partial');
          r.socket?.destroy();
          return;
        }
        r.setHeader('content-type', 'application/javascript');
        return r.end('export const full = 2;');
      }
      r.statusCode = 404; r.end();
    });
    await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
    const dist = site({ 'index.html': '<p>' });
    try {
      const out = await new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', `http://127.0.0.1:${server.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, stdout) => (e ? fail(e) : ok(stdout))));
      expect(out).toContain('1 files carried');
    } finally {
      server.close();
    }
    expect(hits).toBe(2);
    expect(readFileSync(join(dist, 'assets/cut-ASSET.js'), 'utf8')).toBe('export const full = 2;');
  });

  it('exits nonzero when the live origin is unreachable, while still allowing a genuine 404 first deploy', async () => {
    // Unreachable port (closed immediately): must fail rather than write an empty history.
    const dead = createServer(() => {});
    await new Promise((ok) => dead.listen(0, '127.0.0.1', ok));
    const deadPort = dead.address().port;
    await new Promise((ok) => dead.close(ok));
    const distDead = site({ 'index.html': '<p>' });
    const deadErr = await new Promise((resolve) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), distDead, '--from', `http://127.0.0.1:${deadPort}`],
      { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e) => resolve(e)));
    expect(deadErr).not.toBeNull();
    expect(deadErr.code).not.toBe(0);

    // HTTP 403 denial: must fail immediately (1 hit, nonzero exit) rather than look like a first deploy.
    let deniedHits = 0;
    const denied = createServer((_q, r) => { deniedHits++; r.statusCode = 403; r.end('forbidden'); });
    await new Promise((ok) => denied.listen(0, '127.0.0.1', ok));
    const distDenied = site({ 'index.html': '<p>' });
    try {
      const deniedRes = await new Promise((resolve) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), distDenied, '--from', `http://127.0.0.1:${denied.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, _out, stderr) => resolve({ e, stderr })));
      expect(deniedRes.e).not.toBeNull();
      expect(deniedRes.e.code).not.toBe(0);
      expect(deniedRes.stderr).toContain('HTTP 403');
      expect(deniedHits).toBe(1);
    } finally {
      denied.close();
    }

    // Genuine first deploy (404 on asset-history.json and index.html): succeeds cleanly.
    const empty = createServer((_q, r) => { r.statusCode = 404; r.end(); });
    await new Promise((ok) => empty.listen(0, '127.0.0.1', ok));
    const distFirst = site({ 'index.html': '<p>', 'assets/first-A.js': 'js' });
    try {
      const out = await new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), distFirst, '--from', `http://127.0.0.1:${empty.address().port}`],
        { env: { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' } }, (e, stdout) => (e ? fail(e) : ok(stdout))));
      expect(out).toContain('nothing at');
    } finally {
      empty.close();
    }
  });
});
