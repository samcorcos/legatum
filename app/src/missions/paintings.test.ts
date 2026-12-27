// Every mission's painting (docs/design/missions/README.md). One that is missing falls back to plain ground
// (`MissionArt`). While the art is being painted this only names what is missing; once it is all in, set ALL_IN.
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { FACTIONS } from '../data';

const ALL_IN = false;

it('names every mission without a painting', () => {
  const missing = FACTIONS.flatMap((f) => [1, 2, 3, 4, 5, 6, 7, 8].flatMap((c) => [1, 2].map((r) => `${f.toLowerCase()}-${c}-${r}.webp`)))
    .filter((file) => !existsSync(resolve(process.cwd(), 'src/assets/missions', file)));
  if (missing.length && !ALL_IN) process.stdout.write(`Missing mission paintings (${missing.length}): ${missing.join(', ')}\n`);
  if (ALL_IN) expect(missing).toEqual([]);
});
