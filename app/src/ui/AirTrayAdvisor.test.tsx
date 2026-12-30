// @vitest-environment happy-dom
// The air tray (issue 2112): the advisor's air lessons ring its orbs (ui/Advisor.tsx::targetElement), the status line says
// Ready without repeating the target count, and its list tag is a kit class of its own (not the pregame pager's `.m-tag`).
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, URL as NodeURL } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { RemoteClient } from '../remote';
import { WasmClient } from '../wasmClient';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { siegeFixture } from '../test/siegeFixture';
import { targetElement } from './Advisor';
import type { PlayerView } from '../types';
import { AirTray } from '../mobile/trays/AirTray';
import { stockRow } from '../test/stockFixture';

const available = existsSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum.js', import.meta.url)));
let client: WasmClient;
let container: HTMLDivElement;
let root: Root;

describe.skipIf(!available)('the air tray', () => {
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
  });

  function render(planeId: number, quiet = false, edit?: (view: PlayerView) => void) {
    const s = siegeFixture({ fresh: true });
    const aircraft = JSON.stringify([{ id: 900, kind: 'Bomber', city: s.own, hp: 100 }, { id: 901, kind: 'Fighter', city: s.own, hp: 60 }]);
    const save = coreFixture(s.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":901');
    client.load(save.replace(/^\{/, `{"aircraft":${aircraft},`));
    const view = client.view(0);
    if (quiet) { view.units = view.units.filter((u) => u.owner === 0); view.cities = view.cities.filter((c) => c.owner === 0); }
    edit?.(view);
    useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[]], errors: [[]], ready: [false], air: { plane: null, what: null, hover: null }, airHeld: {}, selection: { kind: 'air', id: planeId } });
    const plane = view.aircraft!.find((a) => a.id === planeId)!;
    act(() => root.render(<div className="m-shell"><AirTray plane={plane} view={view} /></div>));
    return view;
  }

  it("rings its Recon and Heal orbs for the advisor's air lessons", () => {
    render(901, true);
    const tray = container.querySelector('[data-testid="air-tray"]')!;
    expect(tray.hasAttribute('data-advisor-actions')).toBe(true);
    const heal = targetElement({ kind: 'control', name: 'heal' });
    expect(heal?.dataset.advisorAction).toBe('heal');
    expect(tray.contains(heal)).toBe(true);
    // Recon is an orb when it fits the first four, else More holds it.
    const recon = targetElement({ kind: 'control', name: 'airRecon' });
    expect(['recon', 'more']).toContain(recon?.dataset.advisorAction);
    expect(tray.contains(recon)).toBe(true);
  });

  it('rings Recon on the air wing page when it is past the fourth orb: More opens the page with it (issue 2142)', () => {
    // A damaged Fighter with a target in reach and a promotion waiting: Promote, Strike, Guard and Heal fill the tray.
    render(901, false, (view) => { view.aircraft!.find((a) => a.id === 901)!.promotion_choices = ['Dogfighter', 'Ace']; });
    const tray = container.querySelector('[data-testid="air-tray"]')!;
    expect(tray.querySelector('[data-advisor-action="recon"]')).toBeNull();
    const more = targetElement({ kind: 'control', name: 'airRecon' })!;
    expect(more.dataset.advisorAction).toBe('more');
    act(() => more.click());
    const page = container.querySelector('[data-testid="air-wing-page"]')!;
    expect(page).not.toBeNull();
    const recon = targetElement({ kind: 'control', name: 'airRecon' });
    expect(recon?.dataset.advisorAction).toBe('recon');
    expect(page.querySelector('[data-testid="air-page-orders"]')!.contains(recon)).toBe(true);
  });

  it('rings Upgrade for the air defence tip: More on the tray, then the orb on the page', () => {
    render(901, true, (view) => {
      view.economy = { ...view.economy, gold: 5000 };
      view.stockpiles = [stockRow('Silicon', 10)];
      view.aircraft!.find((a) => a.id === 901)!.upgrade_options = [{ via: 'JetFighter', to: 'StealthFighter', cost: 100 }];
    });
    const more = targetElement({ kind: 'control', name: 'upgrade' })!;
    expect(more.dataset.advisorAction).toBe('more');
    act(() => more.click());
    expect(targetElement({ kind: 'control', name: 'upgrade' })?.textContent).toContain('Upgrade');
  });

  it("fills no orb once an online connection is over: the banner's Rejoin is the one filled button", () => {
    const filled = () => [...container.querySelectorAll<HTMLElement>('.m-orb.pri')].map((o) => o.dataset.advisorAction);
    for (const [plane, noTarget, promotion, lead] of [[900, false, false, 'strike'], [901, true, false, 'heal'], [901, false, true, 'promote']] as const) {
      const view = render(plane, noTarget, (v) => { if (promotion) v.aircraft!.find((a) => a.id === plane)!.promotion_choices = ['Dogfighter', 'Ace']; });
      const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'reconnecting' as const };
      act(() => useGame.setState({ client: new RemoteClient(0, 'Ana'), net }));
      expect(filled()).toEqual([lead]);
      act(() => useGame.setState({ net: { ...net, conn: 'taken' } }));
      expect(filled()).toEqual([]);
      expect(container.textContent).not.toMatch(/needs orders/i);
      expect(container.querySelector(`[data-advisor-action="${lead}"]`)).not.toBeNull();
    }
  });

  it('says Ready once: the Strike orb carries the target count', () => {
    render(900);
    const row = container.querySelector('[data-testid="air-row-900"] small')!;
    expect(row.textContent).toBe('Ready');
    const strike = container.querySelector<HTMLElement>('[data-advisor-action="strike"]')!;
    expect(strike.textContent).toMatch(/Strike\d+ targets?/);
  });
});
