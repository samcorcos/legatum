// @vitest-environment happy-dom
// Eliminated empires leave every active list (race, diplomacy, alarms) and remain only
// in history: the turn report and the final standings.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { useMissionsUi } from '../missions/state';
import { DiplomacySection } from '../test/sections';
import { VpTrack } from './VpTrack';
import { ObjectiveSheet } from './ObjectiveSheet';
import { alarmsForTurn } from '../celebrate/alarms';
import { buildTracks } from '../vp';
import { isTeamAlive, livingPlayers } from '../empires';
import { eliminatedState, ELIMINATED } from '../test/eliminatedFixture';
import { factionName } from '../data';
import type { Event, Relation } from '../types';

let container: HTMLDivElement, root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  client.load(JSON.stringify(eliminatedState()));
  useGame.setState({ client, views: [client.view(0)], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

const dead = factionName(ELIMINATED.faction);

it('the fixture view reports the empire as eliminated and still lists its standing', () => {
  const view = useGame.getState().views![0];
  expect(view.players.find((p) => p.id === ELIMINATED.player)!.alive).toBe(false);
  expect(view.standings.some((s) => s.team === ELIMINATED.team)).toBe(true);
  expect(isTeamAlive(view, ELIMINATED.team)).toBe(false);
  expect(livingPlayers(view)).toHaveLength(5);
});

it('the race lists only living empires, with no War badge for the eliminated one', () => {
  act(() => root.render(<VpTrack />));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  const rows = [...container.querySelectorAll('.rv-row')];
  expect(rows).toHaveLength(5);
  expect(container.textContent).not.toContain(dead);
  expect(container.querySelectorAll('.rv-rel')).toHaveLength(4);
  expect(container.querySelector('.rv-row.dead')).toBeNull();
  // Final standings (history) still carry every empire.
  expect(buildTracks(useGame.getState().views![0])).toHaveLength(6);
});

it('the score ledger skips the eliminated empire', () => {
  useGame.setState({ vpExpanded: true });
  useMissionsUi.setState({ tab: 'ledger' });
  act(() => root.render(<ObjectiveSheet />));
  const sheet = document.body.querySelector('.vh-sheet')!;
  expect(sheet).not.toBeNull();
  expect(sheet.textContent).not.toContain(dead);
  expect(sheet.textContent).not.toContain('AI 5');
  expect(sheet.querySelectorAll('.sl-cols .sl-col')).toHaveLength(5);
});

it('the score ledger writes a people with "the" in its tooltips', () => {
  const view = useGame.getState().views![0];
  const rival = view.players.find((p) => p.alive && p.team !== view.team && p.team !== ELIMINATED.team)!;
  const players = view.players.map((p) => (p.id === rival.id ? { ...p, faction: 'Mongols' as const, name: 'Mongols' } : p));
  useGame.setState({ views: [{ ...view, players }], vpExpanded: true });
  useMissionsUi.setState({ tab: 'ledger' });
  act(() => root.render(<ObjectiveSheet />));
  const labels = [...document.body.querySelectorAll('.vh-sheet [aria-label]')].map((el) => el.getAttribute('aria-label')!);
  expect(labels).toContain("The Mongols hold no rival's first capital");
  expect(labels.filter((l) => /^Mongols(’| (hold|have|has|are|scored)\b)/.test(l))).toEqual([]);
});

it('diplomacy lists only living empires and still shows active betrayal records against an eliminated victim', () => {
  act(() => root.render(<DiplomacySection />));
  const list = [...container.querySelectorAll('[data-testid=met-empire]')];
  expect(list).toHaveLength(4);
  expect(list.map((el) => el.querySelector('b')!.textContent)).not.toContain(dead);
  const betrayer = useGame.getState().views![0].diplomacy.betrayals!.find((b) => b.against === ELIMINATED.team)!.by;
  act(() => useGame.setState({ diplomacyTeam: betrayer }));
  const betrayal = container.querySelector('.betrayal-line');
  expect(betrayal?.textContent?.trim()).toMatch(/^Betrayed .+ on turn 30\. Other AI empires remember until turn 50\.$/);
});

it('an alarm from an eliminated empire is not raised, but a living one is', () => {
  const view = useGame.getState().views![0];
  const war = (by: number): Event[] => [{ type: 'WarDeclared', relation: { a: 0, b: by, state: 'War', security: null, effective_turn: view.turn, guarantee_until: 0, version: 2, war_id: 9, declarers: [by] } as Relation }];
  expect(alarmsForTurn(war(ELIMINATED.team), view, view)).toEqual([]);
  expect(alarmsForTurn(war(1), view, view).map((a) => a.kind)).toEqual(['war']);
});

it('LeaderRibbon does not crash when Seat 0 is eliminated in human play or AI-vs-AI Observer God view (#1063)', () => {
  const base = useGame.getState().views![0];
  const seat0Fallen = {
    ...base,
    players: base.players.map((p) => (p.team === base.team ? { ...p, alive: false } : p)),
  };

  // Human play (watching after own team falls): renders cleanly without throwing on undefined faction.
  useGame.setState({ views: [seat0Fallen] });
  expect(() => {
    act(() => root.render(<VpTrack />));
  }).not.toThrow();
  expect(container.querySelector('[data-testid="leader-ribbon"]')).not.toBeNull();

  // AI-vs-AI Observer God view: renders cleanly and drops the eliminated Seat 0 just like any other fallen AI.
  useGame.setState({
    views: [seat0Fallen],
    observer: { ...useGame.getState().observer, active: true, perspective: 'god' },
  });
  expect(() => {
    act(() => root.render(<VpTrack />));
  }).not.toThrow();
  const medallions = container.querySelectorAll('[data-testid="leader-ribbon"] .lr-medallion');
  // 6 empires total, ELIMINATED + Seat 0 are both fallen -> 4 living medallions in God view.
  expect(medallions).toHaveLength(4);

  // Opening Rivals in God view applies the same living-team filter: no row or inspect action for Seat 0.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  const rivalRows = [...container.querySelectorAll('.rv-row')];
  expect(rivalRows).toHaveLength(4);
  const seat0Name = factionName(base.players.find((p) => p.id === base.me)!.faction);
  expect(container.querySelector('[data-testid="leader-ribbon-popover"]')?.textContent).not.toContain(seat0Name);
});
