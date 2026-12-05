// World Age cards as the player reads them: one public card per Age, and each card is a price. Everything here echoes
// the core (`objectives::Objective`, `objectives::Price`, the viewer's `objective_progress`); the app adds no rule.
import { ERA_COUNT, RULES, ageName, eraName, itemName } from './data';
import { counted } from './plural';
import type { AgeCardKind, AgePrice, GameAction, Order, OrderError, PlayerId, PlayerPublic, PlayerView, Resource, UnitId } from './types';

/** From this Age on a card is worth 2 VP (core `objectives::TWO_VP_FROM_ERA`). */
const TWO_VP_FROM_ERA = 6;
/** What an Age's card is worth (core `objectives::card_vp`): 1 VP, or 2 VP for the later Ages. */
export const cardVp = (era: number): number => (era >= TWO_VP_FROM_ERA ? 2 : 1);
/** The first Age whose card is worth 2 VP, by name ("Machine Age"). */
export const TWO_VP_AGE = ageName(eraName(TWO_VP_FROM_ERA - 1));
/** Every VP the Age cards of one game can give an empire. */
export const AGE_CARD_VP_TOTAL = Array.from({ length: Math.max(0, ERA_COUNT - 1) }, (_, i) => cardVp(i + 2)).reduce((a, b) => a + b, 0);
/** A unit without its resource fights this much weaker. Read from the rules directly: importing it from `resources.ts` makes an import cycle through the order list. */
export const UNSUPPLIED_PERCENT: number = RULES.supply.unsuppliedStrengthPercent;

/** "1 VP", "2 VP". */
export const vpWords = (vp: number): string => `${vp} VP`;

/** One plain line on what a capture card counts. */
export function cardHint(kind: string | undefined): string {
  switch (kind) {
    case 'HumbleTheMighty': return 'Captures count after the Age begins. Capitals and wonder cities do not count.';
    case 'Breach': return 'Captures count after the Age begins. Capitals and wonder cities do not count.';
    default: return '';
  }
}

/** A card's short name for compact places: "Tribute", "Humble the mighty". */
export const cardName = (text: string): string => text.split(':')[0];

/** A card's name and its plain ask, for places where the ask is not on screen nearby: "Tribute, pay 320 Gold". */
export const cardNameAndAsk = (text: string): string => (text.includes(':') ? `${cardName(text)}, ${text.slice(text.indexOf(':') + 1).trim()}` : text);

/** The card's rule as a sentence: "Pay 320 Gold." */
export function cardAsk(text: string): string {
  const ask = text.includes(':') ? text.slice(text.indexOf(':') + 1).trim() : text;
  const sentence = ask.charAt(0).toUpperCase() + ask.slice(1);
  return /[.!?]$/.test(sentence) ? sentence : `${sentence}.`;
}

const resourceWords = (resources: readonly Resource[]): string => (resources.length === 1 ? resources[0] : 'strategic resource');

/** A price in a few words, for a button or a "Next Age" line: "450 Gold", "1 veteran", "all your Iron". */
export function priceWords(price: AgePrice): string {
  switch (price.price) {
    case 'Gold': return `${price.amount} Gold`;
    case 'Science': return `${price.amount} Science`;
    case 'Veterans': return counted(price.units, 'veteran');
    case 'Supply': return price.resources.length === 1 ? `all your ${price.resources[0]}` : 'every strategic resource';
    case 'People': return price.cities === 1 ? 'half of your largest city' : `half of your ${price.cities} largest cities`;
    case 'Walls': return price.all ? 'every city’s Walls' : 'your capital’s Walls';
    case 'Captures': return counted(price.cities, 'capture');
  }
}

/** The meter of a capture card, in words. */
export function cardMeter(objective: { kind: string }, current: number, target: number): { value: number; target: number; label: string } | null {
  switch (objective.kind) {
    case 'Breach': case 'HumbleTheMighty': return { value: current, target, label: `${Math.min(current, target)} of ${counted(target, 'capture')}` };
    default: return null;
  }
}

/** The turn and card with which you scored an Age (null if you have not). */
export function scoredCard(view: PlayerView, era: number): { turn: number; slot: number } | null {
  const s = view.eras?.find((e) => e.era === era)?.scored_by.find((x) => x.player === view.me);
  return s ? { turn: s.turn, slot: s.slot } : null;
}

