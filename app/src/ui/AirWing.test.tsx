// @vitest-environment happy-dom
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, URL as NodeURL } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { RemoteClient } from '../remote';
import { WasmClient } from '../wasmClient';
import { useGame } from '../store';
import { AirWing } from './AirWing';
import { useAdvisor } from './advisorModel';
import { settleHealing, withoutAsk } from '../airWing';
import { handleAircraftKey, handleGameKey } from '../screens/gameKeyHandler';
import { hexEq } from '../hex';
import { describeOrder } from '../orders';
import { coreFixture } from '../test/coreFixture';
import { siegeFixture } from '../test/siegeFixture';
import type { Order } from '../types';
import { stockRow } from '../test/stockFixture';

const available = existsSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum.js', import.meta.url)));
let client: WasmClient;
let container: HTMLDivElement;
let root: Root;

describe.skipIf(!available)('the air wing of a city, on the Rust engine', () => {
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    client = new WasmClient(mod.Game);
  });
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    useGame.setState(useGame.getInitialState(), true);
    container = document.body.appendChild(document.createElement('div'));
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  function render(shape?: (view: ReturnType<WasmClient['view']>) => void, planeId = 900) {
    const s = siegeFixture({ fresh: true });
    const aircraft = JSON.stringify([{ id: 900, kind: 'Bomber', city: s.own, hp: 100 }, { id: 901, kind: 'Fighter', city: s.own, hp: 80 }]);
    const save = coreFixture(s.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":901');
    client.load(save.replace(/^\{/, `{"aircraft":${aircraft},`));
    const view = client.view(0);
    shape?.(view);
    const city = view.cities.find((c) => c.id === s.own)!;
    useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[]], errors: [[]], ready: [false], air: { plane: null, what: null, hover: null }, airHeld: {} });
    act(() => root.render(<AirWing city={city} view={view} planeId={planeId} />));
    return { view, city };
  }
  const button = (text: RegExp, within: ParentNode = container) => [...within.querySelectorAll<HTMLButtonElement>('button')].find((b) => text.test(b.textContent ?? ''))!;
  const card = (plane: number) => container.querySelector<HTMLElement>(`[data-plane="${plane}"]`)!;
  /** Nobody to strike: the fixture's enemy Spearmen and cities are removed from the view. */
  const quiet = (view: { units: { owner: number }[]; cities: { owner: number }[] }) => { (view as { units: unknown[] }).units = view.units.filter((u) => u.owner === 0); (view as { cities: unknown[] }).cities = view.cities.filter((c) => c.owner === 0); };

  it('shows one selected aircraft in the side card and nothing for a city without it', () => {
    render();
    expect(container.querySelectorAll('[data-plane]')).toHaveLength(1);
    expect([...container.querySelectorAll('.up-stat')].map((stat) => stat.textContent)).toEqual(expect.arrayContaining(['Hangar2/2', 'Range8']));
    expect(container.textContent).toContain('Bomber');
    expect(container.querySelector('.up-kind')?.textContent).toBe('Bomber');
    const view = useGame.getState().views![0]!;
    act(() => root.render(<AirWing city={{ ...view.cities[0], id: 4242 }} view={view} planeId={900} />));
    expect(container.querySelector('[data-testid="air-wing"]')).toBeNull();
  });

  it.each([['not seen', false], ['seen', true]])('the target list names an enemy Fighter that could intercept the strike: %s', (_, seen) => {
    render((view) => {
      const foe = view.cities.find((c) => c.owner !== view.me)!;
      foe.visible = false;
      if (seen) view.air_contacts = [{ owner: foe.owner, kind: 'JetFighter', turn: 1, city: foe.id }];
    });
    act(() => button(/^Strike/, card(900)).click());
    expect(container.querySelector('.air-target')).not.toBeNull();
    const lines = [...container.querySelectorAll('[data-testid="air-known-fighter"]')];
    expect(lines.length > 0).toBe(seen);
    for (const line of lines) expect(line.textContent).toMatch(/^\S+ Jet Fighter seen at .+ on turn 1 could intercept if still on guard$/);
  });

  it('warns of no Fighter on a target that cannot be struck', () => {
    const { view } = render((v) => {
      const foe = v.cities.find((c) => c.owner !== v.me)!;
      foe.visible = false;
      v.air_contacts = [{ owner: foe.owner, kind: 'JetFighter', turn: 1, city: foe.id }];
      const other = v.players.find((p) => p.team !== v.team && p.id !== foe.owner)!;
      const city = { ...foe, id: 4243, owner: other.id, name: 'Quiet', pos: v.units.find((u) => u.owner === foe.owner)!.pos, visible: true };
      v.units = v.units.filter((u) => !hexEq(u.pos, city.pos));
      v.cities.push(city);
      v.diplomacy = { ...v.diplomacy, legacy: false, relations: v.players.filter((p) => p.team !== v.team).map((p) => (
        { a: v.team, b: p.team, state: p.id === other.id ? 'Peace' : 'War', guarantee_until: p.id === other.id ? 30 : 0 })) } as never;
    });
    expect(view.turn).toBeLessThan(30);
    act(() => button(/^Strike/, card(900)).click());
    const rows = [...container.querySelectorAll('.air-target')];
    const quietRow = rows.find((r) => r.textContent!.includes('Quiet'))!;
    expect(quietRow.textContent).toContain('No War before turn 30');
    expect(quietRow.querySelector('[data-testid="air-known-fighter"]')).toBeNull();
    expect(container.querySelector('[data-testid="air-known-fighter"]')).not.toBeNull();
  });

  it('disbands a selected aircraft in place of its strike, and cancels from the card or keyboard', () => {
    const { view } = render();
    act(() => useGame.getState().select({ kind: 'air', id: 900 }));
    act(() => button(/^Strike/, card(900)).click());
    act(() => container.querySelector<HTMLButtonElement>('.air-target')!.click());
    expect(useGame.getState().orders[0][0]).toMatchObject({ type: 'AirStrike', plane: 900 });

    const disband = button(/^Disband$/, card(900));
    expect(disband.classList.contains('danger')).toBe(true);
    expect(disband.getAttribute('aria-keyshortcuts')).toBe('Shift+X');
    act(() => disband.click());
    const order = { type: 'DisbandUnit', unit: 900 } as const;
    expect(useGame.getState().orders[0]).toEqual([order]);
    expect(useGame.getState().errors[0]).toEqual([]);
    expect(describeOrder(order, view)).toBe('Bomber: disband');
    expect(button(/^Disband$/, card(900)).getAttribute('aria-pressed')).toBe('true');
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Disbands at turn end');
    expect(button(/^Strike/, card(900))).toBeUndefined();

    act(() => button(/^Cancel order$/, card(900)).click());
    expect(useGame.getState().orders[0]).toEqual([]);
    document.body.addEventListener('keydown', handleGameKey);
    try {
      act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'X', shiftKey: true })); });
      expect(useGame.getState().orders[0]).toEqual([order]);
      act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Backspace' })); });
      expect(useGame.getState().orders[0]).toEqual([]);
    } finally {
      document.body.removeEventListener('keydown', handleGameKey);
    }
  });

  it('Return opens a Stealth Bomber on its strike list, however far away its only target is', () => {
    const { city } = render((view) => {
      const enemy = view.units.find((u) => u.owner !== 0)!;
      quiet(view);
      const home = view.cities.find((c) => c.id === view.aircraft![0].city)!;
      view.aircraft![0].kind = 'StealthBomber';
      view.units.push({ ...enemy, pos: { q: home.pos.q + 25, r: home.pos.r } });
    });
    act(() => useGame.getState().openDecision({ kind: 'air', id: 900, city: city.id, label: '' }));
    expect(useGame.getState().air).toMatchObject({ plane: 900, what: 'strike' });
  });

  it('strikes: the Bomber lists what is in range with its forecast, and picking one queues one order', () => {
    const { view } = render();
    act(() => button(/^Strike/, card(900)).click());
    expect(useGame.getState().air).toMatchObject({ plane: 900, what: 'strike' });
    const rows = [...container.querySelectorAll<HTMLButtonElement>('.air-target')];
    expect(rows.length).toBeGreaterThan(0);
    expect(rows[0].textContent).toMatch(/Destroys it|Drops it to 0 health|−\d+ Walls|−\d+ (city )?health/);
    const spearman = rows.find((r) => /^Spearman ·\u00a0Byzantium\d+ tiles/.test(r.textContent ?? ''));
    expect(spearman).toBeDefined();
    act(() => spearman!.click());
    const orders = useGame.getState().orders[0];
    expect(orders).toHaveLength(1);
    expect(orders[0]).toMatchObject({ type: 'AirStrike', plane: 900 });
    expect(client.validate(0, orders)).toEqual([]);
    // The pending order replaces the buttons and can be cancelled.
    expect(container.textContent).toContain('Strikes Byzantium’s Spearman');
    expect(card(900).textContent).toContain('Striking this turn');
    act(() => button(/Cancel order/).click());
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(view.aircraft).toHaveLength(2);
  });

  it('an occupied city about to go home says what the strike does first, then who gets it back (#4531)', () => {
    // The siege leaves no army beside the rival's capital to see it (#4324), and a strike needs a target in sight.
    const { view } = render((v) => { v.cities.find((c) => c.owner !== 0)!.visible = true; });
    const { name, pos } = view.cities.find((c) => c.owner !== 0)!;
    const real = client.forecast.bind(client);
    const stub = vi.spyOn(client, 'forecast');
    const row = (bombard: { population: number; population_lost: number }) => {
      stub.mockImplementation((...args) => { const f = real(...args); return f && hexEq(args[2], pos) ? { ...f, win_chance: 0, garrison: undefined, spill: undefined, bombard, liberated_to: 0 } : f; });
      act(() => button(/^Strike/, card(900)).click());
      const text = [...container.querySelectorAll('.air-target')].find((r) => r.textContent!.startsWith(name))!.querySelector('.air-forecast')!.textContent;
      act(() => button(/^Strike/, card(900)).click());
      return text;
    };
    expect(row({ population: 3, population_lost: 1 })).toBe(`War·−1 population · ${name} returns to you unless a replacement arrives.`);
    expect(row({ population: 1, population_lost: 0 })).toBe(`War·No effect: a strike can't kill the last population · ${name} returns to you unless a replacement arrives.`);
  });

  it('recon: the button opens a map picker, a click on a highlighted tile queues one order that names its target, and the order can be cancelled', () => {
    render();
    const recon = button(/^Recon/, card(900));
    expect(recon.textContent).toContain('A');
    expect(recon.getAttribute('aria-keyshortcuts')).toBe('A');
    act(() => recon.click());
    expect(useGame.getState().air).toMatchObject({ plane: 900, what: 'recon' });
    expect(container.querySelector('[data-testid="recon-hint"]')?.textContent).toContain('highlighted tile');
    const view = useGame.getState().views![0]!;
    const city = view.cities.find((c) => c.id === useGame.getState().views![0]!.aircraft![0].city)!;
    const target = { q: city.pos.q + 5, r: city.pos.r };
    act(() => useGame.getState().editOrders((ord) => [...ord, { type: 'AirRecon', plane: 900, target }], 'commit'));
    const orders = useGame.getState().orders[0];
    expect(client.validate(0, orders)).toEqual([]);
    expect(card(900).textContent).toContain('Scouting this turn');
    expect(card(900).textContent).toContain('Scouts the tile 5 tiles');
    expect(card(900).textContent).toContain('next turn only');
    act(() => button(/Cancel order/).click());
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('recon says why it is unavailable', () => {
    render((view) => { (view as { finished: boolean }).finished = true; });
    const recon = button(/^Recon/, card(900));
    expect(recon.disabled).toBe(true);
    expect(card(900).textContent).toContain('Recon unavailable: the game is over.');
  });

  it('a Fighter with an enemy in reach asks: strike, or establish air superiority (the job is on the card)', () => {
    render(undefined, 901);
    const fighter = card(901);
    expect(fighter.getAttribute('data-air-state')).toBe('ready');
    expect(fighter.textContent).toMatch(/\d+ targets? within 5 tiles/);
    expect(fighter.textContent).toContain('establish air superiority');
    expect([...fighter.querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Strike…S', 'Recon…A', 'Air superiorityF', 'HealH', 'Rebase…R', 'Disband']);
    // The standing posture persists even with targets in range.
    act(() => button(/Air superiority/, fighter).click());
    expect(card(901).getAttribute('data-air-state')).toBe('guard');
    expect(card(901).textContent).toContain('Air superiority: covers 5 tiles around Waypost Seven');
    expect(card(901).textContent).toContain('Fighters duel one-on-one over raids');
    expect(useGame.getState().airHeld[0].asleep).toEqual([901]);
    expect(useGame.getState().airHeld[0].planes).toEqual([]);
    // A strike order says it used the turn.
    act(() => button(/^Strike/, card(901)).click());
    const row = container.querySelector<HTMLButtonElement>('.air-target')!;
    act(() => row.click());
    expect(useGame.getState().orders[0][0]).toMatchObject({ type: 'AirStrike', plane: 901 });
    expect(card(901).textContent).toContain('Striking this turn, so it will not intercept');
  });

  it('a Fighter with nothing in reach still offers Air superiority and Wait for target', () => {
    render(quiet, 901);
    const fighter = card(901);
    expect(fighter.getAttribute('data-air-state')).toBe('guard');
    // Unanswered, so the status says it is awaiting orders (red), not that it is settled.
    expect(fighter.querySelector('.up-status')?.textContent).toBe('Needs orders · on guard over 5 tiles around Waypost Seven');
    expect(fighter.textContent).toContain('No enemy unit or city is visible within 5 tiles');
    expect(fighter.textContent).not.toContain('or rebase it');
    // The fixture has one city, so Rebase explains why it is unavailable.
    expect([...fighter.querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Recon…A', 'Air superiorityF', 'HealH', 'Skip this turnSpace', 'Rebase…R', 'Disband']);
    expect(button(/^Rebase/, fighter).disabled).toBe(true);
    expect(fighter.textContent).toContain('Rebase unavailable: no other city');
    act(() => button(/^Air superiority/, fighter).click());
    expect(card(901).textContent).toContain('Air superiority');
    expect([...card(901).querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Recon…A', 'Air superiorityF', 'HealH', 'Rebase…R', 'Disband']);
    expect(useGame.getState().airHeld[0].asleep).toEqual([901]);
  });

  it('a Fighter can leave Heal for air superiority even with a target in range', () => {
    render(undefined, 901);
    act(() => button(/^Heal/, card(901)).click());
    expect(card(901).textContent).toContain('Cannot fight while healing');
    act(() => button(/^Air superiority/, card(901)).click());
    expect(useGame.getState().airHeld[0]).toMatchObject({ asleep: [901], healing: [] });
  });

  it('a Bomber with no target says why', () => {
    render(quiet);
    const bomber = card(900);
    expect(bomber.getAttribute('data-air-state')).toBe('idle');
    expect(bomber.querySelector('.up-status')?.textContent).toBe('Needs orders · no targets within 8 tiles');
    // Only the reason: the buttons above it already say Wait, Skip and Rebase (#2805).
    expect(bomber.querySelector('.up-hints')?.textContent).toMatch(/^No enemy unit or city is visible within 8 tiles of Waypost Seven\.$/);
    expect([...bomber.querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Recon…A', 'Wait for targetF', 'Skip this turnSpace', 'Rebase…R', 'Disband']);
    // A card with nothing to strike still shows the next action: Wait is the one primary (8.9.6 UI review).
    expect(button(/^Wait for target/, bomber).classList.contains('primary')).toBe(true);
  });

  it('a queued Ground Crew promotion counts in the heal rate, hint, breakdown and time to full health', () => {
    const { view, city } = render((v) => {
      quiet(v);
      Object.assign(v.aircraft![0], { hp: 25, level: 2, promotions: ['DiveBomber'], promotion_choices: ['PrecisionBombing', 'GroundCrew'] });
    });
    const hint = () => card(900).querySelector('[data-testid="air-heal-hint"]')?.textContent?.trim();
    const show = (orders: Order[]) => {
      act(() => useGame.setState({ orders: [orders] }));
      act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    };
    expect(hint()).toBe('Heals 20 health a turn while it rests in its hangar (no strike, scout or rebase).');
    // The engine applies the promotion before healing, so the card shows the new rate at once.
    show([{ type: 'PromoteUnit', unit: 900, perk: 'GroundCrew' }]);
    expect(hint()).toBe('Heals 30 health a turn while it rests in its hangar (no strike, scout or rebase).');
    // Switching to the other perk takes the bonus back off.
    show([{ type: 'PromoteUnit', unit: 900, perk: 'PrecisionBombing' }]);
    expect(hint()).toBe('Heals 20 health a turn while it rests in its hangar (no strike, scout or rebase).');
    // Healing this turn with Ground Crew queued: 75 health at 30 a turn is 3 turns, not 4.
    show([{ type: 'PromoteUnit', unit: 900, perk: 'GroundCrew' }]);
    act(() => button(/^Heal/, card(900)).click());
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Healing: full in 3 turns');
    expect(card(900).textContent).toContain('Heals 30 health a turn. Asks for orders again at full health.');
  });

  it('a damaged Bomber offers Heal (H): it rests in its hangar until full, then asks for orders again', () => {
    render((view) => { quiet(view); view.aircraft![0].hp = 25; });
    const bomber = card(900);
    expect(bomber.querySelector('[data-testid="air-heal-hint"]')?.textContent?.trim()).toBe('Heals 20 health a turn while it rests in its hangar (no strike, scout or rebase).');
    expect([...bomber.querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Recon…A', 'Wait for targetF', 'HealH', 'Skip this turnSpace', 'Rebase…R', 'Disband']);
    // One primary: Heal, not Wait, for a damaged plane with nothing in reach.
    expect(button(/^Heal/, bomber).classList.contains('primary')).toBe(true);
    expect(button(/^Wait for target/, bomber).classList.contains('primary')).toBe(false);
    act(() => button(/^Heal/, bomber).click());
    expect(useGame.getState().airHeld[0].healing).toEqual([900]);
    const view = useGame.getState().views![0]!;
    const city = view.cities.find((c) => c.id === view.aircraft![0].city)!;
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Healing: full in 4 turns');
    expect(card(900).textContent).toContain('Heals 20 health a turn. Asks for orders again at full health.');
    expect(card(900).querySelector('[data-testid="air-heal-hint"]')).toBeNull();
    expect(button(/^Heal/, card(900)).classList.contains('active')).toBe(true);
    // While healing, Heal is the one rest control: Wait and Skip are gone.
    expect([...card(900).querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Recon…A', 'HealH', 'Rebase…R', 'Disband']);
    // H again stops it; with no selection the key does nothing.
    act(() => useGame.getState().select({ kind: 'air', id: 900 }));
    document.body.addEventListener('keydown', handleAircraftKey);
    try {
      act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'h' })); });
      expect(useGame.getState().airHeld[0].healing).toEqual([]);
      act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'h' })); });
      expect(useGame.getState().airHeld[0].healing).toEqual([900]);
    } finally {
      document.body.removeEventListener('keydown', handleAircraftKey);
    }
    // At full health the order ends when the turn's view arrives: it needs orders again and says why.
    view.aircraft![0].hp = 100;
    act(() => useGame.setState((s) => ({ airHeld: settleHealing(s.airHeld, [view]) })));
    expect(useGame.getState().airHeld[0].healing).toEqual([]);
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Healed to full · needs orders');
    expect(card(900).querySelector('[data-testid="air-heal-hint"]')).toBeNull();
    expect(button(/^Heal/, card(900))).toBeUndefined();
    // Damaged again on a later turn (say, by an interception): the finished Heal does not come back on its own.
    view.aircraft![0].hp = 60;
    act(() => useGame.setState((s) => ({ airHeld: settleHealing(s.airHeld, [view]) })));
    expect(useGame.getState().airHeld[0].healing).toEqual([]);
    expect(useGame.getState().airHeld[0].healed).toEqual([]);
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    expect(card(900).querySelector('.up-status')?.textContent).not.toMatch(/^Heal/);
    expect(button(/^Heal/, card(900)).classList.contains('active')).toBe(false);
  });

  it('a healing Bomber sits out a target in reach', () => {
    render((view) => { view.aircraft![0].hp = 30; });
    expect(card(900).getAttribute('data-air-state')).toBe('ready');
    act(() => useGame.getState().healAir(900));
    const view = useGame.getState().views![0]!;
    const city = view.cities.find((c) => c.id === view.aircraft![0].city)!;
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    expect(card(900).getAttribute('data-air-state')).toBe('idle');
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Healing: full in 4 turns');
    // A strike ends the Heal order.
    act(() => button(/^Strike/, card(900)).click());
    act(() => container.querySelector<HTMLButtonElement>('.air-target')!.click());
    expect(useGame.getState().airHeld[0].healing).toEqual([]);
  });

  it('a Bomber with targets is ready: Strike is the primary, Wait sets it aside for the turn', () => {
    render();
    const bomber = card(900);
    expect(bomber.textContent).toMatch(/\d+ targets? within 8 tiles/);
    expect(button(/^Strike/, bomber).classList.contains('primary')).toBe(true);
    // Hold and Skip end in the same order when a target is in reach, so the Bomber's card shows only Skip.
    expect([...bomber.querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual(['Strike…S', 'Recon…A', 'Skip this turnSpace', 'Rebase…R', 'Disband']);
    act(() => button(/^Skip this turn/, bomber).click());
    expect(card(900).getAttribute('data-air-state')).toBe('idle');
    expect(card(900).textContent).toContain('Waiting this turn');
    // The answer stays on the card as the active button, like a fortified unit's Fortify.
    const skip = button(/^Skip this turn/, card(900));
    expect(skip.getAttribute('aria-pressed')).toBe('true');
    expect(skip.querySelector('.action-check')).not.toBeNull();
  });

  it('once an online connection is over no order is filled, because the banner holds the primary; while it retries, one still is', () => {
    const { view } = render();
    const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'reconnecting' as const };
    act(() => useGame.setState({ client: new RemoteClient(0, 'Ana'), net }));
    expect(card(900).querySelectorAll('button.primary')).toHaveLength(1);
    act(() => useGame.setState({ net: { ...net, conn: 'closed' } }));
    expect(card(900).querySelectorAll('button.primary')).toHaveLength(0);
    expect(button(/^Strike/, card(900))).toBeTruthy();
    // Nothing can be sent, so nothing asks for orders; what else the status said stays.
    expect(container.textContent).not.toMatch(/needs orders/i);
    expect(card(900).querySelector('.up-status')!.className).toContain('standing');
    expect([withoutAsk('Needs orders · no targets within 8 tiles'), withoutAsk('Healed to full · needs orders')]).toEqual(['No targets within 8 tiles', 'Healed to full']);
  });

  it('has no filled button while an advisor card is open, and fills the same one again when it closes (#4164)', () => {
    useAdvisor.setState({ showing: null, quiet: false });
    render();
    const filled = () => [...card(900).querySelectorAll('button.primary')].map((b) => b.textContent);
    const [strike, ...rest] = filled();
    expect(strike).toMatch(/^Strike/);
    expect(rest).toEqual([]);
    act(() => useAdvisor.setState({ showing: 'gold' }));
    expect(filled()).toEqual([]);
    expect(button(/^Strike/, card(900)).disabled).toBe(false);
    act(() => useAdvisor.setState({ showing: null }));
    expect(filled()).toEqual([strike]);
  });

  it('marks each strike target with the real relation: War, Peace, Alliance, and a War declared this turn', () => {
    const rows = (state?: 'Peace' | 'Alliance' | 'War', declare = false) => {
      act(() => root.render(<></>));
      const { view: shown } = render((view) => {
        if (!state) return;
        const enemy = view.players.find((p) => p.id !== view.me)!;
        // A surprise War on a Peace takes effect this turn, War on an ally next turn (the declaration's action says so).
        const actions = state !== 'War' ? [{ order: { type: 'DeclareWar', against: enemy.team, breach: false }, effective_turn: view.turn + (state === 'Alliance' ? 1 : 0), cost: 0 }] : [];
        view.diplomacy = { ...view.diplomacy, legacy: false, actions, relations: [{ a: view.team, b: enemy.team, state }] } as typeof view.diplomacy;
      });
      const enemyTeam = shown.players.find((p) => p.id !== shown.me)!.team;
      act(() => useGame.getState().set({ air: { plane: 900, what: 'strike', hover: null }, ...(declare ? { orders: [[{ type: 'DeclareWar', against: enemyTeam }]] } : {}) }));
      return [...container.querySelectorAll<HTMLElement>('.air-target')];
    };
    const war = rows('War');
    expect(war.length).toBeGreaterThan(0);
    for (const r of war) { expect(r.dataset.relation).toBe('War'); expect(r.classList.contains('at-war')).toBe(true); expect(r.querySelector('.empire-relation')?.textContent).toBe('War'); }
    const peace = rows('Peace');
    for (const r of peace) { expect(r.dataset.relation).toBe('Peace'); expect(r.classList.contains('at-peace')).toBe(true); expect(r.textContent).toContain('Declare War and strike'); }
    const ally = rows('Alliance');
    expect(ally.length).toBeGreaterThan(0);
    for (const r of ally) { expect(r.dataset.relation).toBe('Alliance'); expect(r.querySelector('.empire-relation')?.textContent).toBe('Alliance'); expect(r.textContent).toContain('Declare War, strike next turn'); }
    for (const r of rows('Alliance', true)) { expect(r.dataset.relation).toBe('Alliance'); expect(r.textContent).toContain('War starts next turn'); }
    const declared = rows('Peace', true);
    expect(declared.length).toBeGreaterThan(0);
    for (const r of declared) { expect(r.dataset.relation).toBe('War'); expect(r.classList.contains('at-war')).toBe(true); }
  });

  it('a Fighter with only an at-Peace rival in reach keeps Strike as the primary and says why there is no target', () => {
    render((view) => {
      const enemy = view.players.find((p) => p.id !== view.me)!;
      view.diplomacy = { ...view.diplomacy, legacy: false, relations: [{ a: view.team, b: enemy.team, state: 'Peace' }],
        actions: [{ order: { type: 'DeclareWar', against: enemy.team, breach: false }, effective_turn: view.turn, cost: 0, betrayal: false }] } as unknown as typeof view.diplomacy;
    }, 901);
    const fighter = card(901);
    expect(fighter.getAttribute('data-air-state')).toBe('guard');
    expect(button(/^Strike/, fighter).classList.contains('primary')).toBe(true);
    expect(fighter.querySelector('.up-hints')?.textContent).toMatch(/within reach: declare War to strike/);
    expect(fighter.querySelector('.up-hints')?.textContent).toContain('Fighters duel one-on-one over raids');
    expect(fighter.querySelector('.up-hints')?.textContent).not.toContain('Nothing to strike');
    // While a picker is the decision, nothing is primary but the button that opened it.
    act(() => useGame.getState().set({ air: { plane: 901, what: 'rebase', hover: null } }));
    expect(container.querySelector('.act.primary')).toBeNull();
  });

  it('shows Strength from the engine data, and a held Fighter keeps Air superiority as its active button', () => {
    render(undefined, 901);
    const stats = [...container.querySelectorAll('.up-stat')].map((stat) => stat.textContent);
    expect(stats.find((t) => t?.startsWith('Strength'))).toMatch(/^Strength\d+$/);
    act(() => button(/^Air superiority/, card(901)).click());
    const guard = button(/^Air superiority/, card(901));
    expect(guard.getAttribute('aria-pressed')).toBe('true');
    expect(guard.querySelector('.action-check')).not.toBeNull();
    expect(button(/^Skip this turn/, card(901))).toBeUndefined();
  });

  it('offers the Stealth upgrade as an Improve row with its Gold price, and says what is short', () => {
    render((view) => { view.aircraft![0].upgrade_cost = 300; view.aircraft![0].upgrade_options = [{ via: 'StealthBomber', to: 'StealthBomber', cost: 300 }]; view.economy.gold = 100; });
    const row = container.querySelector<HTMLButtonElement>('.improve-row button')!;
    expect(row.textContent).toContain('Upgrade to Stealth Bomber');
    expect(container.querySelector('.improve-row')?.textContent).toContain('300');
    expect(row.disabled).toBe(true);
    expect(container.querySelector('.improve-reason')?.textContent).toContain('Not enough Gold: the upgrade costs 300 and you have 100.');
    expect(row.getAttribute('aria-describedby')?.split(' ')[0]).toBe(container.querySelector('.improve-reason')?.id);
    act(() => root.unmount());
    root = createRoot(container);
    render((view) => { view.aircraft![0].upgrade_cost = 300; view.aircraft![0].upgrade_options = [{ via: 'StealthBomber', to: 'StealthBomber', cost: 300 }]; view.economy.gold = 1000; view.stockpiles = [stockRow('Silicon', 10)]; });
    const ready = container.querySelector<HTMLButtonElement>('.improve-row button')!;
    expect(ready.disabled).toBe(false);
    act(() => ready.click());
    expect(useGame.getState().orders[0][0]).toMatchObject({ type: 'UpgradeAircraft', plane: 900 });
  });

  it('says when a short material will be ready, beside the 10 it costs', () => {
    render((v) => { v.aircraft![0].upgrade_options = [{ via: 'StealthBomber', to: 'StealthBomber', cost: 300 }]; v.economy.gold = 1000; v.stockpiles = [stockRow('Silicon', 4, { income: 3 })]; });
    const row = container.querySelector('.improve-row')!;
    expect(row.querySelector('button')!.disabled).toBe(true);
    expect(row.querySelector('.improve-cost')!.getAttribute('aria-label')).toBe('Costs 300 Gold and 10 Silicon');
    expect(container.querySelector('.improve-reason')?.textContent).toContain('eeds 10 Silicon: you have 4. +3\u00a0a\u00a0turn, ready in 2 turns.');
  });

  it('disables an aircraft upgrade when a queued city purchase leaves too little Gold', () => {
    const { view, city } = render((v) => { v.aircraft![0].upgrade_cost = 300; v.aircraft![0].upgrade_options = [{ via: 'StealthBomber', to: 'StealthBomber', cost: 300 }]; v.stockpiles = [stockRow('Silicon', 10)]; });
    const option = city.detail!.options.find((o) => o.buy_cost !== null && o.buy_cost > 0)!;
    view.economy.gold = option.buy_cost! + 250;
    const orders = [{ type: 'BuyItem' as const, city: city.id, item: option.item }];
    act(() => useGame.setState({ orders: [orders], errors: [[]] }));
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    const upgrade = button(/Upgrade to Stealth Bomber/);
    expect(upgrade.disabled).toBe(true);
    expect(container.querySelector('.improve-reason')?.textContent).toContain('250 left after your queued orders');
  });

  it('says why the Treasury is lower when a gift is queued (#4798)', () => {
    const { view, city } = render((v) => { v.aircraft![0].upgrade_options = [{ via: 'StealthBomber', to: 'StealthBomber', cost: 300 }]; v.economy.gold = 1000; v.stockpiles = [stockRow('Silicon', 10)]; });
    act(() => useGame.setState({ orders: [[{ type: 'GiveGold', to: 1, amount: 400 }]] }));
    act(() => root.render(<AirWing city={city} view={view} planeId={900} />));
    act(() => button(/Upgrade to Stealth Bomber/).closest('.improve-row')!.querySelector<HTMLButtonElement>('button[aria-expanded]')!.click());
    const tip = [...document.querySelectorAll<HTMLElement>('.tip-bubble')].filter((b) => !b.hidden).map((b) => b.textContent).join(' ').replace(/\u00a0/g, ' ');
    expect(tip).toContain('Treasury: 600 Gold → 300 Gold.Your other orders this turn keep 400 Gold.');
  });

  it('a refused rebase returns to needs orders and explains full reachable hangars', () => {
    const { view, city } = render();
    const destination = { ...city, id: 77, name: 'Emain Macha', pos: { q: city.pos.q + 1, r: city.pos.r } };
    view.cities.push(destination);
    view.aircraft![1].city = destination.id;
    const refused = "Emain Macha's hangar is full (2 aircraft)";
    act(() => useGame.setState({
      orders: [[{ type: 'Rebase', plane: 901, to: destination.id }, { type: 'Rebase', plane: 900, to: destination.id }]],
      errors: [[{ index: 1, message: refused }]],
    }));
    expect(card(900).getAttribute('data-air-state')).toBe('ready');
    expect(card(900).querySelector('.up-status-why')?.textContent).toBe(refused);
    expect(card(900).textContent).not.toContain('Rebasing this turn');
    expect(button(/^Rebase/, card(900)).disabled).toBe(true);
    expect(card(900).textContent).toContain('Rebase unavailable: every other city hangar is full.');
    // The status names the refused order, not the plane's accepted state.
    expect(card(900).querySelector('.up-status')?.textContent).toBe('Rebasing to Emain Macha · won’t resolve');
  });
});
