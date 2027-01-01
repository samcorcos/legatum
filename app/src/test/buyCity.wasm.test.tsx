// @vitest-environment happy-dom
// Byzantium's Buy a city against the real engine: the view's price reaches the city panel, Buy queues
// `BuyCity`, and ending the turn transfers the city and pays the seller.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, URL as NodeURL } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { buyCityState } from './buyCityState';
import { RemoteClient } from '../remote';
import { useGame } from '../store';
import { CityBuy, buyIsPrimary } from '../ui/CityBuy';
import { buyChoice, cityBuyTileLines } from '../buyCity';
import { contextFromViews, formatEvents } from '../format';
import type { PlayerView } from '../types';

const available = existsSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
let container: HTMLDivElement, root: Root;

describe.skipIf(!available)('Buy a city', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
    useGame.setState(useGame.getInitialState(), true);
  });
  afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

  const seat = (view: PlayerView) => useGame.setState({ views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });

  it('Byzantium sees the price with every line, queues Buy, and the turn completes the sale', () => {
    const fx = buyCityState('buyer');
    const core = makeCore(); core.load(coreFixture(fx.state));
    const v = core.view(0);
    const buy = v.city_buys!.find((b) => b.city === fx.pylos && b.buyer === 0)!;
    expect(buy.blocker ?? null).toBeNull();
    expect(buy.breakdown.parts.reduce((n, [, x]) => n + x, 0)).toBe(buy.price);
    expect(buy.breakdown.parts.map(([l]) => l).join(' | ')).not.toMatch(/armed|Base price/);
    // Its capital is never for sale, and the fall is public.
    expect(v.byzantine_capitals).toEqual([expect.objectContaining({ player: 0, capital: fx.constantinople, towns: 1 })]);
    expect(v.byzantine_capitals![0].unseen ?? 0).toBe(0); // Byzantium knows all its own cities.

    seat(v);
    const pylos = v.cities.find((c) => c.id === fx.pylos)!;
    expect(buyIsPrimary(v, pylos, [])).toBe(true);
    act(() => root.render(<CityBuy view={v} city={pylos} />));
    const button = container.querySelector<HTMLButtonElement>('[data-testid=buy-city-offer]')!;
    expect(button.textContent).toBe(`Buy Pylos (${buy.price} Gold)`);
    expect(button.className).toContain('primary');
    // Once an online connection is over, the banner's Rejoin is the one filled button.
    const net = { status: { mode: 'server' as const, has_game: true, turn: v.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'open' as const };
    act(() => useGame.setState({ client: new RemoteClient(0, 'Ana'), net }));
    expect(container.querySelectorAll('.primary')).toHaveLength(1);
    act(() => useGame.setState({ net: { ...net, conn: 'closed' } }));
    expect(container.querySelectorAll('.primary')).toHaveLength(0);
    expect(container.querySelector('[data-testid=buy-city-offer]')).not.toBeNull();
    act(() => useGame.setState({ client: null, net: null }));
    // The price's lines are on its hover (a Tip around the title), not in the panel: title, button, then the rule.
    expect(container.querySelector('.city-buy .bd')).toBeNull();
    expect(container.querySelector('.city-buy-title')!.textContent).toContain(`Buy for ${buy.price}`);
    expect(container.querySelector('.city-buy-rule')!.textContent).toContain('The Gold goes to Sparta.');
    act(() => container.querySelector<HTMLButtonElement>('[data-testid=buy-city-offer]')!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'BuyCity', city: fx.pylos }]);
    expect(container.querySelector('[data-testid=buy-city-queued]')!.textContent).toContain('Queued: Pylos becomes yours when the turn ends.');
    expect(buyIsPrimary(v, pylos, useGame.getState().orders[0])).toBe(false);

    const before1 = core.view(1);
    const result = core.endTurn({ 0: [{ type: 'BuyCity', city: fx.pylos }] });
    const bought = result.events.find((e): e is Extract<typeof e, { type: 'CityBought' }> => e.type === 'CityBought');
    expect(bought).toBeDefined();
    expect(bought).toMatchObject({ city: fx.pylos, buyer: 0, seller: 1, paid: buy.price });
    const after0 = core.view(0), after1 = core.view(1);
    expect(after0.cities.find((c) => c.id === fx.pylos)!.owner).toBe(0);
    const sellerLines = formatEvents(result.events, contextFromViews(before1, after1)).map((l) => l.text);
    expect(sellerLines.some((t) => t.startsWith('Byzantium bought Pylos from you:') && t.includes(`${bought!.paid} Gold`))).toBe(true);
  });

  it('a refused purchase promises nothing, is taken back, and gives way to another city', () => {
    const fx = buyCityState('buyer');
    const core = makeCore(); core.load(coreFixture(fx.state));
    const v = core.view(0), pylos = v.cities.find((c) => c.id === fx.pylos)!, price = v.city_buys!.find((b) => b.city === fx.pylos && b.buyer === 0)!.price;
    seat(v);
    act(() => useGame.setState({ orders: [[{ type: 'BuyCity', city: fx.pylos }]], errors: [[{ index: 0, message: `Needs ${price} Gold: you have 100` }]] }));
    act(() => root.render(<CityBuy view={v} city={pylos} />));
    const said = container.querySelector('[data-testid=buy-city-refused]')!;
    expect(said.textContent!.replace(/\u00a0/g, ' ').trim()).toBe(`Can’t buy Pylos. Needs ${price} Gold: you have 100. Undo`);
    expect(container.textContent).not.toMatch(/becomes yours|Queued/);
    expect(container.querySelector<HTMLButtonElement>('[data-testid=buy-city-offer]')!.disabled).toBe(true);
    act(() => said.querySelector('button')!.click());
    expect(useGame.getState().orders[0]).toEqual([]);

    // Another city's refused purchase is not "one purchase per turn": this one takes its place.
    const other = [{ type: 'BuyCity' as const, city: fx.sparta }], errors = [{ index: 0, message: 'Sparta is a capital' }];
    expect(buyChoice(v, pylos, other, [])!.reason).toMatch(/^Already buying/);
    expect(buyChoice(v, pylos, other, errors)).toMatchObject({ reason: null, queued: false });
    expect(buyIsPrimary(v, pylos, other, errors)).toBe(true);
  });

  it('the owner sees Byzantium’s price on its own bordering city', () => {
    const fx = buyCityState('seller');
    const core = makeCore(); core.load(coreFixture(fx.state));
    const v = core.view(0);
    seat(v);
    const pylos = v.cities.find((c) => c.id === fx.pylos)!;
    act(() => root.render(<CityBuy view={v} city={pylos} />));
    expect(container.querySelector('[data-testid=city-buy-owner]')!.textContent).toContain('Byzantium can buy this city for');
    expect(container.querySelector('[data-testid=buy-city-offer]')).toBeNull();
  });

  it('a city of an empire Byzantium has not met names nobody, though the engine still lists it', () => {
    const fx = buyCityState('buyer');
    fx.state.diplomacy!.contacts = [];
    const core = makeCore(); core.load(coreFixture(fx.state));
    const v = core.view(0);
    seat(v);
    const pylos = v.cities.find((c) => c.id === fx.pylos)!;
    expect(v.city_buys!.find((b) => b.city === fx.pylos)!.blocker).toMatch(/^You have not met /);
    expect(cityBuyTileLines(v, pylos)).toEqual([]);
    act(() => root.render(<CityBuy view={v} city={pylos} />));
    expect(container.textContent).toBe('');
  });
});
