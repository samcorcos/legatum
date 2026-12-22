// @vitest-environment happy-dom
// Gold forecasts take off this turn's purchases, which core pays first (`rules/mod.rs::resolve_turn`),
// and an offer replaces the one queued to the same team.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { freeGold, giftShort, offerGoldForecast, queuedGift } from '../deals';
import { withoutOrdersTo } from '../diplomacy';
import { GiftControl, giftForecast } from './GiveGold';
import { buyChoice } from './CityBuy';
import type { AgePrice, CityView, Order, PlayerView } from '../types';

const breakdown = { total: 400, parts: [['Starting price', 400]] as [string, number][] };
const view = (gold: number, over: Partial<PlayerView> = {}) => ({
  team: 0, me: 0, turn: 20,
  economy: { gold, gold_per_turn: { total: 10, parts: [] } },
  players: [
    { id: 0, team: 0, alive: true, faction: 'Byzantium', name: 'Ada', gold },
    { id: 1, team: 0, alive: true, faction: 'Rome', name: 'Bo', gold: 30 },
    { id: 2, team: 2, alive: true, faction: 'Sparta', name: 'Cy' },
  ],
  units: [{ id: 7, owner: 0, upgrade_cost: 100 }],
  aircraft: [{ id: 9, owner: 0, kind: 'Biplane', upgrade_cost: 80, upgrade_options: [{ to: 'Fighter', via: 'Fighter', cost: 80 }] }],
  cities: [{ id: 3, owner: 2, name: 'Pylos', pos: { q: 3, r: 0 }, is_capital: false, visible: true, population: 4 }],
  city_buys: [{ city: 3, buyer: 0, price: 400, breakdown }],
  diplomacy: { deals: true, proposals: [], relations: [{ a: 0, b: 2, state: 'Peace' }], actions: [], queued: [], superseded: [], peace_cooldowns: [], legacy: false, open_borders: [] },
  courier_halls: [], tiles: [], width: 1, height: 1,
  ...over,
}) as unknown as PlayerView;
const tribute: Order = { type: 'Action', action: { action: 'PayAgeCard', era: 3 } };
const ages = (price: AgePrice): Partial<PlayerView> => ({ eras: [{ era: 3, objectives: [{ price }], scored_by: [] }] }) as unknown as Partial<PlayerView>;
const upgrade: Order = { type: 'UpgradeUnit', unit: 7 };

describe('Gold left for gifts, offers and Buy a city', () => {
  it('takes off this turn\'s purchases, which core pays first', () => {
    expect(freeGold(view(200), [upgrade])).toBe(100);
    expect(giftForecast(view(200), 1, 50, [upgrade]).keep).toBe(50);
    // An aircraft upgrade is paid after gifts, in the ranged phase.
    expect(freeGold(view(200), [{ type: 'UpgradeAircraft', plane: 9 }])).toBe(200);
  });

  it('takes off a queued Tribute, which core pays before gifts, and no Gold for an Age card paid in anything else', () => {
    const v = view(500, ages({ price: 'Gold', amount: 450 }));
    expect(freeGold(v, [tribute])).toBe(50);
    expect(giftForecast(v, 1, 30, [tribute]).keep).toBe(20);
    expect(freeGold(view(500, ages({ price: 'Science', amount: 450 })), [tribute])).toBe(500);
  });

  it('a gift queued with a Tribute arrives short, whichever was ordered first', () => {
    const v = view(500, ages({ price: 'Gold', amount: 450 }));
    const gift: Order = { type: 'GiveGold', to: 1, amount: 200 };
    expect(queuedGift(v, 1, [gift, tribute])).toEqual({ promised: 200, arrives: 50 });
    expect(queuedGift(v, 1, [tribute, gift])).toEqual({ promised: 200, arrives: 50 });
    expect(queuedGift(v, 1, [gift])).toEqual({ promised: 200, arrives: 200 });
    expect(giftShort({ promised: 200, arrives: 0 })).toBe('Your other payments go first, so no Gold is left for this gift.');
  });

  it('checks Buy a city against what this turn\'s purchases leave', () => {
    const pylos = view(500).cities[0] as CityView;
    expect(buyChoice(view(500), pylos, [upgrade])?.reason ?? null).toBeNull();
    const short = view(500, { units: [{ id: 7, owner: 0, upgrade_cost: 200 }] } as Partial<PlayerView>);
    expect(buyChoice(short, pylos, [upgrade])?.reason).toBe('Costs 400 Gold. You have 300.');
  });
});

describe('an offer to a team with an offer queued', () => {
  let container: HTMLDivElement, root: Root;
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    container = document.body.appendChild(document.createElement('div'));
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  it('does not count the Gold of the offer it replaces', () => {
    const queued: Order[] = [{ type: 'ProposeTreaty', to: 2, kind: 'Alliance', gold: 100 }];
    // The deal table forecasts from the orders the new offer leaves standing.
    const v = view(150);
    const rest = withoutOrdersTo(v, queued, 2);
    expect(freeGold(v, rest)).toBe(150);
    const forecast = offerGoldForecast(v, 100, rest)!;
    expect(forecast.text).toBe('You pay 100 Gold when they accept.');
    expect(forecast.error).toBeUndefined();
    // More than is free with the old offer counted would be an error: here it is not.
    expect(offerGoldForecast(v, 150, rest)!.error).toBeUndefined();
  });

  it('a queued gift says what arrives after the turn\'s other payments', () => {
    const orders: Order[] = [{ type: 'GiveGold', to: 1, amount: 150 }, upgrade];
    act(() => root.render(<GiftControl view={view(200)} to={1} orders={orders} />));
    const line = container.querySelector('[data-testid=gift-queued]')!.textContent!;
    expect(line).toContain('you give 100 Gold to');
    expect(line).toContain('Your other payments go first, so not all 150 Gold arrives.');
  });
});
