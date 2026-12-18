// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { RULES } from '../data';
import { Hud } from '../mobile/shell/Hud';
import { useGame } from '../store';
import type { PlayerView, ScorePart } from '../types';
import { ScoreTable } from './ScoreTable';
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

it('lists teams best first with the five parts, mine highlighted', () => {
  const view = scored(base);
  act(() => root.render(<ScoreTable view={view} />));
  expect(host.textContent).toContain('The highest score after turn 40 wins.');
  const rows = [...host.querySelectorAll('.st-row')];
  expect(rows).toHaveLength(view.standings.length);
  expect(rows[0]!.classList.contains('mine')).toBe(true);
  // My team has two empires: 4 + 2 cities, 1 + 1 buildings, 2 + 2 technologies, 3 + 3 citizens.
  expect(rows[0]!.querySelector('.st-total')!.textContent).toBe('920');
  expect(rows[0]!.querySelector('.st-parts')!.textContent).toBe('6 cities 600 · 2 buildings 100 · 4 technologies 160 · 6 population 60 · 0 VP 0');
});

it('greys an eliminated team and puts it last', () => {
  const view = scored(base);
  view.players[0]!.alive = true;
  const out = view.players.find((p) => p.team !== view.team)!;
  out.alive = false;
  act(() => root.render(<ScoreTable view={view} />));
  const rows = [...host.querySelectorAll('.st-row')];
  expect(rows.at(-1)!.classList.contains('out')).toBe(true);
  expect(rows.at(-1)!.textContent).toContain('Eliminated');
});

it('opens as the first section of the desktop race panel, and the ribbon shows scores', () => {
  act(() => {
    useGame.setState({ views: [scored(base)] });
    root.render(<div className="game"><VpTrack /></div>);
  });
  expect(host.querySelector('[data-testid="lr-score"]')!.textContent).toBe('920 · 1st');
  act(() => host.querySelector<HTMLElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  const pop = host.querySelector('[data-testid="leader-ribbon-popover"]')!;
  expect(pop.firstElementChild!.tagName).toBe('HEADER');
  expect(pop.children[1]!.getAttribute('data-testid')).toBe('score-table');
});

it('shows no score anywhere in a standard game', () => {
  act(() => root.render(<div className="game"><VpTrack /></div>));
  expect(host.querySelector('[data-testid="lr-score"]')).toBeNull();
  act(() => host.querySelector<HTMLElement>('[data-testid="leader-ribbon-toggle"]')!.click());
  expect(host.querySelector('[data-testid="score-table"]')).toBeNull();
});

it('the phone HUD shows the turn counter and the score chip in a score game only', () => {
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
});
