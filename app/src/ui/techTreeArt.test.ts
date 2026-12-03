import { expect, it } from 'vitest';
import { TECHS } from '../data';
import type { ResearchView } from '../types';
import { techTreeArtUrls } from './techTreeArt';

const research = { unlocks: [], catalog: TECHS.map((tech) => ({ tech })) } as unknown as ResearchView;

it('lists the tech tree paintings for one people at the size the screen takes, each once', () => {
  const small = techTreeArtUrls(research, 'Egypt', false), dense = techTreeArtUrls(research, 'Egypt', true);
  expect(small.length).toBeGreaterThan(30);
  expect(new Set(small).size).toBe(small.length);
  for (const url of small) expect(url, url).toMatch(/-64[.-]/);
  for (const url of dense) expect(url, url).toMatch(/-128[.-]/);
  // One people's tree is a fraction of the whole small-art set, which is why it is fetched first.
  expect(small.length).toBeLessThan(150);
});
