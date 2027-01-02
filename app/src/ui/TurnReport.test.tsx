// @vitest-environment happy-dom
// The turn report can always be found again (Last turn, L), steps back through recent turns, marks
// each line good or bad for you, and a combat line shows where the attack came from.
import { act, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CelebrationProvider } from '../celebrate/MomentLane';
import { momentsForTurn } from '../celebrate/moments';
import { FixtureClient } from '../test/fixtureEngine';
import { pushReport, useGame, type TurnReport as Report } from '../store';
import { contextFromViews, formatEvents, turnLines } from '../format';
import type { Event, PlayerView } from '../types';
import { SeatBar } from './SeatBar';
import { TurnReport } from './TurnReport';
import { handleGameKey } from '../screens/gameKeyHandler';
import { handleOverlayKey } from '../gameplayKeys';
import { followQueue } from '../map/queueCamera';

let root: Root, host: HTMLDivElement;
let view: PlayerView;

function report(turn: number, events: Event[]): Report {
  return { turn, hash: `t${turn}`, events: [events], moments: [[]], lines: [formatEvents(events, contextFromViews(view, view))] };
}

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  document.body.addEventListener('keydown', handleGameKey);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'India', 'Byzantium', 'Your Dominion', 'Byzantium');
  setup.players[1].is_human = false;
  await client.newGame(setup);
  view = client.view(0);
  const mine = view.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const target = { q: mine.pos.q + 1, r: mine.pos.r };
  const from = { q: mine.pos.q + 3, r: mine.pos.r };
  const enemy = view.players.find((p) => p.team !== view.team)!.id;
  // Turn 1: quiet. Turn 2: a Byzantium Archer shot our Spearman from two tiles away.
  const quiet = report(1, [{ type: 'TechResearched', player: 0, tech: 'BronzeWorking' }]);
  const shot = report(2, [{
    type: 'Battle', attacker: 900, attacker_owner: enemy, defender: { kind: 'Unit', unit: mine.id, owner: 0, unit_kind: 'Spearman' }, at: target,
    attacker_at: from, attacker_strength: { total: 15, parts: [] }, defender_strength: { total: 10, parts: [] }, damage_to_attacker: 0,
    damage_to_defender: 35, attacker_roll: 100, defender_roll: 0, attacker_hp_after: 100, defender_hp_after: 65, ranged: true, meeting: false,
  }]);
  useGame.setState({ client, humans: [0], views: [view], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal', busy: null, error: null,
    report: shot, reportHistory: pushReport(pushReport([], quiet), shot), reportOpen: false });
});
afterEach(() => {
  act(() => root.unmount());
  document.body.removeEventListener('keydown', handleGameKey);
  useGame.setState(useGame.getInitialState(), true);
  vi.restoreAllMocks(); vi.unstubAllGlobals();
});
const render = () => act(() => root.render(<StrictMode><CelebrationProvider><SeatBar /><TurnReport /></CelebrationProvider></StrictMode>));
const key = (k: string) => act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true })); });
const $ = <T extends Element = HTMLElement>(sel: string) => host.querySelector<T & HTMLElement>(sel);

it('Last turn in This Turn shows how the turn went and reopens the report', () => {
  render();
  expect($('.report')).toBeNull();
  const button = $<HTMLButtonElement>('.seatbar .last-turn')!;
  expect(button.textContent).toContain('Turn report · T2');
  expect(button.querySelector('.chip-count.bad')?.textContent).toBe('1 bad');
  expect(button.querySelector('.chip-count.bad .mask-icon')).not.toBeNull();
  act(() => button.click());
  expect($('.report')?.dataset.reportTurn).toBe('2');
  act(() => button.click());
  expect($('.report')).toBeNull();
});

it('the footer names This Turn only for a player: an observer has no such panel', () => {
  useGame.setState({ reportOpen: true });
  render();
  expect($('.report-foot')?.textContent).toBe('Reopen any time: Turn report in This Turn, or L');
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, active: true } })));
  expect($('.report-foot')?.textContent).toBe('Reopen any time: Turn report or L');
  // An eliminated player whose teammate plays on has no This Turn either.
  const out = { ...view, players: view.players.map((p) => p.id === view.me ? { ...p, alive: false } : p) };
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, active: false }, views: [out] })));
  expect($('.report-foot')?.textContent).toBe('Reopen any time: Turn report or L');
});

