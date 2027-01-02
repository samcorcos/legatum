// Limited wars (core `limited_wars`): what a Peace settles, in words. Shared by the
// peace table and every surface that reads an offer. Pure: the browser tests import it without a bundler.
import type { ForYou } from './diplomacyTerms';
import { capitalFallOf } from './buyCity';
import { atWar, queuedWarTeams, relationWith, treatyLabel, withQueuedWars } from './diplomacy';
import { attacksInMelee, isNoGoldPlayer, itemName, WORK_RADIUS } from './data';
import { hexEq, tileIndex, within } from './hex';
import { empireMembers, empireOfPlayer, empireTitle, headNameIfMet, headNamesIfMet, unmetTeam } from './empires';
import { counted, pluralName, possessiveName, upperFirst, verbFor } from './plural';
import { withThe } from './resources';
import { RESOURCE_INFO } from './resources';
import { thousands } from './score';
import { pointsText, positionOf, positionParts, standingsAfter, weighed, weightReason } from './position';
import type { CityId, CityView, ClaimView, Concession, DiplomaticAction, LimitedWarsView, Order, OrderError, PeaceProposal, PlayerId, PlayerView, Position, TeamId, WarFront, Weariness } from './types';

/** Core `limited_wars::WAR_MOVED_ON`: a Peace lapses when cities between the two sides change hands. */
export const WAR_MOVED_ON = 'The war moved on: cities changed hands';

export const limitedWars = (view: PlayerView): LimitedWarsView | undefined => view.diplomacy?.limited;
export const warFront = (view: PlayerView, enemy: TeamId): WarFront | undefined => limitedWars(view)?.wars?.find((w) => w.enemy === enemy);
/** You can end the War with `team` on your terms: they have no free city. */
export const canImpose = (view: PlayerView, team: TeamId): boolean => !!warFront(view, team)?.impose;
/** The enemies you could not impose Peace on before this turn and now can. */
export const newlyImposable = (before: PlayerView | null, after: PlayerView): TeamId[] =>
  (before ? (limitedWars(after)?.wars ?? []).filter((w) => w.impose && !canImpose(before, w.enemy)).map((w) => w.enemy) : []);
/** The action as you may use it now: an open Peace offer doesn't stop an imposed Peace. */
export const imposable = (view: PlayerView, a: DiplomaticAction): DiplomaticAction =>
  (a.blocked_reason && a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && canImpose(view, a.order.to) ? { ...a, blocked_reason: null } : a);
/** The War with `team` when its Peace is about cities: some are occupied, the offer names some, or this game has no
 *  other deals. Otherwise Peace is an ordinary deal, for Gold or Food if you like. */
export function settlementFront(view: PlayerView, team: TeamId, offer?: Pick<PeaceProposal, 'settlement'> | null): WarFront | undefined {
  const front = warFront(view, team);
  return front && (!view.diplomacy.deals || !!offer?.settlement?.claims.length || (front.cities ?? []).some((c) => c.holder !== c.legal)) ? front : undefined;
}
/** The War with `team` when its Peace may still ask for a city though none is occupied: the ordinary deal links to the peace table. */
export function askFront(view: PlayerView, team: TeamId): WarFront | undefined {
  const front = warFront(view, team);
  return front?.cities?.length ? front : undefined;
}
/** The AI empire that answers a settlement for `team` (settlement.rs `settles_for_team`), if it has one. */
export const settlementSpeaker = (view: PlayerView, team: TeamId) => empireMembers(view, team).find((p) => p.alive && !p.is_human);
export const isOccupied = (c: Pick<CityView, 'occupied_from'>): boolean => c.occupied_from != null;
/** How many cities are the viewer's own, for the prices that rise with them: one an army only occupies costs nothing. */
export const ownedCityCount = (view: Pick<PlayerView, 'cities' | 'me'>): number => view.cities.filter((c) => c.owner === view.me && !isOccupied(c)).length;

const teamOf = (view: PlayerView, player: number): TeamId | undefined => view.players.find((p) => p.id === player)?.team;
export const ours = (view: PlayerView, player: number) => teamOf(view, player) === view.team;
const list = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`);
const orList = (names: string[]) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names[names.length - 1]}`);

/** Whether a capture by `view.me` burns `city` instead of occupying it (core `battle::celts_sack` + `limited_wars::liberates`). */
function willSack(view: PlayerView, warView: PlayerView, city: CityView): boolean {
  const me = view.players.find((p) => p.id === view.me);
  if (me?.faction !== 'Celts' || view.rule_experiments?.faction_rules_off?.includes('celts_no_keep')) return false;
  if (city.original_capital || city.founder === view.me) return false;
  return !(city.occupied_from != null && !atWar(warView, city.occupied_from));
}

/** Whether a per-turn resource payment from `city`'s owner draws on a deposit within this city's reach. */
function paysResourceFrom(view: PlayerView, city: CityView, concession: Concession | null | undefined): boolean {
  if (!concession?.resource || concession.at_once || concession.payer !== city.owner) return false;
  if (!view.width || !view.height || !view.tiles?.length) return false;
  return within(city.pos, WORK_RADIUS).some((h) => {
    const i = tileIndex(h, view.width, view.height);
    const t = i >= 0 ? view.tiles[i] : undefined;
    return t?.owner === city.owner && t.resource === concession.resource!.resource;
  });
}

export interface PeaceCaptureRisk { city: CityView; sack: boolean; retake: boolean }

