// World Age cards as the player reads them: one public card per Age, and each card is a price. Everything here echoes
// the core (`objectives::Objective`, `objectives::Price`, the viewer's `objective_progress`); the app adds no rule.
import { RULES, ageName, eraName, itemName } from './data';
import { counted, possessiveName } from './plural';
import { placeName } from './empires';
import { thousands } from './score';
import type { AgeCardKind, AgePrice, GameAction, Order, OrderError, PlayerId, PlayerPublic, PlayerView, Resource, UnitId } from './types';
import { missionsOn } from './missions/model';

/** From this Age on a card is worth 2 VP (core `objectives::TWO_VP_FROM_ERA`). */
export const TWO_VP_FROM_ERA = 8;
/** What an Age's card is worth (core `objectives::card_vp`): 1 VP, or 2 VP for the later Ages. */
export const cardVp = (era: number): number => (era >= TWO_VP_FROM_ERA ? 2 : 1);
/** The first Age whose card is worth 2 VP, by name ("Modern Age"). */
export const TWO_VP_AGE = ageName(eraName(TWO_VP_FROM_ERA - 1));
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

/** The card's rule as a sentence: "Pay 320 Gold." */
export function cardAsk(text: string, kind?: string): string {
  const ask = text.includes(':') ? text.slice(text.indexOf(':') + 1).trim() : text;
  const sentence = ask.charAt(0).toUpperCase() + ask.slice(1);
  const rule = /[.!?]$/.test(sentence) ? sentence : `${sentence}.`;
  return kind === 'HumbleTheMighty' ? `${rule} If first or tied for first, target your top rival.` : rule;
}

const resourceWords = (resources: readonly Resource[]): string => (resources.length === 1 ? resources[0] : 'strategic resource');

