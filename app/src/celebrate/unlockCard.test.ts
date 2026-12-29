import { expect, it } from 'vitest';
import { unlockSentence } from './unlockCard';

it('explains Egypt’s industrial buildings without promising Production', () => {
  for (const building of ['Workshop', 'Forge', 'Factory'] as const) {
    const line = unlockSentence({ kind: 'Building', building }, 'Egypt', true, true);
    expect(line).toContain('0 Production');
    if (building === 'Forge') expect(line).toContain('3 or more');
  }
});