/**
 * Held, accepted orders sending one of your soldiers into a city whose capture this turn would cancel
 * a Peace with `enemy` (`WAR_MOVED_ON` in core `limited_wars::stale` / `terms`, or elimination).
 * Only melee moves onto the city's tile count, never ranged fire alone; a free city the Celts burn
 * without touching the offer's terms or ending the empire does not cancel it.
 */
export function peaceCaptureCities(
  view: PlayerView,
  enemy: TeamId,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
  terms?: { cities?: readonly CityId[]; concession?: Concession | null },
): PeaceCaptureRisk[] {
  if (view.diplomacy?.legacy) return [];
  const accepted = errors.length ? orders.filter((_, i) => !errors.some((e) => e.index === i)) : orders;
  const warView = withQueuedWars(view, queuedWarTeams(view, accepted));
  const seen = new Set<CityId>();
  const out: PeaceCaptureRisk[] = [];
  for (const o of accepted) {
    if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath') continue;
    const unit = view.units.find((u) => u.id === o.unit);
    if (!unit || unit.owner !== view.me || !unit.military || !attacksInMelee(unit.kind)) continue;
    const city = view.cities.find((c) => hexEq(c.pos, o.to));
    if (!city || seen.has(city.id) || !atWar(warView, city.owner)) continue;
    const holderTeam = teamOf(view, city.owner);
    const legalTeam = teamOf(view, city.occupied_from ?? city.owner);
    if (holderTeam === undefined || holderTeam === view.team) continue;
    const sack = willSack(view, warView, city);
    const retake = holderTeam === enemy && legalTeam === view.team;
    const cancels = sack
      ? (terms?.cities ?? []).includes(city.id)
        || (!!city.last_city && legalTeam === enemy)
        || paysResourceFrom(view, city, terms?.concession)
      : retake || legalTeam === enemy;
    if (!cancels) continue;
    seen.add(city.id);
    out.push({ city, sack, retake });
  }
  return out;
}

/** One-line warning before the turn ends when your accepted orders could cancel this Peace: "If you take Ariminum this turn, this Peace is cancelled." */
export function peaceCaptureWarning(
  view: PlayerView,
  enemy: TeamId,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
  terms?: { cities?: readonly CityId[]; concession?: Concession | null; offer?: boolean },
): string | null {
  const hits = peaceCaptureCities(view, enemy, orders, errors, terms);
  if (!hits.length) return null;
  const verb = hits.every((h) => h.sack) ? 'sack' : hits.every((h) => h.retake) ? 'retake' : 'take';
  const what = terms?.offer ? 'this Peace offer' : 'this Peace';
  return `If you ${verb} ${orList(hits.map((h) => h.city.name))} this turn, ${what} is cancelled.`;
}

/** "Limited wars": a team's remembered conquest points, in hundredths. */
export const conquestPoints = (view: PlayerView, team: TeamId): number => limitedWars(view)?.conquests?.find((c) => c.team === team)?.points ?? 0;

/** Points still remembered when a Peace takes effect: one signed this turn, or one offered this turn and signed next. */
const pointsThen = (view: PlayerView, team: TeamId, when: 'at_signing' | 'at_answer'): number => limitedWars(view)?.conquests?.find((c) => c.team === team)?.[when] ?? 0;

/** The usual points of an ordinary city. */
export const CITY_POINTS = 400;
/** A side's conquest points in hundredths. `cities` and `payment` are the usual points of what it gets, and `position` says how
 *  much they count: for the other side, as far as you can tell. `others`: more neighbours may be in reach, by cities you have not seen. */
export interface Backlash { team: TeamId; before: number; after: number; target: number; joiners: TeamId[]; others?: boolean; cities: number; payment: number; position: Position }
/** The terms on a table or in an offer: which cities change owner, and the player who proposes them (they get a city nobody occupies). */
export interface Terms { cities: readonly CityId[]; claims: readonly Pick<ClaimView, 'city' | 'legal' | 'holder'>[]; proposer: PlayerId; imposed?: boolean; concession?: Concession | null }
/** The empires these terms leave without a city: they are out of the game (core `check_elimination`). */
export function fallen(view: PlayerView, enemy: TeamId, t: Terms): PlayerId[] {
  const front = warFront(view, enemy);
  if (!front) return [];
  const taken = t.claims.filter((c) => t.cities.includes(c.city));
  const gains = new Set(taken.map((c) => (c.holder === c.legal ? t.proposer : c.holder)));
  const loses = (id: PlayerId, owned: CityId[]) => owned.length > 0 && !gains.has(id) && owned.every((c) => taken.some((x) => x.city === c && x.legal === id));
  return [
    ...(front.last_cities ?? []).filter((id) => loses(id, (front.cities ?? []).filter((c) => c.legal === id).map((c) => c.city))),
    ...view.players.filter((p) => p.team === view.team && p.alive && loses(p.id, view.cities.filter((c) => (c.occupied_from ?? c.owner) === p.id).map((c) => c.id))).map((p) => p.id),
  ];
}
/** What a Peace does to the team that gets the terms, so every screen names it alike: it takes their last city (and they
 *  can't refuse, or can), it can't be refused, it asks for some of their cities or a payment, or it is a plain offer. */
