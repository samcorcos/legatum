// @vitest-environment happy-dom
// This turn's end button (issue 2136): a Ready that asks first opens the sheet armed with the reason over the foot (VP
// left unclaimed, issue 2107, says what it is), and a double tap never ends the turn, armed in place or opened armed.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { empireOfPlayer } from '../../empires';
import { useGame } from '../../store';
import { RemoteClient } from '../../remote';
import { diplomacyState } from '../../test/diplomacyFixture';
import { FixtureClient } from '../../test/fixtureEngine';
import { scorchedEarthState } from '../../test/goalActionsFixture';
import { requestReady } from '../../turnReady';
import { ThisTurnSheet } from './ThisTurnSheet';

let root: Root, host: HTMLDivElement, now = 1000, scrolled: Element[] = [];
const onClose = vi.fn();

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  scrolled = [];
  Element.prototype.scrollIntoView = function (this: Element) { scrolled.push(this); };
  const client = new FixtureClient(); client.load(JSON.stringify(scorchedEarthState()));
  const view = client.view(0);
  // Scorched Earth counts as VP on offer only once its 2 VP would win.
  const mine = view.standings.find((s) => s.team === view.team)!;
  mine.vp = mine.target - 2;
  const orders = [{ type: 'SkipUnit' as const, unit: 1 }, ...view.cities.filter((c) => c.owner === 0)
    .map((c) => ({ type: 'SetProduction' as const, city: c.id, item: { kind: 'Unit' as const, unit: 'Scout' as const } })),
  { type: 'SetResearch' as const, tech: view.research.available[0]!.tech }];
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, views: [view], humans: [0], seat: 0, ready: [false], orders: [orders], errors: [[]], goalDecisionSeen: {} });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  onClose.mockReset();
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const endButton = () => host.querySelector<HTMLButtonElement>('[data-testid=phone-end-anyway], [data-testid=phone-ready]')!;
const tapAt = (t: number) => { now = t; act(() => endButton().click()); };

it('opened armed by VP left unclaimed, it says what is on offer and ignores a tap 80 ms after opening', () => {
  act(() => requestReady(0));
  expect(useGame.getState().endTurnConfirmation).not.toBeNull();
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  // VP available is its own line, in ink (no away line beside it), and the faction act's row is scrolled into view.
  expect(host.querySelector('[data-testid=end-turn-why-vp]')?.textContent).toBe('+2\u00a0VP available: enact Scorched Earth.');
  expect(host.querySelector('[data-testid=end-turn-why-vp]')?.classList.contains('m-why-ink')).toBe(true);
  expect(host.querySelector('[data-testid=end-turn-why]')).toBeNull();
  expect(scrolled.some((el) => el.closest('[data-testid="goal-row"], [data-goal-decision]'))).toBe(true);
  expect(endButton().textContent).toMatch(/^Tap again to/);
  tapAt(1080);
  expect(onClose).not.toHaveBeenCalled();
  expect(useGame.getState().endTurnConfirmation).not.toBeNull();
  tapAt(1500);
  expect(onClose).toHaveBeenCalled();
});

it('armed in place, a second tap 80 ms later does not end the turn; one past the guard does', () => {
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  expect(host.querySelector('[data-testid=end-turn-why-vp]')).toBeNull();
  tapAt(2000);
  expect(endButton().textContent).toMatch(/^Tap again to/);
  // Armed by its own tap (no review), it names what is on offer too.
  expect(host.querySelector('[data-testid=end-turn-why-vp]')?.textContent).toContain('+2\u00a0VP available');
  tapAt(2080);
  expect(onClose).not.toHaveBeenCalled();
  expect(endButton().textContent).toMatch(/^Tap again to/);
  tapAt(2400);
  expect(onClose).toHaveBeenCalled();
});

