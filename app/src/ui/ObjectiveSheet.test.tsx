// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { HoldStrips } from './VpHoldings';
import { keepNameTogether } from './nameWrap';
import { ObjectiveSheet } from './ObjectiveSheet';
import { empireTitle } from '../empires';
import { captureHoldLine, holdSources } from '../holdSources';
import { hexAt } from '../hex';
import { useGame } from '../store';
import { withV2 } from '../test/vpV2Fixture';
import { buildVpModel } from '../vpModel';
import type { VpSource } from '../types';
import { meetEveryone } from '../test/meetEveryone';

let host: HTMLElement, root: Root;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('min-height') && false, addEventListener() {}, removeEventListener() {} }));
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const base = meetEveryone(client.view(0));
  const rival = base.players.find((p) => p.team !== base.team)!.id;
  const view = withV2(base, { era: 2, scored: [2] });
  view.players = view.players.map((p) => [view.me, rival].includes(p.id)
    ? { ...p, vp_sources: [...p.vp_sources, [{ kind: 'GreatWork', of: p.id }, 2] as [VpSource, number]] }
    : p);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, vpExpanded: true });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });
const sheet = () => document.querySelector('.vh-sheet')!;
const row = (id: string) => sheet().querySelector(`.sl-row[data-row="${id}"]`)!;

it('keeps the dialog shell and close control', () => {
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().getAttribute('data-dismissible')).toBe('victory');
  expect(sheet().querySelector('.sl-table')).not.toBeNull();
  expect(sheet().querySelector('.vh-card')).toBeNull();
  expect(document.getElementById(sheet().getAttribute('aria-labelledby')!)?.textContent).toBe('Score ledger');
  expect(sheet().querySelector('.vh-close')?.getAttribute('aria-label')).toBe('Close score ledger');
  act(() => sheet().querySelector<HTMLButtonElement>('.vh-close')!.click());
  expect(useGame.getState().vpExpanded).toBe(false);
});

it('a twin people has one name in the ledger: its column says what its goal does', () => {
  const st = useGame.getState(), view = structuredClone(st.views![0]!);
  for (const p of view.players) p.faction = 'Switzerland';
  useGame.setState({ views: [view] });
  act(() => root.render(<ObjectiveSheet />));
  const twin = buildVpModel(view).empires.find((e) => !e.isMe)!;
  expect(twin.name).toMatch(/^Switzerland · /);
  const plain = (s: string) => s.replace(/\u00a0/g, ' ');
  expect([...sheet().querySelectorAll('.sl-col-name')].map((c) => plain(c.textContent!))).toContain(twin.name);
  expect(sheet().querySelector(`[title^="${twin.name}"][title*=" goal: "]`)).not.toBeNull();
});

it('shows all score sources in rank ordered columns, with the viewer gilt', () => {
  act(() => root.render(<ObjectiveSheet />));
  const view = useGame.getState().views![0], model = buildVpModel(view);
  expect([...sheet().querySelectorAll('.sl-cols .sl-col')].map((c) => c.getAttribute('title'))).toHaveLength(model.empires.length);
  expect([...sheet().querySelectorAll('.sl-cols .sl-col .sl-col-name')].map((c) => c.textContent)).toEqual(model.rows.flatMap((r) => r.members.map((e) => e.isMe ? 'You' : keepNameTogether(e.name))));
  expect([...sheet().querySelectorAll('.sl-ai-level')].map((e) => e.textContent)).toEqual(model.empires.filter((e) => e.aiLevel).map(() => 'AI · Normal'));
  expect(sheet().querySelectorAll('.sl-cols .sl-col.mine')).toHaveLength(1);
  expect(sheet().querySelectorAll('.sl-row.k-work')).toHaveLength(1);
  expect(sheet().querySelectorAll('.sl-row.k-goal')).toHaveLength(1);
  expect(sheet().querySelectorAll('.sl-row.k-heldGoal')).toHaveLength(1);
  // The Ages that have begun; the newest one you have not scored opens with the ledger.
  expect(sheet().querySelectorAll('.sl-row.k-era')).toHaveLength(2);
  expect(sheet().querySelectorAll('.sl-row-detail')).toHaveLength(1);
});