/**
 * Where a card stands for the viewer. `ready`: a price you can pay now. `met`: a capture card whose captures are made;
 * it scores when the turn ends. `paying`: a Treatise your Science is going into. `queued`: you have ordered the payment
 * this turn. `open`: not payable yet. `scored`: its VP is yours.
 */
export type AgeCardStatus = 'ready' | 'met' | 'paying' | 'queued' | 'open' | 'scored';

export interface AgeCardVeteran { id: UnitId; name: string; level: number; place: string | null }
export interface AgeCardCity { id: number; name: string; population: number; lost: number }

/** One Age's card with everything the viewer needs to weigh it. */
export interface AgeCard {
  era: number;
  /** The card's slot in its Age: 0 in a real game (one card per Age). */
  slot: number;
  /** "Medieval Age". */
  age: string;
  /** "Tribute". */
  name: string;
  kind: AgeCardKind;
  vp: number;
  /** A card you pay with an order; false for the two capture cards, which score by themselves. */
  paid: boolean;
  status: AgeCardStatus;
  /** The rule as a sentence at today's price: "Pay 450 Gold." */
  rule: string;
  price: AgePrice | null;
  /** The price once the next Age begins, when that is dearer. */
  nextPrice: AgePrice | null;
  current: number;
  target: number;
  /** Why you cannot pay now, in the core's words, when the card's own count does not already say it. */
  blocker: string | null;
  /** Your own numbers behind the price. */
  facts: string[];
  /** Triumph: the units that may retire, most promoted first, and how many the price takes. */
  veterans: AgeCardVeteran[];
  need: number;
  /** Emigration: the cities halved. Open Gates: the cities that lose their Walls. */
  cities: AgeCardCity[];
  /** Levy: your units that would go unsupplied. */
  unitsHit: number;
  /** The turn you scored it. */
  scoredTurn: number | null;
  /** Empires that have scored this Age. */
  scoredBy: PlayerId[];
}

/** This turn's valid order to pay an Age card, with its place in the order list. */
export function pendingAgePayment(orders: readonly Order[], errors: readonly OrderError[] = []): { index: number; action: Extract<GameAction, { action: 'PayAgeCard' }> } | null {
  for (let index = 0; index < orders.length; index++) {
    const o = orders[index];
    if (o.type === 'Action' && o.action.action === 'PayAgeCard' && !errors.some((e) => e.index === index)) return { index, action: o.action };
  }
  return null;
}

/** The engine's refusal of this turn's payment order, if it refused one. */
export function agePaymentRefusal(orders: readonly Order[], errors: readonly OrderError[]): { era: number; message: string } | null {
  for (const e of errors) {
    const o = orders[e.index];
    if (o?.type === 'Action' && o.action.action === 'PayAgeCard') return { era: o.action.era, message: e.message };
  }
  return null;
}

/** Order the payment of `era`'s card. An empire pays at most one Age card a turn, so it replaces any other payment ordered this turn. */
export function payAgeCard(orders: Order[], era: number, units: readonly UnitId[] = []): Order[] {
  const action: GameAction = units.length ? { action: 'PayAgeCard', era, units: [...units] } : { action: 'PayAgeCard', era };
  return [...cancelAgePayment(orders), { type: 'Action', action }];
}

/** Drop this turn's payment order. */
export const cancelAgePayment = (orders: Order[]): Order[] => orders.filter((o) => !(o.type === 'Action' && o.action.action === 'PayAgeCard'));

const unitPlace = (view: PlayerView, id: UnitId): string | null => {
  const u = view.units.find((x) => x.id === id);
  if (!u) return null;
  return view.cities.find((c) => c.pos.q === u.pos.q && c.pos.r === u.pos.r)?.name ?? null;
};

