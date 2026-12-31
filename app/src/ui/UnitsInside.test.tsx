// @vitest-environment happy-dom
// The units that hold up a War: what to do about them depends on whose they are, as only a unit's owner can move or disband it.
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { addUnit, arenaView } from '../test/arenaView';
import type { DiplomaticAction, Order, PlayerView } from '../types';
import { UnitsInside } from './UnitsInside';

/** The list with one unit of each of `owners` inside; player 1 is on player 0's team. */
async function shown(owners: number[]): Promise<HTMLElement> {
  const v = await arenaView('Mongols');
  const players = v.players.map((p) => (p.id === 1 ? { ...p, team: v.team } : p));
  const units = owners.map((owner, i) => addUnit(v, owner, 'Spearman', { q: 6 + i, r: 5 }).id);
  const order: Order = { type: 'DeclareWar', against: players.find((p) => p.team !== v.team)!.team };
  const action: DiplomaticAction = { order, effective_turn: v.turn, cost: 0, blocked_reason: 'Units inside.' };
  const view: PlayerView = { ...v, players, diplomacy: { ...v.diplomacy!, units_inside: [{ order, units }] } };
  const host = document.createElement('div');
  host.innerHTML = renderToStaticMarkup(<UnitsInside view={view} action={action} />);
  return host;
}

it.each([
  ['your own', [0], 'Move them out first, or disband them.'],
  ['a teammate’s', [1], 'Your teammate must move their units out or disband them.'],
  ['both', [0, 1], 'Each player must move their own units out or disband them.'],
])('says who has to move %s units, with Show on map for each', async (_, owners, text) => {
  const host = await shown(owners);
  expect(host.querySelector('p')!.textContent).toBe(text);
  expect([...host.querySelectorAll('button')].map((b) => b.textContent)).toEqual(owners.map(() => 'Show on map'));
});