export type PeaceAct = 'annex' | 'surrender' | 'impose' | 'demand' | 'offer';
export function peaceAct(view: PlayerView, from: TeamId, to: TeamId, t: Terms): PeaceAct {
  const out = fallen(view, from === view.team ? to : from, t);
  const members = view.players.filter((p) => p.team === to && p.alive);
  if (members.length > 0 && members.every((p) => out.includes(p.id))) return t.imposed ? 'annex' : 'surrender';
  if (t.imposed) return 'impose';
  return demanded(view, to, t) ? 'demand' : 'offer';
}
/** What terms ask of team `to`: some of its own cities, a payment, or both. Empty when they ask for nothing. */
export type Demanded = '' | 'cities' | 'payment' | 'cities and payment';
export function demanded(view: PlayerView, to: TeamId, t: Pick<Terms, 'cities' | 'claims' | 'concession'>): Demanded {
  const cities = t.claims.some((c) => teamOf(view, c.legal) === to && t.cities.includes(c.city));
  const payment = !!t.concession && teamOf(view, t.concession.payer) === to;
  return cities && payment ? 'cities and payment' : cities ? 'cities' : payment ? 'payment' : '';
}
const their = (view: PlayerView, team: TeamId) => withThe(empireTitle(view, team));
interface OurTerms { to: TeamId; cities: readonly CityId[]; impose?: boolean; concession?: Concession | null }
/** Our order's or draft's act. */
export const ourAct = (view: PlayerView, o: OurTerms): PeaceAct =>
  peaceAct(view, view.team, o.to, { cities: o.cities, claims: warFront(view, o.to)?.cities ?? [], proposer: view.me, imposed: o.impose, concession: o.concession });
/** What our order or draft asks of them. */
export const weDemand = (view: PlayerView, o: OurTerms): Demanded => demanded(view, o.to, { cities: o.cities, claims: warFront(view, o.to)?.cities ?? [], concession: o.concession });
/** An offer's act; a plain Peace moves no city. */
export const offerAct = (view: PlayerView, p: Pick<PeaceProposal, 'from' | 'to' | 'proposer' | 'settlement'>): PeaceAct =>
  (p.settlement ? peaceAct(view, p.from, p.to, { ...p.settlement, proposer: p.proposer }) : 'offer');
/** The button that sends it. */
export function actButton(view: PlayerView, team: TeamId, act: PeaceAct): string {
  switch (act) {
    case 'annex': return `Annex ${their(view, team)}`;
    case 'surrender': return `Demand ${possessiveName(their(view, team))} surrender`;
    case 'impose': return 'Impose Peace';
    case 'demand': return 'Send demands';
    case 'offer': return 'Offer Peace';
  }
}
/** The same with the empire named, for a title or a list of orders; `what` a demand asks for. */
export function actTitle(view: PlayerView, team: TeamId, act: PeaceAct, what: Demanded = 'cities'): string {
  switch (act) {
    case 'impose': return `Impose Peace on ${their(view, team)}`;
    case 'demand': return `Demand ${what || 'cities'} from ${their(view, team)}`;
    case 'offer': return `Offer Peace to ${their(view, team)}`;
    default: return actButton(view, team, act);
  }
}
/** Cities your team occupies in this War. */
export const heldFrom = (view: PlayerView, enemy: TeamId): CityId[] =>
  (warFront(view, enemy)?.cities ?? []).filter((c) => c.holder !== c.legal && ours(view, c.holder)).map((c) => c.city);
/** The buttons you may see on a table that imposes: "Impose Peace", or that and "Annex Germany" when you hold all they have. */
export function imposeButtons(view: PlayerView, enemy: TeamId): string {
  const act = ourAct(view, { to: enemy, cities: heldFrom(view, enemy), impose: true });
  return act === 'annex' ? `Impose Peace or ${actButton(view, enemy, act)}` : 'Impose Peace';
}
/** What opens that table, from an occupied `city` when there is one: it opens with that city kept and the others given back. */
export const settleButton = (view: PlayerView, enemy: TeamId, city?: CityId): string =>
  (canImpose(view, enemy) ? actButton(view, enemy, ourAct(view, { to: enemy, cities: city === undefined ? [] : [city], impose: true })) : 'Settle it at Peace');
/** An offer's act as its sender puts it, for a headline: "Germany demands your surrender", "Rome demands cities and payment". Null for a plain offer. */
export function actHeadline(view: PlayerView, p: Pick<PeaceProposal, 'from' | 'to' | 'proposer' | 'settlement'>): string | null {
  const act = offerAct(view, p), us = p.from === view.team;
  if (act !== 'surrender' && act !== 'demand') return null;
  const who = us ? 'You' : upperFirst(their(view, p.from)), verb = us ? 'demanded' : verbFor(empireTitle(view, p.from), 'demand');
  return act === 'demand' ? `${who} ${verb} ${demanded(view, p.to, p.settlement!)}${us ? ` from ${their(view, p.to)}` : ''}` : `${who} ${verb} ${us ? possessiveName(their(view, p.to)) : 'your'} surrender`;
}
/** An offer that asks for cities or a payment, whose it is and what it is: "Germany’s demands", "your demand for Germany’s surrender". Null for a plain offer. */
export function demandName(view: PlayerView, p: Pick<PeaceProposal, 'from' | 'to' | 'proposer' | 'settlement'>): string | null {
  const act = offerAct(view, p);
  if (act !== 'surrender' && act !== 'demand') return null;
  const whose = (team: TeamId) => (team === view.team ? 'your' : possessiveName(their(view, team)));
  return act === 'demand' ? `${whose(p.from)} demands` : `${whose(p.from)} demand for ${whose(p.to)} surrender`;
}
/** Your queued offer as a line with Cancel names it, and when it happens. */
export function queuedOffer(view: PlayerView, o: Extract<Order, { type: 'ProposeTreaty' | 'ProposeSettlement' }>, counter = false): { name: string; when: string } {
  const act = o.type === 'ProposeSettlement' ? ourAct(view, o) : 'offer';
  return {
    name: act === 'offer' ? `${treatyLabel(o.type === 'ProposeTreaty' ? o.kind : 'Peace')} ${counter ? 'counter-offer' : 'offer'} to ${their(view, o.to)}` : actTitle(view, o.to, act, o.type === 'ProposeSettlement' ? weDemand(view, o) : ''),
    when: o.type === 'ProposeSettlement' && o.impose ? IMPOSE_WHEN : 'sent when you end the turn',
  };
}
export const IMPOSE_WHEN = 'Your terms apply when you end the turn, unless they have a free city by then.';
/** "Germany loses its last city and is out of the game.", one line for each empire the terms finish. */
export function fallenLines(view: PlayerView, enemy: TeamId, t: Terms): ForYou[] {
  return fallen(view, enemy, t).map((id) => {
    const me = id === view.me, name = withThe(empireOfPlayer(view, id)), many = me || pluralName(empireOfPlayer(view, id));
    const lost = t.claims.filter((c) => c.legal === id && t.cities.includes(c.city)).length;
    const whose = me ? 'your' : many ? 'their' : 'its';
    return { tone: teamOf(view, id) === view.team ? 'cost' : 'note',
      text: `${me ? 'You' : upperFirst(name)} ${many ? 'lose' : 'loses'} ${lost > 1 ? `all ${whose} cities` : `${whose} last city`} and ${many ? 'are' : 'is'} out of the game.` };
  });
}

