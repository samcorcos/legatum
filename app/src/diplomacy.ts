import { empireOfPlayer, empireTitle } from './empires';
import { possessiveName, verbFor } from './plural';
import { withThe } from './resources';
import { isBarbarian } from './barbarians';
import type { DiplomaticAction, Order, OrderError, PlayerView, TeamId, WarCall, TreatyKind, Hex, Event, UnitKind, UnitView } from './types';
import { hexAt, hexEq, neighbors, tileIndex } from './hex';
import { unitTileMoveCost } from './data';
import { bordersOpen } from './deals';

export function teamName(view: PlayerView, team: TeamId): string {
  return empireTitle(view, team);
}

/** Whom `team` is dealing with in the pairwise proposal (core `counterparty`). */
export function proposalCounterparty(_view: Pick<PlayerView, 'diplomacy'>, p: { kind?: TreatyKind | null; from: TeamId; to: TeamId }, team: TeamId): TeamId {
  return team === p.from ? p.to : p.from;
}
/** Calls to arms waiting for this team's answer (core `DiplomacyView::calls`). */
export function incomingCalls(view: Pick<PlayerView, 'diplomacy'>) {
  return view.diplomacy?.calls ?? [];
}
/** Offers waiting for this team's answer. */
export function incomingOffers(view: PlayerView) {
  return view.diplomacy?.proposals.filter((p) => p.needs ? p.needs.includes(view.team) : p.to === view.team) ?? [];
}

export function diplomaticCost(view: Pick<PlayerView, 'diplomacy'>, order: Order): number | null {
  return view.diplomacy?.actions?.find((a) => Object.entries(order).filter(([key])=>key!=='explanation').every(([key, value]) =>
    (a.order as unknown as Record<string, unknown>)[key] === value))?.cost ?? null;
}

/** Team IDs and player IDs differ in team games. Public does not mean personal. */
export function diplomaticTeams(event: Event): TeamId[] {
  if ('relation' in event) return [event.relation.a, event.relation.b];
  if ('proposal' in event && typeof event.proposal === 'object') return event.proposal.required_teams?.length
    ? event.proposal.required_teams : [event.proposal.from, event.proposal.to];
  if ('call' in event) return [event.call.ally, event.call.team];
  switch (event.type) {
    case 'TreatyEnded':
    case 'BordersOpened':
    case 'BordersClosed': return [event.a, event.b];
    case 'WarWearied': return [event.team, event.enemy];
    case 'TreatyBreached': return [event.by, event.with];
    case 'AllianceBetrayed': return [event.betrayal.by, event.betrayal.against];
    case 'Coalition': return event.team === undefined ? [event.target] : [event.team, event.target];
    case 'OrderSuperseded': return [event.decision.team];
    default: return [];
  }
}
export function relationWith(view: PlayerView, team: TeamId, from = view.team) {
  return view.diplomacy?.relations.find((r) => (r.a === from && r.b === team) || (r.b === from && r.a === team));
}
/** War, Peace or Alliance with a unit or city owner, for the relation badge; null for your own team. Barbarians read as War. */
export function relationKindOf(view: PlayerView, owner: number): 'War' | 'Peace' | 'Alliance' | null {
  if (isBarbarian(owner)) return 'War';
  const team = view.players.find((p) => p.id === owner)?.team;
  if (team === undefined || team === view.team) return null;
  if (atWar(view, owner)) return 'War';
  return relationWith(view, team)?.state === 'Alliance' ? 'Alliance' : 'Peace';
}
export function atWar(view: PlayerView, owner: number, attacker = view.me): boolean {
  // Barbarians are always hostile: no relation, no Declare War step.
  if (attacker === owner) return false;
  if (isBarbarian(owner) || isBarbarian(attacker)) return true;
  const from = (attacker === view.me ? view.team : undefined) ?? view.players.find((p) => p.id === attacker)?.team;
  const team = view.players.find((p) => p.id === owner)?.team;
  if (from === undefined || team === undefined || team === from) return false;
  return !view.diplomacy || view.diplomacy.legacy || relationWith(view, team, from)?.state === 'War';
}
/**
 * Barbarians never attack the Celts (core `rules::barbarians::spares`, `PlayerView::barbarians_spare_me`):
 * a public rule, true when the viewer is the Celts.
 */
