// @vitest-environment happy-dom
import { cleanup, render, renderHook } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { cityFireOnUnit, cityFireView } from './cityFire';
import { cancelSelected, declareWarAndAttack, sleepSelected } from './commands';
import { ForecastCard, ForecastSummary } from './ui/ForecastCard';
import { fromOffset } from './hex';
import { useMapPreview } from './map/MapCards';
import { undoNotice } from './notice';
import { unitsNeedingOrders } from './orders';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FixtureClient, idxOf, keepAliveCity, refreshVision, spawnUnit, stateFromCore } from './test/fixtureEngine';
import { warPromptCoreSave } from './test/warPromptFixture';
import type { Order } from './types';
import { DeclareWarPrompt } from './ui/DeclareWarPrompt';
import { useUnitCard } from './ui/unitCardModel';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); useGame.setState(useGame.getInitialState(), true); });

const start = { q: 17, r: 8 }, mid = { q: 18, r: 8 };
function scene(kind: 'hill' | 'flat' | 'pursuit' | 'shot' | 'shootScout', hp = 3, { ally = false, promote = false, friend = false, second = false } = {}) {
  const s = stateFromCore(warPromptCoreSave());
  const attacker = s.units.find((u) => u.owner === 0)!;
  const ranged = kind === 'shot' || kind === 'shootScout';
  attacker.pos = start;
  attacker.hp = hp;
  if (ranged) attacker.kind = 'Archer';
  if (promote) attacker.xp = 16;
  const unit = attacker.id, city = s.cities[1];
  city.buildings.push('Walls');
  const target = kind === 'pursuit' || kind === 'shootScout' ? mid : city.pos;
  s.units.find((u) => u.kind === 'Scout')!.pos = target === mid ? mid : fromOffset(5, 6);
  s.terrain[idxOf(s, mid)] = kind === 'hill' ? 'Hills' : 'Plains';
  if (friend) spawnUnit(s, 0, 'Scout', { q: 18, r: 7 }, false).hp = 1;
  if (second) {
    const other = keepAliveCity(s, 1, { q: 15, r: 8 });
    other.name = 'Bern';
    other.buildings.push('Walls');
  }
  if (ally) Object.assign(s.diplomacy.relations[0], { state: 'Alliance', security: { id: 1, started_turn: 0, protected_until: 0 } });
  for (const p of s.players) { p.explored.fill(1); p.isHuman = true; }
  s.setup.players[1].is_human = true;
  refreshVision(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const view = client.view(0), ownSel = view.units.find((u) => u.id === unit)!;
  const prior: Order[] = promote ? [{ type: 'PromoteUnit', unit, perk: 'Bulwark' }] : [];
  const prompt = { view, seat: 0, unit, target, team: 1, ranged };
  useGame.setState({ client, humans: [0], seat: 0, views: [view], orders: [prior], errors: [[]], warPrompt: prompt, selection: { kind: 'unit', id: unit } });
  const dialog = render(<DeclareWarPrompt />);
  const text = dialog.container.textContent;
  const button = dialog.getByRole('button', { name: /^Declare War/ }).textContent;
  expect(dialog.getByRole('button', { name: 'Keep the Peace' })).toBeTruthy();
  dialog.unmount();
  const declare = () => declareWarAndAttack(unit, target, 1, ranged);
  declare();
  const { notice, orders: [orders] } = useGame.getState();
  const preview = renderHook(() => useMapPreview({ view, client, ownSel, seat: 0, mode: 'normal', orders,
    orderErrors: undefined, forecastTick: 0, pingMode: false, hover: { hex: target }, dragTarget: null })).result.current;
  const fire = cityFireView(view, orders);
  const shots = cityFireOnUnit(fire, ownSel);
  const resolve = () => {
    const { events } = client.endTurn({ 0: orders });
    expect(events.some((e) => e.type === 'OrderFailed')).toBe(false);
    return { battles: events.filter((e) => e.type === 'Battle'), survivor: client.view(0).units.find((u) => u.id === unit) };
  };
  return { view, unit, target, ownSel, text, button, notice: notice?.text, orders, shots, preview, resolve, declare };
}

it.each(['hill', 'flat', 'pursuit'] as const)('lethal fire replaces the %s attack promise but keeps both orders', (kind) => {
  const { text, button, notice, preview, orders, shots, resolve, ownSel, target } = scene(kind);
  expect(text).toContain('War starts now. Harmonia destroys your Spearman before anyone moves.');
  expect(text).not.toMatch(/attacks|reaches|pursues|only moves/);
  expect(text.includes('Harmonia is out of sight, so this uses what you last saw.')).toBe(kind === 'hill');
  expect(button).toBe('Declare War');
  expect(notice).toBe('War declared on Switzerland; Harmonia destroys your Spearman before anyone moves');
  expect(orders.map((o) => o.type)).toEqual(['DeclareWar', 'MoveUnit']);
  expect(preview.previewDoomed).toBe(true);
  expect(preview.pathInfo?.warning).toContain('Harmonia destroys this unit before anyone moves');
  for (const Card of [ForecastCard, ForecastSummary]) {
    const card = render(<Card forecast={preview.forecast!} ranged={false} view={preview.attackView!} target={target}
      unit={ownSel} doomed={preview.previewDoomed} reachTurns={preview.reachTurnsAt(target)} />);
    expect(card.container.textContent).toContain('No attack this turn');
    expect(card.container.textContent).not.toMatch(/reaches|attacks then|moves closer/);
    card.unmount();
  }
  const { battles, survivor } = resolve();
  expect(survivor).toBeUndefined();
  expect(battles).toMatchObject([{ attacker: { city: shots[0].city.id }, at: start, defender_hp_after: 0 }]);
});

it('a ranged attack lands together with the lethal shot', () => {
  const { text, button, notice, unit, preview, resolve, ownSel, view } = scene('shot');
  expect(text).toContain('Your Archer fires on Harmonia this turn, but Harmonia destroys it.');
  expect(button).toBe('Declare War and attack');
  expect(notice).toBe('War declared on Switzerland; your Archer fires, but Harmonia destroys it');
  expect(preview.previewDoomed).toBe(false);
  expect(renderHook(() => useUnitCard(ownSel, view)).result.current.lastShot).toBe(true);
  const { battles, survivor } = resolve();
  expect(battles.some((b) => b.attacker === unit && b.ranged && b.damage_to_defender > 0)).toBe(true);
  expect(survivor).toBeUndefined();
});

it('a ranged forecast names the lethal city even when the Archer shoots a Scout', () => {
  const { text, unit, ownSel, target, preview, resolve } = scene('shootScout');
  expect(text).toContain('Your Archer fires on their Scout this turn, but Harmonia destroys it.');
  for (const Card of [ForecastCard, ForecastSummary]) {
    const card = render(<Card forecast={preview.forecast!} ranged view={preview.attackView!} target={target} unit={ownSel} />);
    expect(card.container.textContent).toContain('Harmonia destroys this unit');
    expect(card.container.textContent).not.toMatch(/Both units survive|you lose no health/);
    card.unmount();
  }
  const { battles, survivor } = resolve();
  expect(battles.some((b) => b.attacker === unit && b.ranged && b.damage_to_defender > 0)).toBe(true);
  expect(survivor).toBeUndefined();
});

it('the hill still delays a surviving unit, using only the last known city in fog', () => {
  const { text, notice, shots, preview, resolve } = scene('hill', 100);
  expect(text).toContain('Your Spearman reaches Harmonia next turn and attacks then. This turn it only moves.');
  expect(notice).toBe('War declared on Switzerland; your Spearman only moves this turn');
  expect(preview.previewDoomed).toBe(false);
  expect(shots[0].city.visible).toBe(false);
  const { battles, survivor } = resolve();
  expect(survivor?.pos).toEqual(mid);
  expect(shots[0].damage).not.toBe(battles[0].damage_to_defender);
});

it('a queued Bulwark changes a lethal forecast and resolves before city fire', () => {
  const { view, orders, ownSel, shots, preview, resolve } = scene('hill', 44, { promote: true });
  const without = cityFireView(view, orders.filter((o) => o.type !== 'PromoteUnit'));
  expect(cityFireOnUnit(without, ownSel)[0].damage).toBe(44);
  expect(shots[0].damage).toBeLessThan(44);
  expect(preview.previewDoomed).toBe(false);
  expect(ownSel.promotions ?? []).toEqual([]);
  expect(resolve().survivor).toMatchObject({ pos: mid, hp: 1 });
});

it('counts two nonlethal shots together and names the city that finishes the unit', () => {
  const { shots, text, resolve } = scene('flat', 60, { second: true });
  expect(shots).toHaveLength(2);
  expect(shots.every((s) => s.damage < 60)).toBe(true);
  expect(text).toContain('Bern destroys your Spearman');
  expect(resolve().survivor).toBeUndefined();
});

it('warns the weaker friendly unit instead of the attacker', () => {
  const { text, view, orders, shots, resolve } = scene('flat', 100, { friend: true });
  expect(shots).toEqual([]);
  expect(text).toContain('Your Spearman attacks Harmonia this turn.');
  const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout')!;
  expect(unitsNeedingOrders(view, orders)).not.toContain(scout);
  expect(renderHook(() => useUnitCard(scout, view)).result.current.fireLine).toContain('Cancel the War declaration to save it.');
  expect(resolve().battles.some((b) => b.defender.kind === 'Unit' && b.defender.unit === scout.id && b.defender_hp_after === 0)).toBe(true);
});

it('Undo or cancelling War clears the warning, cancelling just the attack leaves it', () => {
  const { view, ownSel, declare } = scene('hill');
  const card = () => {
    const hook = renderHook(() => useUnitCard(ownSel, view));
    const line = hook.result.current.fireLine;
    hook.unmount();
    return line;
  };
  expect(card()).toContain('Cancel the War declaration to save it.');
  undoNotice();
  expect(card()).toBeNull();
  declare();
  useGame.getState().editOrders((orders) => orders.filter((o) => o.type !== 'DeclareWar'));
  expect(card()).toBeNull();
  declare();
  cancelSelected();
  expect(card()).toContain('Cancel the War declaration to save it.');
  sleepSelected();
  expect(useGame.getState().error).toContain('Cancel the War declaration to save it.');
  expect(useGame.getState().orders[0].map((o) => o.type)).toEqual(['DeclareWar']);
  expect(unitsNeedingOrders(view, useGame.getState().orders[0])).not.toContain(ownSel);
});

it('a declaration on an ally does not expose the unit this turn', () => {
  const { shots, text, resolve } = scene('pursuit', 3, { ally: true });
  expect(text).toContain('War starts next turn');
  expect(shots).toEqual([]);
  const { battles, survivor } = resolve();
  expect(battles).toEqual([]);
  expect(survivor?.pos).toEqual(start);
});

it('a refused War leaves the card, hover and Sleep command available (#5194)', () => {
  const { view, ownSel, target, orders } = scene('flat');
  const orderErrors = [{ index: 0, message: 'Not enough Gold.' }];
  useGame.setState({ errors: [orderErrors], selection: { kind: 'unit', id: ownSel.id } });
  const { client } = useGame.getState();
  const preview = renderHook(() => useMapPreview({ view, client, ownSel, seat: 0, mode: 'normal', orders,
    orderErrors, forecastTick: 0, pingMode: false, hover: { hex: target }, dragTarget: null })).result.current;
  expect.soft(preview.previewDoomed).toBe(false);
  expect.soft(preview.forecast).toBeNull();
  expect.soft(renderHook(() => useUnitCard(ownSel, view)).result.current.doomed).toBe(false);
  sleepSelected();
  expect(useGame.getState().orders[0]).toContainEqual(expect.objectContaining({ type: 'SleepUnit', unit: ownSel.id }));
});

it('both ranged cards ignore city fire from a refused War (#5194)', () => {
  const { view, ownSel, target, preview } = scene('shootScout');
  useGame.setState({ errors: [[{ index: 0, message: 'Not enough Gold.' }]] });
  for (const Card of [ForecastCard, ForecastSummary]) {
    const card = render(<Card forecast={preview.forecast!} ranged view={view} target={target} unit={ownSel} />);
    expect.soft(card.container.textContent).not.toContain('Harmonia destroys this unit');
    card.unmount();
  }
});