it('someone watching AI empires sees every line in the view they picked, with no Mine or Team to choose', () => {
  useGame.setState((s) => ({ reportOpen: true, observer: { ...s.observer, active: true, perspective: 1 } }));
  render();
  expect($('.report .seg')).toBeNull();
  expect($('.report .chip-count')).not.toBeNull();
});

it('shows the shared insignia on a promotion report line', () => {
  const mine = view.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const promoted = report(3, [{ type: 'UnitPromoted', unit: mine.id, owner: 0, unit_kind: 'Spearman', level: 4, healed: 0, at: mine.pos }]);
  useGame.setState({ report: promoted, reportHistory: pushReport([], promoted), reportOpen: true });
  render();
  const mark = $('.report .rline-main .rank-insignia');
  expect(mark?.getAttribute('aria-label')).toBe('Level 4');
  expect(mark?.querySelectorAll('g')).toHaveLength(4);
});

it('the L key toggles the latest report and [ ] step through turns', () => {
  render();
  key('l');
  expect($('.report')?.dataset.reportTurn).toBe('2');
  expect($('.report-age')).toBeNull();
  key('[');
  expect($('.report')?.dataset.reportTurn).toBe('1');
  expect($('.report-age')?.textContent).toBe('1 turn ago');
  expect($<HTMLButtonElement>('.report-step[aria-label^="Previous"], .report-step[aria-label="No earlier report"]')!.disabled).toBe(true);
  act(() => $<HTMLButtonElement>('.report-step[aria-label^="Next turn"]')!.click());
  expect($('.report')?.dataset.reportTurn).toBe('2');
  // Closing and reopening always starts on the latest turn.
  key('[');
  key('L');
  key('L');
  expect($('.report')?.dataset.reportTurn).toBe('2');
});

it('marks the line bad with an icon and a signed red HP change; clicking it centres the map and draws the arrow', () => {
  useGame.setState({ reportOpen: true });
  render();
  const line = $('.rline[data-tone="bad"]')!;
  expect(line.querySelector('.rline-tone')?.textContent).toBe('');
  expect(line.querySelector('.rline-tone .rm.bad .rm-sign .mask-icon')).not.toBeNull();
  expect(line.querySelector('.sr-only')?.textContent).toBe('Bad for you: ');
  expect(line.querySelector('.hp-delta.bad')?.textContent).toBe('−35 health');
  expect(line.textContent).toMatch(/bombarded your Spearman .*, from 2 tiles E: −35 health \(65 left\)/);
  expect($('.chip[data-category="combat"]')?.textContent).toContain('1 bad');
  act(() => line.querySelector<HTMLButtonElement>('.rline-text')!.click());
  const { focus, reportArrow, report: r } = useGame.getState();
  const battle = r!.events[0][0] as Extract<Event, { type: 'Battle' }>;
  expect(focus?.hex).toEqual(battle.at);
  expect(focus?.clear).toBe(true);
  expect(reportArrow).toMatchObject({ from: battle.attacker_at, to: battle.at });
  // Closing the report removes the arrow.
  act(() => $<HTMLButtonElement>('[aria-label="Close report"]')!.click());
  expect(useGame.getState().reportArrow).toBeNull();
});

it('counts and offers only categories and events in the selected report scope', () => {
  const rival = view.players.find((p) => p.team !== view.team)!.id;
  const at = { q: 1, r: 2 };
  const mixed = report(3, [
    { type: 'TechResearched', player: 0, tech: 'BronzeWorking' },
    { type: 'TechResearched', player: rival, tech: 'BronzeWorking' },
    { type: 'UnitMoved', unit: 900, owner: rival, from: at, to: { q: 2, r: 2 } },
  ]);
  useGame.setState({ report: mixed, reportHistory: [mixed], reportOpen: true });
  render();
  const chipCount = (category: string) => $(`.chip[data-category="${category}"] .chip-count`)?.textContent;
  const selectScope = (name: string) => act(() => [...host.querySelectorAll<HTMLButtonElement>('.report .seg button')].find((button) => button.textContent === name)!.click());

  expect(chipCount('science')).toBe('1 good');
  expect($('.chip[data-category="movement"]')).toBeNull();
  selectScope('Everyone');
  expect(chipCount('science')).toBe('1 good');
  expect(host.querySelectorAll('.chip[data-category="science"] .chip-count')).toHaveLength(2);
  expect(chipCount('movement')).toBe('1');
  expect($('.report-group[data-category="movement"]')).toBeNull();
  act(() => $<HTMLButtonElement>('.chip[data-category="movement"]')!.click());
  expect($('.report-group[data-category="movement"]')).not.toBeNull();
  selectScope('Mine');
  expect(host.querySelectorAll('.chip[data-category="science"] .chip-count')).toHaveLength(1);
  expect($('.chip[data-category="movement"]')).toBeNull();
});

