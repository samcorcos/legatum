// tools/release/keep-builds.mjs: each build stays playable at v/<id>/ for a while and is listed in versions.json,
// so an older save opens in the build that wrote it while that is kept, then in a kept build with matching rules (app/src/platform/versions.ts reads the list).
import { execFile, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { startStaticServer } from '../e2e-hosted/serve.mjs';

const tools = resolve(__dirname, '../../tools/release');
const env = { ...process.env, NO_PROXY: '127.0.0.1', no_proxy: '127.0.0.1' };

function build(id) {
  const dir = mkdtempSync(join(tmpdir(), 'keep-builds-'));
  const files = {
    'index.html': `<!doctype html><html><head><meta charset="UTF-8" /><script type="module" src="./assets/index-${id}.js"></script></head><body></body></html>`,
    [`assets/index-${id}.js`]: `new URL(\`tank-${id}.webp\`,import.meta.url)`,
    [`assets/tank-${id}.webp`]: 'art',
    [`terrain/grass-${id}.webp`]: 'grass',
    '404.html': '<html><body>There is nothing at this address</body></html>',
  };
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true });
    writeFileSync(join(dir, name), text);
  }
  return dir;
}

const keep = (dist, id, rules, from) => new Promise((ok, fail) => execFile(process.execPath,
  [join(tools, 'keep-builds.mjs'), dist, '--id', id, '--rules', String(rules), '--protocol', '1', '--label', `Version 0.1.0 · web ${id}`, ...(from ? ['--from', from] : [])],
  { env }, (e, stdout, stderr) => (e ? fail(new Error(stderr || String(e))) : ok(stdout))));
const carry = (dist, from) => new Promise((ok, fail) => execFile(process.execPath, [join(tools, 'carry-assets.mjs'), dist, '--from', from],
  { env }, (e, stdout, stderr) => (e ? fail(new Error(stderr || String(e))) : ok(stdout))));
const versions = (dist) => JSON.parse(readFileSync(join(dist, 'versions.json'), 'utf8'));

