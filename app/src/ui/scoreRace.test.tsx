// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { RULES } from '../data';
import { useGame } from '../store';
import type { PlayerView, ScorePart } from '../types';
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

