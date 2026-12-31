// Limited wars (core `limited_wars`): what a Peace settles, in words. Shared by the
// peace table and every surface that reads an offer. Pure: the browser tests import it without a bundler.
import type { ForYou } from './diplomacyTerms';
import { capitalFallOf } from './buyCity';
import { relationWith, treatyLabel } from './diplomacy';
import { isNoGoldPlayer, itemName } from './data';
import { empireMembers, empireOfPlayer, empireTitle, headNameIfMet, headNamesIfMet, unmetTeam } from './empires';
import { counted, pluralName, possessiveName, upperFirst, verbFor } from './plural';
import { withThe } from './resources';
import type { CityId, CityView, ClaimView, DiplomaticAction, LimitedWarsView, Order, PeaceProposal, PlayerId, PlayerView, TeamId, WarFront, Weariness } from './types';

export const limitedWars = (view: PlayerView): LimitedWarsView | undefined => view.diplomacy?.limited;
export const warFront = (view: PlayerView, enemy: TeamId): WarFront | undefined => limitedWars(view)?.wars?.find((w) => w.enemy === enemy);
/** You can end the War with `team` on your terms: they have no free city. */
export const canImpose = (view: PlayerView, team: TeamId): boolean => !!warFront(view, team)?.impose;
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

/** "Limited wars": a team's remembered conquest points. */
export const conquestPoints = (view: PlayerView, team: TeamId): number => limitedWars(view)?.conquests?.find((c) => c.team === team)?.points ?? 0;

/** Points still remembered when a Peace takes effect: one signed this turn, or one offered this turn and signed next. */
const pointsThen = (view: PlayerView, team: TeamId, when: 'at_signing' | 'at_answer'): number => limitedWars(view)?.conquests?.find((c) => c.team === team)?.[when] ?? 0;

export interface Backlash { team: TeamId; before: number; after: number; target: number; joiners: TeamId[]; /** Others may be in reach, by cities you have not seen. */ others?: boolean }
/** The terms on a table or in an offer: which cities change owner, and the player who proposes them (they get a city nobody occupies). */
export interface Terms { cities: readonly CityId[]; claims: readonly Pick<ClaimView, 'city' | 'legal' | 'holder'>[]; proposer: PlayerId; imposed?: boolean }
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
 *  can't refuse, or can), it can't be refused, it asks for some of their cities, or it is a plain offer. */
export type PeaceAct = 'annex' | 'surrender' | 'impose' | 'demand' | 'offer';
export function peaceAct(view: PlayerView, from: TeamId, to: TeamId, t: Terms): PeaceAct {
  const out = fallen(view, from === view.team ? to : from, t);
  const members = view.players.filter((p) => p.team === to && p.alive);
  if (members.length > 0 && members.every((p) => out.includes(p.id))) return t.imposed ? 'annex' : 'surrender';
  if (t.imposed) return 'impose';
  return t.claims.some((c) => teamOf(view, c.legal) === to && t.cities.includes(c.city)) ? 'demand' : 'offer';
}
const their = (view: PlayerView, team: TeamId) => withThe(empireTitle(view, team));
/** Our order's or draft's act. */
export const ourAct = (view: PlayerView, o: { to: TeamId; cities: readonly CityId[]; impose?: boolean }): PeaceAct =>
  peaceAct(view, view.team, o.to, { cities: o.cities, claims: warFront(view, o.to)?.cities ?? [], proposer: view.me, imposed: o.impose });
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
/** The same with the empire named, for a title or a list of orders. */
export function actTitle(view: PlayerView, team: TeamId, act: PeaceAct): string {
  switch (act) {
    case 'impose': return `Impose Peace on ${their(view, team)}`;
    case 'demand': return `Demand cities from ${their(view, team)}`;
    case 'offer': return `Offer Peace to ${their(view, team)}`;
    default: return actButton(view, team, act);
  }
}
/** Cities your team occupies in this War: what the peace table opens on when you can impose. */
export const heldFrom = (view: PlayerView, enemy: TeamId): CityId[] =>
  (warFront(view, enemy)?.cities ?? []).filter((c) => c.holder !== c.legal && ours(view, c.holder)).map((c) => c.city);
