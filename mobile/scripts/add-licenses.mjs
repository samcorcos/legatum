#!/usr/bin/env node
// Adds the app shell's own open-source components to the web build's licence notices, so the iPhone app
// carries them too (in the game under How to Play, Credits).
//
//   node mobile/scripts/add-licenses.mjs [DIST]      DIST defaults to app/dist
//
// tools/release/third-party-licenses.mjs writes THIRD_PARTY_LICENSES.txt for the web build. The iPhone app adds
// the Rust crates only its native engine links (added first, via third-party-licenses.mjs --append-native) and the packages in mobile/package.json's "dependencies" (Capacitor and its plugins) to the binary; this appends
// their names, versions and licence texts in the same layout. Needs `npm ci` in mobile/. Running it twice
// changes nothing.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MOBILE = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dist = path.resolve(process.argv[2] ?? path.join(MOBILE, '../app/dist'));
const out = path.join(dist, 'THIRD_PARTY_LICENSES.txt');
const HEADING = 'iPhone app';

try {
  if (!fs.existsSync(out)) throw new Error(`${out} is missing: build the web version first (scripts/build-web.sh)`);
  // The native engine's Rust crates come first (they need cargo and the repo's lockfile).
  execFileSync('node', [path.join(MOBILE, '../tools/release/third-party-licenses.mjs'), '--append-native', dist], { stdio: 'inherit' });
  const current = fs.readFileSync(out, 'utf8');
  const rule = '='.repeat(100);
  if (current.includes(`\n${rule}\n${HEADING}\n${rule}\n`)) {
    console.log('add-licenses: shell packages already added');
    process.exit(0);
  }
  const names = Object.keys(JSON.parse(fs.readFileSync(path.join(MOBILE, 'package.json'), 'utf8')).dependencies ?? {}).sort();
  const texts = new Map(); // licence text -> the packages under it
  const listed = [];
  for (const name of names) {
    const dir = path.join(MOBILE, 'node_modules', name);
    if (!fs.existsSync(dir)) throw new Error(`${name} is not installed: run npm ci in mobile/ first`);
    const pkg = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8'));
    const file = fs.readdirSync(dir).find((f) => /^licen[sc]e/i.test(f));
    if (!file) throw new Error(`${name} ships no licence file`);
    const text = fs.readFileSync(path.join(dir, file), 'utf8').replace(/\r\n/g, '\n').replace(/[ \t]+$/gm, '').trim();
    listed.push(`  ${pkg.name} ${pkg.version}  ${pkg.license ?? 'see licence text'}`);
    texts.set(text, [...(texts.get(text) ?? []), `${pkg.name} ${pkg.version} (${file})`]);
  }
  const lines = ['', rule, HEADING, rule, '', `The iPhone app also includes these open-source components (${listed.length}):`, ...listed, ''];
  for (const [text, users] of texts) lines.push(rule, `Used by: ${users.join(', ')}`, rule, '', text, '');
  fs.writeFileSync(out, `${current.replace(/\n*$/, '\n')}${lines.join('\n')}`);
  console.log(`add-licenses: added ${listed.length} packages to ${out}`);
} catch (error) {
  console.error(`add-licenses: ${error.message}`);
  process.exit(1);
}