it('opens one row at a time with the public numbers, rule and era progress', () => {
  act(() => root.render(<ObjectiveSheet />));
  act(() => row('GreatWork').querySelector<HTMLButtonElement>('button')!.click());
  expect(sheet().querySelector('#sl-detail-GreatWork')).not.toBeNull();
  act(() => row('era-2').querySelector<HTMLButtonElement>('button')!.click());
  expect(sheet().querySelector('#sl-detail-GreatWork')).toBeNull();
  expect(sheet().querySelectorAll('#sl-detail-era-2 .vh-obj')).toHaveLength(3);
  expect(row('era-2').querySelector('.sl-token')?.getAttribute('aria-label')).toMatch(/scored the Classical Age/);
});

it('shows team VP over its first member and hold turns in that head', () => {
  const v = structuredClone(useGame.getState().views![0]);
  const team = v.standings.find((s) => s.team === v.team)!;
  team.victory_hold = { turns_held: 4, turns_needed: 10 };
  team.vp = team.target;
  act(() => useGame.setState({ views: [v] }));
  act(() => root.render(<ObjectiveSheet />));
  const mine = [...sheet().querySelectorAll('.sl-col.own-team')];
  expect(mine).toHaveLength(team.members.length);
  expect(sheet().querySelectorAll('.sl-col.mine')).toHaveLength(1);
  expect(mine[0].querySelector('.sl-col-vp')!.textContent).toBe(`${team.target}/${team.target} VP`);
  expect(mine[0].querySelector('.sl-hold')!.textContent).toBe('Wins in 6');
  for (const other of mine.slice(1)) expect(other.querySelector('.sl-col-vp')!.textContent).toBe(`${team.target}/${team.target} VP`);
  // The last turn of the hold reads "now", never "in 0".
  act(() => useGame.setState({ views: [{ ...v, standings: v.standings.map((r) => r.team === v.team ? { ...r, victory_hold: { turns_held: 10, turns_needed: 10 } } : r) }] }));
  expect(sheet().querySelector('.sl-col.own-team .sl-hold')!.textContent).toBe('Wins now');
});

it('an Age scored with a card no longer drawn shows a token beside "scored", never an empty socket', () => {
  // A turn-203 save: you scored Age II with a card whose slot is gone; the status word and the token use one check.
  const view = structuredClone(useGame.getState().views![0]);
  view.eras = view.eras.map((ev) => ev.era === 2
    ? { ...ev, objectives: ev.objectives.slice(0, 1), scored_by: ev.scored_by.map((s) => s.player === view.me ? { ...s, slot: 7 } : s) }
    : ev);
  useGame.setState({ views: [view] });
  act(() => root.render(<ObjectiveSheet />));
  const era2 = row('era-2');
  expect(era2.textContent).toContain('scored');
  const mine = era2.querySelector('.sl-token.mine')!;
  expect(mine.getAttribute('aria-label')).toBe('You scored the Classical Age');
  expect(era2.querySelector('.sl-socket[aria-label^="You"]')).toBeNull();
});

it('hides an empire you have not met: only its rank and VP show, no name, crest, goal, Gold or AI level', async () => {
  const view = useGame.getState().views![0];
  const rival = view.players.find((p) => p.team !== view.team)!;
  const { factionName, FACTION_GOAL } = await import('../data');
  const others = [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team);
  const unmet = { ...view, diplomacy: { ...view.diplomacy, met: others.filter((t) => t !== rival.team), relations: view.diplomacy.relations.filter((r) => r.state !== 'War') } };
  useGame.setState({ views: [unmet] });
  act(() => root.render(<ObjectiveSheet />));
  const col = [...sheet().querySelectorAll<HTMLElement>('th.sl-col')].find((c) => c.classList.contains('unmet'))!;
  expect(col).toBeTruthy();
  expect(col.querySelector('.sl-col-name')!.textContent).toBe('Unknown');
  expect(col.querySelector('.sl-gold')).toBeNull();
  expect(col.querySelector('.vh-unknown')).not.toBeNull();
  expect(col.querySelector('.sl-col-vp b')!.textContent).toBe(String(view.standings.find((s) => s.team === rival.team)!.vp));
  // Open every faction-goal row: the unmet rival's faction and goal appear nowhere in the ledger.
  for (const id of ['goal', 'held-goal', 'capitals-held']) {
    const btn = row(id)?.querySelector<HTMLButtonElement>('.sl-row-btn');
    if (btn && btn.getAttribute('aria-expanded') !== 'true') act(() => btn.click());
    const text = sheet().textContent!;
    expect(text).not.toContain(factionName(rival.faction));
    expect(text).not.toContain(FACTION_GOAL[rival.faction].name);
  }
  expect(sheet().textContent).toContain('1 empire not met yet. Explore to meet them.');
  const model = buildVpModel(unmet);
  expect(model.empires.find((e) => e.id === rival.id)!.name).toBe('Unknown empire');
  expect(model.rows.find((r) => r.team === rival.team)!.label).toBe('Unknown');
  // A War names the enemy even before contact.
  const atWar = { ...unmet, diplomacy: { ...unmet.diplomacy, relations: [...unmet.diplomacy.relations, { a: view.team, b: rival.team, state: 'War' } as (typeof view.diplomacy.relations)[number]] } };
  expect(buildVpModel(atWar).empires.find((e) => e.id === rival.id)!.unmet).toBe(false);
});

