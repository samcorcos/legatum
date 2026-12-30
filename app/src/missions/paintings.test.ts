// Every mission has its painting (docs/design/missions/README.md). One that is missing falls back to plain ground
// (`MissionArt`), so only this test would notice.
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { FACTIONS } from '../data';
import { CHAPTERS, ROUTES } from './catalog';

/** Still to be painted (#4190). Until then the card shows the people's seal. Remove a slot as its painting lands. */
const UNPAINTED: Record<string, string> = {
  athens: '1-2 3-2 4-1 5-1 6-2 8-2',
  aztecs: '1-2 2-2 3-1 4-1 6-1',
  byzantium: '1-1 1-2 2-2 3-2 4-1 5-1 5-2 6-1 6-2',
  celts: '1-2 2-1 2-2 3-2 4-2 5-1 6-1',
  egypt: '1-1 1-2 2-2 4-1 4-2 8-2',
  germany: '1-1 2-2 3-1 4-1 4-2 5-1 8-1',
  inca: '2-1 3-2 4-2 5-2 6-1',
  india: '1-1 2-1 3-1 4-1 5-2 6-2 7-2 8-2',
  mongols: '1-1 3-2 4-1 4-2 5-1 6-2 7-2 8-2',
  rome: '1-1 2-1 3-1 4-1 4-2 5-1 5-2 6-1 6-2 8-2',
  russia: '3-1 5-2 6-2 8-1',
  sparta: '2-1 2-2 3-1 4-1 4-2 6-1 6-2 7-1 8-2',
  switzerland: '1-1 1-2 3-1 5-2 8-2',
};

it('every mission has its painting, or is listed as still to be painted', () => {
  const missing = FACTIONS.flatMap((f) => CHAPTERS.flatMap((c) => ROUTES.map((r) => `${f.toLowerCase()}-${c}-${r}`)))
    .filter((file) => !existsSync(resolve(process.cwd(), 'src/assets/missions', `${file}.webp`)));
  const listed = Object.entries(UNPAINTED).flatMap(([people, slots]) => slots.split(' ').map((slot) => `${people}-${slot}`));
  expect(missing.sort()).toEqual(listed.sort());
});