function factsOf(view: PlayerView, card: Omit<AgeCard, 'facts'>): string[] {
  const price = card.price;
  if (!price || card.status === 'scored') return [];
  switch (price.price) {
    case 'Gold': return card.status === 'open' ? [] : [`You have ${card.current} Gold.`];
    case 'Science': {
      const perTurn = view.economy.science_per_turn.total;
      if (card.status === 'paying') {
        const left = Math.max(0, card.target - card.current);
        const turns = perTurn > 0 ? Math.ceil(left / perTurn) : null;
        return [`Your research waits until it is paid${turns === null ? '' : `, about ${counted(turns, 'more turn')}`}.`];
      }
      const left = Math.max(0, price.amount - card.current);
      const turns = perTurn > 0 ? Math.ceil(left / perTurn) : null;
      return [`You have ${card.current} Science stored${left > 0 && turns !== null ? `. The rest takes about ${counted(turns, 'turn')}` : ''}.`];
    }
    case 'Veterans': {
      if (card.veterans.length < card.need) return [`You have ${card.veterans.length} of ${counted(card.need, 'unit')} with ${price.level} promotions.`];
      return [`Retires: ${card.veterans.slice(0, card.need).map((v) => (v.place ? `${v.name} in ${v.place}` : v.name)).join(', ')}.`];
    }
    case 'Supply': {
      const what = resourceWords(price.resources);
      return [`${counted(card.unitsHit, 'unit')} of yours ${card.unitsHit === 1 ? 'uses' : 'use'} ${price.resources.length === 1 ? what : `a ${what}`}. ${card.unitsHit === 1 ? 'It fights' : 'They fight'} ${UNSUPPLIED_PERCENT}% weaker for ${price.turns} turns.`];
    }
    case 'People': return card.cities.map((c) => `${c.name}: ${c.population} people, loses ${c.lost}.`);
    case 'Walls': {
      if (!card.cities.length) return [];
      const names = card.cities.length <= 2 ? card.cities.map((c) => c.name).join(' and ') : `${card.cities.length} cities`;
      return [`${names} ${card.cities.length === 1 ? 'loses its Walls' : 'lose their Walls'} and can build none for ${price.turns} turns.`];
    }
    case 'Captures': return [cardHint(card.kind)].filter(Boolean);
  }
  return [];
}

/** Every Age begun so far as a card for the viewer, oldest Age first. `orders` and `errors` mark a payment ordered this turn. */
export function ageCards(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = []): AgeCard[] {
  const me = view.players.find((p) => p.id === view.me);
  const queued = pendingAgePayment(orders, errors);
  return [...(view.eras ?? [])].sort((a, b) => a.era - b.era).flatMap((ev): AgeCard[] => {
    const o = ev.objectives[0];
    if (!o) return [];
    const p = view.objective_progress?.find((x) => x.era === ev.era && x.slot === o.slot);
    const scored = ev.scored_by.find((s) => s.player === view.me);
    const paid = o.family === 'Pay';
    const paying = me?.treatise?.era === ev.era;
    const status: AgeCardStatus = scored ? 'scored' : paying ? 'paying' : queued?.action.era === ev.era ? 'queued' : p?.ready ? (paid ? 'ready' : 'met') : 'open';
    const price = o.price ?? null;
    const veterans = (p?.veterans ?? []).map((id): AgeCardVeteran => {
      const u = view.units.find((x) => x.id === id);
      return { id, name: u ? itemName({ kind: 'Unit', unit: u.kind }, me?.faction) : 'Unit', level: u?.level ?? 0, place: unitPlace(view, id) };
    });
    const cities = (p?.cities ?? []).map(([id, lost]): AgeCardCity => {
      const c = view.cities.find((x) => x.id === id);
      return { id, name: c?.name ?? 'City', population: c?.population ?? 0, lost };
    });
    const base: Omit<AgeCard, 'facts'> = {
      era: ev.era, slot: o.slot, age: ageName(ev.name), name: o.name || cardName(o.text), kind: o.objective.kind, vp: o.vp ?? cardVp(ev.era), paid, status,
      rule: cardAsk(o.text), price, nextPrice: o.next_price ?? null,
      current: paying ? me!.treatise!.paid : p?.current ?? 0, target: paying ? me!.treatise!.price : p?.target ?? o.target,
      // The Gold meter and the veteran count already say what is missing, in the player's own numbers.
      blocker: status === 'open' && paid && price?.price !== 'Gold' && !(price?.price === 'Veterans' && veterans.length < price.units) ? p?.blocker ?? null : null,
      veterans, need: price?.price === 'Veterans' ? price.units : 0, cities, unitsHit: p?.units_hit ?? 0,
      scoredTurn: scored?.turn ?? null, scoredBy: ev.scored_by.map((s) => s.player),
    };
    return [{ ...base, facts: factsOf(view, base) }];
  });
}

