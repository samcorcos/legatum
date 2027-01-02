import { expect, it } from 'vitest';
import { TECHS } from '../data';
import type { ResearchView } from '../types';
import { techTreeArtUrls } from './techTreeArt';

const research = { unlocks: [], catalog: TECHS.map((tech) => ({ tech })) } as unknown as ResearchView;

it('lists the tech tree paintings for one people at the size the screen takes, each once', () => {
  const small = techTreeArtUrls(research, 'Egypt', false), dense = techTreeArtUrls(research, 'Egypt', true);
  expect(small.length).toBeGreaterThan(30);
  expect(new Set(small).size).toBe(small.length);
  for (const url of small) expect(url, url).toMatch(/-128[.-]/);
  for (const url of dense) expect(url, url).toMatch(/-256[.-]/);
  // One people's tree is a fraction of the whole small-art set, which is why it is fetched first.
  expect(small.length).toBeLessThan(150);
});

it("fetches only the mode's own tree", () => {
  // The catalog lists every technology either mode has; a Standard game never asks for an Industry-only card's art.
  const unlocks = [{ tech: 'Automobile', item: { kind: 'Unit', unit: 'Tank' }, name: 'Tank', yields: {} }];
  const card = { unlocks, catalog: [{ tech: 'Automobile' }] } as unknown as ResearchView;
  expect(techTreeArtUrls(card, 'Switzerland', false, true)).not.toEqual([]);
  expect(techTreeArtUrls(card, 'Switzerland', false, false)).toEqual([]);
});
