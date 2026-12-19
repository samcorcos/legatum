// desktop/serve.cjs: how the desktop app serves its own files to its window.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { serve, resolveFile, parseRange } = require('../serve.cjs');

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'legatum-serve-'));
fs.writeFileSync(path.join(root, 'index.html'), '<!doctype html><p>Legatum</p>');
fs.mkdirSync(path.join(root, 'assets'));
fs.writeFileSync(path.join(root, 'assets', 'legatum_bg-1.wasm'), Buffer.from([0, 97, 115, 109]));
fs.mkdirSync(path.join(root, 'cinematics', 'unit'), { recursive: true });
fs.writeFileSync(path.join(root, 'cinematics', 'unit', 'film.mp4'), '0123456789');
fs.mkdirSync(path.join(root, 'v', 'abc'), { recursive: true });
fs.writeFileSync(path.join(root, 'v', 'abc', 'index.html'), 'kept build');
fs.writeFileSync(path.join(os.tmpdir(), 'legatum-secret.txt'), 'secret');

test('serves the start page with the website\'s content security policy', async () => {
  const r = await serve(root, '/');
  assert.equal(r.status, 200);
  assert.equal(r.headers.get('content-type'), 'text/html; charset=utf-8');
  assert.match(r.headers.get('content-security-policy'), /script-src 'self' 'wasm-unsafe-eval'/);
  assert.equal(await r.text(), '<!doctype html><p>Legatum</p>');
  assert.equal(await (await serve(root, '/v/abc/')).text(), 'kept build');
});

test('serves the engine as WebAssembly, which streaming compilation requires', async () => {
  const r = await serve(root, '/assets/legatum_bg-1.wasm');
  assert.equal(r.headers.get('content-type'), 'application/wasm');
  assert.deepEqual([...new Uint8Array(await r.arrayBuffer())], [0, 97, 115, 109]);
});

test('answers byte ranges, as film and music players ask', async () => {
  const part = await serve(root, '/cinematics/unit/film.mp4', { range: 'bytes=2-5' });
  assert.equal(part.status, 206);
  assert.equal(part.headers.get('content-range'), 'bytes 2-5/10');
  assert.equal(part.headers.get('content-length'), '4');
  assert.equal(part.headers.get('content-type'), 'video/mp4');
  assert.equal(await part.text(), '2345');
  assert.equal(await (await serve(root, '/cinematics/unit/film.mp4', { range: 'bytes=7-' })).text(), '789');
  assert.equal(await (await serve(root, '/cinematics/unit/film.mp4', { range: 'bytes=-3' })).text(), '789');
  const beyond = await serve(root, '/cinematics/unit/film.mp4', { range: 'bytes=20-' });
  assert.equal(beyond.status, 416);
  assert.equal(beyond.headers.get('content-range'), 'bytes */10');
  const head = await serve(root, '/cinematics/unit/film.mp4', { method: 'HEAD' });
  assert.equal(head.headers.get('content-length'), '10');
  assert.equal(await head.text(), '');
});

test('is 404 for anything not in the build, and never reads outside it', async () => {
  assert.equal((await serve(root, '/missing.js')).status, 404);
  assert.equal((await serve(root, '/assets')).status, 404);
  for (const p of ['/../legatum-secret.txt', '/%2e%2e/legatum-secret.txt', '/assets/..%2f..%2flegatum-secret.txt', '/%00', '/%E0%A4%A']) {
    const r = await serve(root, p);
    assert.equal(r.status, 404, p);
  }
  assert.equal(resolveFile(root, '/../x'), path.join(path.resolve(root), 'x'));
});

test('parses single ranges only', () => {
  assert.equal(parseRange(undefined, 10), null);
  assert.equal(parseRange('bytes=0-1,4-5', 10), null);
  assert.equal(parseRange('items=0-1', 10), null);
  assert.deepEqual(parseRange('bytes=0-99', 10), [0, 9]);
  assert.equal(parseRange('bytes=5-2', 10), 'unsatisfiable');
});
