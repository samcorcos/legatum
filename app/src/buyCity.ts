// Byzantium's Buy a city and the fall of Constantinople (core `buy_city`, rules 85): the words and
// numbers every surface shares (city panel, tile card, turn report, advisor).
// The core owns every rule and number; this file only reads `PlayerView.city_buys` and
// `byzantine_capitals` and says them in the player's terms.
import { isUnseated } from './capitalMark';
import { RULES } from './data';
import { freeGold } from './deals';
import { barbariansSpareMe } from './diplomacy';
import { acceptedOrders, heldOrder } from './orders';
import { empireOfPlayer, unmetPlayer } from './empires';
import { withThe } from './resources';
import { thousands } from './score';
import type { Breakdown, CityBuyView, CityView, CapitalFallView, Order, OrderError, PlayerView } from './types';

/** Core `buy_city` constants (exported with the rules). */
export const BUY_CITY = RULES.buyCity;
/** Percent added to future city prices per city Byzantium has already bought. */
export const PRIOR_PURCHASE_PERCENT: number = BUY_CITY.priorPurchasePercent;

type Seats = Pick<PlayerView, 'players'>;

/** Core reasons name players by seat ("You are at War with AI 2"): name them by their empire, as everywhere else. */
export function renameSeats(view: Seats, text: string): string {
  return view.players.filter((p) => p.name).sort((a, b) => b.name.length - a.name.length).reduce((out, p) => {
    const escaped = p.name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return out.replace(new RegExp(`(^|[^\\w])${escaped}(?![\\w])`, 'g'), (_, before: string) => `${before}${empireOfPlayer(view, p.id)}`);
  }, text);
}

type Contacts = Pick<PlayerView, 'me' | 'team' | 'players' | 'diplomacy'>;

/**
 * The viewer's own price for a city, as Byzantium (undefined for any other viewer or city). None for the city of an
 * empire it has not met: the core refuses that sale by naming the owner.
 */
export function myCityBuy(view: Contacts & Partial<Pick<PlayerView, 'city_buys'>>, city: Pick<CityView, 'id' | 'owner'>): CityBuyView | undefined {
  if (unmetPlayer(view, city.owner)) return undefined;
  return view.city_buys?.find((b) => b.city === city.id && b.buyer === view.me);
}

/** What a Byzantium would pay for a city of someone else's, as public knowledge: the first Byzantium that can buy it now. */
export function publicCityBuy(view: Pick<PlayerView, 'me'> & Partial<Pick<PlayerView, 'city_buys'>>, city: number): CityBuyView | undefined {
  return view.city_buys?.find((b) => b.city === city && b.buyer !== view.me && !b.blocker);
}

const isBuy = (o: Order): o is Extract<Order, { type: 'BuyCity' }> => o.type === 'BuyCity';
/** The BuyCity order queued this turn, if any (one per turn). */
export const queuedBuy = (orders: readonly Order[]): Extract<Order, { type: 'BuyCity' }> | undefined => orders.find(isBuy);

/** Queue a purchase for `city`, replacing any other queued purchase (core takes one per turn). */
export const withBuy = (orders: readonly Order[], city: number): Order[] =>
  [...orders.filter((o) => o.type !== 'BuyCity'), { type: 'BuyCity', city }];

/** The Gold free to buy a city with: the purchase is paid before the ranged phase, so before any aircraft upgrade. */
export const goldForCity = (view: PlayerView, orders: readonly Order[]): number =>
  freeGold(view, withoutBuy(orders).filter((o) => o.type !== 'UpgradeAircraft'));

/** Drop the queued purchase. */
export const withoutBuy = (orders: readonly Order[]): Order[] => orders.filter((o) => o.type !== 'BuyCity');

/** The price's lines worth reading: the base always, the others only when they add something. */
export function priceLines(b: Breakdown): [string, number][] {
  return b.parts.filter(([, v], i) => i === 0 || v !== 0).map(([label, v]) => [label.replace(/ x (\d)/, ' × $1').replace(/: x(\d)/, ': ×$1'), v]);
}