/** A price in a few words, for a button or a "Next Age" line: "450 Gold", "1 veteran", "all your Iron". */
export function priceWords(price: AgePrice): string {
  switch (price.price) {
    case 'Gold': return `${thousands(price.amount)} Gold`;
    case 'Food': return `${thousands(price.amount)} Food`;
    case 'Science': return `${thousands(price.amount)} Science`;
    case 'Veterans': return counted(price.units, 'veteran');
    case 'Supply': return price.resources.length === 1 ? `all your ${price.resources[0]}` : 'every strategic resource';
    case 'People': return price.cities === 1 ? 'half of your largest city' : `half of your ${price.cities} largest cities`;
    case 'Captures': return counted(price.cities, 'capture');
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

export interface AgeCardVeteran { id: UnitId; name: string; level: number; place: string | null;
  /** Where it stands, by the nearest city ("1 tile SE of St. Gallen"), and its health: what tells two of a kind apart. */
  where: string | null; hp: number }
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
  /** Emigration: the cities halved. */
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

function veteranOf(view: PlayerView, id: UnitId, faction: PlayerPublic['faction'] | undefined): AgeCardVeteran {
  const ground = view.units.find((unit) => unit.id === id);
  const aircraft = ground ? undefined : view.aircraft?.find((plane) => plane.id === id);
  const unit = ground ?? aircraft;
  const city = aircraft
    ? view.cities.find((c) => c.id === aircraft.city)
    : ground && view.cities.find((c) => c.pos.q === ground.pos.q && c.pos.r === ground.pos.r);
  return {
    id,
    name: unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction) : 'Unit',
    level: unit?.level ?? 0,
    place: city?.name ?? null,
    where: city ? `In ${city.name}` : ground ? placeName(view, ground.pos) : null,
    hp: unit?.hp ?? 100,
  };
}

/** Food each person eats a turn (core `data::FOOD_PER_POP`). */
const FOOD_PER_POP = 2;

/** The Food a turn an Inca Tribute takes: each city's Food beyond what its people eat (core `rules::cities::process_cities`). */
export function tributeFoodPerTurn(view: PlayerView): number {
  return view.cities
    .filter((c) => c.owner === view.me && c.detail && (c.detail.resistance ?? 0) === 0)
    .reduce((sum, c) => sum + Math.max(0, c.detail!.yields.total.food - (c.detail!.shared_food ?? 0) - FOOD_PER_POP * c.population), 0);
}

function factsOf(view: PlayerView, card: Omit<AgeCard, 'facts'>): string[] {
  const price = card.price;
  if (!price || card.status === 'scored') return [];
  switch (price.price) {
    case 'Gold': return card.status === 'open' ? [] : [`You have ${thousands(card.current)} Gold.`];
    case 'Food': {
      const perTurn = tributeFoodPerTurn(view);
      const left = Math.max(0, card.target - card.current);
      const turns = perTurn > 0 ? Math.ceil(left / perTurn) : null;
      if (card.status === 'paying') return turns === null ? [] : [`About ${counted(turns, 'more turn')} to pay it.`];
      return [`Your cities make ${perTurn} surplus Food a turn${turns === null ? '' : `: about ${counted(turns, 'turn')} to pay it`}.`];
    }
    case 'Science': {
      const perTurn = view.economy.science_per_turn.total;
      if (card.status === 'paying') {
        const left = Math.max(0, card.target - card.current);
        const turns = perTurn > 0 ? Math.ceil(left / perTurn) : null;
        return [`Your research waits until it is paid${turns === null ? '' : `, about ${counted(turns, 'more turn')}`}.`];
      }
      const left = Math.max(0, price.amount - card.current);
      const turns = perTurn > 0 ? Math.ceil(left / perTurn) : null;
      return [`You have ${thousands(card.current)} Science stored${left > 0 && turns !== null ? `. The rest takes about ${counted(turns, 'turn')}` : ''}.`];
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
    case 'Captures': return [cardHint(card.kind)].filter(Boolean);
  }
  return [];
}

/** Core locks the price when payment starts, even if another Age begins before it finishes. */
export function activeAgePayment(player: PlayerPublic | undefined, era: number) {
  if (player?.treatise?.era === era) {
    const { price, paid } = player.treatise;
    return { price: { price: 'Science', amount: price }, paid, rule: `Spend ${thousands(price)} Science. Research waits until it is paid.` } as const;
  }
  if (player?.food_tribute?.era === era) {
    const { price, paid } = player.food_tribute;
    return { price: { price: 'Food', amount: price }, paid, rule: `Pay ${thousands(price)} Food. Your cities don't grow until it is paid.` } as const;
  }
  return null;
}

/** Every Age begun so far as a card for the viewer, oldest Age first. `orders` and `errors` mark a payment ordered this turn. */
export function ageCards(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = []): AgeCard[] {
  // Mission trees (Beta): missions score in place of the Age cards.
  if (missionsOn(view)) return [];
  const me = view.players.find((p) => p.id === view.me);
  const queued = pendingAgePayment(orders, errors);
  return [...(view.eras ?? [])].sort((a, b) => a.era - b.era).flatMap((ev): AgeCard[] => {
    const o = ev.objectives[0];
    if (!o) return [];
    const p = view.objective_progress?.find((x) => x.era === ev.era && x.slot === o.slot);
    const scored = ev.scored_by.find((s) => s.player === view.me);
    const paid = o.family === 'Pay';
    const paying = activeAgePayment(me, ev.era);
    const status: AgeCardStatus = scored ? 'scored' : paying ? 'paying' : queued?.action.era === ev.era ? 'queued' : p?.ready ? (paid ? 'ready' : 'met') : 'open';
    const price = paying?.price ?? o.price ?? null;
    const rule = paying?.rule ?? cardAsk(o.text, o.objective.kind);
    const veterans = (p?.veterans ?? []).map((id) => veteranOf(view, id, me?.faction));
    const cities = (p?.cities ?? []).map(([id, lost]): AgeCardCity => {
      const c = view.cities.find((x) => x.id === id);
      return { id, name: c?.name ?? 'City', population: c?.population ?? 0, lost };
    });
    const base: Omit<AgeCard, 'facts'> = {
      era: ev.era, slot: o.slot, age: ageName(ev.name), name: o.name || cardName(o.text), kind: o.objective.kind, vp: o.vp ?? cardVp(ev.era), paid, status,
      rule, price, nextPrice: o.next_price ?? null,
      current: paying?.paid ?? p?.current ?? 0, target: paying?.price.amount ?? p?.target ?? o.target,
      blocker: status === 'open' && paid && price?.price !== 'Gold' && !(price?.price === 'Veterans' && veterans.length < price.units) ? p?.blocker ?? null : null,
      veterans, need: price?.price === 'Veterans' ? price.units : 0, cities, unitsHit: p?.units_hit ?? 0,
      scoredTurn: scored?.turn ?? null, scoredBy: ev.scored_by.map((s) => s.player),
    };
    return [{ ...base, facts: factsOf(view, base) }];
  });
}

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
    case 'Gold': return `You will have ${thousands(Math.max(0, card.current - price.amount))} Gold left. ${seen}`;
    case 'Food': return seen;
    case 'Science': return `Your research stops until the Science is paid. ${seen}`;
    case 'Veterans': return `${price.units === 1 ? 'The unit leaves' : 'The units leave'} your army for good. ${seen}`;
    case 'Supply': return `Your ${price.resources.length === 1 ? `${price.resources[0]} units` : 'units that use a strategic resource'} fight at ${UNSUPPLIED_PERCENT}% less for ${price.turns} turns. ${seen}`;
    case 'People': return `The people do not come back, and ${card.cities.length === 1 ? 'the city works' : 'the cities work'} fewer tiles. ${seen}`;
    case 'Captures': return seen;
  }
}