it('in observer mode, suppresses personal Age-card status, mine class, gilt legend, and You headers while keeping public scorers', () => {
  const view = structuredClone(useGame.getState().views![0]);
  // Human mode keeps the gilt-column legend.
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().querySelector('.sl-corner-sub')!.textContent).toBe('The race, best first. Your column is gilt.');

  // Configure Age 2 (Classical) as ready for seat 0 and Age 3 (Medieval) as already scored by seat 0.
  const era2 = view.eras.find((ev) => ev.era === 2)!;
  const era3 = view.eras.find((ev) => ev.era === 3)!;
  expect(era2?.objectives[0]).toBeDefined();
  expect(era3?.objectives[0]).toBeDefined();
  era2.scored_by = era2.scored_by.filter((s) => s.player !== view.me);
  view.objective_progress = [
    ...(view.objective_progress ?? []).filter((p) => !(p.era === 2 && p.slot === era2.objectives[0].slot)),
    { era: 2, slot: era2.objectives[0].slot, current: era2.objectives[0].target, target: era2.objectives[0].target, ready: true, entered: true, era_scored: false },
  ];
  if (!era3.scored_by.some((s) => s.player === view.me)) {
    era3.scored_by.push({ player: view.me, slot: era3.objectives[0].slot, turn: view.turn });
  }
  act(() => useGame.setState({
    views: [view],
    observer: { ...useGame.getState().observer, active: true, perspective: 'god' },
  }));
  act(() => root.render(<ObjectiveSheet />));

  // Legend omits "Your column is gilt." and no column header says "You" or gets .mine.
  expect(sheet().querySelector('.sl-corner-sub')!.textContent).toBe('The race, best first.');
  const colNames = [...sheet().querySelectorAll('.sl-col-name')].map((el) => el.textContent?.trim());
  expect(colNames.length).toBeGreaterThan(0);
  expect(colNames).not.toContain('You');
  expect(sheet().querySelector('.sl-col.mine')).toBeNull();

  // Open Age 2 (ready for seat 0): personal status and pay button stay hidden.
  const btn2 = row('era-2')!.querySelector<HTMLButtonElement>('.sl-row-btn')!;
  if (btn2.getAttribute('aria-expanded') !== 'true') act(() => btn2.click());
  const detail2 = sheet().querySelector('#sl-detail-era-2')!;
  expect(detail2).not.toBeNull();
  expect(detail2.textContent).not.toContain('You can pay this now');
  expect(detail2.querySelector('.vh-obj.mine')).toBeNull();
  expect(detail2.querySelector('.vh-obj-pay')).toBeNull();

  // Open Age 3 (scored by seat 0): no .mine class, but public scorer text renders.
  const btn3 = row('era-3')!.querySelector<HTMLButtonElement>('.sl-row-btn')!;
  if (btn3.getAttribute('aria-expanded') !== 'true') act(() => btn3.click());
  const detail3 = sheet().querySelector('#sl-detail-era-3')!;
  expect(detail3).not.toBeNull();
  expect(detail3.querySelector('.vh-obj.mine')).toBeNull();
  expect(detail3.textContent).toContain('Scored with this');
});

