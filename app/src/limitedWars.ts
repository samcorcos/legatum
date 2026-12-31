// Limited wars (core `limited_wars`): what a Peace settles, in words. Shared by the
// peace table and every surface that reads an offer. Pure: the browser tests import it without a bundler.
import type { ForYou } from './diplomacyTerms';
import { relationWith, treatyLabel } from './diplomacy';
import { itemName } from './data';
import { empireMembers, empireOfPlayer, empireTitle, headNameIfMet, headNamesIfMet, unmetTeam } from './empires';
import { pluralName, possessiveName, upperFirst, verbFor } from './plural';
import { withThe } from './resources';
import { RESOURCE_INFO } from './resources';
import { pointsText, positionOf, positionParts, standingsAfter, weighed, weightReason } from './position';
import type { CityId, CityView, ClaimView, Concession, DiplomaticAction, LimitedWarsView, Order, PeaceProposal, PlayerId, PlayerView, Position, TeamId, WarFront, Weariness } from './types';

export const limitedWars = (view: PlayerView): LimitedWarsView | undefined => view.diplomacy?.limited;
export const warFront = (view: PlayerView, enemy: TeamId): WarFront | undefined => limitedWars(view)?.wars?.find((w) => w.enemy === enemy);
/** You can end the War with `team` on your terms: they have no free city. */
export const canImpose = (view: PlayerView, team: TeamId): boolean => !!warFront(view, team)?.impose;
/** The action as you may use it now: what stops a Peace offer (an open one, the War's last turn) doesn't stop an imposed Peace. */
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

