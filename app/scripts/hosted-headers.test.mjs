// app/hosted/_headers, as e2e-hosted/serve.mjs applies it: the 3D map's binary files leave under a type Cloudflare compresses,
// and arrive as they were written.
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, extname, join, resolve } from 'node:path';
import { expect, it } from 'vitest';
import { startStaticServer } from '../e2e-hosted/serve.mjs';

const packs = resolve(__dirname, '../../assets/tabletop');
/** The types in use here that are on Cloudflare's list, and the pictures, which are compressed already. */
const SMALL = ['application/json', 'application/x-protobuf', 'image/webp'];

it('sends every kind of file the 3D map loads under a type Cloudflare compresses', async () => {
  const kinds = new Map(readdirSync(packs, { recursive: true, withFileTypes: true }).filter((f) => f.isFile())
    .map((f) => [extname(f.name), join(f.parentPath, f.name).slice(packs.length + 1)]));
  expect([...kinds.keys()]).toEqual(expect.arrayContaining(['.v', '.i', '.f32', '.u16']));
  const dist = mkdtempSync(join(tmpdir(), 'hosted-headers-'));
  copyFileSync(resolve(__dirname, '../hosted/_headers'), join(dist, '_headers'));
  for (const file of [...kinds.values()].map((f) => `map-gpu/board/${f}`).concat('elsewhere/mesh.v')) {
    mkdirSync(dirname(join(dist, file)), { recursive: true });
    writeFileSync(join(dist, file), new Uint8Array([0, 255, 13, 10, 128]));
  }
  const server = await startStaticServer(0, dist);
  try {
    for (const [kind, file] of kinds) {
      const res = await fetch(`${server.url}/map-gpu/board/${file}?v=0123456789abcdef`);
      expect(SMALL, kind).toContain(res.headers.get('content-type'));
      expect(res.headers.get('x-content-type-options'), kind).toBe('nosniff');
      expect([...new Uint8Array(await res.arrayBuffer())], kind).toEqual([0, 255, 13, 10, 128]);
    }
    expect((await fetch(`${server.url}/elsewhere/mesh.v`)).headers.get('content-type')).toBe('application/octet-stream');
  } finally {
    await server.close();
    rmSync(dist, { recursive: true });
  }
  expect(readFileSync(resolve(__dirname, '../hosted/_headers'), 'utf8').split('\n').filter((l) => /^\/.*\*.*\*/.test(l))).toEqual([]); // Pages allows one `*`.
});