it('history keeps the last 20 turns and a replayed turn replaces its entry', () => {
  let h: Report[] = [];
  for (let t = 1; t <= 25; t++) h = pushReport(h, report(t, []));
  expect(h.map((r) => r.turn)).toEqual(Array.from({ length: 20 }, (_, i) => i + 6));
  // Loading an earlier save and resolving turn 10 again drops the now-stale later turns.
  h = pushReport(h, report(10, []));
  expect(h.map((r) => r.turn)).toEqual([6, 7, 8, 9, 10]);
});

it('every category header and every line wears a medallion with the line’s own icon; star dividers sit between sections', () => {
  const events: Event[] = [
    { type: 'CityCaptured', city: 1, from: view.players.find((p) => p.team !== view.team)!.id, to: 0 },
    { type: 'TechResearched', player: 0, tech: 'BronzeWorking' },
    { type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: 1, name: 'Home', vp: 1 },
  ];
  useGame.setState({ report: report(3, events), reportHistory: pushReport([], report(3, events)), reportOpen: true });
  render();
  const groups = [...host.querySelectorAll('.report-group')];
  expect(groups.length).toBeGreaterThanOrEqual(3);
  for (const g of groups) expect(g.querySelector('.report-cat .rm.neutral')).not.toBeNull();
  // One divider between sections, none before the first.
  expect(groups[0].querySelector('.report-sd')).toBeNull();
  for (const g of groups.slice(1)) expect(g.querySelector('.report-sd')).not.toBeNull();
  for (const line of host.querySelectorAll('.rline')) expect(line.querySelector('.rline-tone .rm')).not.toBeNull();
  // A capture is its own emblem; the tone ring and arrow stay (good for you).
  const capture = host.querySelector('.rline[data-tone="good"] .rm.good')!;
  expect(capture).not.toBeNull();
  expect(capture.querySelector('.rm-sign')).not.toBeNull();
});

it('a mission line in the report opens the score ledger from its control', () => {
  const scored = report(3, [{ type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: view.cities[0].id, name: view.cities[0].name, vp: 1 }]);
  useGame.setState({ report: scored, reportHistory: pushReport([], scored), reportOpen: true, vpExpanded: false });
  render();
  const row = [...host.querySelectorAll<HTMLElement>('.rline')].find((r) => r.textContent?.includes('mission'))!;
  const links = [...row.querySelectorAll<HTMLButtonElement>('.rline-show-card')];
  expect(links.map((b) => b.textContent)).toEqual(['Score ledger']);
  act(() => links[0].click());
  expect(useGame.getState().vpExpanded).toBe(true);
});

it('opening a line brings its detail into view (#2174)', () => {
  const rival = view.players.find((p) => p.team !== view.team)!.id;
  const cityId = view.cities[0].id;
  const capture = report(3, [{ type: 'CityCaptured', city: cityId, from: rival, to: 0 }]);
  useGame.setState({ report: capture, reportHistory: pushReport([], capture), reportOpen: true });
  render();
  const scrolled: Element[] = [];
  const spy = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) { scrolled.push(this); });
  const row = [...host.querySelectorAll<HTMLElement>('.rline')].find((r) => /retook|captured/.test(r.textContent ?? ''))!;
  const text = row.querySelector<HTMLButtonElement>('.rline-text')!;
  act(() => text.click());
  const details = row.querySelector<HTMLElement>('.rline-details')!;
  expect(details.hidden).toBe(false);
  expect(scrolled).toContain(details);
  expect(spy).toHaveBeenLastCalledWith({ block: 'nearest', behavior: 'instant' });
  // Closing it scrolls nothing.
  spy.mockClear();
  act(() => text.click());
  expect(details.hidden).toBe(true);
  expect(spy).not.toHaveBeenCalled();
});

