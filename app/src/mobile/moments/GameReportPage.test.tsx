// @vitest-environment happy-dom
// The phone's Over time chart in a Blitz game (issue 2235): score when it decided the game, otherwise VP.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from '../../gameSetup';
import { postGame } from '../../postgame';
import { useGame } from '../../store';
import { FixtureClient } from '../../test/fixtureEngine';
import { scoreGame } from '../../test/scoreGameFixture';
import { setSeatFactions } from '../../theme';
import type { PlayerView } from '../../types';
import { GameReportPage } from './GameReportPage';

let host: HTMLElement, root: Root, base: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  base = client.view(0);
  // Each seat its own colour: the lines are told apart by it.
  setSeatFactions(base.players.map((p) => p.faction));
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

function overTime(view: PlayerView) {
  act(() => root.render(<GameReportPage key={Math.random()} view={view} pg={postGame(view)!} leave="Back to title" onBack={() => {}} onTitle={() => {}} onMap={() => {}} />));
  act(() => host.querySelector<HTMLButtonElement>('[data-part="time"]')!.click());
}
const heading = () => host.querySelector('[data-testid="report-metric"]')!.textContent;
const measures = () => [...host.querySelectorAll('.m-gr-metrics button')].map((b) => b.getAttribute('aria-label'));
const caption = () => host.querySelector('figcaption span:nth-child(2)')!.textContent;
/** How many turns the line of `id` covers. */
const points = (view: PlayerView, id: number) => {
  const ink = postGame(view)!.empires.find((e) => e.id === id)!.ink;
  return [...host.querySelectorAll('.m-gr-chart path')].find((p) => p.getAttribute('stroke') === ink)!.getAttribute('d')!.match(/[ML]/g)!.length;
};

it('opens on Score, keeps VP a tap away, and stops a fallen empire\'s line on both', () => {
  const view = scoreGame(base);
  overTime(view);
  expect(heading()).toBe('Score');
  expect(measures().slice(0, 2)).toEqual(['Score', 'VP']);
  expect(caption()).toBe('The score decided the game. Score at the end of each turn');
  expect(host.querySelector('.m-gr-chart svg')!.getAttribute('aria-label')).toBe('Score of every empire over the game');
  expect(host.querySelector('.m-gr-chart .target')).toBeNull();
  expect(host.querySelector('.m-gr-val')!.textContent).toBe('900');
  expect([points(view, 0), points(view, 2)]).toEqual([4, 2]);
  act(() => host.querySelector<HTMLButtonElement>('.m-gr-metrics [aria-label="VP"]')!.click());
  expect(heading()).toBe('VP');
  expect(caption()).toBe('The score decided the game. VP at the end of each turn');
  expect([points(view, 0), points(view, 2)]).toEqual([4, 2]);
});

it('opens on VP without a whole score series, or when the win was not on score', () => {
  overTime(scoreGame(base, { drop: 1 }));
  expect(heading()).toBe('VP');
  expect(measures()).not.toContain('Score');
  overTime(scoreGame(base, { reason: 'Ada held 10 of 10 VP for 10 turns' }));
  expect(heading()).toBe('VP');
  expect(measures()).not.toContain('Score');
});