it('with the connection down, the end button neither looks armed nor asks for a second tap, and the timer note takes the date\'s place', () => {
  const view = useGame.getState().views![0]!;
  useGame.setState({ client: new RemoteClient(0, 'Ana'), net: { status: { mode: 'server', has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'open', turnSecondsLeft: 75 } });
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  tapAt(2000);
  expect(endButton().classList.contains('armed')).toBe(true);
  expect(host.querySelectorAll('header .m-mut')).toHaveLength(2);
  act(() => useGame.setState({ net: { ...useGame.getState().net!, conn: 'taken' } }));
  expect(endButton().disabled).toBe(true);
  expect(endButton().classList.contains('armed')).toBe(false);
  expect(endButton().textContent).not.toContain('Tap again');
  expect([...host.querySelectorAll('header .m-mut')].map((e) => e.textContent)).toEqual(['· Timer unavailable']);
});

it('with the connection down, Keep planning is off: Ready can only be taken back once the host hears it', () => {
  const view = useGame.getState().views![0]!;
  useGame.setState({ ready: [true], client: new RemoteClient(0, 'Ana'), net: { status: { mode: 'server', has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'open', turnSecondsLeft: 75 } });
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  const keep = () => [...host.querySelectorAll<HTMLButtonElement>('footer button, button')].find((b) => b.textContent === 'Keep planning')!;
  expect(keep().disabled).toBe(false);
  act(() => useGame.setState({ net: { ...useGame.getState().net!, conn: 'closed' } }));
  expect(keep().disabled).toBe(true);
  // Still planning: Next opens a decision while the app reconnects, but not once the connection is over.
  act(() => useGame.setState({ ready: [false], net: { ...useGame.getState().net!, conn: 'reconnecting' } }));
  const next = () => host.querySelector<HTMLButtonElement>('[data-primary-action]')!;
  expect(next().textContent).toMatch(/^Next: /);
  expect(next().disabled).toBe(false);
  expect(host.querySelector<HTMLButtonElement>('[data-testid="phone-end-anyway"]')!.disabled).toBe(true);
  act(() => useGame.setState({ net: { ...useGame.getState().net!, conn: 'closed' } }));
  expect(next().disabled).toBe(true);
});

it('someone watching AI empires reads the whole view they picked, with no team to choose', () => {
  const view = useGame.getState().views![0]!;
  const line = { category: 'cities' as const, text: 'Rival city grew', details: [], at: null, players: [view.players.find((p) => p.team !== view.team)!.id], weight: 1 as const, tone: 'neutral' as const };
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 }, reportOpen: true,
    report: { turn: 1, hash: '', events: [[]], lines: [[line]], moments: [[]] } }));
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  expect(host.textContent).toContain('Rival city grew');
  expect(host.textContent).not.toMatch(/your team|other empires|your empire/i);
});

it("a quiet turn names the empire a watcher follows; God view heads its news with every empire's", () => {
  const view = useGame.getState().views![0]!;
  const quiet = { turn: 2, hash: '', events: [[]], lines: [[]], moments: [[]] };
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 0 }, report: quiet }));
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  expect(host.querySelector('.m-empty')!.textContent).toBe(`No news for ${empireOfPlayer(view, 0)} on turn 2.`);
  const line = { category: 'cities' as const, text: 'Rival city grew', details: [], at: null, players: [0], weight: 1 as const, tone: 'neutral' as const };
  act(() => useGame.setState({ report: { ...quiet, lines: [[line]] } }));
  expect(host.querySelector('.m-rsec h3')!.textContent).toBe('Empire');
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, perspective: 'god' } })));
  expect(host.querySelector('.m-rsec h3')!.textContent).toBe('Empires');
  act(() => useGame.setState({ report: quiet }));
  expect(host.querySelector('.m-empty')!.textContent).toBe('Nothing happened on turn 2.');
});

it('someone watching AI empires gets the Turn report alone: nothing asks for orders, before the first report or after it', () => {
  useGame.setState((s) => ({ observer: { ...s.observer, active: true, perspective: 'god' }, reportOpen: false, report: null }));
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  const onlyReport = () => {
    expect(host.querySelector('[role=dialog]')?.getAttribute('aria-label')).toBe('Turn report');
    expect(host.querySelector('[role=tablist], footer, [data-testid=goal-row], .m-orders')).toBeNull();
    expect(host.textContent).not.toMatch(/need|Ready|End turn|Next:|orders? given/);
  };
  onlyReport();
  expect(host.textContent).toContain('No report yet.');
  const report = { turn: 1, hash: '', events: [[]], lines: [[]], moments: [[]] };
  act(() => useGame.setState({ report, reportHistory: [report] }));
  onlyReport();
  expect(host.querySelector('.m-stepper')?.textContent).toMatch(/^Turn 1 · /);
  // Once the game is over, its report is the one thing left to open.
  act(() => useGame.setState((s) => ({ views: s.views!.map((v) => ({ ...v, finished: true })) })));
  expect([...host.querySelectorAll('footer button')].map((b) => b.textContent)).toEqual(['Game report']);
});

it("an offer's row shows the treaty mark, not an empty circle", () => {
  const client = new FixtureClient();
  const state = diplomacyState(16, { met: true });
  state.diplomacy!.next_proposal_id = 1;
  state.diplomacy!.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 16, respond_by: 18, relation_version: 0 }];
  client.load(JSON.stringify(state));
  const view = client.view(0);
  useGame.setState({ client, views: [view], orders: [[]] });
  act(() => root.render(<ThisTurnSheet onClose={onClose} />));
  const row = [...host.querySelectorAll('.m-row')].find((r) => /offers /.test(r.textContent ?? ''));
  expect(row?.querySelector('.m-emblem .rm-star')).toBeTruthy();
});