it('in a narrow window a choice made while a celebration holds the report back cancels the report (#2535)', () => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('max-width: 960px'), addEventListener() {}, removeEventListener() {} }));
  const city = view.cities.find((c) => c.owner === 0)!;
  const ruin: Event = { type: 'RuinExplored', unit: 2, owner: 0, at: city.pos, reward: { kind: 'Gold', amount: 40, balance: 80, affordable: null } };
  const held = { ...report(3, [ruin]), moments: [momentsForTurn([ruin], 0, null, view)] };
  act(() => useGame.setState({ report: held, reportHistory: [held], reportOpen: true }));
  render();
  expect($('.report'), 'the celebration comes first').toBeNull();
  expect(useGame.getState().reportOpen).toBe(true);
  act(() => useGame.getState().select({ kind: 'city', id: city.id }));
  expect(useGame.getState().reportOpen, 'the report never opens over the panel just chosen').toBe(false);
  expect($('.report')).toBeNull();
});

it('while your fights play, Esc only skips them; the next Esc closes the report (#2428)', () => {
  // The fights have just begun: no strip on the page yet.
  const queue = { beats: [], start: 0, end: 1000 };
  const anim = { start: performance.now(), duration: 0, paths: new Map(), plan: { queue }, moments: null } as unknown as NonNullable<ReturnType<typeof useGame.getState>['anim']>;
  useGame.setState({ reportOpen: true, anim });
  render();
  window.addEventListener('keydown', handleOverlayKey, true);
  const glide = (run: (isActive: () => boolean, setRaf: (raf: number) => void, done: () => void) => void) => {
    let raf = 0, active = true;
    run(() => active, (id) => { raf = id; }, () => { active = false; raf = 0; });
    return () => { active = false; cancelAnimationFrame(raf); raf = 0; };
  };
  const stop = followQueue(anim, { canvas: document.createElement('canvas'), cam: { x: 0, y: 0, zoom: 1 }, glide, redraw: () => {}, covers: () => [], clearHover: () => {}, moves: () => 0, story: () => false });
  const skipFights = vi.fn(() => useGame.setState({ anim: null }));
  useGame.setState({ skipFights });
  try {
    key('Escape');
    expect(skipFights).toHaveBeenCalledTimes(1);
    expect($('.report'), 'the report stays').not.toBeNull();
    key('Escape');
    expect($('.report')).toBeNull();
    expect(skipFights).toHaveBeenCalledTimes(1);
  } finally { stop(); window.removeEventListener('keydown', handleOverlayKey, true); }
});

