import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { withWorldAges } from './test/vpV2Fixture';
import { payAgeCard } from './ageCards';
import { availableWords, pointsAvailable, pointsKey, sourceList } from './pointsAvailable';
import type { Order, PlayerView } from './types';

async function baseView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  return structuredClone(client.view(0));
}

/** The viewer as Russia with Scorched Earth ready. */
function russia(view: PlayerView, blocker: string | null = null): PlayerView {
  view.players.find((p) => p.id === view.me)!.faction = 'Russia';
  view.actions = { ...view.actions, scorched_earth: { required: 20, standing: 24, improvements: 24, strategic_deposits: 0, blocker } };
  return view;
}

describe('VP available this turn (issue 2107)', () => {
  it('is empty when nothing can be scored', async () => {
    const points = pointsAvailable(await baseView());
    expect(points).toEqual({ vp: 0, sources: [], moreCards: 0 });
    expect(pointsKey(points)).toBe('');
  });

  it('counts the ready Age card once, since only one can be paid a turn', async () => {
    const view = withWorldAges(await baseView());
    view.objective_progress.find((p) => p.era === 3)!.ready = true;
    const points = pointsAvailable(view);
    expect(points.vp).toBe(1);
    expect(points.moreCards).toBe(1);
    expect(availableWords(points.vp)).toBe('+1 VP available');
    expect(sourceList(points)).toBe('pay the Tribute (1 VP)');
  });

  it('adds a one-time faction act such as Scorched Earth, leading with the bigger reward', async () => {
    const points = pointsAvailable(russia(withWorldAges(await baseView())));
    expect(points.vp).toBe(3);
    expect(points.sources.map((s) => s.title)).toEqual(['Enact Scorched Earth', 'Pay the Tribute']);
    expect(sourceList(points)).toBe('enact Scorched Earth (2 VP) and pay the Tribute (1 VP)');
    expect(pointsKey(points)).toBe('age:2|goal:ScorchedEarth');
  });

  it('drops a source once it is ordered, or while it is blocked', async () => {
    const view = russia(withWorldAges(await baseView()));
    const orders: Order[] = [{ type: 'Action', action: { action: 'ScorchedEarth' } }];
    expect(pointsAvailable(view, orders).sources.map((s) => s.kind)).toEqual(['age']);
    expect(pointsAvailable(view, payAgeCard(orders, 2)).vp).toBe(0);
    expect(pointsAvailable(russia(await baseView(), 'Needs at least 20 standing tile improvements')).vp).toBe(0);
  });

  it('counts Share the Learning only once its VP would win, since it gifts every rival technologies', async () => {
    const view = await baseView();
    view.players.find((p) => p.id === view.me)!.faction = 'Athens';
    view.actions = { ...view.actions, broadcast: { techs_each: 2, blocker: null, receivers: [] } };
    expect(pointsAvailable(view).vp).toBe(0);
    const mine = view.standings.find((s) => s.team === view.team)!;
    mine.vp = mine.target - 2;
    expect(pointsAvailable(view).sources.map((s) => s.title)).toEqual(['Share the Learning']);
  });

  it('is empty once the game is over', async () => {
    const view = russia(withWorldAges(await baseView()));
    view.finished = true;
    expect(pointsAvailable(view).vp).toBe(0);
  });
});