export function barbariansSpareMe(view: Pick<PlayerView, 'me' | 'players'>): boolean {
  return view.players.find((p) => p.id === view.me)?.faction === 'Celts';
}

/**
 * Whether `owner` is a threat to the viewer (core `rules::is_threat`): at War, except barbarians when they spare the
 * viewer. Warnings, alerts, wake-ups and danger marks ask this; orders that attack ask `atWar`, because the Celts may
 * still fight barbarians when they choose to.
 */
export function isThreat(view: PlayerView, owner: number): boolean {
  return atWar(view, owner) && !(isBarbarian(owner) && barbariansSpareMe(view));
}

/**
 * A unit or city of another team at Peace at a hex (military units first). A move never attacks
 * it: attacking needs a War declaration first (playtest G2). In a city only its owner's side counts: another empire's
 * guard gives way (`guardGivesWay`), so War on that empire is never what the move needs (#4590).
 */
export function peacefulAt(v: PlayerView, h: Hex): { kind: 'unit' | 'city'; owner: number; team: TeamId; id: number } | null {
  const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
  const peaceful = (owner: number) => { const t = teamOf(owner); return t !== undefined && t !== v.team && !atWar(v, owner); };
  const c = v.cities.find((c) => hexEq(c.pos, h));
  if (c && !peaceful(c.owner)) return null;
  const units = v.units.filter((u) => hexEq(u.pos, h) && peaceful(u.owner) && (!c || teamOf(u.owner) === teamOf(c.owner))).sort((a, b) => Number(b.military) - Number(a.military));
  const u = units[0];
  if (u) return { kind: 'unit', owner: u.owner, team: teamOf(u.owner)!, id: u.id };
  if (c) return { kind: 'city', owner: c.owner, team: teamOf(c.owner)!, id: c.id };
  return null;
}

/** The ally's city at a hex (never a teammate's). Allied units pass through it and can't stop there. */
export function allyCityAt(v: PlayerView, h: Hex) {
  return v.cities.find((c) => hexEq(c.pos, h) && relationWith(v, v.players.find((p) => p.id === c.owner)?.team ?? -1)?.state === 'Alliance') ?? null;
}

/** Why a move can't end in the ally's city at a hex (core `units.rs::allied_city_destination`). Attacking an ally stays a choice made in Diplomacy. */
export function allyCityRefusal(v: PlayerView, h: Hex): string | null {
  const city = allyCityAt(v, h);
  return city && `Allied units can pass through ${city.name} but can't stop there.`;
}

/**
 * A military unit or city of another team at Peace (or under a treaty) that a ranged attack could
 * hit once War is declared. Lone civilians can't be shot, so they never prompt a declaration.
 */
export function peacefulRangedAt(v: PlayerView, h: Hex): { kind: 'unit' | 'city'; owner: number; team: TeamId; id: number } | null {
  const target = peacefulAt(v, h);
  if (!target) return null;
  if (target.kind === 'city' || v.units.find((u) => u.id === target.id)?.military) return target;
  const c = v.cities.find((c) => hexEq(c.pos, h) && c.owner === target.owner);
  return c ? { kind: 'city', owner: c.owner, team: target.team, id: c.id } : null;
}

/** Own team, War, an Alliance (passage), or Open Borders (deals). */
export function canEnter(view: PlayerView, _kind: UnitKind, owner: number | null, city = false): boolean {
  const team = owner === null ? undefined : view.players.find((p) => p.id === owner)?.team;
  const allied = team !== undefined && relationWith(view, team)?.state === 'Alliance';
  if (city && team !== undefined && team !== view.team && !atWar(view, owner!)) return false;
  return owner === null || team === view.team || atWar(view, owner)
    || allied || (team !== undefined && bordersOpen(view, team));
}