describe('keep-builds', () => {
  it('publishes the build at v/<id>/ with a base at the site root, and the refs check follows the base', async () => {
    const dist = build('aaa1111');
    await keep(dist, 'aaa1111', 49);
    const page = readFileSync(join(dist, 'v/aaa1111/index.html'), 'utf8');
    expect(page).toMatch(/<head>\n {4}<base href="\.\.\/\.\.\/" \/>/);
    const list = versions(dist);
    expect(list.builds.map((b) => [b.id, b.rules, b.retiredAt])).toEqual([['aaa1111', 49, null]]);
    expect(list.publicFiles).toEqual(['terrain/grass-aaa1111.webp']);
    const r = spawnSync(process.execPath, [join(tools, 'check-dist-refs.mjs'), dist], { encoding: 'utf8' });
    expect(r.status, r.stderr).toBe(0);
  });

  it('keeps the live site\'s earlier builds and the root files they used, and retires the one it replaces', async () => {
    const first = build('aaa1111');
    await keep(first, 'aaa1111', 49);
    const live = await startStaticServer(0, first);
    const next = build('bbb2222');
    try {
      await carry(next, live.url);
      const out = await keep(next, 'bbb2222', 50, live.url);
      expect(out).toContain('kept 1 earlier builds');
    } finally {
      await live.close();
    }
    const list = versions(next);
    expect(list.builds.map((b) => [b.id, b.rules])).toEqual([['bbb2222', 50], ['aaa1111', 49]]);
    expect(list.builds[0].retiredAt).toBeNull();
    expect(typeof list.builds[1].retiredAt).toBe('string');
    expect(existsSync(join(next, 'v/aaa1111/index.html'))).toBe(true);
    // The old build's script, art and root file are all still on the site.
    expect(existsSync(join(next, 'assets/index-aaa1111.js'))).toBe(true);
    expect(existsSync(join(next, 'terrain/grass-aaa1111.webp'))).toBe(true);
    const r = spawnSync(process.execPath, [join(tools, 'check-dist-refs.mjs'), next], { encoding: 'utf8' });
    expect(r.status, r.stderr).toBe(0);
  });

  it('drops a build retired longer ago than --keep-days', async () => {
    const first = build('aaa1111');
    await keep(first, 'aaa1111', 49);
    const list = versions(first);
    list.builds.push({ id: 'old0000', label: '', rules: 48, protocol: 1, deployedAt: '2026-01-01T00:00:00Z', retiredAt: '2026-01-02T00:00:00Z' });
    writeFileSync(join(first, 'versions.json'), JSON.stringify(list));
    const live = await startStaticServer(0, first);
    const next = build('bbb2222');
    try {
      await keep(next, 'bbb2222', 50, live.url);
    } finally {
      await live.close();
    }
    expect(versions(next).builds.map((b) => b.id)).toEqual(['bbb2222', 'aaa1111']);
  });

  it('keeps every page in order when they are fetched together, and fails only on a page it needs', async () => {
    const ago = (days) => new Date(Date.now() - days * 86_400_000).toISOString();
    const ids = Array.from({ length: 40 }, (_, i) => `b${String(i).padStart(3, '0')}`);
    const page = (id) => `<!doctype html><html><head><base href="../../" /></head><body>${id}</body></html>`;
    const listed = ids.map((id, i) => ({ id, label: '', rules: 60, protocol: 1, deployedAt: ago(0.1 + i / 100), retiredAt: ago(0.05) }));
    // Newest for rules 58 is good, so the older rules 58 page, which breaks, is never needed.
    listed.push({ id: 'good58', label: '', rules: 58, protocol: 1, deployedAt: ago(11), retiredAt: ago(10) });
    listed.push({ id: 'broken58', label: '', rules: 58, protocol: 1, deployedAt: ago(16), retiredAt: ago(15) });
    let needBroken = false;
    const server = createServer((req, res) => {
      const id = /^\/v\/([^/]+)\//.exec(req.url)?.[1];
      if (req.url === '/versions.json') {
        res.end(JSON.stringify({ builds: needBroken ? listed.filter((b) => b.id !== 'good58') : listed, publicFiles: [] }));
      } else if (id === 'broken58') req.socket.destroy();
      // Later builds answer first.
      else if (id) setTimeout(() => res.end(page(id)), Math.max(0, 40 - Number(id.slice(1) || 0)));
      else { res.statusCode = 404; res.end(); }
    });
    await new Promise((done) => server.listen(0, '127.0.0.1', done));
    const from = `http://127.0.0.1:${server.address().port}`;
    try {
      const dist = build('new0000');
      await keep(dist, 'new0000', 61, from);
      expect(versions(dist).builds.map((b) => b.id)).toEqual(['new0000', ...ids, 'good58']);
      for (const id of ids) expect(readFileSync(join(dist, 'v', id, 'index.html'), 'utf8')).toContain(id);
      needBroken = true;
      await expect(keep(build('new0001'), 'new0001', 61, from)).rejects.toThrow();
    } finally {
      server.closeAllConnections();
      await new Promise((done) => server.close(done));
    }
  });

  it('keeps all deploys for 3 days plus the newest build per RULES_VERSION for 30 days, and carries only their assets', async () => {
    const isoAgo = (days) => new Date(Date.now() - days * 86_400_000).toISOString();
    const dayAgo = (days) => isoAgo(days).slice(0, 10);
    const liveDir = build('r50a');
    await keep(liveDir, 'r50a', 50);

    // Seed earlier builds on the live site:
    // - r50a: rules 50, retired 1d ago (within 3d -> kept)
    // - r50b: rules 50, retired 5d ago (same rules as current, past 3d -> pruned)
    // - r49new: rules 49, retired 10d ago (newest for rules 49 within 30d -> kept, assets carried)
    // - r49old: rules 49, retired 15d ago (superseded rules 49, past 3d -> pruned, assets dropped)
    // - r48exp: rules 48, retired 35d ago (past 30d -> pruned)
    const addBuild = (id, days) => {
      mkdirSync(join(liveDir, 'v', id), { recursive: true });
      writeFileSync(join(liveDir, 'v', id, 'index.html'),
        `<!doctype html><html><head><base href="../../" /><script type="module" src="./assets/index-${id}.js"></script></head><body></body></html>`);
      writeFileSync(join(liveDir, `assets/index-${id}.js`), `new URL(\`tank-${id}.webp\`,import.meta.url)`);
      writeFileSync(join(liveDir, `assets/tank-${id}.webp`), `art-${id}`);
      return { [`assets/index-${id}.js`]: dayAgo(days), [`assets/tank-${id}.webp`]: dayAgo(days) };
    };
    const historyFiles = {
      'assets/index-r50a.js': dayAgo(1),
      'assets/tank-r50a.webp': dayAgo(1),
      ...addBuild('r50b', 5),
      ...addBuild('r49new', 10),
      ...addBuild('r49old', 15),
      ...addBuild('r48exp', 35),
    };
    writeFileSync(join(liveDir, 'asset-history.json'), JSON.stringify({ files: historyFiles }));
    writeFileSync(join(liveDir, 'versions.json'), JSON.stringify({
      builds: [
        { id: 'r50a', label: '', rules: 50, protocol: 1, deployedAt: isoAgo(1.5), retiredAt: isoAgo(1) },
        { id: 'r50b', label: '', rules: 50, protocol: 1, deployedAt: isoAgo(6), retiredAt: isoAgo(5) },
        { id: 'r49new', label: '', rules: 49, protocol: 1, deployedAt: isoAgo(11), retiredAt: isoAgo(10) },
        { id: 'r49old', label: '', rules: 49, protocol: 1, deployedAt: isoAgo(16), retiredAt: isoAgo(15) },
        { id: 'r48exp', label: '', rules: 48, protocol: 1, deployedAt: isoAgo(36), retiredAt: isoAgo(35) },
      ],
      publicFiles: [],
    }));

    const live = await startStaticServer(0, liveDir);
    const next = build('cur50');
    try {
      // scripts/build-web.sh runs keep-builds before carry-assets so kept v/<id>/ pages are crawled.
      await keep(next, 'cur50', 50, live.url);
      await carry(next, live.url);
    } finally {
      await live.close();
    }

    expect(versions(next).builds.map((b) => b.id)).toEqual(['cur50', 'r50a', 'r49new']);
    expect(existsSync(join(next, 'v/r50a/index.html'))).toBe(true);
    expect(existsSync(join(next, 'v/r49new/index.html'))).toBe(true);
    expect(existsSync(join(next, 'v/r50b/index.html'))).toBe(false);
    expect(existsSync(join(next, 'v/r49old/index.html'))).toBe(false);
    expect(existsSync(join(next, 'v/r48exp/index.html'))).toBe(false);

    // 10-day-old r49new assets are carried because v/r49new/index.html is kept; pruned builds' assets are dropped.
    expect(existsSync(join(next, 'assets/index-r49new.js'))).toBe(true);
    expect(existsSync(join(next, 'assets/tank-r49new.webp'))).toBe(true);
    expect(existsSync(join(next, 'assets/index-r50b.js'))).toBe(false);
    expect(existsSync(join(next, 'assets/index-r49old.js'))).toBe(false);
    expect(existsSync(join(next, 'assets/tank-r49old.webp'))).toBe(false);

    // Every kept build's references resolve cleanly.
    const r = spawnSync(process.execPath, [join(tools, 'check-dist-refs.mjs'), next], { encoding: 'utf8' });
    expect(r.status, r.stderr).toBe(0);
  });
});