describe('urgent news in This Turn (#4132)', () => {
  const at = { q: 2, r: 2 };
  const news = (events: Event[]) => act(() => useGame.setState({ report: report(3, events) }));
  const taken: Event = { type: 'SettlerCaptured', unit: 5, from: 0, to: 1, at };
  const failed: Event = { type: 'OrderFailed', player: 0, reason: 'Hymnal can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked' };
  const click = (sel: string) => act(() => $<HTMLButtonElement>(sel)!.click());

  it('says nothing after an ordinary turn', () => {
    render();
    expect($('.urgent-news')).toBeNull();
  });

  it.each<[string, Event]>([
    ['Settler captured', taken],
    ['Hymnal stopped building Settler', failed],
    ['An order failed', { type: 'OrderFailed', player: 0, reason: 'The offer had already closed' }],
    ['City not bought', { type: 'OrderFailed', player: 0, reason: 'City not bought: War began this turn' }],
  ])('names it: %s', (label, event) => {
    render(); news([event]);
    expect($('.urgent-label')?.textContent).toBe(label);
    expect($('.urgent-act')?.textContent).toBe('See why');
    expect($('.urgent-more')).toBeNull();
  });

  it('See why shows how to retry a move in the report line itself', () => {
    render();
    const id = view.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!.id;
    news([{ type: 'OrderFailed', player: 0, reason: `Move of unit ${id} failed` }]);
    expect($('.urgent-act')?.textContent).toBe('See why');
    click('.urgent-first');
    expect($('.rline.asked .rline-main')?.textContent).toContain("couldn't reach its destination. Try a nearer explored tile.");
  });

  it('names a stopped unit and one lost to an empty treasury, but not one you disbanded', () => {
    render();
    const id = view.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!.id;
    news([{ type: 'AutomationStopped', unit: id, owner: 0, at, reason: 'Threatened' }]);
    expect($('.urgent-label')?.textContent).toBe('Spearman stopped exploring');
    news([{ type: 'UnitDisbanded', unit: id, owner: 0, reason: 'Treasury ran dry, 4 Gold short of upkeep' }]);
    expect($('.urgent-label')?.textContent).toBe('Spearman disbanded');
    const guard: Event = { type: 'GuardLeft', unit: id, owner: 0, unit_kind: 'Spearman', city: 1, city_owner: 1, at, lost: true, why: 'AllianceEnded' };
    news([guard]);
    expect($('.urgent-label')?.textContent).toBe('Spearman disbanded');
    news([{ ...guard, lost: false }]);
    expect($('.urgent-news')).toBeNull();
    news([{ type: 'UnitDisbanded', unit: id, owner: 0, reason: 'Disbanded by order' }]);
    expect($('.urgent-news')).toBeNull();
  });

  it.each([
    ["You can't declare War while you have units in their territory", 'War not declared'],
    ["You can't join this War while your teammate has units in Rome's territory: Rome would defend them", 'War not joined'],
  ])('names a War held up by units inside (#4137): %s', (reason, label) => {
    expect(turnLines([{ type: 'OrderFailed', player: view.me, reason }], view, view, false)[0].urgent?.label).toBe(label);
  });

  it('names an accepted Alliance that units inside held up, for both sides only (#4137)', () => {
    const { team } = view, other = view.players.find((p) => p.team !== team)!.team;
    const ended = (from: number, to: number, reason = "This Alliance would start a War that can't begin yet"): Event => ({ type: 'ProposalInvalidated', effective_turn: 4, reason,
      proposal: { id: 9, kind: 'Alliance', from, to, proposer: 0, created_turn: 3, respond_by: 4, relation_version: 1, consents: [] } });
    const label = (e: Event, watching = false) => turnLines([e], view, view, watching)[0]?.urgent?.label;
    expect([label(ended(team, other)), label(ended(other, team))]).toEqual(['Alliance not signed', 'Alliance not signed']);
    expect(label(ended(90, 91))).toBeUndefined();
    expect(label(ended(team, other), true)).toBeUndefined();
    expect(label(ended(team, other, 'Relationship changed or a unilateral exit was ordered'))).toBeUndefined();
  });

  it('shows Peace cancelled by a city capture as an urgent notice naming the city and opening Diplomacy (#5446)', () => {
    const { team } = view;
    const rival = view.players.find((p) => p.team !== team)!;
    const third = view.players.find((p) => p.team !== team && p.team !== rival.team)!;
    const before = structuredClone(view), after = structuredClone(view);
    before.cities.push(
      { id: 70, name: 'Ariminum', owner: rival.id, pos: { q: 3, r: 3 }, population: 3, hp: 50, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
      { id: 71, name: 'Ostia', owner: rival.id, occupied_from: view.me, pos: { q: 4, r: 3 }, population: 3, hp: 50, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
      { id: 72, name: 'Memphis', owner: rival.id, occupied_from: third.id, pos: { q: 5, r: 3 }, population: 3, hp: 50, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
    );
    after.cities.push(
      { id: 70, name: 'Ariminum', owner: view.me, occupied_from: rival.id, pos: { q: 3, r: 3 }, population: 2, hp: 0, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
      { id: 71, name: 'Ostia', owner: view.me, pos: { q: 4, r: 3 }, population: 3, hp: 0, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
      { id: 72, name: 'Memphis', owner: view.me, occupied_from: third.id, pos: { q: 5, r: 3 }, population: 3, hp: 0, max_hp: 200, strength: 15, is_capital: false, walls: false, great_works: [] } as never,
    );
    const invalidated = (from: number, to: number): Event => ({
      type: 'ProposalInvalidated', effective_turn: 4, reason: 'The war moved on: cities changed hands',
      proposal: { id: 12, kind: 'Peace', from, to, proposer: rival.id, created_turn: 3, respond_by: 5, relation_version: 1, consents: [from], settlement: { cities: [], claims: [] } },
    });
    const captured: Event = { type: 'CityCaptured', city: 70, from: rival.id, to: view.me };
    const thirdCity: Event = { type: 'CityCaptured', city: 72, from: rival.id, to: view.me };
    const lines = turnLines([captured, thirdCity, invalidated(rival.team, team)], before, after, false);
    const peace = lines.find((l) => l.urgent?.label === 'Peace not signed')!;
    expect(peace).toBeDefined();
    expect(peace.text).toContain('Ariminum changed hands');
    expect(peace.text).not.toContain('Memphis');
    expect(peace.openInboxTeam).toBe(rival.team);

    // Retaking your own occupied city (CityLiberated) names that city too.
    const freed: Event = { type: 'CityLiberated', city: 71, from: rival.id, to: view.me, at: { q: 4, r: 3 }, by: view.me };
    const freedLine = turnLines([freed, invalidated(rival.team, team)], before, after, false).find((l) => l.urgent?.label === 'Peace not signed')!;
    expect(freedLine.text).toContain('Ostia changed hands');
    expect(freedLine.openInboxTeam).toBe(rival.team);

    // Another pair's Peace or watcher view is never urgent and never opens Diplomacy.
    expect(turnLines([captured, invalidated(90, 91)], before, after, false).some((l) => l.urgent?.label === 'Peace not signed')).toBe(false);
    const watched = turnLines([captured, invalidated(rival.team, team)], before, after, true);
    expect(watched.some((l) => l.urgent)).toBe(false);
    expect(watched.some((l) => l.openInboxTeam !== undefined)).toBe(false);

    // UrgentNews renders "Peace not signed" and See why opens the report with the Open Diplomacy button.
    render();
    act(() => useGame.setState({ views: [after], report: { turn: 4, hash: 'h4', lines: [lines], events: [[captured, invalidated(rival.team, team)]] } }));
    expect($('.urgent-label')?.textContent).toBe('Peace not signed');
    click('.urgent-first');
    expect($('.rline.asked')?.textContent).toContain('Ariminum changed hands');
    expect($('.rline.asked button.btn')?.textContent).toBe('Open Diplomacy');
  });

  it("leaves out another empire's news", () => {
    render(); news([{ ...failed, player: 1 }, { ...taken, from: 1, to: 0 }]);
    expect($('.urgent-news')).toBeNull();
  });

  it('names only the most urgent, and each click opens the report at its own line with the reason unfolded', () => {
    render();
    news([failed, { type: 'BarbarianRaidLaunched', camp: 1, city: 1, owner: 0, direction: 'north' }, taken]);
    expect(host.querySelectorAll('.urgent-label')).toHaveLength(1);
    expect($('.urgent-label')?.textContent).toBe('Settler captured');
    expect($('.urgent-more')?.textContent).toBe('2 more');
    click('.urgent-first');
    expect($('.rline.asked')?.textContent).toContain('captured your Settler');
    expect(host.querySelectorAll('.rline.urgent')).toHaveLength(3);
    click('.urgent-more');
    expect(host.querySelectorAll('.rline.asked')).toHaveLength(1);
    expect($('.rline.asked')?.textContent).toContain('Barbarians from a camp to the north are set to raid');
    expect($('.rline.asked .rline-details')?.hidden).toBe(false);
  });

  it('See why again brings back a line whose category was hidden meanwhile', () => {
    render(); news([taken]);
    click('.urgent-first');
    expect($('.rline.asked')).not.toBeNull();
    act(() => [...host.querySelectorAll<HTMLButtonElement>('.report button[aria-pressed]')].find((b) => /combat/i.test(b.textContent!))!.click());
    expect($('.rline.asked')).toBeNull();
    const scrolled: Element[] = [];
    const spy = vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) { scrolled.push(this); });
    click('.urgent-first');
    expect($('.rline.asked')?.textContent).toContain('captured your Settler');
    expect(scrolled, 'the restored line is scrolled to once').toEqual([$('.rline.asked')]);
    act(() => [...host.querySelectorAll<HTMLButtonElement>('.report button[aria-pressed]')].find((b) => b.textContent === 'Everyone')!.click());
    expect(scrolled, 'and not again by a later click').toHaveLength(1);
    spy.mockRestore();
  });
});