/** The owner whose land this unit must still leave after this turn's declarations. */
export function closedLandOwner(view: PlayerView, u: UnitView): number | null {
  if (!u.exit_path) return null;
  const owner = view.tiles[tileIndex(u.pos, view.width, view.height)].owner;
  return canEnter(view, u.kind, owner) ? null : owner;
}

/** The engine's default walk for a unit without an order or continuing march. */
export function automaticExit(view: PlayerView, u: UnitView): Hex[] | undefined {
  return u.owner === view.me && !u.goto && u.exit_path?.length && closedLandOwner(view, u) != null
    ? u.exit_path : undefined;
}

/**
 * Another empire's guard in the city at `at` does not stop your soldiers (core `occupation::make_way`): it steps aside
 * for an enemy of the city it isn't at War with, and changes places with the city's own side.
 */
export function guardGivesWay(view: PlayerView, at: Hex): boolean {
  return (view.cities ?? []).some((c) => hexEq(c.pos, at)
    && (atWar(view, c.owner) || view.players.find((p) => p.id === c.owner)?.team === view.team));
}
export function neutralBlocker(view: PlayerView, at: Hex): boolean {
  return (view.units ?? []).some((u) => hexEq(u.pos, at)
    && view.players.find((p) => p.id === u.owner)?.team !== view.team
    && relationWith(view, view.players.find((p) => p.id === u.owner)?.team ?? -1)?.state !== 'Alliance'
    && !atWar(view, u.owner)) && !guardGivesWay(view, at);
}
function answeredCall(view: PlayerView, order: Order) {
  return order.type === 'RespondToProposal' ? incomingCalls(view).find((c) => c.id === order.proposal) : undefined;
}

/** Calls have one reply each, independent of ordinary orders to either the ally or the target. */
export function diplomacySlot(view: PlayerView, order: Order): TeamId | `call:${number}` | null {
  const call = answeredCall(view, order);
  return call ? `call:${call.id}` : otherTeam(view, order);
}

export function otherTeam(view: PlayerView, order: Order): TeamId | null {
  if (order.type === 'BreakTreaty') return order.with;
  if (order.type === 'DeclareWar') return order.against;
  if (order.type === 'ProposeTreaty' || order.type === 'ProposeSettlement') return order.to;
  if (order.type === 'RespondToProposal' || order.type === 'WithdrawProposal') {
    const call = answeredCall(view, order);
    if (call) return call.ally;
    const p = view.diplomacy.proposals.find((p) => p.id === order.proposal);
    return p ? proposalCounterparty(view, p, view.team) : null;
  }
  return null;
}
/**
 * Teams with a free ordinary diplomacy slot. A one-click bundle (joining a coalition) offers
 * only to these, so it never replaces an offer the player already set with their own terms (`queueDiplomacy` keeps
 * one ordinary order per counterparty).
 */
export function unqueuedTeams(view: PlayerView, orders: Order[], teams: TeamId[]): TeamId[] {
  return teams.filter((t) => !orders.some((o) => diplomacySlot(view, o) === t));
}

/**
 * Orders that end every offer between the two teams when the turn resolves: War and leaving an
 * Alliance each change the relation, and core withdraws the pair's offers then. Closing Open
 * Borders does not change the relation, so it ends no offer.
 */
export const endsOffers = (o: Order) => o.type === 'DeclareWar' || (o.type === 'BreakTreaty' && o.agreement !== 'OpenBorders');

/** Whether `order` also puts you at War with `team`: a defender of the empire it names, or an enemy a new ally is defending against. */
export const bringsWar = (view: PlayerView, order: Order, team: TeamId): boolean =>
  !!view.diplomacy.actions.find((a) => sameDiplomaticAction(a.order, order))?.new_wars?.some((w) => (w.team === team && w.enemy === view.team) || (w.team === view.team && w.enemy === team));