/** Core `concessions::TURNS`. */
export const CONCESSION_TURNS = 30;
/** The usual conquest points of a payment (core `concessions::points`). Gold each turn counts as all of it at once. */
export function paymentPoints(c: Concession | null | undefined): number {
  const gold = (c?.gold ?? 0) + (c?.gold_per_turn ?? 0) * CONCESSION_TURNS, amount = c?.resource?.amount ?? 0;
  if (gold <= 0 && amount <= 0) return 0;
  return gold > 200 || (gold > 0 && amount > 0) || amount > (c?.at_once ? 20 : 2) ? 200 : 100;
}

/** What terms from `proposer` do to each side's conquest points (core `LimitedWarsView::forecast`): only a side that gets any. */
function forecast(view: PlayerView, front: WarFront, t: { claims: readonly ClaimView[]; cities: readonly CityId[]; proposer: PlayerId }, when: 'at_signing' | 'at_answer', pay?: Concession | null): Backlash[] {
  const limited = limitedWars(view);
  const moves = t.claims.filter((c) => t.cities.includes(c.city)).map((c) => ({ from: c.legal, to: c.holder === c.legal ? t.proposer : c.holder, points: c.points }));
  const rows = standingsAfter(limited?.standings ?? [], moves);
  return [
    { team: view.team, joiners: front.joiners ?? [] },
    { team: front.enemy, joiners: front.enemy_joiners ?? [] },
  ].flatMap(({ team, joiners }) => {
    const cities = moves.filter((m) => ours(view, m.to) === (team === view.team)).reduce((n, m) => n + m.points, 0);
    const payment = pay && ours(view, pay.recipient) === (team === view.team) ? paymentPoints(pay) : 0;
    if (cities + payment === 0) return [];
    const position = positionOf(rows, team);
    return [{ team, before: conquestPoints(view, team), after: pointsThen(view, team, when) + weighed(cities + payment, position.weight),
      target: limited?.target ?? 0, joiners, cities, payment, position }];
  });
}

/** What the settlement's annexed `cities`, and what is paid for the others, do to each side's conquest points. */
export const backlash = (view: PlayerView, front: WarFront, cities: readonly CityId[], when: 'at_signing' | 'at_answer' = 'at_answer', pay?: Concession | null): Backlash[] =>
  forecast(view, front, { cities, claims: front.cities ?? [], proposer: view.me }, when, pay);

/** What taking Byzantium's capital now does to your conquest points, with your other gains certain to come this turn. Core works it
 *  out (`conquest_charge`), as it does when the turn ends. No Peace is signed with Byzantium, so the attack is where you learn it. */
export function fallBacklash(view: PlayerView, city: CityId): Backlash | null {
  const fall = capitalFallOf(view, city), limited = limitedWars(view);
  if (!fall?.charge || !limited) return null;
  const { cities, position, points } = fall.charge;
  return { team: view.team, before: conquestPoints(view, view.team), after: pointsThen(view, view.team, 'at_signing') + points,
    target: limited.target, joiners: fall.joiners ?? [], others: fall.others, cities, payment: 0, position };
}

/** An occupied city on fire: gone in `turns` turns, and whose it is. */
export interface Burning { turns: number; from: PlayerId }
/** The viewer's most conquest points from the turn the occupied `city` is gone, `turns` from now, while the `others` it razes
 *  burn down too. Points forgotten by then don't count. */
