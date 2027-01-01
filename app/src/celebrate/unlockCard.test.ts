import { expect, it } from 'vitest';
import { unlockSentence } from './unlockCard';

it('explains Egypt’s industrial buildings without promising Production', () => {
  for (const building of ['Workshop', 'Forge', 'Factory'] as const) {
    const line = unlockSentence({ kind: 'Building', building }, 'Egypt', true);
    expect(line).toContain('0 Production');
    if (building === 'Forge') expect(line).toContain('3 or more');
  }
});

it('shows where each works goes and what it makes', () => {
  for (const [building, site, recipe] of [
    ['FertilizerWorks', 'Mill and a working Farm', '+2 Food per working Farm'],
    ['HaberBoschPlant', 'working Factory', 'Turns 2 Coal and 1 Iron into 3 Niter each turn. The city makes no Steel'],
    ['MunitionsWorks', '4 or more', 'Turns 2 Niter and 1 Iron into 3 Munitions each turn'],
    ['Factory', '6 or more', 'Turns 2 Steel and 1 Coal into 3 Machines each turn'],
    ['Forge', '3 or more', 'Turns 2 Iron and 1 Coal into 3 Steel each turn'],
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