// Exits and declarations resolve before joins. A decline can still be recorded first.
export function endsCall(view: PlayerView, order: Order, call: WarCall): boolean {
  // A declaration on the target's ally brings the target in against you, which voids the call too.
  return order.type === 'DeclareWar' ? order.against === call.ally || order.against === call.target || bringsWar(view, order, call.target)
    : order.type === 'BreakTreaty' && order.agreement !== 'OpenBorders' && order.with === call.ally;
}

/** Plans are in seat order. Only the first order in each ordinary team slot can end a call. */
export function callEnding(view: PlayerView, plans: { order: Order }[], call: WarCall): Order | undefined {
  const slots = plans.map((q) => diplomacySlot(view, q.order));
  for (const team of new Set([call.ally, call.target, ...slots])) {
    const order = plans[slots.indexOf(team)]?.order;
    if (order && endsCall(view, order, call)) return order;
  }
}

/**
 * The queued order (ours or a teammate's) that already settles incoming offer `p`: a reply to it,
 * or a war or exit toward its sender (playtest 8.9.2: declaring War on Switzerland left
 * its Alliance offer as the turn's primary decision, and answering it again cancelled the war).
 */
export function offerSettledBy(view: PlayerView, queued: { order: Order }[], p: { id: number; kind?: TreatyKind | null; from: TeamId; to: TeamId }): Order | undefined {
  return queued.find((q) => q.order.type === 'RespondToProposal' && q.order.proposal === p.id)?.order ?? offerEnding(view, queued, p) ?? counterTo(view, queued, p);
}

/** Your queued counter-offer to incoming offer `p`: an offer to its sender, which replaces theirs. */
export function counterTo(view: PlayerView, queued: { order: Order }[], p: { id: number; kind?: TreatyKind | null; from: TeamId; to: TeamId }): Extract<Order, { type: 'ProposeTreaty' | 'ProposeSettlement' }> | undefined {
  const other = proposalCounterparty(view, p, view.team);
  return queued.map((q) => q.order).find((o): o is Extract<Order, { type: 'ProposeTreaty' | 'ProposeSettlement' }> => (o.type === 'ProposeTreaty' || o.type === 'ProposeSettlement') && o.to === other);
}

/** The queued war or exit toward its sender that ends incoming offer `p`, whatever the reply. */
export function offerEnding(view: PlayerView, queued: { order: Order }[], p: { id: number; kind?: TreatyKind | null; from: TeamId; to: TeamId }): Order | undefined {
  const other = proposalCounterparty(view, p, view.team);
  return queued.find((q) => endsOffers(q.order) && otherTeam(view, q.order) === other)?.order;
}

/** The orders a new diplomatic order to TEAM would keep: `queueDiplomacy` replaces the one already queued to it. */
export const withoutOrdersTo = (view: PlayerView, orders: readonly Order[], team: TeamId | null | undefined): Order[] =>
  team === null || team === undefined ? [...orders] : orders.filter((o) => diplomacySlot(view, o) !== team);

/**
 * Replace only the order in the same team or call slot. Declining an
 * offer from an empire this plan already declares War on (leaves, pays off) changes nothing:
 * that order ends the offer anyway, and the reply must never discard it.
 */
export function queueDiplomacy(orders: Order[], order: Order, view: PlayerView): Order[] {
  const slot = diplomacySlot(view, order);
  if (order.type === 'RespondToProposal' && !order.accept && typeof slot === 'number'
    && orders.some((o) => endsOffers(o) && otherTeam(view, o) === slot)) return orders;
  return [...orders.filter((o) => slot === null || diplomacySlot(view, o) !== slot), order];
}