export function razeBacklash(view: PlayerView, city: Pick<CityView, 'occupied_from'>, turns: number, others: readonly Burning[] = []): Backlash | null {
  const enemy = city.occupied_from == null ? undefined : teamOf(view, city.occupied_from);
  const limited = limitedWars(view);
  if (enemy === undefined || !limited) return null;
  const before = conquestPoints(view, view.team);
  const earned = limited.conquests?.find((c) => c.team === view.team)?.earned ?? [];
  const all = [{ turns, from: city.occupied_from! }, ...others];
  // A turn's conquests are weighed once, together, when every city that burns down that turn or before it is gone.
  const position = (n: number) => positionOf(standingsAfter(limited.standings ?? [], all.filter((c) => c.turns <= n).map((c) => ({ from: c.from, to: null }))), view.team);
  const gained = (n: number) => weighed(CITY_POINTS * all.filter((c) => c.turns === n).length, position(n).weight);
  const ends = [...new Set(all.map((c) => c.turns))];
  const pointsIn = (n: number) => before - earned.filter((c) => c.turn + limited.memory <= view.turn + n).reduce((sum, c) => sum + c.points, 0)
    + ends.filter((end) => end <= n).reduce((sum, end) => sum + gained(end), 0);
  const after = Math.max(...ends.filter((end) => end >= turns).map(pointsIn));
  return { team: view.team, before, after, target: limited.target, joiners: warFront(view, enemy)?.joiners ?? [], cities: CITY_POINTS, payment: 0, position: position(turns) };
}

const inTruce = (view: PlayerView, r: ReturnType<typeof relationWith>): boolean => r?.state === 'Peace' && r.guarantee_until > view.turn + 1;

/** A neighbour who could join, and what stands in its way: "Rome (truce until turn 57)". */
function joinerText(view: PlayerView, joiner: TeamId, target: TeamId): string {
  const name = joiner === view.team ? 'you' : headNameIfMet(view, joiner);
  const r = relationWith(view, target, joiner);
  if (r?.state === 'War') return `${name} (already at War)`;
  return inTruce(view, r) ? `${name} (truce until turn ${r!.guarantee_until})` : name;
}

/** "Your conquest points: 4 → 9.6. You are well ahead of the empires you know, so this counts 1.40 times. Neighbours in reach may unite against you: the Celts and Rome (already at War)."
 *  `brief`, on a card with little room: "Conquest points: 4 → 12. Possible coalition: the Celts, Rome and maybe others. Truces may delay it." */
export function backlashText(view: PlayerView, b: Backlash, brief = false): string {
  const mine = b.team === view.team;
  const whose = mine ? 'Your conquest points' : `${possessiveName(upperFirst(headNameIfMet(view, b.team)))} conquest points`;
  // How a team compares with those it knows is for its own eyes: the other side reads the points alone.
  const why = mine ? weightReason(b.position) : '';
  const them = mine ? 'you' : 'them';
  const total = `${pointsText(b.before)} → ${pointsText(b.after)}`;
  if (brief && b.after >= b.target && b.joiners.length) {
    const truce = b.joiners.some((t) => inTruce(view, relationWith(view, b.team, t)));
    return `${mine ? 'Conquest points' : whose}: ${total}. Possible coalition: ${list([...headNamesIfMet(view, b.joiners, 'you'), ...(b.others ? ['maybe others'] : [])])}.${truce ? ' Truces may delay it.' : ''}`;
  }
  const met = b.joiners.filter((t) => !unmetTeam(view, t));
  const names = [...met.map((t) => joinerText(view, t, b.team)), ...headNamesIfMet(view, b.joiners.filter((t) => !met.includes(t)))];
  const first = limitedWars(view)?.first_target;
  const sooner = !brief && first != null && first !== b.team ? ` ${first === view.team ? 'You are near victory and take' : `${upperFirst(headNameIfMet(view, first))} ${pluralName(headNameIfMet(view, first)) ? 'are near victory and take' : 'is near victory and takes'}`} priority as a coalition target.` : '';
  const risk = b.after < b.target ? `At ${pointsText(b.target)}, neighbours may unite against ${them}.`
    : names.length ? `Neighbours in reach may unite against ${them}: ${list(names)}.${b.others ? ' Others may be in reach too.' : ''}${sooner}`
    : b.others ? `Neighbours in reach may unite against ${them}, but you can’t see who is.${sooner}` : `No known neighbour can join against ${them} now.`;
  return `${whose}: ${total}. ${why && `${why} `}${risk}`;
}

/** The coalition risk on the peace table: a team's points when these terms take effect, in tenths rounded down, so that 12 always
 *  means the line is crossed. The payment takes the last tenth, or the cities without one: the parts add up to the total. */
export interface Risk { team: TeamId; now: number; cities: number; payment: number; total: number; line: number; over: boolean; /** Some points are forgotten before these terms take effect. */ fades: boolean; backlash: Backlash }
export function riskOf(view: PlayerView, front: WarFront, team: TeamId, b: Backlash | undefined, when: 'at_signing' | 'at_answer'): Risk {
  const target = limitedWars(view)?.target ?? 0, then = pointsThen(view, team, when), tenths = (n: number) => Math.floor(n / 10);
  const all: Backlash = b ?? { team, before: conquestPoints(view, team), after: then, target, joiners: (team === view.team ? front.joiners : front.enemy_joiners) ?? [],
    cities: 0, payment: 0, position: positionOf(limitedWars(view)?.standings ?? [], team) };
  const now = tenths(then), total = tenths(all.after), cities = all.payment ? tenths(weighed(all.cities, all.position.weight)) : total - now;
  return { team, now, cities, payment: total - now - cities, total, line: tenths(target), over: all.after >= target, fades: then < all.before, backlash: all };
}
/** Who may unite, three names or two and a count: "The Mongols, the Celts and 2 others may unite against you." */
export function uniteText(view: PlayerView, b: Backlash): string {
  const them = b.team === view.team ? 'you' : their(view, b.team), names = headNamesIfMet(view, b.joiners, 'you');
  if (!names.length) return `No known neighbour can join against ${them} now.`;
  return `${upperFirst(list(names.length > 3 ? [...names.slice(0, 2), `${names.length - 2} others`] : names))} may unite against ${them}.`;
}
/** Everything behind the figure, for its hover: each cost before the weight, the comparisons, when points expire and what stands in a joiner's way.
 *  How a team compares with those it knows is for its own eyes. */