function rivalHold() {
  const view = useGame.getState().views![0];
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  const standing = view.standings.find((s) => s.team === rival.team)!;
  Object.assign(standing, { vp: 10, target: 10, victory_hold: { turns_held: 5, turns_needed: 10 } });
  const city = { ...view.cities[0]!, id: 999, name: 'Sparta', owner: rival.id };
  view.cities = [city];
  rival.vp_sources = [[{ kind: 'CapitalTaken', capital: city.id }, 1],
    [{ kind: 'EraObjective', era: 2 }, 9]];
  rival.capitals_taken = [[city.id, city.name]];
  return { view, rival, city, standing };
}

it('links only scored, known locations and closes the ledger before centering the map', () => {
  const { city } = rivalHold();
  const jumpTo = vi.fn();
  useGame.setState({ jumpTo });
  act(() => root.render(<ObjectiveSheet />));
  const panel = sheet().querySelector('.sl-countdown')!;
  expect(panel.textContent).toContain('9 permanent · 1 at risk');
  expect(panel.textContent).toContain('net loss of 1 VP');
  expect(panel.querySelectorAll('button')).toHaveLength(1);
  act(() => panel.querySelector('button')!.click());
  expect(jumpTo).toHaveBeenCalledWith(city.pos, true);
  expect(useGame.getState().vpExpanded).toBe(false);
});

it('distinguishes taking the last point from reducing a margin and hides unknown locations', () => {
  const { view, rival, city, standing } = rivalHold();
  expect(captureHoldLine(view, city)).toBe(`Capture takes 1 VP from ${empireTitle(view, rival.team)}, leaving 9 of 10. Their countdown resets unless they score this turn.`);
  standing.vp++;
  rival.vp_sources.push([{ kind: 'EraObjective', era: 3 }, 1]);
  expect(captureHoldLine(view, city)).toMatch(/, leaving 10 of 10\. Their countdown continues\.$/);
  view.cities = [];
  expect(holdSources(view, rival.team)?.stakes[0]).toEqual({ name: 'Captured capital', vp: 1, at: undefined });
  expect(captureHoldLine(view, city)).toBeNull();
  view.diplomacy = { ...view.diplomacy, met: [], relations: [] };
  expect(holdSources(view, rival.team)).toBeNull();
});

it('shows the countdown and hides it after continuing a finished game', () => {
  const { view } = rivalHold();
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('wins in 5 turns');
  act(() => useGame.setState({ views: [{ ...view, continued_after_victory: true }] }));
  expect(sheet().querySelector('.sl-countdown')).toBeNull();
  expect(sheet().querySelector('.rv-coalition')).toBeNull();
});

it('counts earned points from eliminated teammates and combines two stakes at one city', () => {
  const { view, rival, standing, city } = rivalHold();
  view.players.push({ ...rival, id: 88, alive: false, vp_sources: [[{ kind: 'EraObjective', era: 3 }, 1]] });
  standing.members.push(88);
  rival.vp_sources.push([{ kind: 'GreatWork', of: rival.id }, 1]);
  view.tiles = [{ ...view.tiles[0]!, owner: rival.id, landmark: { of: rival.id, building: 'GreatLibrary', city: city.id } }];
  standing.vp = 12;
  expect(holdSources(view, rival.team)?.secured).toBe(10);
  expect(captureHoldLine(view, city)).toMatch(/ takes 2 VP from .+, leaving 10 of 10\. Their countdown continues\.$/);
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('Enough VP are permanent');
});

it('agrees with the ledger on whether a hold can be reset', () => {
  const { view, rival } = rivalHold();
  const render = () => act(() => root.render(<><HoldStrips view={view} model={buildVpModel(view)} /><ObjectiveSheet /></>));
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('1 VP loss to reset');
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('net loss of 1 VP');
  rival.vp_sources = [[{ kind: 'EraObjective', era: 2 }, 10]];
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('10 VP kept for good');
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('Enough VP are permanent');
  rival.vp_sources = [];
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('Below 10 VP to reset');
});


