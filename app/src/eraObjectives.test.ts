import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { withWorldAges } from './test/vpV2Fixture';
import { newlyPayable, priceForVp } from './eraObjectives';
import type { PlayerView } from './types';

async function baseView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  return structuredClone(client.view(0));
}

describe('cards you can pay as of this turn', () => {
  it('reports a card the turn its price first becomes payable, once', async () => {
    const base = await baseView();
    const was = withWorldAges(base);
    was.objective_progress = was.objective_progress.map((p) => (p.era === 2 ? { ...p, current: 400, ready: false, blocker: 'The Tribute costs 450 Gold; you have 400' } : p));
    const now = withWorldAges(base);
    expect(newlyPayable(was, now).map((c) => [c.age, c.name, priceForVp(c)])).toEqual([['Classical Age', 'Tribute', '450 Gold for 1 VP']]);
    // Still payable the next turn: nothing new to say.
    expect(newlyPayable(now, now)).toEqual([]);
    // A card payable on the first report of a game is said once.
    expect(newlyPayable(null, now)).toHaveLength(1);
    // A scored Age never nags, and a capture card is not paid.
    const scored = withWorldAges(base);
    scored.eras = scored.eras.map((e) => (e.era === 2 ? { ...e, scored_by: [...e.scored_by, { player: scored.me, slot: 0, turn: 50 }] } : e));
    expect(newlyPayable(was, scored)).toEqual([]);
  });
});
