// @vitest-environment happy-dom
// A modifier held never draws a route the click would refuse (UI review of #2688): over a queued route that ends in an
// attack, Shift+right-click refuses a stop, so the Shift preview keeps the queued route drawn rather than a route to the
// hovered tile, and the reach stays the unit's own.
import { act, renderHook } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { FixtureClient, refreshVision, spawnUnit } from '../test/fixtureEngine';
import { hexEq, neighbors, tileIndex } from '../hex';
import { useGame } from '../store';
import { useMapPreview } from './MapCards';
import type { Hex, Order } from '../types';

afterEach(() => useGame.setState(useGame.getInitialState(), true));

async function scene() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  const s = client.debugState();
  const home = s.cities.find((c) => c.owner === 0)!.pos;
  // A clear row of grassland beside the capital: the unit, a step, the enemy, and a tile to hover the other way.
  const [at, ...rest] = neighbors(home);
  const ring = neighbors(at).filter((h) => !hexEq(h, home) && !rest.some((r) => hexEq(r, h)));
  const mid = ring[0];
  const enemy = neighbors(mid).find((h) => !hexEq(h, at) && !neighbors(at).some((n) => hexEq(n, h)))!;
  const away = ring[ring.length - 1];
  for (const h of [at, mid, enemy, away]) s.terrain[tileIndex(h, s.width, s.height)] = 'Grassland';
  s.units = s.units.filter((u) => ![at, mid, enemy, away].some((h) => hexEq(h, u.pos)));
  const mine = spawnUnit(s, 0, 'Spearman', at, false);
  spawnUnit(s, 2, 'Spearman', enemy, false); // Player 1 is your teammate.
  const adjacent = spawnUnit(s, 2, 'Spearman', ring[1], false);
  s.diplomacy!.relations.forEach((r) => { r.state = 'War'; });
  refreshVision(s);
  client.load(JSON.stringify(s));
  return { client, mine: mine.id, at, mid, enemy, adjacent: adjacent.pos, away };
}

it.each([
  ['a one-tile attack', 'adjacent'],
  ['a longer route that ends in an attack', 'route'],
  // Declare War queues an attack further off as a plain move, which `waypointRoute` does not see (#2779).
  ['an attack queued as a move further off', 'move'],
] as const)('Shift over %s keeps the queued route drawn', async (_, kind) => {
  const { client, mine, mid, enemy, adjacent, away } = await scene();
  const view = client.view(0);
  const target: Hex = kind === 'adjacent' ? adjacent : enemy;
  const queued: Order[] = [kind === 'route'
    ? { type: 'MoveUnitPath', unit: mine, to: enemy, path: [mid, enemy] }
    : { type: 'MoveUnit', unit: mine, to: target }];
  useGame.setState({ client, humans: [0], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: mine } });
  const ownSel = view.units.find((u) => u.id === mine)!;
  const input = { view, ownSel, seat: 0, mode: 'normal' as const, orders: queued, orderErrors: undefined, client: client as never, forecastTick: 0,
    pingMode: false, hover: { hex: away }, dragTarget: null, shell: false };
  const { result } = renderHook(() => useMapPreview(input));
  expect(result.current.previewTarget).toEqual(away);
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Shift' })); });
  expect(result.current.previewTarget).toEqual(target);
  expect(result.current.reachFrom).toBeNull();
  expect(result.current.pathAttack).toBe(true);
  act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'Shift' })); });
});