it('a one-step goal of yours shows its words, never a 0/1 bar, and says once why nobody holds it (#2428)', () => {
  act(() => root.render(<ObjectiveSheet />));
  const goal = buildVpModel(useGame.getState().views![0]!).empires.find((e) => e.isMe)!.goal;
  expect(goal.progress?.target, 'India needs one Imperial Diwan').toBe(1);
  expect(goal.owners).toEqual([]);
  const cell = row('held-goal').querySelector('td.mine')!;
  expect(cell.querySelector('.sl-mini-meter')).toBeNull();
  expect(cell.querySelector('.sl-public')?.textContent).toBe(goal.progress!.label);
  if (!document.getElementById('sl-detail-held-goal')) act(() => row('held-goal').querySelector<HTMLButtonElement>('.sl-row-btn')!.click());
  const mine = document.querySelector('#sl-detail-held-goal li.me')!;
  expect(mine.querySelector('.vh-meter-label')?.textContent).toBe(goal.progress!.label);
  expect(mine.querySelector('.sl-goal-note'), 'the public line would repeat it').toBeNull();
});

it('the Mongols’ opened row says once that their Station is not built (#2428)', () => {
  const view = structuredClone(useGame.getState().views![0]!);
  view.players.find((p) => p.id === view.me)!.faction = 'Mongols';
  view.faction_goal = { ...view.faction_goal!, value: 0, target: 1, label: 'The Yam Relay Station is not built', done: false };
  useGame.setState({ views: [view] });
  act(() => root.render(<ObjectiveSheet />));
  const cell = () => row('held-goal').querySelector('td.mine')!;
  expect(cell().querySelector('.sl-public')?.textContent).toBe('The Yam Relay Station is not built');
  if (!document.getElementById('sl-detail-held-goal')) act(() => row('held-goal').querySelector<HTMLButtonElement>('.sl-row-btn')!.click());
  expect(cell().querySelector('.sl-public'), 'column omits the line while the row is open').toBeNull();
  const mine = document.querySelector('#sl-detail-held-goal li.me')!;
  expect(mine.querySelector('.vh-meter-label')?.textContent).toBe('The Yam Relay Station is not built');
  expect(mine.querySelector('.sl-goal-note')).toBeNull();
  // Closing the row puts the line back in the column.
  act(() => row('held-goal').querySelector<HTMLButtonElement>('.sl-row-btn')!.click());
  expect(cell().querySelector('.sl-public')?.textContent).toBe('The Yam Relay Station is not built');
});

it('unclaimed Station in the ledger: says how to claim it once, with an underlined Show on map link (#2428)', () => {
  const view = structuredClone(useGame.getState().views![0]!);
  view.players.find((p) => p.id === view.me)!.faction = 'Mongols';
  view.courier_halls = [];
  const label = "The Yam Relay Station stands on unclaimed land: grow a city's borders over it";
  view.faction_goal = { ...view.faction_goal!, value: 0, target: 1, label, done: false };
  const idx = view.tiles.findIndex((t) => t.explored && t.owner == null);
  expect(idx).toBeGreaterThanOrEqual(0);
  view.tiles[idx] = { ...view.tiles[idx], visible: true, landmark: { building: 'YamRelayStation', city: 999, of: view.me } };
  const jumpTo = vi.fn();
  useGame.setState({ views: [view], jumpTo });
  act(() => root.render(<ObjectiveSheet />));
  const cell = () => row('held-goal').querySelector('td.mine')!;
  expect(cell().querySelector('.sl-public')?.textContent).toBe(label);
  act(() => row('held-goal').querySelector<HTMLButtonElement>('.sl-row-btn')!.click());
  expect(cell().querySelector('.sl-public')).toBeNull();
  const mine = document.querySelector('#sl-detail-held-goal li.me')!;
  expect(mine.querySelector('.vh-meter-label')?.textContent).toBe(label);
  expect(sheet().textContent!.split(label).length - 1, 'label appears once while open').toBe(1);
  const locate = mine.querySelector<HTMLButtonElement>('.sl-locate')!;
  expect(locate.textContent).toBe('Show on map');
  expect(locate.classList.contains('link')).toBe(true);
  expect(locate.classList.contains('btn')).toBe(false);
  expect(locate.classList.contains('quiet')).toBe(false);
  act(() => locate.click());
  expect(useGame.getState().vpExpanded).toBe(false);
  expect(jumpTo).toHaveBeenCalledWith(hexAt(idx, view.width));
});