export function riskDetails(view: PlayerView, r: Risk): string[] {
  const b = r.backlash, limited = limitedWars(view);
  if (b.team !== view.team) return [backlashText(view, b)];
  const earned = limited?.conquests?.find((c) => c.team === view.team)?.earned ?? [];
  const costs = [b.cities && `${pointsText(b.cities)} for cities`, b.payment && `${pointsText(b.payment)} for the payment`].filter(Boolean).join(' and ');
  return [
    ...(costs ? [`Before your position counts, this deal is ${costs}.`] : []), positionParts(b.position),
    ...earned.map((c) => `${pointsText(c.points)} of your points ${c.points === 100 ? 'is' : 'are'} forgotten on turn ${c.turn + (limited?.memory ?? 0)}.`),
    backlashText(view, b),
  ];
}

/** Every city an offer names, as the table lists it. Core lists in `front` only the cities the viewer may ask for, so a free
 *  city they ask you for is here alone; it counts double, as every unoccupied one does. */
export function offerClaims(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to'>): ClaimView[] {
  const front = warFront(view, p.from === view.team ? p.to : p.from);
  return (p.settlement?.claims ?? []).map((c) => front?.cities?.find((x) => x.city === c.city) ?? { ...c, name: view.cities.find((x) => x.id === c.city)?.name ?? 'A city', points: 2 * CITY_POINTS });
}
/** What signing an offer does to each side's conquest points. */
export function offerBacklash(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to' | 'proposer'>): Backlash[] {
  const front = warFront(view, p.from === view.team ? p.to : p.from), s = p.settlement;
  return front && s ? forecast(view, front, { cities: s.cities, claims: offerClaims(view, p), proposer: p.proposer }, 'at_signing', s.concession) : [];
}

/** What is paid once, and what is paid each turn. */
const lumpSum = (c: Concession) => !!(c.gold || (c.resource && c.at_once)), eachTurn = (c: Concession) => !!(c.gold_per_turn || (c.resource && !c.at_once));
/** "521 Gold and 20 Niter", "5 Gold and 3 Iron a turn for 30 turns", "200 Gold at once and 3 Iron a turn for 30 turns". */
export function concessionText(c: Concession): string {
  const goods = c.resource ? `${thousands(c.resource.amount)} ${RESOURCE_INFO[c.resource.resource].name}` : '', join = (...parts: string[]) => parts.filter(Boolean).join(' and ');
  const once = join(c.gold ? `${thousands(c.gold)} Gold` : '', c.at_once ? goods : ''), each = join(c.gold_per_turn ? `${c.gold_per_turn} Gold` : '', c.at_once ? '' : goods);
  return join(once && each ? `${once} at once` : once, each && `${each} a turn for ${CONCESSION_TURNS} turns`);
}
/** Who pays it, as the viewer's gain or cost. */
export function concessionTerm(view: PlayerView, c: Concession, imposed = false): ForYou {
  const most = imposed && lumpSum(c) ? 'up to ' : '';
  const text = `${most}${concessionText(c)}`, cut = eachTurn(c) ? ' War between the two sides ends it.' : '';
  if (c.payer === view.me) return { tone: 'cost', text: `You pay ${text}.${cut}` };
  if (c.recipient === view.me) return { tone: 'gain', text: `They pay you ${text}.${cut}` };
  const name = (id: PlayerId) => withThe(empireOfPlayer(view, id));
  return { tone: ours(view, c.payer) ? 'cost' : ours(view, c.recipient) ? 'gain' : 'note', text: `${upperFirst(name(c.payer))} ${verbFor(empireOfPlayer(view, c.payer), 'pay')} ${name(c.recipient)} ${text}.${cut}` };
}

/** Their Peace offer in one sentence, a cost and what it brings: "You pay 521 Gold and 20 Niter to get Memphis back." A payment
 *  is always in it, with who pays; the rows below say what happens to each city. Empty when the offer only ends the War. */
export function dealText(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to'>): string {
  const s = p.settlement, claims = offerClaims(view, p), pay = s?.concession, mine = !!pay && ours(view, pay.payer);
  const named = (cs: ClaimView[]) => cs.length && (cs.length > 3 ? `${cs.length} cities` : list(cs.map((c) => c.name)));
  const cities = (my: boolean, held: boolean, taken: boolean) => claims.filter((c) => ours(view, c.legal) === my && (c.holder !== c.legal) === held && s!.cities.includes(c.city) === taken);
  const who = (id: PlayerId) => withThe(empireOfPlayer(view, id)), pays = (c: Concession) => `${who(c.payer)} ${verbFor(empireOfPlayer(view, c.payer), 'pay')} ${who(c.recipient)} ${concessionText(c)}`;
  const up = named(cities(true, false, true)), back = named(cities(false, true, false)), kept = named(cities(true, true, true));
  const cost = mine ? (pay.payer === view.me ? `You pay ${concessionText(pay)}${up ? ` and give up ${up}` : ''}` : upperFirst(pays(pay))) : up ? `You give up ${up}` : back ? `You give back ${back}` : '';
  const home = cities(true, true, false), owners = [...new Set(home.map((c) => c.legal))], own = owners.length === 1 && owners[0] === (mine ? pay.payer : view.me);
  const got = named(cities(false, false, true)), held = named(cities(false, true, true)), paid = pay?.recipient === view.me ? concessionText(pay) : '';
  // What you get, and what happens when it goes to someone else.
  const city = own ? `get ${named(home)} back` : !home.length && got ? `get ${got}` : !home.length && held ? `keep ${held}` : '';
  const gain = city ? `${city}${paid && ` and receive ${paid}`}` : paid && `get ${paid}`;
  const rest = [
    !city && home.length ? `${named(home)} ${home.length === 1 ? 'returns' : 'return'} to ${owners.length === 1 ? (owners[0] === view.me ? 'you' : who(owners[0]!)) : 'your team'}` : '',
    pay && !mine && !paid ? pays(pay) : '', !cost && kept ? `they keep ${kept}` : '',
  ];
  const parts = [cost && gain ? `${cost} to ${gain}` : cost || (gain && `You ${gain}`), ...rest].filter(Boolean);
  return parts.length ? `${upperFirst(parts.length > 2 ? `${parts.slice(0, -1).join(', ')}, and ${parts.at(-1)}` : parts.join(', and '))}.` : '';
}