/** The buttons you may see on a table that imposes: "Impose Peace", or that and "Annex Germany" when you hold all they have. */
export function imposeButtons(view: PlayerView, enemy: TeamId): string {
  const act = ourAct(view, { to: enemy, cities: heldFrom(view, enemy), impose: true });
  return act === 'annex' ? `Impose Peace or ${actButton(view, enemy, act)}` : 'Impose Peace';
}
/** What opens that table from an occupied city. */
export const settleButton = (view: PlayerView, enemy: TeamId): string =>
  (canImpose(view, enemy) ? actButton(view, enemy, ourAct(view, { to: enemy, cities: heldFrom(view, enemy), impose: true })) : 'Settle it at Peace');
/** An offer's act as its sender puts it, for a headline: "Germany demands your surrender". Null for a plain offer. */
export function actHeadline(view: PlayerView, p: Pick<PeaceProposal, 'from' | 'to' | 'proposer' | 'settlement'>): string | null {
  const act = offerAct(view, p), us = p.from === view.team;
  if (act !== 'surrender' && act !== 'demand') return null;
  const who = us ? 'You' : upperFirst(their(view, p.from)), verb = us ? 'demanded' : verbFor(empireTitle(view, p.from), 'demand');
  return act === 'demand' ? `${who} ${verb} cities${us ? ` from ${their(view, p.to)}` : ''}` : `${who} ${verb} ${us ? possessiveName(their(view, p.to)) : 'your'} surrender`;
}
/** An offer that asks for cities, whose it is and what it is: "Germany’s demands", "your demand for Germany’s surrender". Null for a plain offer. */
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
    name: act === 'offer' ? `${treatyLabel(o.type === 'ProposeTreaty' ? o.kind : 'Peace')} ${counter ? 'counter-offer' : 'offer'} to ${their(view, o.to)}` : actTitle(view, o.to, act),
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

/** What the settlement's annexed `cities` do to each side's conquest points: only a side that gains any. */
export function backlash(view: PlayerView, front: WarFront, cities: readonly CityId[], when: 'at_signing' | 'at_answer' = 'at_answer'): Backlash[] {
  const target = limitedWars(view)?.target ?? 0;
  const gained = (us: boolean) => (front.cities ?? []).filter((c) => cities.includes(c.city) && (c.holder === c.legal || ours(view, c.holder)) === us)
    .reduce((n, c) => n + c.points, 0);
  return [
    { team: view.team, add: gained(true), joiners: front.joiners ?? [] },
    { team: front.enemy, add: gained(false), joiners: front.enemy_joiners ?? [] },
  ].filter((b) => b.add > 0).map(({ team, add, joiners }) => {
    return { team, before: conquestPoints(view, team), after: pointsThen(view, team, when) + add, target, joiners };
  });
}

/** What taking Byzantium's capital now does to your conquest points: no Peace is signed, so the attack is where you learn it. */
export function fallBacklash(view: PlayerView, city: CityId): Backlash | null {
  const fall = capitalFallOf(view, city), limited = limitedWars(view);
  if (!fall?.conquests || !limited) return null;
  return { team: view.team, before: conquestPoints(view, view.team), after: pointsThen(view, view.team, 'at_signing') + fall.conquests, target: limited.target, joiners: fall.joiners ?? [], others: fall.others };
}

/** The viewer's most conquest points from the turn the occupied `city` is gone, `turns` from now, while the occupied cities it
 *  razes besides, gone in `others` turns, follow. Points forgotten by then don't count. */
export function razeBacklash(view: PlayerView, city: Pick<CityView, 'occupied_from'>, turns: number, others: readonly number[] = []): Backlash | null {
  const enemy = city.occupied_from == null ? undefined : teamOf(view, city.occupied_from);
  const limited = limitedWars(view);
  if (enemy === undefined || !limited) return null;
  const before = conquestPoints(view, view.team);
  const fades = limited.conquests?.find((c) => c.team === view.team)?.fades ?? [];
  const pointsIn = (n: number) => before - fades.filter(([turn]) => turn <= view.turn + n).reduce((sum, [, points]) => sum + points, 0)
    + 1 + others.filter((o) => o <= n).length;
  const after = Math.max(...[turns, ...others.filter((o) => o > turns)].map(pointsIn));
  return { team: view.team, before, after, target: limited.target, joiners: warFront(view, enemy)?.joiners ?? [] };
}

const inTruce = (view: PlayerView, r: ReturnType<typeof relationWith>): boolean => r?.state === 'Peace' && r.guarantee_until > view.turn + 1;

