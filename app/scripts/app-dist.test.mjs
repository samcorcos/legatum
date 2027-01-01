// The desktop app's web build (tools/release/app-dist.sh) always holds the 3D map.
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { expect, it } from 'vitest';

it('builds the desktop app with the 3D map, whatever the shell has set', () => {
  const root = mkdtempSync(join(tmpdir(), 'app-dist-'));
  try {
    mkdirSync(join(root, 'tools/release'), { recursive: true });
    mkdirSync(join(root, 'scripts'));
    cpSync(resolve(import.meta.dirname, '../../tools/release/app-dist.sh'), join(root, 'tools/release/app-dist.sh'));
    // Stands in for the web build: it says what it was asked for and stops the script there.
    writeFileSync(join(root, 'scripts/build-web.sh'), '#!/bin/sh\necho "map=$LEGATUM_WEB_MAP"\nexit 9\n', { mode: 0o755 });
    const run = spawnSync(join(root, 'tools/release/app-dist.sh'), { encoding: 'utf8', env: { ...process.env, LEGATUM_WEB_MAP: '0' } });
    expect(run.stdout).toBe('map=1\n');
    expect(run.status).toBe(9);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
