// Teams chosen in the lobby are the only starting alliances: no setting adds AI Alliances.
// (The core still reads `ai_alliances` so games saved with it load as they were.)
import { expect, it } from 'vitest';
import { buildSetup, newLobby, setSlot } from '../../lobby';
import { configFromLobby } from '../../staging';

it('no new setup or room asks for starting AI alliances', () => {
  for (const mode of ['solo', 'host'] as const) {
    const ffa = newLobby(mode, '42');
    for (const l of [ffa, setSlot(ffa, 1, { team: 0 })]) {
      expect('ai_alliances' in buildSetup(l)).toBe(false);
      expect('ai_alliances' in configFromLobby(l)).toBe(false);
    }
  }
});
