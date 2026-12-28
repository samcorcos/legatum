// World Age cards as the celebration screens, the advisor and the rival banner word them. A card is a price: an empire
// pays it with an order and keeps the card's VP for good. Everything here reads the public view and the viewer's own
// progress; the prices and the rule text come from the engine, and this file adds no rule.
import { activeAgePayment } from '../ageCards';
import { ageName } from '../data';
import { upperFirst } from '../plural';
import { thousands } from '../score';
import type { AgeCardKind, AgePrice, ObjectiveProgress, ObjectiveView, PlayerId, PlayerView } from '../types';
import { missionsOn } from '../missions/model';

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);
const sentence = (s: string) => (/[.!?]$/.test(s) ? s : `${s}.`);

/** A price in a few words, as a table cell or a button would say it: "450 Gold", "All your Iron for 30 turns". */
export function priceLabel(price: AgePrice): string {
  switch (price.price) {
    case 'Gold': return `${thousands(price.amount)} Gold`;
    case 'Food': return `${thousands(price.amount)} Food`;
    case 'Science': return `${thousands(price.amount)} Science`;
    case 'Veterans': return `${plural(price.units, 'unit')} with ${plural(price.level, 'promotion')}`;
    case 'Supply': return `${price.resources.length === 1 ? `All your ${price.resources[0]}` : 'Every strategic resource'} for ${plural(price.turns, 'turn')}`;
    case 'People': return price.cities === 1 ? 'Half the people of your largest city' : `Half the people of your ${price.cities} largest cities`;
    case 'Captures': return plural(price.cities, 'capture');
  }
}

/** The card's name from the rule text an event or the view carries: "Tribute: pay 320 Gold" is the Tribute. */
export const cardTitle = (text: string): string => (text.split(':')[0] ?? '').trim();
/** The card's rule as one sentence, without its name: "Pay 320 Gold." */
export const cardRule = (text: string): string => (text.includes(':') ? sentence(upperFirst(text.slice(text.indexOf(':') + 1).trim())) : sentence(text));
/** A card's name with its article, for a sentence: "the Tribute", "the Emigration", "Humble the mighty". */
export const theCard = (name: string): string => (/^(Humble the mighty|Breach)$/i.test(name) ? name : `the ${name}`);
/** Cards that score by themselves at turn end (captures); every other card is paid with an order. */
export const scoresByItself = (kind: AgeCardKind | undefined): boolean => kind === 'Breach' || kind === 'HumbleTheMighty';

/**
 * The engine's `how` ("Paid 320 Gold", "Gave up all its Iron for 30 turns") as a sentence about the viewer
 * ("You paid 320 Gold.") or about a named empire ("Rome gave up all its Iron for 30 turns.").
 */
export function howSentence(how: string | undefined, who: string | null): string {
  const text = (how ?? '').trim();
  if (!text) return who === null ? 'You scored it.' : `${upperFirst(who)} scored it.`;
  if (who === null) {
    const yours = text.replace(/\bits\b/g, 'your');
    // "12 people left your largest city" already has its subject.
    return sentence(/^\d/.test(yours) ? yours : `You ${lowerFirst(yours)}`);
  }
  return sentence(/^\d/.test(text) ? text : `${upperFirst(who)} ${lowerFirst(text)}`);
}

/** One begun Age's card as the viewer stands with it. */
export interface AgeCardState {
  /** The Age, 1-based as the engine numbers it. */
  era: number;
  /** "Medieval Age". */
  age: string;
  /** "Tribute". */
  name: string;
  kind: AgeCardKind | undefined;
  vp: number;
  /** "Pay 450 Gold." */
  rule: string;
  price: AgePrice | null;
  /** What it will cost once the next Age begins, when that is dearer. */
  nextPrice: AgePrice | null;
  /** The turn the viewer scored it; null while it is unpaid. */
  paidTurn: number | null;
  /** Science or Food already committed to an active payment. */
  paidAmount: number | null;
  /** Payable now (a paid card), or met and scoring at turn end (a capture card). */
  ready: boolean;
  /** Why the viewer cannot pay now, in the engine's words. */
  blocker: string | null;
  progress: ObjectiveProgress | null;
}