/** A Peace offer's cities as the viewer's gains and costs. Nothing for an offer without occupied or asked-for cities. */
export function settlementTerms(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to' | 'proposer'>): ForYou[] {
  const s = p.settlement;
  if (!s?.claims.length) return [];
  const name = (id: CityId) => view.cities.find((c) => c.id === id)?.name ?? 'A city';
  const rows: Record<string, { tone: ForYou['tone']; ids: CityId[] }> = {};
  const add = (key: string, tone: ForYou['tone'], id: CityId) => { (rows[key] ??= { tone, ids: [] }).ids.push(id); };
  for (const c of s.claims) {
    const theirs = !ours(view, c.legal), held = c.holder !== c.legal;
    if (s.cities.includes(c.city)) add(held ? (theirs ? 'You keep' : 'They keep') : theirs ? 'You also get' : 'You also give up', theirs ? 'gain' : 'cost', c.city);
    else add(theirs ? 'You give back' : 'You get back', theirs ? 'cost' : 'gain', c.city);
  }
  const out: ForYou[] = Object.entries(rows).map(([verb, { tone, ids }]) => ({ tone, text: `${verb} ${list(ids.map(name))}.` }));
  if (s.concession) out.push(concessionTerm(view, s.concession, s.imposed));
  const other = p.from === view.team ? p.to : p.from;
  const front = warFront(view, other);
  out.push(...fallenLines(view, other, { ...s, proposer: p.proposer }));
  if (front) {
    for (const b of offerBacklash(view, p)) out.push({ tone: b.team === view.team ? 'cost' : 'note', text: backlashText(view, b) });
  }
  return out;
}

/** "turns 24 · units lost 16": where a side's weariness comes from (pillar 5). */
export function wearinessParts(w: Weariness): string {
  const parts = ([['turns', w.turns], ['units lost', w.units], ['cities lost', w.cities]] as const).filter(([, n]) => n > 0).map(([k, n]) => `${k} ${n}`);
  return (parts.join(' · ') || 'none yet') + (w.turns + w.units + w.cities > w.total ? ` · counts up to ${w.total}` : '');
}

/** What counts toward weariness, and the most it can be (core `WEARY_*`). */
const WEARY_TURN = 3, WEARY_UNIT = 4, WEARY_CITY = 15, WEARY_CAP = 150;
/** "12 turns at War, 4 units lost and 1 city lost": the same in the things that happened. */
export const wearinessCauses = (w: Weariness): string => list([
  ...(w.turns ? [`${counted(w.turns / WEARY_TURN, 'turn')} at War`] : []),
  ...(w.units ? [`${counted(w.units / WEARY_UNIT, 'unit')} lost`] : []),
  ...(w.cities ? [`${counted(w.cities / WEARY_CITY, 'city', 'cities')} lost`] : []),
]);
/** The percent the viewer's highest weariness costs now: of city Gold, or for the Inca, who use none, added to what the army
 *  eats (core `inca_army_food_upkeep_total_for`). */
export function wearinessPercent(view: PlayerView): number {
  const limited = limitedWars(view);
  return isNoGoldPlayer(view) ? Math.floor(Math.max(0, ...(limited?.wars ?? []).map((w) => w.mine.total)) / 2) : limited?.gold_percent ?? 0;
}
/** That cost in a sentence, shown beside one War; null when there is none. Only the highest weariness counts, so when another
 *  War sets it, the sentence says so. */
export function wearinessCost(view: PlayerView, front: WarFront): string | null {
  const percent = wearinessPercent(view), food = isNoGoldPlayer(view), here = Math.floor(front.mine.total / 2);
  if (percent <= 0) return null;
  const cost = food ? `Your army eats ${percent}% more Food` : `Your cities make ${percent}% less Gold`;
  return here >= percent ? `${cost}.` : `${cost} because of another War. This War alone would ${food ? 'add' : 'take'} ${here}%.`;
}
/** The War's place in the Diplomacy panel: how tired each side is, and what it costs you. */
export function warWearinessLine(view: PlayerView, front: WarFront): string {
  const cost = front.mine.total > 0 ? wearinessCost(view, front) : null;
  return `War weariness: you ${front.mine.total}, they ${front.theirs.total}.${cost ? ` ${cost}` : ''}`;
}
/** The warning as your weariness of a War passes 50, 100 or 150: which War, what it costs, why, and what to do. */
export function wearyWarning(view: PlayerView, front: WarFront): { title: string; cost: string | null; why: string; advice: string } {
  return {
    title: `Your war with ${their(view, front.enemy)} is wearing you down`,
    cost: wearinessCost(view, front),
    why: `War weariness ${front.mine.total}: ${wearinessCauses(front.mine)}.`,
    advice: `${front.mine.total >= WEARY_CAP ? 'It is at its most, and stays there' : 'It keeps rising'} until you make Peace. Try to agree terms with them.`,
  };
}

