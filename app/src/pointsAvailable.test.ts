import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { withWorldAges } from './test/vpV2Fixture';
import { ageCards, payAgeCard } from './ageCards';
import { availableWords, pointsAvailable, pointsKey, recommendedCard, sourceList, turnsToScore } from './pointsAvailable';
import type { Order, PlayerView } from './types';

async function baseView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  return structuredClone(client.view(0));
}

/** The viewer as Russia with Scorched Earth ready, its 2 VP enough to win (the window it is offered in). */
function russia(view: PlayerView, blocker: string | null = null, close = true): PlayerView {
  view.players.find((p) => p.id === view.me)!.faction = 'Russia';
  view.actions = { ...view.actions, scorched_earth: { required: 20, standing: 24, improvements: 24, strategic_deposits: 0, blocker } };
  const mine = view.standings.find((s) => s.team === view.team)!;
  mine.vp = close ? mine.target - 2 : 0;
  return view;
}

/** The Classical card as a Treatise of 486 Science, with `stored` Science banked and `perTurn` made a turn. */
function treatise(view: PlayerView, stored: number, perTurn: number): PlayerView {
  const era = view.eras.find((e) => e.era === 2)!;
  era.objectives = [{ ...era.objectives[0]!, name: 'Treatise', text: 'Treatise: spend 486 Science', target: 486, price: { price: 'Science', amount: 486 }, next_price: null }];
  Object.assign(view.objective_progress.find((p) => p.era === 2)!, { current: stored, target: 486, ready: true });
  view.economy.science_per_turn = { ...view.economy.science_per_turn, total: perTurn };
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
    expect(availableWords(points.vp)).toBe('+1\u00a0VP available');
    expect(sourceList(points)).toBe('pay the Tribute (1 VP)');
  });

  it('adds a one-time faction act such as Scorched Earth, leading with the bigger reward', async () => {
    const points = pointsAvailable(russia(withWorldAges(await baseView())));
    expect(points.vp).toBe(3);
    expect(points.sources.map((s) => s.title)).toEqual(['Enact Scorched Earth', 'Pay the Tribute']);
    expect(sourceList(points)).toBe('enact Scorched Earth (2 VP) and pay the Tribute (1 VP)');
    expect(pointsKey(points)).toBe('age:2|goal:ScorchedEarth');
  });

  it('leaves out a Treatise the stored Science cannot cover this turn, and recommends a card that scores now (review of 2107)', async () => {
    const view = treatise(withWorldAges(await baseView()), 125, 19);
    expect(turnsToScore(view, ageCards(view).find((c) => c.era === 2)!)).toBe(19);
    expect(pointsAvailable(view, [], [], null).vp).toBe(0);
    // The Triumph can be paid at once: it is the one recommended, here and in the advisor.
    view.objective_progress.find((p) => p.era === 3)!.ready = true;
    expect(recommendedCard(view, ageCards(view), null)?.name).toBe('Triumph');
    expect(pointsAvailable(view, [], [], null)).toMatchObject({ vp: 1, moreCards: 0 });
    // Stored Science and this turn's research cover it: it scores when the turn ends, the oldest card first.
    const covered = treatise(withWorldAges(await baseView()), 470, 19);
    expect(pointsAvailable(covered, [], [], null).sources.map((s) => s.title)).toEqual(['Pay the Treatise']);
  });

  it('follows the Hard plan when it pays a different card', async () => {
    const view = withWorldAges(await baseView());
    view.objective_progress.find((p) => p.era === 3)!.ready = true;
    expect(pointsAvailable(view, [], [], [payAgeCard([], 3)[0]!]).sources[0]).toMatchObject({ kind: 'age', title: 'Pay the Triumph' });
  });

  it('counts Scorched Earth only once its VP would win, since it destroys every improvement', async () => {
    expect(pointsAvailable(russia(await baseView(), null, false)).vp).toBe(0);
    expect(pointsAvailable(russia(await baseView())).sources.map((s) => s.title)).toEqual(['Enact Scorched Earth']);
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