/** Edge permissions mirror core egress distance, using only the team's known map. */
export function borderSteps(view: PlayerView, kind: UnitKind, from: Hex): (a: Hex, b: Hex) => boolean {
  const index = (h: Hex) => tileIndex(h, view.width, view.height);
  const open = (h: Hex) => index(h) >= 0 && canEnter(view, kind, view.tiles[index(h)].owner);
  if (open(from)) return (_, to) => open(to);
  // A closed city is a wall, not a stepping stone: nobody stops in a foreign city at Peace, so
  // no exit route runs through one (core `path::exit_distances_around`).
  const cityTiles = new Set((view.cities ?? []).map((c) => index(c.pos)));
  const passable = (terrain: PlayerView['tiles'][number]['terrain']) =>
    unitTileMoveCost(view, terrain ?? 'Grassland') !== null;
  // Match PlayerView::known_exits. Aim for unexplored land only if
  // this part of the map has no known way out.
  const distances = (known: boolean) => {
    const dist = new Int32Array(view.tiles.length).fill(0x7fffffff);
    const queue: number[] = [];
    view.tiles.forEach((t, i) => {
      if ((!known || t.explored) && passable(t.terrain) && canEnter(view, kind, t.owner)) {
        dist[i] = 0; queue.push(i);
      }
    });
    for (let head = 0; head < queue.length; head++) {
      const i = queue[head];
      for (const nb of neighbors(hexAt(i, view.width))) {
        const j = index(nb);
        if (j < 0 || (known && !view.tiles[j].explored) || !passable(view.tiles[j].terrain) || cityTiles.has(j) || dist[j] <= dist[i] + 1) continue;
        dist[j] = dist[i] + 1; queue.push(j);
      }
    }
    return dist;
  };
  const dist = distances(true);
  if (dist.some((d, i) => d === 0x7fffffff && view.tiles[i].explored && !cityTiles.has(i)
    && passable(view.tiles[i].terrain) && !canEnter(view, kind, view.tiles[i].owner))) {
    const frontier = distances(false);
    dist.forEach((d, i) => { if (d === 0x7fffffff) dist[i] = frontier[i]; });
  }
  return (a, b) => open(b) || (!open(a) && index(a) >= 0 && index(b) >= 0 && dist[index(b)] < dist[index(a)]);
}

/** Merge this browser's queued diplomatic plans into the same contract online publishes. */
export function withLocalDiplomacy(view: PlayerView, humans: number[], orders: Order[][], errors?: OrderError[][]): PlayerView {
  const local = new Set(humans);
  const queued = view.diplomacy.queued.filter((q) => !local.has(q.player));
  orders.forEach((os, seat) => {
    const player = humans[seat];
    if (player === undefined || !view.players.some((p) => p.id === player && p.team === view.team)) return;
    os.forEach((order, index) => {
      if (otherTeam(view, order) !== null && !errors?.[seat]?.some((e) => e.index === index)) queued.push({ player, order });
    });
  });
  queued.sort((a, b) => a.player - b.player);
  return { ...view, diplomacy: { ...view.diplomacy, queued } };
}
// A teammate's lower-numbered seat can win this call with a decline.
export function willJoin(view: PlayerView, call: WarCall): boolean {
  const plans = view.diplomacy.queued;
  const reply = plans.find(({ order }) => order.type === 'RespondToProposal' && order.proposal === call.id)?.order;
  return reply?.type === 'RespondToProposal' && reply.accept && !callEnding(view, plans, call);
}
/** Another call you already plan to join that brings War with this call's target (the first to resolve). */
export const joinedCall = (forecastView: PlayerView, call: WarCall): WarCall | undefined =>
  incomingCalls(forecastView).filter((c) => c.id !== call.id && willJoin(forecastView, c)
    && (c.target === call.target || bringsWar(forecastView, { type: 'RespondToProposal', proposal: c.id, accept: true }, call.target)))
    .sort((a, b) => a.id - b.id)[0];
/** The teammate who queued `order`, as a sentence names them, or null when it is this seat's own. */
export function plannedByTeammate(forecastView: PlayerView, order: Order | undefined): string | null {
  const plan = forecastView.diplomacy.queued.find((q) => q.order === order);
  return plan && plan.player !== forecastView.me ? withThe(empireOfPlayer(forecastView, plan.player)) : null;
}
/** The teammate who queued the Join on `call`, or null when it is this seat's own. */
export const joinPlannedBy = (forecastView: PlayerView, call: WarCall): string | null =>
  plannedByTeammate(forecastView, forecastView.diplomacy.queued.find(({ order }) => order.type === 'RespondToProposal' && order.proposal === call.id)?.order);
