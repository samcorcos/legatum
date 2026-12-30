// MissionArt silently falls back to the people’s seal when a painting is missing.
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it } from 'vitest';
import { FACTIONS } from '../data';
import { CHAPTERS, ROUTES } from './catalog';

it('every mission has a painting', () => {
  const missing = FACTIONS.flatMap((f) => CHAPTERS.flatMap((c) => ROUTES.map((r) => `${f.toLowerCase()}-${c}-${r}`)))
    .filter((file) => !existsSync(resolve(process.cwd(), 'src/assets/missions', `${file}.webp`)));
  expect(missing).toEqual([]);
});
