// The installed apps' web build (tools/release/app-dist.sh) never holds the optional 3D map.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { expect, it } from 'vitest';

it('builds the apps without the 3D map, whatever the shell has set', () => {
  const root = mkdtempSync(join(tmpdir(), 'app-dist-'));
  try {
    mkdirSync(join(root, 'tools/release'), { recursive: true });
    mkdirSync(join(root, 'scripts'));
    cpSync(resolve(import.meta.dirname, '../../tools/release/app-dist.sh'), join(root, 'tools/release/app-dist.sh'));
    // Stands in for the web build: it says what it was asked for and stops the script there.
    writeFileSync(join(root, 'scripts/build-web.sh'), '#!/bin/sh\necho "map=$LEGATUM_WEB_MAP"\nexit 9\n', { mode: 0o755 });
    const run = spawnSync(join(root, 'tools/release/app-dist.sh'), { encoding: 'utf8', env: { ...process.env, LEGATUM_WEB_MAP: '1' } });
    expect(run.stdout).toBe('map=0\n');
    expect(run.status).toBe(9);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