/** Why a Join on `call` would do nothing, in a few words for a list's row, or null when it stands: a plan ends the call first, or an earlier Join brings its war. */
export function joinLapse(forecastView: PlayerView, call: WarCall): string | null {
  const ending = callEnding(forecastView, forecastView.diplomacy.queued, call);
  if (ending) {
    const mate = plannedByTeammate(forecastView, ending);
    if (ending.type === 'BreakTreaty' && mate) return `${mate} ${verbFor(mate, 'leave')} the Alliance first`;
    if (ending.type !== 'DeclareWar' || ending.against === call.ally) return 'your Alliance ends first';
    return mate ? `${mate} ${verbFor(mate, 'declare')} War first` : 'you declare War first';
  }
  const other = joinedCall(forecastView, call);
  if (!other || other.id > call.id) return null;
  const mate = joinPlannedBy(forecastView, other), them = (team: TeamId) => withThe(teamName(forecastView, team));
  // One ally can call you to two wars: then the war it is on tells them apart.
  return `${mate ? `${mate} ${verbFor(mate, 'join')}` : 'you join'} ${possessiveName(them(other.ally))} war${other.ally === call.ally ? ` on ${them(other.target)}` : ''} first`;
}

/** Player-facing name of a proposal kind (a missing kind is a Peace offer). */
export const offerLabel = (p: { kind?: TreatyKind | null }) => treatyLabel(p.kind);
/** Whether an order is an offer, which the other side answers. A Peace you impose is none. */
export const isOffer = (o: Order): boolean => o.type === 'ProposeTreaty' || (o.type === 'ProposeSettlement' && !o.impose);
export const treatyLabel = (kind?: TreatyKind | null) => kind === 'OpenBorders' ? 'Open Borders' : kind ?? 'Peace';
/** Betrayal records still refusing Alliances where `team` broke an alliance. */
export function betrayalsBy(view: PlayerView, team: TeamId) {
  return (view.diplomacy?.betrayals ?? []).filter((b) => b.by === team);
}


export function sameDiplomaticAction(a: Order,b: Order): boolean {
  if(a.type==='RespondToProposal'&&b.type==='RespondToProposal')return a.proposal===b.proposal&&a.accept===b.accept;
  // One offer per pair: the same treaty offered with other Gold is the same action (deals).
  if(a.type==='ProposeTreaty'&&b.type==='ProposeTreaty')return a.to===b.to&&a.kind===b.kind;
  // Limited wars: a Peace naming cities is still the pair's one Peace offer.
  if(a.type==='ProposeSettlement'&&(b.type==='ProposeSettlement'||(b.type==='ProposeTreaty'&&b.kind==='Peace')))return a.to===b.to;
  if(b.type==='ProposeSettlement'&&a.type==='ProposeTreaty'&&a.kind==='Peace')return a.to===b.to;
  return JSON.stringify(a)===JSON.stringify(b);
}

/** Core's `diplomacy::NOT_MET` prefix: an Alliance needs first contact. */
const NOT_MET_PREFIX = "You haven't met this empire yet";

/** Whether a blocked action is blocked only because the empires haven't met. */
export const blockedByContact = (action: DiplomaticAction) => !!action.blocked_reason?.startsWith(NOT_MET_PREFIX);

/** Core's "haven't met" reason with the empire named ("You haven't met India yet: …"). */
export function notMetText(reason: string, empire: string): string {
  return reason.startsWith(NOT_MET_PREFIX) ? `You haven't met ${empire} yet${reason.slice(NOT_MET_PREFIX.length)}` : reason;
}