/** You can end the War on your terms, or they on yours; null for any other War. */
export function imposeText(view: PlayerView, front: WarFront): string | null {
  if (front.impose) return 'All their cities are occupied. You can impose Peace: they can’t refuse.';
  if (!front.imposed_on) return null;
  return `${upperFirst(headNameIfMet(view, front.enemy))} may impose Peace this turn. Retake one city to stop it.`;
}
/** The units you can see holding your cities, when one of them must be retaken: "Garrisons: Ostia (Spearman, 30 health)." */
export function garrisonsText(view: PlayerView, front: WarFront): string | null {
  if (!front.imposed_on) return null;
  const held = weakestHeld(view).map(({ city, by }) => `${city.name} (${by ? `${itemName({ kind: 'Unit', unit: by.kind }, view.players.find((p) => p.id === by.owner)?.faction)}, ${by.hp} health` : 'none seen'})`);
  return `Garrisons: ${list(held)}.`;
}
/** Your team's occupied cities with the unit you can see holding each, the easiest to win back first. */
function weakestHeld(view: PlayerView) {
  return view.cities.filter((c) => c.occupied_from != null && ours(view, c.occupied_from)).map((city) => ({
    city, by: view.units.find((u) => u.military && u.owner === city.owner && u.pos.q === city.pos.q && u.pos.r === city.pos.r),
  })).sort((a, b) => (a.by?.hp ?? 999) - (b.by?.hp ?? 999) || a.city.id - b.city.id).slice(0, 3);
}

/** Limited wars: an empire's own lines in the Diplomacy panel: its War with you, and the conquests its neighbours count. */
export function limitedWarLines(view: PlayerView, team: TeamId): string[] {
  const limited = limitedWars(view);
  if (!limited) return [];
  const front = warFront(view, team), points = conquestPoints(view, team);
  return [
    ...(front ? [imposeText(view, front), garrisonsText(view, front), warWearinessLine(view, front)].filter((l) => l !== null) : []),
    ...(points > 0 ? [`Conquest points from the last ${limited.memory} turns: ${pointsText(points)}. At ${pointsText(limited.target)}, neighbours may unite against them.`] : []),
  ];
}

/** Who a city belongs to while another army holds it: "Occupied: belongs to France until Peace". */
export function occupiedLine(view: PlayerView, city: Pick<CityView, 'occupied_from' | 'owner'>): string | null {
  if (city.occupied_from == null) return null;
  const owner = city.occupied_from === view.me ? 'you' : headNameIfMet(view, teamOf(view, city.occupied_from) ?? -1);
  return `Occupied. It belongs to ${owner} until Peace settles it, and pays nobody.`;
}

/** Your cities when armies occupy every one of them: you are still in the game, but Peace may end it for you. Capital first. */
export function lastCitiesOccupied(view: PlayerView): CityView[] {
  if (view.players.find((p) => p.id === view.me)?.alive === false || view.cities.some((c) => c.owner === view.me && !isOccupied(c))) return [];
  return view.cities.filter((c) => c.occupied_from === view.me).sort((a, b) => Number(!!b.original_capital) - Number(!!a.original_capital) || a.id - b.id);
}
/** What the warning in This Turn says about them: what can end your game, what can save it, and the city its button goes to. */
export function lastCityWarning(view: PlayerView, held: readonly CityView[]): { title: string; danger: string; hope: string; city: CityView } {
  const one = held.length === 1, what = one ? held[0].name : 'your cities';
  const taker = held.find((c) => warFront(view, teamOf(view, c.owner) ?? -1)?.imposed_on) ?? held[0];
  const team = teamOf(view, taker.owner) ?? -1, who = upperFirst(headNameIfMet(view, team));
  const now = !!warFront(view, team)?.imposed_on;
  // They can keep only what they hold: another empire's army in a second city leaves you that one.
  const theirs = held.filter((c) => teamOf(view, c.owner) === team), all = theirs.length === held.length;
  return {
    title: one ? 'Your last city is occupied' : 'All your cities are occupied',
    danger: now ? `${who} may impose Peace this turn and keep ${all ? what : list(theirs.map((c) => c.name))}. ${all ? 'You would be out of the game.' : 'You are out of the game once Peace takes your last city.'}` : `If Peace takes ${what}, you are out of the game.`,
    hope: now ? `To stop that this turn, retake ${one ? 'it' : 'one'}, have an ally retake ${one ? 'it' : 'one'}, or found a city.`
      : `You stay in if you found a city or get ${one ? 'it' : 'one'} back before or at Peace.`,
    city: taker,
  };
}

/** A queued settlement in a line: what it does to the occupied cities. */
/** The payment in a queued Peace: "200 Gold at once and 3 Iron a turn for 30 turns from Germany". */
export const paidText = (view: PlayerView, c: Concession, imposed = false) =>
  `${imposed && lumpSum(c) ? 'up to ' : ''}${concessionText(c)} from ${c.payer === view.me ? 'you' : withThe(empireOfPlayer(view, c.payer))}`;
export const settledCount = (n: number) => (n === 0 ? 'no city changes hands' : `${n === 1 ? '1 city changes' : `${n} cities change`} hands`);