/** What a payment queued this turn says in the pending-orders list and the confirmation over the map. */
export function paymentWords(card: AgeCard): string {
  return `${card.age}: pay the ${card.name} (${card.price ? priceWords(card.price) : 'its price'}) for ${vpWords(card.vp)}`;
}

/** A public effect of a paid card on an empire: its short label and the sentence behind it. */
export interface AgeEffect { kind: 'levy' | 'treatise' | 'tribute'; label: string; title: string }

/** The Levy and Treatise an empire is under (public). `own` words them for the viewer's own empire. */
export function ageEffects(p: Pick<PlayerPublic, 'levy' | 'treatise' | 'food_tribute'>, name: string, own = false): AgeEffect[] {
  const out: AgeEffect[] = [];
  const whose = own ? 'Your' : possessiveName(name);
  if (p.levy) {
    const what = p.levy.resources.length === 1 ? p.levy.resources[0] : 'strategic resources';
    out.push({ kind: 'levy', label: 'Levy', title: `Levy: no ${what} until turn ${p.levy.until + 1}. ${whose} units that use ${p.levy.resources.length === 1 ? 'it' : 'them'} fight ${UNSUPPLIED_PERCENT}% weaker.` });
  }
  if (p.treatise) {
    out.push({ kind: 'treatise', label: 'Treatise', title: `Treatise: ${thousands(p.treatise.paid)} of ${thousands(p.treatise.price)} Science paid. ${own ? 'Your' : 'Its'} research waits until it is paid.` });
  }
  if (p.food_tribute) {
    out.push({ kind: 'tribute', label: 'Tribute', title: `Tribute: ${thousands(p.food_tribute.paid)} of ${thousands(p.food_tribute.price)} Food paid. ${own ? 'Your' : 'Its'} cities don't grow until it is paid.` });
  }
  return out;
}

/** How many turns an effect that lasts through turn `until` still has, counting this one (core lifts a Levy as `until` ends). */
export const turnsLeft = (until: number, turn: number): number => Math.max(1, until - turn + 1);
