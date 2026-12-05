import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { withV2, withWorldAges } from './test/vpV2Fixture';
import { eraObjectivesFor, howYouWin, newlyPayable, priceForVp } from './eraObjectives';
import { buildVpModel } from './vpModel';
import type { PlayerView } from './types';

async function baseView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  return structuredClone(client.view(0));
}

describe('an Age’s card with your progress', () => {
  it('every begun Age is open to you with your own count; a price you can pay is flagged', async () => {
    const view = withV2(await baseView(), { era: 2, scored: [], progress: { '2:0': [468, 450], '2:1': [0, 1], '2:2': [0, 1], '3:1': [110, 360] } });
    // The rival began the Medieval Age, so it is open to you although you are still in the Classical era.
    expect(eraObjectivesFor(view, 3)).toMatchObject({ name: 'Medieval', state: 'open' });
    const classical = eraObjectivesFor(view, 2)!;
    expect(classical.lines.map((l) => [l.family, l.kind, l.vp, l.met])).toEqual([['Pay', 'Tribute', 1, true], ['Pay', 'Emigration', 1, false], ['Fight', 'Breach', 1, false]]);
    expect(classical.lines[0]).toMatchObject({ text: 'Tribute: pay 450 Gold', current: 468, target: 450, shown: 450, remaining: 0 });
    expect(eraObjectivesFor(view, 3)!.lines[1]).toMatchObject({ current: 110, shown: 110, remaining: 250 });
  });

  it('a scored Age says so, with the card that scored it', async () => {
    const view = withV2(await baseView(), { era: 3, scored: [3] });
    expect(eraObjectivesFor(view, 3)).toMatchObject({ name: 'Medieval', state: 'scored' });
    expect(eraObjectivesFor(view, 3)!.lines.find((l) => l.scoredHere)?.slot).toBe(1);
    expect(eraObjectivesFor(view, 2)).toMatchObject({ name: 'Classical', state: 'open' });
  });

  it('a later Age’s card is worth 2 VP, and an Age not begun has no card', async () => {
    const all = withV2(await baseView(), { era: 7, scored: [2, 3, 4, 5, 6, 7] });
    expect(eraObjectivesFor(all, 6)!.lines[0].vp).toBe(2);
    expect(eraObjectivesFor(all, 9)).toBeNull();
  });
});

describe('how you win', () => {
  it('splits the target into era objectives, the faction goal, and held world wonders, with your count in each', async () => {
    const view = withV2(await baseView(), { era: 3, scored: [2, 3] });
    const win = howYouWin(buildVpModel(view))!;
    // A team of two has twice the era and faction goal opportunities; captured wonders have no per-team cap.
    const n = win.members;
    const part = (key: string) => win.parts.find((p) => p.key === key)!;
    // Eight Ages: four cards worth 1 VP and four worth 2 VP.
    expect(part('eras')).toMatchObject({ have: 2, max: 12 * n });
    expect(part('eras').title).toContain('Pay its price for 1 VP, or 2 VP from the Machine Age on');
    expect(part('goal')).toMatchObject({ have: 0, max: 2 * n });
    expect(part('work')).toMatchObject({ have: 0, max: null });
    expect(win.vp).toBe(buildVpModel(view).rows.find((r) => r.isMine)!.vp);
  });
});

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