/** Every Age that has begun, oldest first, with its one card. An Age not begun yet has no price and is left out. */
export function ageCards(view: PlayerView, of: PlayerId = view.me): AgeCardState[] {
  if (missionsOn(view)) return [];
  const player = view.players.find((p) => p.id === of);
  return (view.eras ?? []).flatMap((era): AgeCardState[] => {
    const o: ObjectiveView | undefined = era.objectives[0];
    if (!o) return [];
    const progress = of === view.me ? (view.objective_progress ?? []).find((p) => p.era === era.era && p.slot === o.slot) ?? null : null;
    const scored = era.scored_by.find((s) => s.player === of);
    // An Age has begun once an empire has entered its era (the first one in begins it).
    const begun = era.entered_by.length > 0 || !!progress?.entered;
    if (!begun) return [];
    const paying = activeAgePayment(player, era.era);
    return [{ era: era.era, age: ageName(era.name), name: o.name ?? cardTitle(o.text), kind: o.objective?.kind, vp: o.vp ?? 1, rule: paying?.rule ?? cardRule(o.text),
      price: paying?.price ?? o.price ?? null, nextPrice: paying ? null : o.next_price ?? null, paidAmount: paying?.paid ?? null,
      paidTurn: scored ? scored.turn : progress?.era_scored ? 0 : null,
      ready: !scored && !paying && !!progress?.ready, blocker: progress?.blocker ?? null, progress }];
  }).sort((a, b) => a.era - b.era);
}

/** The viewer's unpaid cards, the one to go for first: a card ready now, else the one closest to its price, else the oldest. */
export function unpaidCards(view: PlayerView): AgeCardState[] {
  const closeness = (c: AgeCardState): number => {
    if (c.ready) return 2;
    if (c.price?.price === 'Gold') return Math.min(1, Math.max(0, view.economy.gold) / Math.max(1, c.price.amount));
    if (c.progress && c.progress.target > 0) return Math.min(1, c.progress.current / c.progress.target) * 0.9;
    return 0;
  };
  return ageCards(view).filter((c) => c.paidTurn === null).sort((a, b) => closeness(b) - closeness(a) || a.era - b.era);
}

/** Where the viewer stands with an unpaid card, in one short line: "Ready to pay", "You have 468 of 600 Gold". */
export function cardStatus(view: PlayerView, c: AgeCardState): string {
  if (c.paidTurn !== null) return c.paidTurn > 0 ? `Paid on turn ${c.paidTurn}` : 'Paid';
  if (c.paidAmount !== null && c.price) return `${thousands(c.paidAmount)} of ${priceLabel(c.price)} paid`;
  if (scoresByItself(c.kind)) {
    const p = c.progress;
    if (c.ready) return 'Met: it scores when the turn ends';
    return p && p.target > 1 ? `${Math.min(p.current, p.target)} of ${p.target} captured` : 'Not captured yet';
  }
  if (c.price?.price === 'Food' && c.progress && c.progress.current > 0) return `${thousands(c.progress.current)} of ${thousands(c.price.amount)} Food paid`;
  if (c.ready) return 'Ready to pay';
  if (c.price?.price === 'Gold') return `You have ${thousands(Math.max(0, view.economy.gold))} of ${thousands(c.price.amount)} Gold`;
  if (c.blocker) return sentence(c.blocker).replace(/\.$/, '');
  return 'Not ready yet';
}

/** Gold still missing for a Tribute, or null when the card is not a Gold price or is affordable. */
export function goldShort(view: PlayerView, c: AgeCardState): number | null {
  if (c.price?.price !== 'Gold') return null;
  const short = c.price.amount - Math.max(0, view.economy.gold);
  return short > 0 ? short : null;
}
