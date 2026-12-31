// @vitest-environment node
// Every people has its own painted advisor, in both poses and as a face, cut out so the map shows round him.
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { FACTIONS } from '../data';

const art = new URL('../assets/art/advisors/', import.meta.url).pathname;
const masters = new Set((JSON.parse(readFileSync(new URL('../../../tools/art/sources-manifest.json', import.meta.url), 'utf8')) as { files: { path: string }[] }).files.map((f) => f.path));

describe('painted advisors', () => {
  it.each(FACTIONS)('%s has both poses, a face, a prompt and its masters', (faction) => {
    const id = faction.toLowerCase();
    for (const name of ['speak-320', 'speak-640', 'point-320', 'point-640', 'face']) {
      const file = `${art}${id}-${name}.webp`;
      expect(existsSync(file), `${id}-${name}`).toBe(true);
      // The extended WebP header's alpha flag.
      const head = readFileSync(file).subarray(0, 24);
      expect(head.toString('latin1', 12, 16)).toBe('VP8X');
      expect(head[20] & 0x10, `${id}-${name} is see-through`).toBe(0x10);
    }
    expect(existsSync(`${art}${id}.prompt.txt`)).toBe(true);
    for (const pose of ['speak', 'point']) expect(masters.has(`app/src/assets/art/advisors/${id}-${pose}-raw-source.png`), `${id} ${pose} master`).toBe(true);
  });
});
