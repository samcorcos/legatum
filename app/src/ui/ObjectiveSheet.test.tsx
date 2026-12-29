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
import { useMissionsUi } from '../missions/state';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { withRace } from '../test/raceFixture';
import { buildVpModel } from '../vpModel';
import { meetEveryone } from '../test/meetEveryone';

let host: HTMLElement, root: Root;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('min-height') && false, addEventListener() {}, removeEventListener() {} }));
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const base = meetEveryone(client.view(0));
  const view = withRace(base, { era: 2 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, vpExpanded: true });
  useMissionsUi.setState({ tab: 'ledger' });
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

it('shows all score sources in rank ordered columns, with the viewer gilt', () => {
  act(() => root.render(<ObjectiveSheet />));
  const view = useGame.getState().views![0], model = buildVpModel(view);
  expect([...sheet().querySelectorAll('.sl-cols .sl-col')].map((c) => c.getAttribute('title'))).toHaveLength(model.empires.length);
  expect([...sheet().querySelectorAll('.sl-cols .sl-col .sl-col-name')].map((c) => c.textContent)).toEqual(model.rows.flatMap((r) => r.members.map((e) => e.isMe ? 'You' : keepNameTogether(e.name))));
  expect([...sheet().querySelectorAll('.sl-ai-level')].map((e) => e.textContent)).toEqual(model.empires.filter((e) => e.aiLevel).map(() => 'AI · Normal'));
  expect(sheet().querySelectorAll('.sl-cols .sl-col.mine')).toHaveLength(1);
  expect(sheet().querySelectorAll('.sl-row.k-mission')).toHaveLength(2);
  expect(sheet().querySelectorAll('.sl-row.k-capital')).toHaveLength(1);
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

it('hides an empire you have not met: only its rank and VP show, no name, crest, Gold or AI level', async () => {
  const view = useGame.getState().views![0];
  const rival = view.players.find((p) => p.team !== view.team)!;
  const { factionName } = await import('../data');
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
  // Open every row: the unmet rival's faction appears nowhere in the ledger.
  for (const id of ['missions-kept', 'missions-held', 'capitals-held']) {
    const btn = row(id)?.querySelector<HTMLButtonElement>('.sl-row-btn');
    if (btn && btn.getAttribute('aria-expanded') !== 'true') act(() => btn.click());
    const text = sheet().textContent!;
    expect(text).not.toContain(factionName(rival.faction));
  }
  expect(sheet().textContent).toContain('1 empire not met yet. Explore to meet them.');
  const model = buildVpModel(unmet);
  expect(model.empires.find((e) => e.id === rival.id)!.name).toBe('Unknown empire');
  expect(model.rows.find((r) => r.team === rival.team)!.label).toBe('Unknown');
  // A War names the enemy even before contact.
  const atWar = { ...unmet, diplomacy: { ...unmet.diplomacy, relations: [...unmet.diplomacy.relations, { a: view.team, b: rival.team, state: 'War' } as (typeof view.diplomacy.relations)[number]] } };
  expect(buildVpModel(atWar).empires.find((e) => e.id === rival.id)!.unmet).toBe(false);
});

it('in observer mode, suppresses mine class, gilt legend and You headers', () => {
  const view = structuredClone(useGame.getState().views![0]);
  // Human mode keeps the gilt-column legend.
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().querySelector('.sl-corner-sub')!.textContent).toBe('The race, best first. Your column is gilt.');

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
});

/** Scores the rival's missions as `[chapter, route]` pairs, 1 VP each unless said otherwise. */
function scoreRival(view: PlayerView, rival: PlayerView['players'][number], missions: [number, number, number?][], city: number) {
  rival.vp_sources = [...rival.vp_sources.filter(([s]) => s.kind !== 'Mission'),
    ...missions.map(([chapter, route, vp]): PlayerView['players'][number]['vp_sources'][number] => [{ kind: 'Mission', chapter, route }, vp ?? 1])];
  view.missions = missions.map(([chapter, route]) => ({ player: rival.id, chapter, route, status: 'scored' as const, city }));
}

function rivalHold() {
  const view = useGame.getState().views![0];
  const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
  const standing = view.standings.find((s) => s.team === rival.team)!;
  Object.assign(standing, { vp: 10, target: 10, victory_hold: { turns_held: 5, turns_needed: 10 } });
  const city = { ...view.cities[0]!, id: 999, name: 'Sparta', owner: rival.id };
  view.cities = [city];
  rival.vp_sources = [[{ kind: 'CapitalTaken', capital: city.id }, 1]];
  scoreRival(view, rival, [[1, 1, 9]], city.id);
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
  scoreRival(view, rival, [[1, 1, 9], [2, 1]], city.id);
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
  view.players.push({ ...rival, id: 88, alive: false, vp_sources: [[{ kind: 'Mission', chapter: 2, route: 1 }, 1]] });
  standing.members.push(88);
  scoreRival(view, rival, [[1, 1, 9], [8, 1]], city.id);
  view.missions!.push({ player: 88, chapter: 2, route: 1, status: 'scored', city: city.id });
  standing.vp = 12;
  expect(holdSources(view, rival.team)?.secured).toBe(10);
  expect(captureHoldLine(view, city)).toMatch(/ takes 2 VP from .+, leaving 10 of 10\. Their countdown continues\.$/);
  act(() => root.render(<ObjectiveSheet />));
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('Enough VP are permanent');
});

it('agrees with the ledger on whether a hold can be reset', () => {
  const { view, rival, city } = rivalHold();
  const render = () => act(() => root.render(<><HoldStrips view={view} model={buildVpModel(view)} /><ObjectiveSheet /></>));
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('1 VP loss to reset');
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('net loss of 1 VP');
  rival.vp_sources = [];
  scoreRival(view, rival, [[1, 1, 10]], city.id);
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('10 VP kept for good');
  expect(sheet().querySelector('.sl-countdown')?.textContent).toContain('Enough VP are permanent');
  rival.vp_sources = [];
  render();
  expect(host.querySelector('.vhc-reset')?.textContent).toContain('Below 10 VP to reset');
});