/** The declaration an attack on `team` needs: the plain one, or a paid breach if a treaty protects them. */
export function warDeclaration(v: PlayerView, team: TeamId): { action: DiplomaticAction } | { blocked: string } {
  const all = (v.diplomacy?.actions ?? []).filter((a) => a.order.type === 'DeclareWar' && a.order.against === team);
  const plain = all.find((a) => a.order.type === 'DeclareWar' && !a.order.breach);
  const breach = all.find((a) => a.order.type === 'DeclareWar' && a.order.breach);
  if (plain && !plain.blocked_reason) return { action: plain };
  if (relationWith(v, team)?.security && breach && !breach.blocked_reason) return { action: breach };
  return { blocked: (relationWith(v, team)?.security ? breach?.blocked_reason : plain?.blocked_reason)
    ?? plain?.blocked_reason ?? breach?.blocked_reason ?? 'War cannot be declared on this team now.' };
}

/** War on `team` is already queued this turn and opens before attacks resolve (a surprise war). */
export function warQueuedNow(v: PlayerView, orders: readonly Order[], team: TeamId): boolean {
  const war = warDeclaration(v, team);
  return 'action' in war && war.action.effective_turn === v.turn
    && orders.some((o) => o.type === 'DeclareWar' && o.against === team);
}

/** War on `team` is queued but starts only next turn (a declaration on an ally): no attack on them this turn. `orders`: the accepted ones, since leaving an Alliance early costs Gold you may lack. */
export function warQueuedLater(v: PlayerView, orders: readonly Order[], team: TeamId): boolean {
  return orders.some((o) => o.type === 'DeclareWar' && o.against === team) && !warQueuedNow(v, orders, team);
}

/**
 * The teams this turn's queued War declarations put at War before the attacks resolve (#2099): each surprise war's
 * target and the allies who defend it at once (`DiplomaticAction.new_wars`). Battle forecasts project these, so the
 * preview appears on the turn War is declared (core `forecast::project_wars_on_view`).
 */
export function queuedWarTeams(v: PlayerView, orders: readonly Order[]): TeamId[] {
  const out: TeamId[] = [];
  for (const o of orders) {
    if (o.type !== 'DeclareWar' || out.includes(o.against) || !warQueuedNow(v, orders, o.against)) continue;
    const war = warDeclaration(v, o.against);
    out.push(o.against);
    if ('action' in war) {
      for (const w of war.action.new_wars ?? []) if (w.enemy === v.team && !out.includes(w.team)) out.push(w.team);
    }
  }
  return out;
}

// The engine's city-fire cache is keyed by view. A new move doesn't change the wars.
const warViews = new WeakMap<PlayerView, Map<string, PlayerView>>();

/** `v` with the queued surprise wars on `teams` in force, for the battle preview's hostility checks (`atWar`). Marked `queued`: it names nobody. */
export function withQueuedWars(v: PlayerView, teams: readonly TeamId[]): PlayerView {
  if (teams.length === 0 || !v.diplomacy) return v;
  const key = [...new Set(teams)].sort().join(',');
  let cache = warViews.get(v);
  if (!cache) warViews.set(v, cache = new Map());
  const hit = cache.get(key);
  if (hit) return hit;
  const relations = v.diplomacy.relations.map((r) => {
    const other = r.a === v.team ? r.b : r.b === v.team ? r.a : null;
    return other !== null && teams.includes(other) && r.state === 'Peace' && v.turn >= r.guarantee_until ? { ...r, state: 'War' as const, queued: true as const } : r;
  });
  const projected = relations.every((r, i) => r === v.diplomacy.relations[i]) ? v : { ...v, diplomacy: { ...v.diplomacy, relations } };
  // A declaration can open land that grew around a unit. Keep the original exit
  // in the standing view so cancelling the declaration restores it.
  if (projected !== v && v.units?.some((u) => u.exit_path)) {
    projected.units = v.units.map((u) => u.exit_path && closedLandOwner(projected, u) == null ? { ...u, exit_path: undefined } : u);
  }
  cache.set(key, projected);
  return projected;
}
