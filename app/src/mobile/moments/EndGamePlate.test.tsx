// @vitest-environment happy-dom
// A Blitz game's end plate shows each total once (issue 2749): on the podium, or beside your own parts when it cuts you.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { finishMomentFilm } from '../../celebrate/momentFilms';
import { coopVsAiSetup } from '../../gameSetup';
import { useGame } from '../../store';
import { FixtureClient } from '../../test/fixtureEngine';
import type { PlayerView, ScorePart } from '../../types';
import EndGamePlate from './EndGamePlate';

let host: HTMLElement, root: Root, view: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  finishMomentFilm('victory'); finishMomentFilm('defeat');
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  view = client.view(0);
  useGame.setState({ client });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

/** The game over with these cities per team, best first; `mine` is your place (1 is first). */
function show(cities: number[], mine: number) {
  const rivals = view.standings.map((s) => s.team).filter((t) => t !== view.team);
  const order = [...rivals.slice(0, mine - 1), view.team, ...rivals.slice(mine - 1)];
  const players = view.players.map((p) => {
    const n = cities[order.indexOf(p.team)] ?? 0;
    return { ...p, score: [['Cities', n, n * 100]] as [ScorePart, number, number][] };
  });
  act(() => { useGame.setState({ views: [{ ...view, players, turn: 41, turn_limit: 40, finished: true, winner: order[0]! }] }); root.render(<EndGamePlate />); });
  return [...host.querySelectorAll('[data-testid="score-breakdown"] li')].map((li) => li.textContent);
}

it('gives only the parts of a score that stands on the podium', () => {
  expect(show([12, 8, 5, 3], 2)).toEqual([expect.stringMatching(/^[^\d]+ · 12 cities: 1,200$/), 'You · 8 cities: 800']);
  expect(show([12, 8, 5, 3], 1)).toEqual(['You · 12 cities: 1,200']);
});

it('keeps your own total when the podium cuts you, even a score of 0', () => {
  expect(show([12, 8, 5, 3], 4)[1]).toBe('You 300 · 3 cities: 300');
  expect(show([12, 8, 5, 0], 4)[1]).toBe('You 0');
});

it('calls the winner 1st and the ranking leader 2nd when the win was not on VP', () => {
  const [rival, third] = view.standings.map((s) => s.team).filter((t) => t !== view.team);
  const standings = view.standings.map((s) => ({ ...s, vp: s.team === rival ? 3 : s.team === view.team ? 8 : s.team === third ? 2 : 0 }));
  act(() => { useGame.setState({ views: [{ ...view, standings, finished: true, winner: rival! }] }); root.render(<EndGamePlate />); });
  // The winner stands in the middle.
  expect([...host.querySelectorAll('[data-testid="end-podium"] li')].map((li) => li.getAttribute('aria-label')!.replace(/^.*: /, ''))).toEqual(['8 VP, 2nd', '3 VP, 1st', '2 VP, 3rd']);
});
