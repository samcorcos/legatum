// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { RULES } from '../data';
import { Hud } from '../mobile/shell/Hud';
import { useGame } from '../store';
import type { PlayerView, ScorePart } from '../types';
import { RacePage } from '../mobile/pages/race/RacePage';
import { VpTrack } from './VpTrack';

let host: HTMLElement;
let root: Root;
let base: PlayerView;

const scored = (view: PlayerView, turn = view.turn, limit: number | null = 40): PlayerView => ({
  ...view, turn, turn_limit: limit,
  players: view.players.map((p, i) => {
    const s = RULES.blitz.score;
    const n = i === 0 ? 4 : 2;
    const score: [ScorePart, number, number][] = [['Cities', n, n * s.Cities], ['Buildings', 1, s.Buildings], ['Technologies', 2, 2 * s.Technologies], ['Citizens', 3, 3 * s.Citizens], ['Vp', 0, 0]];
    return { ...p, score };
  }),
});

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  base = client.view(0);
  useGame.setState({ client, views: [base], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.unstubAllGlobals();
});

it('the Rivals popover is one list in score order, with rank and score, and no separate Score table', () => {
  const view = scored(base);
  // The rival team out-scores yours, so it comes first although the race lists yours first (here it is unmet, so it is the one folded row).
  const rival = view.players.find((p) => p.team !== view.team)!;
  rival.score = [['Cities', 15, 1500], ['Buildings', 0, 0], ['Technologies', 0, 0], ['Citizens', 0, 0], ['Vp', 0, 0]];
  act(() => {
    useGame.setState({ views: [view] });
    root.render(<div className="game"><VpTrack /></div>);
  });
  // The ribbon shows unmet empires in rank order with their public score (not folded into +N UNMET).
  const ribbonScores = [...host.querySelectorAll('[data-testid="lr-score"]')].map((b) => b.textContent);
  expect(ribbonScores[0]).toBe('1,500');
  expect(host.querySelector('[data-testid="leader-ribbon-mine"] [data-testid="lr-score"]')!.textContent).toBe('920 · 2nd');
  act(() => host.querySelector<HTMLElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  const pop = host.querySelector('[data-testid="leader-ribbon-popover"]')!;
  expect(pop.querySelector('[data-testid="score-table"]')).toBeNull();
  expect(pop.classList.contains('scored')).toBe(true);
  const rows = [...pop.querySelectorAll('.rv-row')];
  expect(rows.map((r) => r.querySelector('.rv-rank')?.textContent)).toEqual(['1', '2']);
  expect(rows[1]!.classList.contains('mine')).toBe(true);
  expect(rows.map((r) => r.querySelector('.rv-vp b')?.textContent)).toEqual(['1,500', '920']);
  expect(pop.textContent).not.toContain('/10');
  expect(ribbonScores.map((t) => parseInt(t!.split(' ')[0]!.replace(/,/g, ''), 10)).slice(0, 2)).toEqual([1500, 920]);
});

it('shows no score anywhere in a standard game', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  expect(host.querySelector('[data-testid="lr-score"]')).toBeNull();
  act(() => host.querySelector<HTMLElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  expect(host.querySelector('.rivals.scored')).toBeNull();
  expect(host.querySelector('.rv-rank')).toBeNull();
  expect(host.querySelector('.link')!.textContent).toBe('Score ledger');
});

it('the phone Victory race is one list in score order: rank and score, the parts on your row, no pips', () => {
  const view = scored(base);
  const rival = view.players.find((p) => p.team !== view.team)!;
  rival.score = [['Cities', 15, 1500], ['Buildings', 0, 0], ['Technologies', 0, 0], ['Citizens', 0, 0], ['Vp', 0, 0]];
  act(() => root.render(<RacePage view={view} tab="race" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />));
  expect(host.querySelector('[data-testid="score-table"]')).toBeNull();
  expect(host.querySelector('[data-testid="race-tab-ledger"]')!.textContent).toBe('VP ledger');
  const rows = [...host.querySelectorAll('.m-vr-team')];
  expect(rows.map((r) => r.querySelector('.m-vr-vp')!.textContent).slice(0, 2)).toEqual(['1,500', '920']);
  // Unmet leader gets its own ranked row (never folded without a rank).
  expect(host.querySelector('[data-testid="race-unmet-fold"]')).toBeNull();
  expect(rows[0]!.textContent).toContain('Unknown empire');
  expect(rows[0]!.textContent).toContain('1st');
  const mine = host.querySelector(`[data-testid="race-score-${view.team}"]`)!;
  expect(mine.textContent).toBe('2nd · 6 cities: 600 · 2 buildings: 100 · 4 technologies: 160 · 6 population: 60');
  expect(host.querySelector('.m-vr-pips')).toBeNull();
});

it("the phone ledger says in words what your own goal's bar counts", () => {
  const label = 'Your level 3 melee veteran must heal to full health first';
  const view = { ...base, faction_goal: { ...base.faction_goal!, done: false, value: 3, target: 3, label } };
  act(() => root.render(<RacePage view={view} tab="ledger" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />));
  const goal = host.querySelector('[data-testid="ledger-line-goal"]')!;
  expect(goal.querySelector('[data-testid="ledger-progress"]')!.textContent).toBe(label);
  // Said once: the bar beside it is only drawn.
  expect(goal.querySelector('.m-vr-meter')!.getAttribute('aria-hidden')).toBe('true');
  expect(host.querySelectorAll('[data-testid="ledger-progress"]')).toHaveLength(1);
  expect(goal.textContent).not.toContain('not yet');
});

it('the phone ledger draws no bar for a goal of one step', () => {
  const label = 'The Imperial Diwan is not built';
  const view = { ...base, faction_goal: { ...base.faction_goal!, done: false, value: 0, target: 1, label } };
  act(() => root.render(<RacePage view={view} tab="ledger" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />));
  const goal = host.querySelector('[data-testid="ledger-line-goal"]')!;
  expect(goal.querySelector('[data-testid="ledger-progress"]')!.textContent).toBe(label);
  expect(goal.querySelector('.m-vr-meter')).toBeNull();
});

it('the phone HUD shows the turn counter and the score chip in a score game only, clamping at game end', () => {
  act(() => root.render(<Hud menu={null} />));
  expect(host.querySelector('[data-testid="turn-counter"]')).toBeNull();
  expect(host.querySelector('[data-testid="score-chip"]')).toBeNull();
  act(() => useGame.setState({ views: [scored(base, 12)] }));
  const turn = host.querySelector('[data-testid="turn-counter"]')!;
  expect(turn.getAttribute('aria-label')).toBe('Turn 12 of 40');
  expect(turn.textContent).toBe('12/40');
  expect(turn.classList.contains('warn')).toBe(false);
  expect(host.querySelector('[data-testid="score-chip"]')!.textContent).toBe('920 · 1st');
  expect(host.querySelector('.m-race')!.getAttribute('aria-label')).toMatch(/^Score: 920, 1st of \d\. Leader 920\./);
  act(() => useGame.setState({ views: [scored(base, 36)] }));
  expect(host.querySelector('[data-testid="turn-counter"]')!.classList.contains('warn')).toBe(true);
  act(() => useGame.setState({ views: [scored(base, 35)] }));
  expect(host.querySelector('[data-testid="turn-counter"]')!.classList.contains('warn')).toBe(false);
  // After turn 40 resolves, view.turn advances to 41 with finished: true — clamp to 40/40.
  act(() => useGame.setState({ views: [{ ...scored(base, 41), finished: true }] }));
  expect(host.querySelector('[data-testid="turn-counter"]')!.textContent).toBe('40/40');
});

it("the phone race chip and race row count a rival's hold down to \"this turn\", never \"in 0 turns\"", () => {
  const holding = (held: number) => {
    const view = structuredClone(base);
    const rival = view.standings.find((r) => r.team !== view.team)!;
    rival.vp = rival.target;
    rival.victory_hold = { turns_held: held, turns_needed: 10 };
    return view;
  };
  const read = (held: number) => {
    const view = holding(held);
    act(() => { useGame.setState({ views: [view] }); root.render(<><Hud menu={null} /><RacePage view={view} tab="race" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} /></>); });
    return [host.querySelector('.m-race')!.textContent, host.querySelector('.m-race')!.getAttribute('aria-label'), host.querySelector('[data-testid="race-hold"] .m-vr-when')!.textContent];
  };
  const soon = read(9);
  expect(soon[0]).toMatch(/wins in 1 turn$/);
  expect(soon[1]).toMatch(/ wins in 1 turn$/);
  expect(soon[2]).toBe('wins in 1 turn');
  const now = read(10);
  expect(now[0]).toMatch(/wins this turn$/);
  expect(now[1]).toMatch(/ wins this turn$/);
  expect(now[2]).toBe('wins this turn');
});