/** The card the top bar and the sidebar lead with: a price you can pay now, the most VP first, then the oldest Age. */
export function readyCard(cards: readonly AgeCard[]): AgeCard | null {
  return [...cards].filter((c) => c.status === 'ready').sort((a, b) => b.vp - a.vp || a.era - b.era)[0] ?? null;
}

/** "1 point ready", "2 points ready": what the top bar says beside your VP while a card can be paid. */
export const pointsReady = (card: AgeCard): string => `${counted(card.vp, 'point')} ready`;

/** The button that pays: "Pay 450 Gold". */
export const payLabel = (card: AgeCard): string => (card.price ? `Pay ${priceWords(card.price)}` : 'Pay');

/** "Next Age: 600 Gold": what waiting costs. */
export const nextPriceLine = (card: AgeCard): string | null => (card.nextPrice && card.status !== 'scored' && card.status !== 'paying' ? `Next Age: ${priceWords(card.nextPrice)}` : null);

/** The exposure a payment leaves you with, in one plain sentence. Every payment is public. */
export function riskLine(card: AgeCard): string {
  const price = card.price;
  const seen = 'Rivals will see this.';
  if (!price) return seen;
  switch (price.price) {
    case 'Gold': return `You will have ${Math.max(0, card.current - price.amount)} Gold left. ${seen}`;
    case 'Science': return `Your research stops until the Science is paid. ${seen}`;
    case 'Veterans': return `${price.units === 1 ? 'The unit leaves' : 'The units leave'} your army for good. ${seen}`;
    case 'Supply': return `Your ${price.resources.length === 1 ? `${price.resources[0]} units` : 'units that use a strategic resource'} fight at ${UNSUPPLIED_PERCENT}% less for ${price.turns} turns. ${seen}`;
    case 'People': return `The people do not come back, and ${card.cities.length === 1 ? 'the city works' : 'the cities work'} fewer tiles. ${seen}`;
    case 'Walls': return `${price.all ? 'Your cities have' : 'Your capital has'} no Walls for ${price.turns} turns and can build none. ${seen}`;
    case 'Captures': return seen;
  }
}

/** What a payment queued this turn says in the pending-orders list and the confirmation over the map. */
export function paymentWords(card: AgeCard): string {
  return `${card.age}: pay the ${card.name} (${card.price ? priceWords(card.price) : 'its price'}) for ${vpWords(card.vp)}`;
}

/** A public effect of a paid card on an empire: its short label and the sentence behind it. */
export interface AgeEffect { kind: 'levy' | 'gates' | 'treatise'; label: string; title: string }

/** The Levy, Open Gates and Treatise an empire is under (public). `own` words them for the viewer's own empire. */
export function ageEffects(p: Pick<PlayerPublic, 'levy' | 'gates' | 'treatise'>, name: string, own = false): AgeEffect[] {
  const out: AgeEffect[] = [];
  const whose = own ? 'Your' : `${name}’s`;
  if (p.levy) {
    const what = p.levy.resources.length === 1 ? p.levy.resources[0] : 'strategic resources';
    out.push({ kind: 'levy', label: 'Levy', title: `Levy: no ${what} until turn ${p.levy.until}. ${whose} units that use ${p.levy.resources.length === 1 ? 'it' : 'them'} fight ${UNSUPPLIED_PERCENT}% weaker.` });
  }
  if (p.gates) {
    out.push({ kind: 'gates', label: 'Gates open', title: `Gates open until turn ${p.gates.until}. ${p.gates.all ? `${whose} cities have` : `${whose} capital has`} no Walls.` });
  }
  if (p.treatise) {
    out.push({ kind: 'treatise', label: 'Treatise', title: `Treatise: ${p.treatise.paid} of ${p.treatise.price} Science paid. ${own ? 'Your' : 'Its'} research waits until it is paid.` });
  }
  return out;
}

/** How many turns an effect that lasts until `until` still has, counting this one. */
export const turnsLeft = (until: number, turn: number): number => Math.max(1, until - turn);
