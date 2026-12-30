import { expect, it } from 'vitest';
import { unlockSentence } from './unlockCard';

it('explains Egypt’s industrial buildings without promising Production', () => {
  for (const building of ['Workshop', 'Forge', 'Factory'] as const) {
    const line = unlockSentence({ kind: 'Building', building }, 'Egypt', true);
    expect(line).toContain('0 Production');
    if (building === 'Forge') expect(line).toContain('3 or more');
  }
});

it('shows what each converter needs and makes', () => {
  for (const [building, site, recipe] of [
    ['FertilizerWorks', 'Mill and a working Farm', '+2 Food per working Farm'],
    ['HaberBoschPlant', 'working Factory', 'Makes 2 Niter each turn instead of 1 Steel'],
    ['MunitionsWorks', '4 or more', '1 Niter + 1 Coal → 1 Munitions'],
    ['Factory', '6 or more', '1 Steel + 1 Oil → 1 Machines'],
    ['Forge', '3 or more', '1 Iron → 1 Steel'],
  ] as const) {
    for (const faction of ['India', 'Germany'] as const) {
      const line = unlockSentence({ kind: 'Building', building }, faction, true);
      expect(line).toContain(site);
      expect(line).toContain(recipe);
      expect(line).not.toContain('in any city');
      expect(line).not.toContain('..');
    }
  }
});
