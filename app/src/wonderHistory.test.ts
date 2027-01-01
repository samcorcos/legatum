import { expect, it } from 'vitest';
import { GREAT_WORKS } from './data';
import { WORLD_WONDER_HISTORY, worldWonderHistory } from './wonderHistory';
import { filmUrl } from './celebrate/filmManifest';

it('covers exactly the current nine historical subjects', () => {
  expect(Object.keys(WORLD_WONDER_HISTORY).sort()).toEqual([...GREAT_WORKS].sort());
  for (const article of Object.values(WORLD_WONDER_HISTORY)) {
    expect(article.sources.length).toBeGreaterThanOrEqual(2);
    expect(article.more.length).toBeGreaterThanOrEqual(2);
  }
  expect(worldWonderHistory('GreatLibrary')?.title).toBe('Library of Alexandria');
  expect(filmUrl('wonders/GreatLibrary')).toContain('/wonders/GreatLibrary/');
});
it.each(['Pyramids', 'HagiaSophia', 'GrandBazaar', 'RoyalArsenal', 'EiffelTower', 'IterFusionReactor', 'unknown'])('does not reinterpret retired or unknown history %s', id => {
  expect(worldWonderHistory(id)).toBeUndefined();
});
