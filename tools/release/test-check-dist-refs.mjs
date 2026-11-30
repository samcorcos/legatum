import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { refsIn } from './check-dist-refs-lib.mjs';

test('relative side-effect imports survive Vite minification and whitespace', () => {
  for (const ext of ['.js', '.mjs']) {
    assert.deepEqual(refsIn(`import"./compact.js"; import '../parent.js'; import\n "./newline.js";`, ext),
      ['./compact.js', '../parent.js', './newline.js']);
  }
});

test('existing dependency forms remain recognized without duplicate side-effect matches', () => {
  assert.deepEqual(refsIn(`import("./lazy.js"); import { value } from "./named.js";
    new URL("./engine.wasm", import.meta.url); const deps = ["assets/style.css"];`, '.js'),
  ['./engine.wasm', './lazy.js', './named.js', 'assets/style.css']);
  assert.deepEqual(refsIn(`import 'package'; import 'https://example.com/module.js';`, '.js'), []);
});

test('build validation fails for a missing side-effect chunk and passes once present', () => {
  const root = mkdtempSync(join(tmpdir(), 'legatum-dist-refs-'));
  try {
    mkdirSync(join(root, 'assets'));
    writeFileSync(join(root, 'index.html'), '<script type="module" src="/assets/main.js"></script>');
    writeFileSync(join(root, 'assets/main.js'), 'import"./side-effect.js";');
    const check = () => spawnSync(process.execPath,
      [fileURLToPath(new URL('./check-dist-refs.mjs', import.meta.url)), root], { encoding: 'utf8' });
    const missing = check();
    assert.equal(missing.status, 1, missing.stderr);
    assert.match(missing.stderr, /assets\/main\.js -> \.\/side-effect\.js/);
    writeFileSync(join(root, 'assets/side-effect.js'), 'globalThis.ready = true;');
    const present = check();
    assert.equal(present.status, 0, present.stderr);
    assert.match(present.stdout, /all 2 references/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
