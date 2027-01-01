// @vitest-environment happy-dom
import { cleanup, render, renderHook } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { declareWarAndAttack } from './commands';
import { fromOffset } from './hex';
import { useMapPreview } from './map/MapCards';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FixtureClient, idxOf, refreshVision, spawnUnit, stateFromCore } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import type { Order } from './types';
import { DeclareWarPrompt } from './ui/DeclareWarPrompt';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); useGame.setState(useGame.getInitialState(), true); });

// The same two steps, with a hill or flat ground between the Spearman and the target.
function approach(kind: 'city' | 'unit', terrain: 'Hills' | 'Plains' | 'Ocean', { promote = false, ally = false, adjacent = false, friend = false } = {}) {
  const s = stateFromCore(warPromptCoreSave());
  const spear = s.units.find((u) => u.owner === 0)!;
  const target = kind === 'city' ? s.cities[1].pos : fromOffset(13, 8);
  const mid = { ...target, q: target.q - 1 };
  spear.pos = adjacent ? mid : { ...mid, q: mid.q - 1 };
  s.units.find((u) => u.kind === 'Scout')!.pos = kind === 'unit' ? target : fromOffset(5, 6);
  s.terrain[idxOf(s, mid)] = terrain;
  if (friend) spawnUnit(s, 0, 'Spearman', mid, false); // Neutral ground. The attacker must go around to attack the Scout.
  if (kind === 'unit') spawnUnit(s, 0, 'Scout', { ...target, r: target.r - 1 }, false); // See the target beyond the hill.
  if (terrain === 'Ocean') for (let r = 0; r < s.height; r++) s.terrain[idxOf(s, fromOffset(12, r))] = terrain;
  if (promote) { spear.xp = 90; spear.promotions = ['Bulwark', 'HoldTheLine']; }
  if (ally) for (const r of s.diplomacy!.relations) { r.state = 'Alliance'; r.security = { id: 1, started_turn: 0, protected_until: 0 }; }
  for (const p of s.players) { p.explored.fill(1); p.isHuman = true; }
  s.setup.players[1].is_human = true;
  refreshVision(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const view = client.view(0), unit = spear.id;
  const prior: Order[] = promote ? [{ type: 'PromoteUnit', unit, perk: 'Vanguard' }] : [];
  // A new attack replaces the old detour, but keeps a free promotion.
  const detour: Order = { type: 'MoveUnitPath', unit, to: target, path: [{ ...mid, r: mid.r - 1 }, mid, target] };
  useGame.setState({ client, humans: [0], seat: 0, views: [view], orders: [[...prior, detour]], errors: [[]], warPrompt: { view, seat: 0, unit, target, team: 1 } });
  const dialog = render(<DeclareWarPrompt />);
  const text = dialog.container.textContent;
  expect(dialog.getByRole('button', { name: 'Declare War and attack' })).toBeTruthy();
  dialog.unmount();
  declareWarAndAttack(unit, target, 1);
  const { notice, orders } = useGame.getState();
  expect(orders[0]).toEqual([...prior, expect.objectContaining({ type: 'DeclareWar', against: 1 }), { type: 'MoveUnit', unit, to: target }]);
  const preview = renderHook(() => useMapPreview({ view, client, ownSel: view.units.find((u) => u.id === unit)!, seat: 0, mode: 'normal',
    orders: orders[0], orderErrors: undefined, forecastTick: 0, pingMode: false, hover: { hex: target }, dragTarget: null })).result.current;
  const stop = preview.pathInfo?.steps?.find((step) => step.endsTurn)?.hex;
  return { text, notice: notice?.text, turns: preview.reachTurnsAt(target), stop, client, unit, mid, orders: orders[0] };
}

it('War starts now, but crossing the hill delays the city attack until next turn', () => {
  const { text, notice, turns, client, orders, unit, mid } = approach('city', 'Hills');
  expect(text).toContain('War starts now. Your Spearman reaches Harmonia next turn and attacks then. This turn it only moves.');
  expect(notice).toBe('War declared on Switzerland; your Spearman only moves this turn');
  expect(turns).toBe(2);
  const first = client.endTurn({ 0: orders }).events;
  expect(first.some((e) => e.type === 'WarDeclared')).toBe(true);
  expect(first.some((e) => e.type === 'Battle')).toBe(false);
  expect(client.view(0).units.find((u) => u.id === unit)?.pos).toEqual(mid);
  expect(client.endTurn({}).events.filter((e) => e.type === 'Battle' && e.attacker === unit)).toHaveLength(1);
});

it.each(['hill', 'friend'])('a pursuit delayed by a %s ends after the approach', (obstacle) => {
  const { text, notice, turns, stop, client, orders, unit, mid } = obstacle === 'hill'
    ? approach('unit', 'Hills') : approach('unit', 'Plains', { friend: true });
  expect(text).toContain("War starts now. Your Spearman can't reach their Scout this turn. It moves closer, then needs a new order.");
  expect(text).not.toContain('If the Scout moves');
  expect(notice).toBe('War declared on Switzerland; your Spearman only moves this turn');
  expect(turns).toBe(2);
  const first = client.endTurn({ 0: orders }).events;
  expect(first.some((e) => e.type === 'Battle')).toBe(false);
  if (obstacle === 'friend') expect(stop).not.toEqual(mid);
  else expect(stop).toEqual(mid);
  expect(client.view(0).units.find((u) => u.id === unit)).toMatchObject({ pos: stop, goto: null });
});

it.each([false, true])('two steps within reach still promise an attack this turn (Vanguard: %s)', (promote) => {
  const { text, notice, turns } = approach('city', promote ? 'Hills' : 'Plains', { promote });
  expect(text).toContain('War starts now. Your Spearman attacks Harmonia this turn.');
  expect(notice).toBe('War declared on Switzerland; the attack goes in this turn');
  expect(turns).toBe(1);
});

it('without a known route only the War is dated', () => {
  const { text, notice } = approach('unit', 'Ocean');
  expect(text).toContain('War starts now. Your units can attack this turn if they can reach the target.');
  expect(notice).toBe('War declared on Switzerland; it starts this turn');
});

it.each([false, true])('War on an ally holds the move (adjacent: %s)', (adjacent) => {
  const { text, notice } = approach('unit', 'Plains', { ally: true, adjacent });
  expect(text).toContain(adjacent ? 'War starts next turn; your Spearman attacks then.' : 'War starts next turn. Your Spearman waits until then.');
  expect(notice).toBe(adjacent ? 'War declared on Switzerland; the attack goes in next turn' : 'War declared on Switzerland; it starts next turn');
});