/** The fall of Constantinople, for a city that is a Byzantine capital. None until the viewer has met Byzantium: only its fall works like this, so any word of it says who holds the city (#4553). `unseated` has already applied the watched empire's contacts. */
export function capitalFallOf(view: Contacts & Partial<Pick<PlayerView, 'byzantine_capitals'>>, city: number): CapitalFallView | undefined {
  return (view.byzantine_capitals ?? []).find((fall) => fall.capital === city && (isUnseated(view) || !unmetPlayer(view, fall.player)));
}

/** "3 other cities become barbarian camps and raid you, and 2 you have not seen may too": what the fall does besides the capital. Empty when it does nothing more. */
export function townsTurn({ towns = 0, unseen = 0, camps }: Pick<CapitalFallView, 'towns' | 'unseen' | 'camps'>, spared: boolean): string {
  const raid = (one: boolean) => (spared ? '' : ` and raid${one ? 's' : ''} you`);
  const known = towns === 1 ? `1 other city ${camps ? `becomes a barbarian camp${raid(true)}` : 'is destroyed'}`
    : `${towns} other cities ${camps ? `become barbarian camps${raid(false)}` : 'are destroyed'}`;
  if (!unseen) return towns ? known : '';
  if (towns) return `${known}, and ${unseen} you have not seen may ${camps ? '' : 'be '}too`;
  return `${unseen} ${unseen === 1 ? 'city' : 'cities'} you have not seen may ${!camps ? 'be destroyed' : `become ${unseen === 1 ? 'a barbarian camp' : 'barbarian camps'}${raid(false)}`}`;
}

/** `townsTurn` for a card with little room: "4 other cities raid you as camps, maybe 2 more". After a line on the cities armies keep (`kept`), "4 others". */
export function townsTurnBrief(fall: Pick<CapitalFallView, 'towns' | 'unseen' | 'camps'>, spared: boolean, kept: boolean): string {
  const { towns = 0, unseen = 0, camps } = fall, one = towns === 1;
  if (!towns) return townsTurn(fall, spared);
  const lost = kept ? (one ? 'other' : 'others') : one ? 'other city' : 'other cities';
  const fate = !camps ? (one ? 'is destroyed' : 'are destroyed')
    : spared ? (one ? 'becomes a barbarian camp' : 'become barbarian camps')
    : one ? 'raids you as a camp' : 'raid you as camps';
  return `${towns} ${lost} ${fate}${unseen ? `, maybe ${unseen} more` : ''}`;
}

/** "3 other cities became barbarian camps": what a fall did besides the capital, for the report and the big moments. */
export const othersLost = (n: number, camps?: boolean): string => n === 1
  ? `1 other city ${camps ? 'became a barbarian camp' : 'was destroyed'}`
  : `${n} other cities ${camps ? 'became barbarian camps' : 'were destroyed'}`;

/** The public line on a Byzantine capital, from the viewer's side: none until it has met Byzantium, which the line names. */
export function capitalFallLine(view: Contacts & Pick<PlayerView, 'cities'> & Partial<Pick<PlayerView, 'byzantine_capitals'>>, city: CityView | number): string | null {
  const fall = capitalFallOf(view, typeof city === 'number' ? city : city.id);
  if (!fall) return null;
  if (isUnseated(view)) return `Whoever takes it ends Byzantium. Armies keep the cities they hold. The rest ${fall.camps ? 'become barbarian camps' : 'are destroyed'}.`;
  if (fall.player === view.me) return 'Lose this city and your empire falls.';
  if (view.players.find((p) => p.id === fall.player)?.team === view.team) return 'Lose this city and Byzantium falls.';
  const rest = townsTurn(fall, barbariansSpareMe(view));
  return `Take it and Byzantium falls${rest && `: ${rest}`}.`;
}

