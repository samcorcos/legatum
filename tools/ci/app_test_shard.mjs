#!/usr/bin/env node
// Interleave Vitest test files evenly across N shards so clustered slow suites (such as
// `src/test/*.wasm.test.ts`, which Vitest's alphabetical `--shard` puts into the last shard)
// spread evenly across every shard.
//
// Usage:
//   node tools/ci/app_test_shard.mjs <shard> <total>   # prints relative paths under app/
//   node tools/ci/app_test_shard.mjs check <total>     # proves every test file lands in exactly one shard
import { readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = fileURLToPath(new URL('../../app', import.meta.url));
const EXCLUDE = new Set(['src/artDistinct.test.ts']);
// Slowest suites placed first so snake-interleaving spreads them across distinct shards
// instead of letting alphabetical modulo luck stack multiple 50s+ files onto one runner.
const HEAVY_ORDER = [
  'src/client.wasm.test.ts',
  'src/report.wasm.test.ts',
  'src/ui/ask/askClaude.test.tsx',
  'src/screens/TitleScreen.test.tsx',
  'src/map/MapCanvas.table.test.ts',
  'src/ui/CityPanel.test.tsx',
  'src/map/surfacePrivacy.wasm.test.ts',
  'src/combatFx.wasm.test.ts',
  'src/map/unitPoses.test.ts',
  'src/ui/commandTopics.test.ts',
  'src/music.wasm.test.ts',
  'src/ui/CommandBar.test.tsx',
  'src/map/MapCanvas.test.ts',
  'src/celebrate/MomentLane.test.tsx',
  'src/training.wasm.test.ts',
];

function walk(dir, pred, out) {
  for (const ent of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, ent.name);
    if (ent.isDirectory()) walk(full, pred, out);
    else if (ent.isFile() && pred(ent.name)) {
      const rel = relative(APP, full).replace(/\\/g, '/');
      if (!EXCLUDE.has(rel)) out.push(rel);
    }
  }
}

function allTestFiles() {
  const out = [];
  walk(join(APP, 'src'), (n) => /\.test\.tsx?$/.test(n), out);
  walk(join(APP, 'scripts'), (n) => /\.test\.mjs$/.test(n), out);
  out.sort();
  const present = new Set(out);
  const heavy = HEAVY_ORDER.filter((f) => present.has(f));
  const heavySet = new Set(heavy);
  return [...heavy, ...out.filter((f) => !heavySet.has(f))];
}

function shardFiles(files, shard, total) {
  return files.filter((_, i) => {
    const row = Math.floor(i / total);
    const col = i % total;
    const slot = row % 2 === 0 ? col : total - 1 - col;
    return slot === shard - 1;
  });
}

const [, , arg1, arg2] = process.argv;
if (arg1 === 'check') {
  const total = Number(arg2);
  if (!Number.isInteger(total) || total < 1) {
    console.error('usage: app_test_shard.mjs check <total>');
    process.exit(2);
  }
  const files = allTestFiles();
  const seen = [];
  for (let s = 1; s <= total; s++) seen.push(...shardFiles(files, s, total));
  if (seen.length !== files.length || new Set(seen).size !== files.length) {
    console.error('app_test_shard: shards do not partition all test files cleanly');
    process.exit(1);
  }
  const lower = files.map((f) => f.toLowerCase());
  for (let i = 0; i < files.length; i++) {
    for (let j = i + 1; j < files.length; j++) {
      if (lower[j].includes(lower[i]) || lower[i].includes(lower[j])) {
        console.error(`app_test_shard: ${files[i]} and ${files[j]} overlap case-insensitively (ambiguous Vitest filter)`);
        process.exit(1);
      }
    }
  }
  console.log(`app_test_shard: ${files.length} files partitioned across ${total} shards`);
} else {
  const shard = Number(arg1);
  const total = Number(arg2);
  if (!Number.isInteger(shard) || !Number.isInteger(total) || shard < 1 || shard > total) {
    console.error('usage: app_test_shard.mjs <shard> <total>');
    process.exit(2);
  }
  for (const f of shardFiles(allTestFiles(), shard, total)) console.log(f);
}