/** The usual conquest points of a payment (core `concessions::points`). */
export function paymentPoints(c: Concession | null | undefined): number {
  const gold = c?.gold ?? 0, amount = c?.resource?.amount ?? 0;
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

/** What else this turn's end is known to change hands: your cities that burn down, and the Peaces that come whoever signs. Not those of `fallen`, which is gone. */
function dueNow(view: PlayerView, fallen: PlayerId): { from: PlayerId; to: PlayerId | null; points: number }[] {
  const burnt = view.cities.filter((c) => c.razing && c.occupied_from != null && c.occupied_from !== fallen && c.population <= 1 && ours(view, c.owner));
  const wars = (limitedWars(view)?.wars ?? []).filter((w) => !w.waits && (w.ends_turn ?? w.due_turn ?? Infinity) <= view.turn);
  const kept = wars.flatMap((w) => w.cities ?? []).filter((c) => c.kept && c.holder !== c.legal && c.legal !== fallen && !burnt.some((b) => b.id === c.city));
  return [...burnt.map((c) => ({ from: c.occupied_from!, to: null, points: CITY_POINTS * (c.original_capital ? 2 : 1) })), ...kept.map((c) => ({ from: c.legal, to: c.holder, points: c.points }))];
}

/** What taking Byzantium's capital now does to your conquest points, with your other gains known to come this turn: core weighs a
 *  turn's gains once, together. No Peace is signed with Byzantium, so the attack is where you learn it. */
export function fallBacklash(view: PlayerView, city: CityId): Backlash | null {
  const fall = view.byzantine_capitals?.find((f) => f.capital === city), limited = limitedWars(view);
  if (!fall?.conquests || !limited) return null;
  const due = dueNow(view, fall.player), position = positionOf(standingsAfter(fall.standings ?? [], due), view.team);
  const cities = fall.conquests + due.filter((m) => m.to === null || ours(view, m.to)).reduce((n, m) => n + m.points, 0);
  return { team: view.team, before: conquestPoints(view, view.team), after: pointsThen(view, view.team, 'at_signing') + weighed(cities, position.weight),
    target: limited.target, joiners: fall.joiners ?? [], others: fall.others, cities, payment: 0, position };
}

/** The Peace that ends a War before a raze of `turns` turns is done: how many of those turns still burn. Null when the raze finishes. */
export function razeCutShort(view: PlayerView, city: Pick<CityView, 'occupied_from'>, turns: number): { burns: number; peace: string } | null {
  const enemy = city.occupied_from == null ? undefined : teamOf(view, city.occupied_from);
  const front = enemy === undefined ? undefined : warFront(view, enemy);
  const last = front && !front.waits ? front.ends_turn ?? front.due_turn : null;
  if (!front || last == null || turns <= last - view.turn + 1) return null;
  return { burns: Math.max(0, last - view.turn + 1), peace: front.ends_turn != null ? `Peace comes at the end of turn ${last}` : `If nothing changes, Peace comes by the end of turn ${last}` };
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

/** "200 Gold", "40 Iron at once", "3 Iron a turn for 30 turns", and both joined. */
export function concessionText(c: Concession): string {
  const goods = c.resource && `${c.resource.amount} ${RESOURCE_INFO[c.resource.resource].name} ${c.at_once ? 'at once' : 'a turn for 30 turns'}`;
  return [c.gold ? `${c.gold} Gold` : '', goods || ''].filter(Boolean).join(' and ');
}
/** Who pays it, as the viewer's gain or cost. */
export function concessionTerm(view: PlayerView, c: Concession, imposed = false): ForYou {
  const most = imposed && (c.gold || c.at_once) ? 'up to ' : '';
  const text = `${most}${concessionText(c)}`, cut = c.resource && !c.at_once ? ' War between the two sides ends it.' : '';
  if (c.payer === view.me) return { tone: 'cost', text: `You pay ${text}.${cut}` };
  if (c.recipient === view.me) return { tone: 'gain', text: `They pay you ${text}.${cut}` };
  const name = (id: PlayerId) => withThe(empireOfPlayer(view, id));
  return { tone: ours(view, c.payer) ? 'cost' : ours(view, c.recipient) ? 'gain' : 'note', text: `${upperFirst(name(c.payer))} ${verbFor(empireOfPlayer(view, c.payer), 'pay')} ${name(c.recipient)} ${text}.${cut}` };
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
    // Near a War's end their open offer still counts unsigned, so declining it can cost more than waiting.
    const waived = (front.cities ?? []).filter((c) => c.waived && !ours(view, c.holder));
    if (p.to === view.team && waived.length > 0) out.push({ tone: 'note', text: `Decline and they keep ${list(waived.map((c) => c.name))}. Leave it open and ${waived.length === 1 ? 'it goes' : 'they go'} home.` });
  }
  return out;
}

/** "40 of 100: 8 turns 24, 4 units lost 16": where a side's weariness comes from (pillar 5). */
export function wearinessParts(w: Weariness): string {
  if (w.overrun) return 'every city is occupied';
  const parts = ([['turns', w.turns], ['units lost', w.units], ['cities lost', w.cities]] as const).filter(([, n]) => n > 0).map(([k, n]) => `${k} ${n}`);
  return parts.join(' · ') || 'none yet';
}

/** Whether a city's holder keeps it if the War's own end comes unsigned: now, or with a `draft` of yours open. */
const staysWith = (view: PlayerView, draft: readonly CityId[] | undefined, pays: boolean) => (c: ClaimView) =>
  (draft ? !!(c.kept || c.waived) && (pays || !ours(view, c.holder) || draft.includes(c.city)) : !!c.kept);
/** An offer sent now can still be open when a War with no longer than this to go ends. */
const ANSWER_TURNS = 3;
/** The same in one short sentence, for the line under the peace table's title. */
export function noDealLine(view: PlayerView, front: WarFront, draft?: readonly CityId[], pays = false): string {
  if (front.waits) return 'Without a deal, the War goes on.';
  const last = front.ends_turn ?? front.due_turn;
  if (last == null) return 'Without a deal, Peace comes two turns after either side reaches 100 weariness.';
  const taken = (front.cities ?? []).filter((c) => c.holder !== c.legal);
  const stays = taken.filter(staysWith(view, last <= view.turn + ANSWER_TURNS ? draft : undefined, pays)).length;
  const what = !taken.length ? 'no city changes hands' : stays === taken.length ? 'each side keeps what it holds'
    : stays ? 'some occupied cities go home' : `${taken.length === 1 ? 'the occupied city goes' : 'every occupied city goes'} home`;
  return `Without a deal, Peace comes ${front.ends_turn == null ? 'by' : 'on'} turn ${last} and ${what}.`;
}

/** What happens if nobody signs, for the war with this enemy. With `draft`, if these cities are offered and nobody signs:
 *  your offer gives back the rest of what you hold, unless a payment comes with it (`pays`), and ends an open offer of theirs. */
export function noDealText(view: PlayerView, front: WarFront, draft?: readonly CityId[], pays = false): string {
  if (front.waits) return 'Peace can’t come by itself while either side holds its victory target.';
  const last = front.ends_turn ?? front.due_turn;
  if (last != null) {
    const stays = staysWith(view, draft, pays);
    const taken = (front.cities ?? []).filter((c) => c.holder !== c.legal);
    const names = (cs: ClaimView[]) => list(cs.map((c) => c.name));
    const mine = taken.filter((c) => stays(c) && ours(view, c.holder)), theirs = taken.filter((c) => stays(c) && !ours(view, c.holder)), home = taken.filter((c) => !stays(c));
    const kept = [mine.length > 0 && `you keep ${names(mine)}`, theirs.length > 0 && `they keep ${names(theirs)}`].filter(Boolean).join('; ');
    const back = home.length > 0 ? `${names(home)} ${home.length === 1 ? 'goes' : 'go'} home` : '';
    const [first, then] = kept ? [kept, back] : [back || 'no city changes hands', ''];
    return `Peace comes ${front.ends_turn == null ? 'by' : 'at'} the end of turn ${last}: ${first}.${then ? ` ${then}.` : ''}`;
  }
  const most = Math.max(front.mine.total, front.theirs.total);
  const returns = !!draft && !pays && (front.cities ?? []).some((c) => c.holder !== c.legal && ours(view, c.holder) && !draft.includes(c.city));
  // The Diplomacy panel lists both sides' weariness just above this line.
  return `At 100 weariness${draft ? ` on either side (now ${most})` : ''}, Peace comes two turns later. Each side keeps what it occupies${returns ? ', except what its open offer returns' : ''}.`;
}

/** How long `them` can answer a Peace offered now ("the Spartans"): the War's own end moves the usual three turns. */
export function answerWindow(front: WarFront, them: string): string {
  if (front.waits) return front.ends_turn != null ? `${upperFirst(them)} can answer until the War ends.` : USUAL_WINDOW;
  if (front.ends_turn != null) return `${upperFirst(them)} can answer until turn ${front.ends_turn}.`;
  return front.due_turn != null ? `If nothing changes, ${them.replace(/^The /, 'the ')} can answer until turn ${front.due_turn}.` : USUAL_WINDOW;
}
const USUAL_WINDOW = 'They normally have 3 turns to answer.';

/** The War's place in the Diplomacy panel: how tired each side is, and what it costs you. */
export function warWearinessLine(view: PlayerView, front: WarFront): string {
  const gold = limitedWars(view)?.gold_percent ?? 0;
  return `War weariness: you ${front.mine.total}, they ${front.theirs.total} of 100.${gold > 0 && front.mine.total > 0 ? ` Your wars cost ${gold}% of your cities’ Gold.` : ''}`;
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
    ...(front ? [imposeText(view, front), garrisonsText(view, front), warWearinessLine(view, front), noDealText(view, front)].filter((l) => l !== null) : []),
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
/** The payment in a queued Peace: "200 Gold and 3 Iron a turn for 30 turns from Germany". */
export const paidText = (view: PlayerView, c: Concession, imposed = false) =>
  `${imposed && (c.gold || c.at_once) ? 'up to ' : ''}${concessionText(c)} from ${c.payer === view.me ? 'you' : withThe(empireOfPlayer(view, c.payer))}`;
export const settledCount = (n: number) => (n === 0 ? 'no city changes hands' : `${n === 1 ? '1 city changes' : `${n} cities change`} hands`);