/**
 * Why Byzantium can't buy a city now, as one line: at War it names the way out ("Make Peace with Sparta to buy it", the
 * War not repeated); every other core reason is said with the empires' names.
 */
export function buyBlocker(view: Pick<PlayerView, 'players' | 'me' | 'team'>, city: Pick<CityView, 'owner'>, buy: Pick<CityBuyView, 'blocker'>): string {
  const reason = renameSeats(view, buy.blocker ?? '');
  return /at War with/.test(reason) ? `Make Peace with ${withThe(empireOfPlayer(view, city.owner))} to buy it` : reason.replace(/\.$/, '');
}

/** The tile card's lines about a city (each `key` becomes a `tile-<key>` test id): the fall of Constantinople and the price. */
export function cityBuyTileLines(view: PlayerView, city: CityView): { key: string; text: string; tone?: 'good' | 'bad'; icon?: string }[] {
  const out: { key: string; text: string; tone?: 'good' | 'bad'; icon?: string }[] = [];
  const fall = capitalFallLine(view, city);
  if (fall) out.push({ key: 'capital-fall', text: fall, icon: 'capital' });
  const mine = myCityBuy(view, city);
  if (mine) {
    // A capital is never for sale: its line is the fall above, not a price.
    if (!city.is_capital && !city.original_capital) {
      out.push({ key: 'city-buy', text: mine.blocker ? `${/^Make Peace/.test(buyBlocker(view, city, mine)) ? '' : 'Not now: '}${buyBlocker(view, city, mine)}.` : `Buy for ${thousands(mine.price)} Gold. Select the city to buy it.`, icon: 'yield-gold' });
    }
    return out;
  }
  const pub = publicCityBuy(view, city.id);
  if (pub) {
    const buyer = empireOfPlayer(view, pub.buyer);
    out.push({ key: 'city-buy', text: city.owner === view.me
      ? `${buyer} can buy this city for ${thousands(pub.price)} Gold. Military units and Walls raise the price.`
      : `${buyer} can buy it for ${thousands(pub.price)} Gold.`, icon: 'yield-gold' });
  }
  return out;
}

/**
 * What the buy button can do for the viewer now: buy `city` for its current price,
 * or the reason it can't (said once, in place). `refused` is why its queued purchase won't happen. `free` is the Gold left after this turn's other orders.
 */
export function buyChoice(view: PlayerView, city: CityView, orders: readonly Order[], errors: readonly OrderError[] = []): { price: number; gold: number; free: number; reason: string | null; queued: boolean; refused?: string; never: boolean } | null {
  const buy = myCityBuy(view, city);
  if (!buy) return null;
  const mine = heldOrder(orders, errors, isBuy);
  const queued = mine?.order.city === city.id;
  // A capital is never for sale: the panel says so in one quiet line, with no price or button.
  const never = city.is_capital || !!city.original_capital;
  const free = goldForCity(view, acceptedOrders(orders, errors));
  let reason = buy.blocker ? buyBlocker(view, city, buy) : null;
  if (!reason && !queued) {
    // One that was refused buys nothing: this one takes its place.
    if (mine && !mine.refused) reason = `Already buying ${view.cities.find((c) => c.id === mine.order.city)?.name ?? 'another city'}: one purchase per turn`;
    else if (free < buy.price) reason = `Costs ${thousands(buy.price)} Gold. You have ${thousands(Math.max(0, free))}.`;
  }
  return { price: buy.price, gold: buy.price, free, reason, queued, refused: queued && mine?.refused ? renameSeats(view, mine.refused) : undefined, never };
}

/** Whether the selected city's purchase is the screen's primary action (the turn's call to action steps back). */
export const buyIsPrimary = (view: PlayerView, city: CityView, orders: readonly Order[], errors: readonly OrderError[] = []): boolean => {
  const c = buyChoice(view, city, orders, errors);
  return !!c && !c.never && !c.reason && !c.queued;
};
