// desktop/serve.cjs: how the desktop app serves its own files to its window.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {
  serve,
  resolveFile,
  parseRange,
  safeExternalUrl,
  isAppUrl,
  isAllowedPermissionOrigin,
} = require('../serve.cjs');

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

test('refuses symlink escapes outside the build root (file and directory symlinks)', async () => {
  const secretPath = path.join(os.tmpdir(), 'legatum-secret.txt');
  fs.symlinkSync(secretPath, path.join(root, 'escape-file.txt'));
  fs.symlinkSync(os.tmpdir(), path.join(root, 'escape-dir'));
  // An internal symlink staying within root is still allowed.
  fs.symlinkSync(path.join(root, 'index.html'), path.join(root, 'alias.html'));

  assert.equal((await serve(root, '/escape-file.txt')).status, 404);
  assert.equal((await serve(root, '/escape-dir/legatum-secret.txt')).status, 404);
  const internal = await serve(root, '/alias.html');
  assert.equal(internal.status, 200);
  assert.equal(await internal.text(), '<!doctype html><p>Legatum</p>');
});

test('refuses backslashes, non-string pathnames, and directory-prefix sibling bypasses', async () => {
  const sibling = `${root}-sibling`;
  fs.mkdirSync(sibling, { recursive: true });
  fs.writeFileSync(path.join(sibling, 'leak.txt'), 'sibling-secret');
  for (const bad of ['/%5c..%5clegatum-secret.txt', '/assets\\..\\index.html', '/..\\legatum-secret.txt', '/%5cindex.html']) {
    assert.equal(resolveFile(root, bad), null, bad);
    assert.equal((await serve(root, bad)).status, 404, bad);
  }
  assert.equal(resolveFile(root, undefined), null);
  assert.equal(resolveFile(root, null), null);
  assert.equal((await serve(root, `/../${path.basename(sibling)}/leak.txt`)).status, 404);
  fs.rmSync(sibling, { recursive: true, force: true });
});

test('refuses HTTP methods other than GET and HEAD', async () => {
  for (const method of ['POST', 'PUT', 'DELETE', 'PATCH', 'OPTIONS']) {
    const r = await serve(root, '/', { method });
    assert.equal(r.status, 405, method);
    assert.equal(r.headers.get('allow'), 'GET, HEAD');
    assert.equal(await r.text(), '');
  }
  const headLower = await serve(root, '/', { method: 'head' });
  assert.equal(headLower.status, 200);
  assert.equal(await headLower.text(), '');
});

test('handles malformed, non-string, empty-file, and overflow Range headers safely', async () => {
  fs.writeFileSync(path.join(root, 'empty.txt'), '');
  assert.equal(parseRange(123, 10), null);
  assert.equal(parseRange('bytes=0-0', 0), 'unsatisfiable');
  assert.equal(parseRange('bytes=-0', 10), 'unsatisfiable');
  assert.equal(parseRange('bytes=-5', 0), 'unsatisfiable');
  assert.equal(parseRange('bytes=0-5', -1), 'unsatisfiable');
  assert.equal(parseRange('bytes=0-5', Number.NaN), 'unsatisfiable');
  assert.equal(parseRange(`bytes=${'9'.repeat(320)}-`, 10), 'unsatisfiable');
  assert.deepEqual(parseRange(`bytes=-${'9'.repeat(320)}`, 10), [0, 9]);
  assert.deepEqual(parseRange(`bytes=2-${'9'.repeat(320)}`, 10), [2, 9]);
  const emptyRange = await serve(root, '/empty.txt', { range: 'bytes=0-0' });
  assert.equal(emptyRange.status, 416);
  assert.equal(emptyRange.headers.get('content-range'), 'bytes */0');
  const emptyFull = await serve(root, '/empty.txt');
  assert.equal(emptyFull.status, 200);
  assert.equal(emptyFull.headers.get('content-length'), '0');
});

test('validates external URLs, app-origin URLs, and permission origins strictly', () => {
  assert.equal(safeExternalUrl('https://playlegatum.com/privacy'), 'https://playlegatum.com/privacy');
  assert.equal(safeExternalUrl('  https://playlegatum.com/path\t\n'), 'https://playlegatum.com/path');
  for (const bad of [
    'http://playlegatum.com/',
    'javascript:alert(1)',
    'file:///etc/passwd',
    'data:text/html,hi',
    'legatum://app/',
    'https://user:pass@example.com/',
    'https://user@example.com/',
    'not a url',
    '',
    null,
    undefined,
  ]) {
    assert.equal(safeExternalUrl(bad), null, String(bad));
  }

  const origin = 'legatum://app';
  assert.equal(isAppUrl('legatum://app/', origin), true);
  assert.equal(isAppUrl('legatum://app/v/abc/?join=room1', origin), true);
  for (const bad of [
    'legatum://app.evil.com/',
    'legatum://evil/',
    'legatum:app/',
    'legatum://user:pass@app/',
    'https://app/',
    'javascript:alert(1)',
    'file:///etc/passwd',
    'not a url',
    '',
    null,
  ]) {
    assert.equal(isAppUrl(bad, origin), false, String(bad));
  }

  assert.equal(isAllowedPermissionOrigin('legatum://app', '', origin), true);
  assert.equal(isAllowedPermissionOrigin('legatum://app/', '', origin), true);
  assert.equal(isAllowedPermissionOrigin('', 'legatum://app/index.html', origin), true);
  assert.equal(isAllowedPermissionOrigin('https://evil.com', 'legatum://app/', origin), false);
  assert.equal(isAllowedPermissionOrigin('legatum://evil', 'legatum://app/', origin), false);
  assert.equal(isAllowedPermissionOrigin('', 'https://evil.com/', origin), false);
  assert.equal(isAllowedPermissionOrigin('', '', origin), false);
});
