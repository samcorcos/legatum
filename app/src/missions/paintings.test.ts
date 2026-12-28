// Every mission has its painting (docs/design/missions/README.md). One that is missing falls back to plain ground
// (`MissionArt`), so only this test would notice.
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { FACTIONS } from '../data';
import { CHAPTERS, ROUTES } from './catalog';

it('every mission has its painting', () => {
  const missing = FACTIONS.flatMap((f) => CHAPTERS.flatMap((c) => ROUTES.map((r) => `${f.toLowerCase()}-${c}-${r}.webp`)))
    .filter((file) => !existsSync(resolve(process.cwd(), 'src/assets/missions', file)));
  expect(missing).toEqual([]);
});