/** A neighbour who could join, and what stands in its way: "Rome (truce until turn 57)". */
function joinerText(view: PlayerView, joiner: TeamId, target: TeamId): string {
  const name = joiner === view.team ? 'you' : headNameIfMet(view, joiner);
  const r = relationWith(view, target, joiner);
  if (r?.state === 'War') return `${name} (already at War)`;
  return inTruce(view, r) ? `${name} (truce until turn ${r!.guarantee_until})` : name;
}

/** "Your conquests: 1 → 3. Neighbours in reach may unite against you: the Celts and Rome (already at War)."
 *  `brief`, on a card with little room: "Conquests: 1 → 3. Possible coalition: the Celts, Rome and maybe others. Truces may delay it." */
export function backlashText(view: PlayerView, b: Backlash, brief = false): string {
  const mine = b.team === view.team;
  const whose = mine ? 'Your conquests' : `${possessiveName(upperFirst(headNameIfMet(view, b.team)))} conquests`;
  const them = mine ? 'you' : 'them';
  const total = `${whose}: ${b.before} → ${b.after}.`;
  if (brief && b.after >= b.target && b.joiners.length) {
    const truce = b.joiners.some((t) => inTruce(view, relationWith(view, b.team, t)));
    return `${mine ? 'Conquests' : whose}: ${b.before} → ${b.after}. Possible coalition: ${list([...headNamesIfMet(view, b.joiners, 'you'), ...(b.others ? ['maybe others'] : [])])}.${truce ? ' Truces may delay it.' : ''}`;
  }
  const met = b.joiners.filter((t) => !unmetTeam(view, t));
  const names = [...met.map((t) => joinerText(view, t, b.team)), ...headNamesIfMet(view, b.joiners.filter((t) => !met.includes(t)))];
  const first = limitedWars(view)?.first_target;
  const sooner = !brief && first != null && first !== b.team ? ` ${first === view.team ? 'You are near victory and take' : `${upperFirst(headNameIfMet(view, first))} ${pluralName(headNameIfMet(view, first)) ? 'are near victory and take' : 'is near victory and takes'}`} priority as a coalition target.` : '';
  const risk = b.after < b.target ? `Neighbours may unite against ${them} at ${b.target}.`
    : names.length ? `Neighbours in reach may unite against ${them}: ${list(names)}.${b.others ? ' Others may be in reach too.' : ''}${sooner}`
    : b.others ? `Neighbours in reach may unite against ${them}, but you can’t see who is.${sooner}` : `No known neighbour can join against ${them} now.`;
  return `${total} ${risk}`;
}

/** Every city an offer names, as the table lists it. Core lists in `front` only the cities the viewer may ask for, so a free
 *  city they ask you for is here alone; it is worth 2, as every unoccupied one is. */
export function offerClaims(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to'>): ClaimView[] {
  const front = warFront(view, p.from === view.team ? p.to : p.from);
  return (p.settlement?.claims ?? []).map((c) => front?.cities?.find((x) => x.city === c.city) ?? { ...c, name: view.cities.find((x) => x.id === c.city)?.name ?? 'A city', points: 2 });
}
/** What signing an offer does to each side's conquest points. */
export function offerBacklash(view: PlayerView, p: Pick<PeaceProposal, 'settlement' | 'from' | 'to'>): Backlash[] {
  const other = p.from === view.team ? p.to : p.from, front = warFront(view, other), s = p.settlement;
  if (!front || !s) return [];
  const known = offerClaims(view, p);
  // A city asked for goes to the proposer's side (`backlash` reads an unoccupied city as ours to gain).
  const asked = known.filter((c) => c.holder === c.legal && s.cities.includes(c.city)).reduce((n, c) => n + c.points, 0);
  const taken = backlash(view, { ...front, cities: known.filter((c) => c.holder !== c.legal) }, s.cities, 'at_signing');
  return [view.team, other].flatMap((team) => {
    const row = taken.find((b) => b.team === team), extra = team === p.from ? asked : 0;
    if (!row && !extra) return [];
    return [{ team, before: conquestPoints(view, team), after: (row?.after ?? pointsThen(view, team, 'at_signing')) + extra, target: limitedWars(view)?.target ?? 0,
      joiners: (team === view.team ? front.joiners : front.enemy_joiners) ?? [] }];
  });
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
    ...(points > 0 ? [`Conquests in the last ${limited.memory} turns: ${points}. At ${limited.target}, neighbours may unite against them.`] : []),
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
export const settledCount = (n: number) => (n === 0 ? 'no city changes hands' : `${n === 1 ? '1 city changes' : `${n} cities change`} hands`);
