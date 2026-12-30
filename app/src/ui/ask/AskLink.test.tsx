// @vitest-environment happy-dom
import { act, cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { useGame } from '../../store';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';
import type { PlayerView } from '../../types';
import { useAdvisor } from '../advisorModel';
import { CommandBar, useCommandBar } from '../CommandBar';
import { AskLink, AskNudge, cityInDanger, facesWalls } from './AskLink';

let view: PlayerView;
function Bar() {
  const bar = useCommandBar(() => {});
  return <>{bar.visible && <CommandBar close={bar.close} ask={bar.ask} places={{ menu: () => {}, sidebar: () => {} }} />}<button onClick={() => bar.open?.()}>Ask</button></>;
}
beforeEach(() => {
  view = viewFromFixture(citiesFixture(), 0);
  useAdvisor.setState({ enabled: true });
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
});
afterEach(cleanup);

it('opens the bar on its answer, and the Ask button on no question', async () => {
  render(<><AskLink id="win" /><Bar /></>);
  await userEvent.click(screen.getByRole('button', { name: 'How do I win?' }));
  expect(screen.getByRole('status').textContent).toContain('How do I win?');
  expect(screen.getByRole('status').textContent).toContain('VP');
  await userEvent.keyboard('{Control>}k{/Control}');
  await userEvent.click(screen.getByText('Ask'));
  expect(screen.getByRole('status').textContent).toBe('');
});

it('goes with the advisor’s tips', () => {
  render(<AskNudge id="gold" when />);
  expect(screen.queryByRole('button')).not.toBeNull();
  act(() => useAdvisor.setState({ enabled: false }));
  expect(screen.queryByRole('button')).toBeNull();
});

it('asks about defence and Walls only when an enemy is near', () => {
  const city = { ...view.cities.find((c) => c.owner === view.me)!, walls: false };
  const soldier = { ...view.units.find((u) => u.military)!, kind: 'Spearman' as const, siege: false, pos: city.pos };
  const rival = view.players.find((p) => p.team !== view.team)!.id;
  const at = (diplomacy?: PlayerView['diplomacy']): PlayerView => ({ ...view, ...(diplomacy ? { diplomacy } : {}), units: [{ ...soldier, owner: rival }], cities: [{ ...city, owner: rival, walls: true }] });
  const war = at({ ...view.diplomacy, legacy: true } as never);
  expect(cityInDanger(war, city)).toBe(true);
  expect(cityInDanger(war, { ...city, walls: true })).toBe(false);
  expect(cityInDanger(war, { pos: { q: city.pos.q + 4, r: city.pos.r } })).toBe(false);
  expect(facesWalls(war, { ...soldier, owner: view.me })).toBe(true);
  expect(facesWalls(war, { ...soldier, owner: view.me, siege: true })).toBe(false);
  const peace = at({ relations: [] } as never);
  expect(cityInDanger(peace, city)).toBe(false);
  expect(facesWalls(peace, { ...soldier, owner: view.me })).toBe(false);
});
