// Big moments that must be impossible to miss (playtest 6: "orange declared war on me ... I only
// just noticed it after several turns"). A war declared on your team takes over the screen before
// the turn report, Civ 6 style; lighter versions cover an ally's war, a treaty broken against you
// and a lost city. Presentation only: every sentence about a rule comes from the turn report's own
// line for the event (format.ts), so the same rule reads the same on every surface.
import { goldTerm } from '../deals';
import { concessionTerm, demandName, offerAct, ours } from '../limitedWars';
import { paymentNote, paymentText } from '../peacePayments';
import { cityChangedHands, cityReturn } from '../cityChanges';
import { itemName, pluralUnit } from '../data';
import { bearing, empireHeadName, empireIfMet, empireMembers, empireOfPlayer, empireTitle, isTeamAlive, unmetTeam } from '../empires';
import { andList, NEAR_VP } from '../rivalWin';
import { contextFromViews, formatEvent, nearRule, victoryNearLine, type HoldCard, type ReportLine } from '../format';
import { distance, hexEq } from '../hex';
import type { Event, Hex, PeaceProposal, PlayerId, PlayerView, SettledCity, TeamId } from '../types';
import { FIGHT_TO_WIN, hasFought } from '../vp';
import { HOLD_TURNS, holdOf, turnsWord } from '../victoryHold';
import { peaceScope } from '../peaceScope';
import { counted, upperFirst } from '../plural';
import { listEmpires, withThe } from '../resources';

type AlarmKind = 'war' | 'warByYou' | 'peaceImposed' | 'peace' | 'peaceDeclined' | 'peaceExpired' | 'alliance' | 'allianceEnded' | 'callJoined' | 'callDeclined' | 'victoryHold' | 'victoryNear' | 'breach' | 'cityLost' | 'allyWar';

/** Whose hold it is, from the viewer's side: their own team, a team they have an Alliance with, or a rival. */
type HoldStance = 'self' | 'ally' | 'rival';
interface HoldInfo {
  stance: HoldStance;
  vp: number;
  target: number;
  needed: number;
  /** Turns held in the current view (1 on the turn it starts); 0 once the hold has ended. */
  held: number;
}

export interface Alarm {
  kind: AlarmKind;
  /** The other empire: who declared, broke the treaty, took the city, or the ally that went to war. */
  team: TeamId;
  /** Every event this alarm stands for (their celebration cards are not shown again). */
  events: number[];
  /** The turn report's line for the main event, for its wording. */
  line: ReportLine;
  /** war: true when no treaty stood between you, so it took effect in the turn it was declared. */
  surprise?: boolean;
  /** war: the first turn of the war. */
  effectiveTurn?: number;
  /** war or breach: the Alliance or deal broken against you, and its report line. */
  broke?: ReportLine;
  /** breach: true when an Alliance was broken; false/absent for a GPT war-default betrayal without an Alliance. */
  allianceBreach?: boolean;
  /** war: true when this empire entered an ally's war on you rather than declaring its own. */
  joined?: boolean;
  /** allyWar: whom your ally is now fighting. */
  enemy?: TeamId;
  /** allyWar: nobody attacked a city of your team this turn, so the alarm can say so. */
  citiesSafe?: boolean;
  /** The viewer's team answered this call; otherwise the pictured team did. */
  actorYou?: boolean;
  /** cityLost: the city taken, and which member of your team held it. */
  city?: { returned?: boolean; name: string; pos: Hex; owner: PlayerId };
  /** cityLost: the VP that went with the city (a held rival capital, a world wonder, a held goal), in one plain line. */
  vpLost?: string;
  /** victoryHold: the team that reached its VP target and how its countdown stands. */
  hold?: HoldInfo;
  /** victoryNear: a team two VP short of its target (`vp` now, `target` to reach), from the viewer's side. */
  near?: { stance: HoldStance; vp: number; target: number; scored: ReportLine[] };
  /** war: the coalition against you launched this turn, or allies joined against the War you declared: the other empires' wars, shown on this one card. */
  coalition?: Alarm[];
  /** peace: the viewer's team imposed it, so nobody signed. */
  dictated?: boolean;
  /** peace, peaceImposed: how the Peace came about, then its terms. */
  terms?: AlarmFact[];
  /** peaceDeclined / peaceExpired: the rejected or unanswered Peace offer's terms. */
  peaceOffer?: { proposalId: number; gold: number; proposer: PlayerId; /** "your demands": what it was, when it asked for cities. */ demands?: string };
}

// Terms imposed on you come first of all, so one Escape can never close them unseen. A team starting its win countdown comes right after a war on you: it decides the game.
const RANK: Record<AlarmKind, number> = {
  peaceImposed: -1, war: 0, victoryHold: 1, victoryNear: 2, allyWar: 3, warByYou: 4, callJoined: 5,
  cityLost: 6, breach: 7, allianceEnded: 8, peace: 9, peaceDeclined: 10, peaceExpired: 11,
  alliance: 12, callDeclined: 13,
};

/** Whether `me`'s team has an Alliance with `team`, in any of these views. */
function alliedWith(views: readonly (PlayerView | null)[], me: TeamId, team: TeamId): boolean {
  return views.some((v) => v?.diplomacy?.relations.some((r) =>
    r.state === 'Alliance' && ((r.a === me && r.b === team) || (r.b === me && r.a === team))));
}

/**
 * The alarm for a team that reached its VP target. From this turn's event (`events` set) the count
 * is at least 1; reopened from a report line it is the live count, 0 once the hold has ended, with the VP they have now.
 */
export function holdAlarm(view: PlayerView, card: HoldCard, line: ReportLine, events: number[] = [], before: PlayerView | null = null): Alarm {
  const live = holdOf(view, card.team);
  const now = events.length ? undefined : view.standings.find((s) => s.team === card.team)?.vp;
  const stance: HoldStance = card.team === view.team ? 'self' : alliedWith([before, view], view.team, card.team) ? 'ally' : 'rival';
  return { kind: 'victoryHold', team: card.team, events, line,
    hold: { stance, vp: live?.vp ?? now ?? card.vp, target: card.target, needed: card.turnsNeeded, held: live?.held ?? (events.length ? 1 : 0) } };
}

/** The VP lines this turn's events scored for a team (its members' VP), for the near-victory card. */
function scoredLines(events: readonly Event[], after: PlayerView, team: TeamId, line: (e: Event) => ReportLine): ReportLine[] {
  const members = new Set(empireMembers(after, team).map((p) => p.id));
  return events.filter((e) => e.type === 'MissionCompleted' && members.has(e.player)).map(line);
}

/** A team that crossed to within two VP of its target this turn, not yet holding it: once per crossing. */
export function nearAlarm(view: PlayerView, card: HoldCard, line: ReportLine, scored: ReportLine[] = [], before: PlayerView | null = null): Alarm {
  const stance: HoldStance = card.team === view.team ? 'self' : alliedWith([before, view], view.team, card.team) ? 'ally' : 'rival';
  return { kind: 'victoryNear', team: card.team, events: [], line, near: { stance, vp: card.vp, target: card.target, scored } };
}

/** The alarms this viewer's (fog-filtered) turn events raise, most serious first. */
/**
 * The VP a lost city took with it, from the turn's own events: a rival capital you held (1 VP), and a mission
 * its holder lost in the same turn. A lost point is told as plainly as a gained one.
 */
export function vpLostWith(events: readonly Event[], city: number, from: PlayerId): string | null {
  const capital = events.some((x) => x.type === 'CapitalLost' && x.capital === city && x.player === from) ? 1 : 0;
  const captures = events.filter((x) => cityChangedHands(x, events) && x.from === from).length;
  // A mission lost in a turn with several captures cannot be placed in one city from the events alone.
  const missions = captures === 1 ? events.reduce((n, x) => n + (x.type === 'MissionLost' && x.player === from ? x.vp : 0), 0) : 0;
  const total = capital + missions;
  if (!total) return null;
  const why = [capital ? 'it was a rival capital you held' : '', missions ? 'its mission scored only while you held it' : ''].filter(Boolean).join(', and ');
  return `You lose ${total} VP: ${why}. Retake the city and the ${total === 1 ? 'point returns' : 'points return'}.`;
}

/** Whether anyone, barbarians included, attacked a city of the viewer's team in these events: its Walls, its people or the unit inside. */
function ownCityAttacked(events: readonly Event[], before: PlayerView | null, after: PlayerView): boolean {
  const ours = (id: PlayerId) => after.players.find((p) => p.id === id)?.team === after.team;
  const cityAt = (h: Hex) => [...(before?.cities ?? []), ...after.cities].some((c) => ours(c.owner) && hexEq(c.pos, h));
  return events.some((e) => {
    switch (e.type) {
      case 'Battle': return ours(e.defender.owner) && (e.defender.kind === 'City' || cityAt(e.at));
      case 'CityCaptured': case 'CityLiberated': return ours(e.from);
      case 'CityRazed': return ours(e.from) && !ours(e.by);
      case 'CityBombarded': case 'CityLooted': case 'WallsBreached': return ours(e.owner);
      default: return false;
    }
  });
}

/** Who has each city this Peace settled, from the viewer's side: "Bern now belongs to the Celts.", "Geneva is yours again." */
function cityFates(rows: readonly SettledCity[], after: PlayerView): AlarmFact[] {
  const groups = new Map<string, { row: SettledCity; names: string[] }>();
  for (const r of rows) {
    const key = `${r.to}:${r.to === r.legal}`;
    groups.set(key, { row: r, names: [...(groups.get(key)?.names ?? []), r.name] });
  }
  return [...groups.values()].map(({ row, names }) => {
    const one = names.length === 1, again = row.to === row.legal ? ' again' : '';
    const whose = row.to === after.me ? `${one ? 'is' : 'are'}${again ? '' : ' now'} yours` : `${again ? '' : 'now '}${one ? 'belongs' : 'belong'} to ${withThe(empireIfMet(after, row.to))}`;
    return { tone: ours(after, row.to) ? 'good' : ours(after, row.legal) ? 'bad' : 'neutral', text: `${andList(names)} ${whose}${again}.` };
  });
}

/** The cities a signed or imposed Peace with `team` settled: as they went home or changed owner, else as the offer named them. */
function settledBy(p: PeaceProposal, team: TeamId, events: readonly Event[], after: PlayerView): SettledCity[] {
  const teamOf = (id: PlayerId) => after.players.find((x) => x.id === id)?.team;
  const rows = events.flatMap((x) => (x.type === 'WarSettled' && x.fallen == null ? [...x.ceded, ...x.returned] : []))
    .filter((r) => [r.legal, r.holder, r.to].every((id) => [after.team, team].includes(teamOf(id) ?? -1)));
  if (rows.length) return rows;
  return (p.settlement?.claims ?? []).map((c) => ({ ...c, name: after.cities.find((x) => x.id === c.city)?.name ?? 'A city',
    to: !p.settlement!.cities.includes(c.city) ? c.legal : c.holder === c.legal ? p.proposer : c.holder }));
}

/** What the losing side pays for the cities handed back: what arrived, for an imposed Peace can ask for more than there is. */
function concessionFacts(p: PeaceProposal, events: readonly Event[], after: PlayerView): AlarmFact[] {
  const c = p.settlement?.concession;
  if (!c) return [];
  const e = events.find((x) => x.type === 'ConcessionDelivered' && x.proposal === p.id);
  const names = { me: after.me, who: (id: PlayerId) => (id === after.me ? 'you' : withThe(empireIfMet(after, id))) };
  const text = e?.type === 'ConcessionDelivered' ? [`${paymentText(e, names)}.`, paymentNote(e, names)].filter(Boolean).join(' ') : concessionTerm(after, c, p.settlement!.imposed).text;
  return [{ tone: ours(after, c.payer) ? 'bad' : ours(after, c.recipient) ? 'good' : 'neutral', text }];
}

/** How a Peace came about and on what terms: nobody should have to guess why a War ended (#4606). */
function peaceTerms(p: PeaceProposal, team: TeamId, events: readonly Event[], before: PlayerView | null, after: PlayerView): AlarmFact[] {
  const imposed = !!p.settlement?.imposed, us = p.from === after.team;
  const act = before ? offerAct(before, p) : 'offer';
  const you = empireMembers(after, after.team).length > 1 ? 'Your team' : 'You';
  const what = act === 'surrender' ? 'demand for surrender' : act === 'demand' ? 'demands' : 'Peace offer';
  const how: AlarmFact = imposed
    ? us ? { tone: 'good', text: 'You imposed this Peace. All their cities were occupied, so they couldn’t refuse.' }
      : { tone: 'bad', strong: true, text: 'All your cities were occupied, so you couldn’t refuse.' }
    : { tone: 'neutral', text: us ? `They accepted your ${what}.` : `${you} accepted their ${what}.` };
  const fates = cityFates(settledBy(p, team, events, after), after);
  const paid = goldTerm(p, before ?? after).map((t): AlarmFact => ({ tone: t.tone === 'gain' ? 'good' : 'bad', text: t.text }));
  // Another empire's army may still hold a city of yours: this Peace doesn't settle that one.
  const still = imposed && !us ? after.cities.filter((c) => c.occupied_from != null && ours(after, c.occupied_from) && ![after.team, team].includes(after.players.find((x) => x.id === c.owner)?.team ?? -1))
    .map((c): AlarmFact => ({ tone: 'bad', text: `${c.name} is still occupied by ${withThe(empireIfMet(after, c.owner))}.` })) : [];
  const terms = [...fates, ...still, ...paid, ...concessionFacts(p, events, after)];
  return [how, ...(terms.length ? terms : [{ tone: 'neutral' as const, text: 'No city changed hands and nothing was paid.' }])];
}

/** Why the viewer's own empire fell, when a Peace took its last city this turn: its Defeat screen says so. */
export function fellAtPeace(view: PlayerView, events: readonly Event[]): string | null {
  const out: string[] = [];
  let dictated = false;
  for (const e of events) {
    if (e.type !== 'ProposalAccepted' || !e.proposal.settlement) continue;
    const p = e.proposal, dictate = !!e.proposal.settlement.imposed, team = p.from === view.team ? p.to : p.to === view.team ? p.from : null;
    if (team === null) continue;
    const lost = settledBy(p, team, events, view).filter((r) => r.legal === view.me && r.to !== view.me);
    if (!lost.length) continue;
    const who = upperFirst(withThe(empireTitle(view, team))), names = andList(lost.map((r) => r.name));
    const imposed = dictate && p.to === view.team;
    dictated ||= imposed;
    out.push(imposed ? `${who} imposed Peace and kept ${names}.`
      : `Your last ${lost.length === 1 ? 'city' : 'cities'}, ${names}, went to ${withThe(empireTitle(view, team))} in the Peace you signed.`);
  }
  if (dictated) out.push('All your cities were occupied, so you couldn’t refuse.');
  return out.join(' ') || null;
}

/** `ordered`: the teams this player declared War on with this turn's own orders. They confirmed it then, so it raises no alarm (#4450). */
export function alarmsForTurn(events: readonly Event[], before: PlayerView | null, after: PlayerView, ordered: readonly TeamId[] = []): Alarm[] {
  const me = after.team;
  if (after.finished || after.players.find((p) => p.id === after.me)?.alive === false) return [];
  const ctx = { ...contextFromViews(before, after), events: [...events] };
  const line = (e: Event) => formatEvent(e, ctx);
  const teamOf = (id: PlayerId) => after.players.find((p) => p.id === id)?.team;
  const out: Alarm[] = [];
  const war = (team: TeamId) => out.find((a) => a.kind === 'war' && a.team === team);
  const joinedOurs: Alarm[] = [];
  events.forEach((e, i) => {
    if (e.type === 'WarDeclared') {
      const r = e.relation;
      const sides = [r.a, r.b];
      if (sides.includes(me) && r.declarers.includes(me)) {
        const other = r.a === me ? r.b : r.a;
        // Both declared at once: theirs is still news. A teammate's declaration, or your coalition's, is news to you too.
        if (r.declarers.includes(other)) out.push({ kind: 'war', team: other, events: [i], line: line(e), surprise: r.effective_turn === ctx.turn, effectiveTurn: r.effective_turn });
        else if (!ordered.includes(other)) out.push({ kind: 'warByYou', team: other, events: [i], line: line(e), surprise: r.effective_turn === ctx.turn, effectiveTurn: r.effective_turn });
      } else if (sides.includes(me)) {
        for (const team of r.declarers) {
          if (war(team)) continue;
          out.push({ kind: 'war', team, events: [i], line: line(e), surprise: r.effective_turn === ctx.turn, effectiveTurn: r.effective_turn });
        }
      }
    } else if (e.type === 'WarJoined') {
      // An ally of the attacked team joined at once, or an ally of the declarer answered its call to arms.
      const r = e.relation, enemy = r.a === e.team ? r.b : r.a;
      if (enemy === me) {
        // An ally of the declarer entered the war on you.
        if (!war(e.team)) {
          const alarm: Alarm = { kind: 'war', team: e.team, events: [i], line: line(e), surprise: r.effective_turn === ctx.turn, effectiveTurn: r.effective_turn, joined: true };
          out.push(alarm);
          if (ordered.includes(e.ally)) joinedOurs.push(alarm);
        }
      } else if (e.team === me && r.declarers.includes(enemy)) {
        // Your ally was attacked, and you defend it at once.
        out.push({ kind: 'allyWar', team: e.ally, enemy, events: [i], line: line(e), citiesSafe: !ownCityAttacked(events, before, after) });
      }
    } else if (e.type === 'PeaceEstablished' && [e.relation.a, e.relation.b].includes(me)) {
      const team = e.relation.a === me ? e.relation.b : e.relation.a;
      // The offer this Peace came from: the one accepted just before it.
      const from = events.findLastIndex((x, n) => n < i && x.type === 'ProposalAccepted' && (x.proposal.kind ?? 'Peace') === 'Peace'
        && [x.proposal.from, x.proposal.to].includes(me) && [x.proposal.from, x.proposal.to].includes(team));
      const cause = events[from];
      const p = cause?.type === 'ProposalAccepted' ? cause.proposal : null;
      const imposed = !!p?.settlement?.imposed && p.to === me;
      out.push({ kind: imposed ? 'peaceImposed' : 'peace', team, events: p ? [from, i] : [i], line: { ...line(imposed ? cause! : e), details: line(e).details },
        effectiveTurn: e.relation.effective_turn, ...(p?.settlement?.imposed && !imposed ? { dictated: true } : {}), ...(p ? { terms: peaceTerms(p, team, events, before, after) } : {}) });
    } else if ((e.type === 'ProposalRejected' || e.type === 'ProposalExpired')
      && (e.proposal.kind ?? 'Peace') === 'Peace' && e.proposal.from === me) {
      const p = e.proposal;
      if (out.some((a) => a.peaceOffer?.proposalId === p.id)) return;
      out.push({
        kind: e.type === 'ProposalRejected' ? 'peaceDeclined' : 'peaceExpired',
        team: p.to,
        events: [i],
        line: line(e),
        effectiveTurn: e.effective_turn,
        peaceOffer: { proposalId: p.id, gold: p.gold ?? 0, proposer: p.proposer, demands: demandName(after, p) ?? undefined },
      });
    } else if (e.type === 'TreatyActivated') {
      const r = e.relation;
      if ([r.a, r.b].includes(me)) out.push({ kind: 'alliance', team: r.a === me ? r.b : r.a, events: [i], line: line(e), effectiveTurn: r.effective_turn });
    } else if (e.type === 'TreatyEnded' && [e.a, e.b].includes(me)) {
      out.push({ kind: 'allianceEnded', team: e.a === me ? e.b : e.a, events: [i], line: line(e), effectiveTurn: e.effective_turn });
    } else if (e.type === 'CallAnswered' && (e.call.team === me || e.call.ally === me)) {
      out.push({ kind: e.joined ? 'callJoined' : 'callDeclined', team: e.call.team === me ? e.call.ally : e.call.team,
        enemy: e.call.target, actorYou: e.call.team === me, events: [i], line: line(e), effectiveTurn: e.effective_turn });
    } else if (e.type === 'VictoryHoldStarted') {
      // Public to every player: the hold itself is the alarm, whoever it belongs to.
      const card = { team: e.team, vp: e.vp, target: e.target, turnsNeeded: e.turns_needed };
      out.push(holdAlarm(after, card, line(e), [i], before));
    } else if (e.type === 'TreatyBreached' && e.with === me) {
      out.push({ kind: 'breach', team: e.by, events: [i], line: line(e), broke: line(e), allianceBreach: true });
    } else if (e.type === 'AllianceBetrayed' && e.betrayal.against === me) {
      // A paid early exit already raised its breach alarm; war on an ally after the protected
      // window or defaulting on active GPT via War raises its own.
      const breach = out.find((a) => a.kind === 'breach' && a.team === e.betrayal.by);
      if (breach) breach.events.push(i);
      else {
        const wasAllied = (before?.diplomacy?.relations ?? []).some((r) =>
          ((r.a === me && r.b === e.betrayal.by) || (r.b === me && r.a === e.betrayal.by)) && r.state === 'Alliance')
          || events.some((ev) => ev.type === 'TreatyEnded' && ((ev.a === me && ev.b === e.betrayal.by) || (ev.b === me && ev.a === e.betrayal.by)));
        out.push({ kind: 'breach', team: e.betrayal.by, events: [i], line: line(e), broke: line(e), allianceBreach: wasAllied });
      }
    } else if (cityChangedHands(e, events)) {
      const outcome = cityReturn(e, events) ?? e;
      const lost = teamOf(e.from) === me && teamOf(outcome.to) !== me;
      const city = [...after.cities, ...(before?.cities ?? [])].find((c) => c.id === e.city);
      const team = teamOf(outcome.to);
      if (lost && city && team !== undefined) {
        const vpLost = vpLostWith(events, e.city, e.from);
        out.push({ kind: 'cityLost', team, events: [i], line: line(outcome), city: { returned: outcome.type === 'CityLiberated', name: city.name, pos: city.pos, owner: e.from }, ...(vpLost ? { vpLost } : {}) });
      }
    }
  });
  // A team that crossed to within two VP of its target; the hold alarm wins on a turn it reaches it. No before view, no crossing.
  if (before) {
    for (const s of after.standings ?? []) {
      const was = before.standings?.find((b) => b.team === s.team);
      if (!was || was.vp >= s.target - NEAR_VP || s.vp < s.target - NEAR_VP || s.vp >= s.target || s.victory_hold) continue;
      const card = { team: s.team, vp: s.vp, target: s.target, turnsNeeded: 0 };
      out.push(nearAlarm(after, card, victoryNearLine(card, ctx), scoredLines(events, after, s.team, line), before));
    }
  }
  // An empire eliminated this turn raises no alarm: nothing is left to act on. Its lines stay in the report.
  out.splice(0, out.length, ...out.filter((a) => isTeamAlive(after, a.team) && (a.enemy === undefined || isTeamAlive(after, a.enemy))));
  // The coalition against you launched: its members' wars are one moment, on one card.
  if (events.some((e) => e.type === 'Coalition' && e.target === me && e.change.kind === 'Launched')) {
    const pact = after.diplomacy?.pact;
    const wars = out.filter((a) => a.kind === 'war' && (!pact || pact.target !== me || pact.members.includes(a.team)));
    const [lead, ...others] = wars;
    if (lead && others.length > 0) {
      lead.coalition = others;
      lead.events.push(...others.flatMap((a) => a.events));
      for (const a of others) out.splice(out.indexOf(a), 1);
    }
  }
  // Everyone who joined against the War you declared is one moment too.
  const [joiner, ...joiners] = joinedOurs.filter((a) => out.includes(a) && !a.coalition);
  if (joiner && joiners.length) {
    joiner.coalition = joiners;
    joiner.events.push(...joiners.flatMap((a) => a.events));
    for (const a of joiners) out.splice(out.indexOf(a), 1);
  }
  // A breach fee and betrayal are one broken-Alliance change. Keep a new War as its own moment.
  for (const breach of out.filter((a) => a.kind === 'breach')) {
    const ended = out.find((a) => a.kind === 'allianceEnded' && a.team === breach.team);
    if (ended) { ended.broke = breach.broke; ended.events.push(...breach.events); out.splice(out.indexOf(breach), 1); }
  }
  return out.sort((a, b) => RANK[a.kind] - RANK[b.kind]);
}

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** "10 VP", "8 of 10" and "· AI 2" never break across lines. */
export const keepWhole = (title: string) => title.replace(/(\d+) VP/g, '$1\u00a0VP').replace(/(\d+) of (\d+)/g, '$1\u00a0of\u00a0$2').replace(/ · AI (\d+)/g, '\u00a0·\u00a0AI\u00a0$1');

/** "The Swiss are 2 VP from victory: 8 of 10". A headline names peoples, always with a plural verb. */
function nearHeadline(view: PlayerView, a: Alarm): string {
  const n = a.near!;
  // Your own team's line and an unmet empire's name nobody, so the report's line already fits.
  if (n.stance === 'self' || unmetTeam(view, a.team)) return a.line.text;
  return `${cap(empireHeadName(view, a.team))} are ${n.target - n.vp} VP from victory: ${n.vp} of ${n.target}`;
}

/** "You have 10 VP", "Your team has 20 VP", "The Swiss have 10 VP"; "reached" once the hold has ended, for the VP are no longer there. */
function holdHeadline(view: PlayerView, a: Alarm): string {
  const h = a.hold!;
  const verb = (plural: boolean) => (h.held === 0 ? 'reached' : plural ? 'have' : 'has');
  if (h.stance === 'self') return empireMembers(view, a.team).length > 1 ? `Your team ${verb(false)} ${h.target} VP` : `You ${verb(true)} ${h.target} VP`;
  if (unmetTeam(view, a.team)) return `An unknown empire ${verb(false)} ${h.target} VP`;
  const who = cap(empireHeadName(view, a.team));
  const have = verb(true);
  return h.stance === 'ally' ? `${who}, your allies, ${have} ${h.target} VP` : `${who} ${have} ${h.target} VP`;
}

/** The sentence under the headline: what must now happen, worded from the viewer's side. Null once the hold has ended. */
export function holdSubline(a: Alarm): string | null {
  const h = a.hold!;
  if (h.held === 0) return null;
  const hold = `hold it for ${turnsWord(h.needed)}`;
  if (h.stance === 'self') return `Hold it for ${turnsWord(h.needed)} to win. Your rivals will try to stop you.`;
  if (h.stance === 'ally') return `They must ${hold}. If they do, they win alone: an Alliance does not share victory.`;
  return `They must ${hold} unless someone stops them.`;
}

/** The screen's one headline for everything it lists. */
export function alarmHeadline(view: PlayerView, alarms: readonly Alarm[]): string {
  const head = (team: TeamId) => empireHeadName(view, team);
  const holds = alarms.filter((a) => a.kind === 'victoryHold');
  if (alarms[0]?.kind === 'victoryNear') return nearHeadline(view, alarms[0]);
  const firstHold = holds[0];
  if (alarms[0]?.kind === 'victoryHold' && firstHold) {
    if (holds.length > 1) return `${holds.length} empires have reached their VP target`;
    return holdHeadline(view, firstHold);
  }
  const wars = alarms[0]?.kind === 'war' ? alarms.filter((a) => a.kind === 'war') : [];
  const firstWar = wars[0];
  const coalition = firstWar?.coalition;
  if (firstWar && coalition && [firstWar, ...coalition].every((a) => a.joined)) return `${cap(andList([firstWar, ...coalition].map((a) => head(a.team))))} join the war against you`;
  if (firstWar && coalition) return `The coalition declares War on you: ${andList([firstWar, ...coalition].map((a) => head(a.team)))}`;
  // Peoples take a plural verb ("The Spartans declare war").
  const declared = wars.filter((a) => !a.joined), joined = wars.filter((a) => a.joined);
  if (wars.length > 2) return `${wars.length} empires ${joined.length ? 'are at War with you' : 'declare war on you'}`;
  const named = (list: readonly Alarm[]) => list.map((a) => head(a.team)).join(' and ');
  if (declared.length && joined.length) return `${cap(named(declared))} declare war on you, and ${named(joined)} join them`;
  if (declared.length) return `${cap(named(declared))} declare war on you`;
  const firstJoined = joined[0];
  if (joined.length === 1 && firstJoined && firstJoined.line.text.includes(' allied with ')) return firstJoined.line.text.replace(/ · started turn \d+$/, '');
  if (joined.length) return `${cap(named(joined))} join the war against you`;
  const top = alarms[0];
  if (!top) return '';
  const who = cap(head(top.team));
  switch (top.kind) {
    case 'warByYou': return `You declare war on ${head(top.team)}`;
    case 'peaceImposed': return `${who} impose Peace on you`;
    case 'peace': return `Peace with ${head(top.team)}`;
    case 'peaceDeclined': return `${who} declined ${top.peaceOffer?.demands ?? 'your Peace offer'}`;
    case 'peaceExpired': return `${who} did not answer ${top.peaceOffer?.demands ?? 'your Peace offer'}`;
    case 'alliance': return `Alliance formed with ${head(top.team)}`;
    case 'allianceEnded': return `Alliance ended with ${head(top.team)}`;
    case 'callJoined': return top.actorYou ? `You answer the call to arms` : `${who} answer your call to arms`;
    case 'callDeclined': return top.actorYou ? `You decline the call to arms` : `${who} decline your call to arms`;
    case 'breach': return top.allianceBreach ? `${who} break their Alliance with you` : `${who} betrayed you`;
    case 'cityLost': return top.city!.returned ? `You lost ${top.city!.name}` : `${top.city!.name} has fallen`;
    // Empires by name ("Sparta attacked your ally Rome"): who fights whom is the news.
    case 'allyWar': return `${cap(withThe(empireTitle(view, top.enemy!)))} attacked your ${empireMembers(view, top.team).length > 1 ? 'allies' : 'ally'} ${withThe(empireTitle(view, top.team))}`;
    default: return '';
  }
}

/** The facts shown on a declined or unanswered Peace offer alarm. */
export function peaceOfferFacts(view: PlayerView, a: Alarm): { tone: 'good' | 'bad' | 'neutral'; text: string; strong?: boolean }[] {
  const them = withThe(empireTitle(view, a.team));
  const gold = a.peaceOffer?.gold ?? 0;
  const proposer = a.peaceOffer?.proposer;
  const actor = proposer === undefined || proposer === view.me
    ? 'You'
    : (view.players.find((p) => p.id === proposer)?.name ?? 'Your team');
  const terms = gold > 0
    ? `${actor} offered ${gold} Gold for Peace.`
    : gold < 0
      ? `${actor} asked for ${-gold} Gold for Peace.`
      : `${actor} offered Peace (no Gold).`;
  const facts: { tone: 'good' | 'bad' | 'neutral'; text: string; strong?: boolean }[] = [
    { tone: 'bad', strong: true, text: `The war with ${them} continues.` },
    ...(a.peaceOffer?.demands ? [] : [{ tone: 'neutral' as const, text: terms }]),
  ];
  const atWar = view.diplomacy?.relations.some((r) =>
    r.state === 'War' && ((r.a === view.team && r.b === a.team) || (r.b === view.team && r.a === a.team)));
  const blocked = atWar ? view.diplomacy?.actions?.find(
    (act) => act.order.type === 'ProposeTreaty' && act.order.to === a.team && (act.order.kind ?? 'Peace') === 'Peace',
  )?.blocked_reason : null;
  if (blocked) facts.push({ tone: 'neutral', text: blocked });
  return facts;
}

export interface Threat {
  /** Their units in sight, nearest to yours first. */
  units: { name: string; at: Hex; tiles: number; scout: boolean }[];
  /** "5 Pikemen, 1 Scout". */
  summary: string;
  /** Where "Show on map" for their forces centres, and how it reads. */
  nearest: { at: Hex; text: string } | null;
  /** Their nearest known city, measured from yours. */
  city: { at: Hex; text: string } | null;
}

/** Where an empire's forces and cities are relative to yours, from this view only (nothing fogged). */
export function threatFrom(view: PlayerView, team: TeamId): Threat {
  const theirs = new Set(empireMembers(view, team).map((p) => p.id));
  const ours = new Set(empireMembers(view, view.team).map((p) => p.id));
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const ourCities = view.cities.filter((c) => ours.has(c.owner)).map((c) => ({ at: c.pos, name: c.name }));
  const anchors = ourCities.length ? ourCities : view.units.filter((u) => ours.has(u.owner))
    .map((u) => ({ at: u.pos, name: `your ${itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner))}` }));
  const closest = (at: Hex) => anchors.reduce<{ tiles: number; name: string; from: Hex } | null>((best, a) => {
    const tiles = distance(a.at, at);
    return !best || tiles < best.tiles ? { tiles, name: a.name, from: a.at } : best;
  }, null);
  const where = (at: Hex) => {
    const c = closest(at);
    return c ? c.tiles === 0 ? `at ${c.name}` : `${c.tiles} tile${c.tiles === 1 ? '' : 's'} ${bearing(c.from, at)} of ${c.name}` : '';
  };
  const units = view.units.filter((u) => theirs.has(u.owner) && u.military !== false)
    .map((u) => ({ name: itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner)), at: u.pos, tiles: closest(u.pos)?.tiles ?? 0, scout: u.kind === 'Scout' }))
    // Scouts last: the nearest fighting unit is the threat.
    .sort((a, b) => Number(a.scout) - Number(b.scout) || a.tiles - b.tiles);
  const counts = new Map<string, number>();
  for (const u of units) counts.set(u.name, (counts.get(u.name) ?? 0) + 1);
  const summary = [...counts].map(([name, n]) => `${n} ${n === 1 ? name : pluralUnit(name)}`).join(', ');
  const city = view.cities.filter((c) => theirs.has(c.owner)).map((c) => ({ c, tiles: closest(c.pos)?.tiles ?? 0 }))
    .sort((a, b) => a.tiles - b.tiles)[0]?.c;
  return {
    units, summary,
    nearest: units[0] ? { at: units[0].at, text: `Nearest: ${units[0].name}, ${where(units[0].at)}` } : null,
    city: city ? { at: city.pos, text: `${city.name}, ${where(city.pos)}` } : null,
  };
}

/** Where an alarm's map jump centres the map: the lost city, else their nearest force in sight, else their nearest known city. */
export function alarmFocus(view: PlayerView, alarms: readonly Alarm[]): Hex | null {
  for (const a of alarms) {
    if (a.kind === 'cityLost') return a.city!.pos;
    if (a.kind !== 'war' && a.kind !== 'warByYou' && a.kind !== 'breach') continue;
    const t = threatFrom(view, a.team);
    if (t.nearest || t.city) return (t.nearest ?? t.city)!.at;
  }
  return null;
}

/**
 * Where an ally's war is: the attacker's city and the ally's city nearest each other, among the cities this view knows
 * (explored ones; a city's owner stays public through fog), and the ally's city, for the map. Null when the viewer knows
 * no city of one side.
 */
export function closestCities(view: PlayerView, attacker: TeamId, ally: TeamId): { text: string; at: Hex } | null {
  const of = (team: TeamId) => {
    const members = new Set(empireMembers(view, team).map((p) => p.id));
    return view.cities.filter((c) => members.has(c.owner));
  };
  const allied = of(ally);
  const pairs = of(attacker).flatMap((a) => allied.map((b) => ({ a, b, tiles: distance(a.pos, b.pos) })));
  if (!pairs.length) return null;
  const { a, b, tiles } = pairs.reduce((best, p) => (p.tiles < best.tiles ? p : best));
  // The owner beside a name that doesn't say it: a captured city keeps its old people's name; Sparta's capital is Sparta.
  const named = (c: typeof a) => {
    const owner = empireOfPlayer(view, c.owner);
    return c.name === owner ? c.name : `${c.name} (${owner})`;
  };
  return { at: b.pos, text: `Closest known cities: ${named(a)} and ${named(b)}, ${counted(tiles, 'tile')} apart.` };
}

export type AlarmTone = 'good' | 'bad' | 'neutral';
/** One line of what an alarm means now: good, bad or plain for the viewer, the lead one strong. */
export interface AlarmFact {
  tone: AlarmTone; text: string; strong?: boolean;
  /** The place it names: the leader screen puts Show on map beside it. */
  at?: Hex;
}

/** What the viewer is told, in the order it matters. Exported for tests. */
export function holdFacts(a: Alarm): AlarmFact[] {
  const h = a.hold!;
  const who = h.stance === 'self' ? 'You' : 'They';
  const facts: AlarmFact[] = [];
  // The count's rules are left out: nothing is counting. A holder still at the target was eliminated.
  if (h.held === 0) return [{ tone: 'neutral', strong: true, text: h.vp >= h.target ? 'This hold has ended.' : `${h.stance === 'self' ? 'Your' : 'Their'} VP fell below ${h.target}.` }];
  facts.push({ tone: h.stance === 'rival' ? 'bad' : 'good', strong: true, text: `${who} win the game when the count reaches ${turnsWord(h.needed)}.` });
  facts.push({ tone: 'neutral', text: `Each turn end at or above ${h.target} VP adds one turn to the count, once the team has fought a rival.` });
  facts.push({ tone: 'neutral', text: `Below ${h.target} VP at any turn end, the count goes back to zero.` });
  return facts;
}

/** What the near-victory card says: what scored this turn, where the team stands, and what stops it, from rules that exist. */
export function nearFacts(a: Alarm, view: PlayerView): AlarmFact[] {
  const n = a.near!;
  const members = new Set(empireMembers(view, a.team).map((p) => p.id));
  const facts: AlarmFact[] = [];
  const own = n.stance === 'self';
  facts.push({ tone: n.stance === 'rival' ? 'bad' : 'good', strong: true, text: own ? `Reach ${n.target} VP and hold it for ${turnsWord(HOLD_TURNS)} to win.` : `At ${n.target} VP they must hold it for ${turnsWord(HOLD_TURNS)} to win.` });
  const standing = view.standings.find((s) => s.team === a.team);
  if (standing && !hasFought(standing)) facts.push({ tone: own ? 'bad' : 'neutral', strong: own, text: own ? FIGHT_TO_WIN : 'They can’t win until they fight a rival.' });
  if (n.scored.length) for (const l of n.scored.slice(0, 3)) facts.push({ tone: 'neutral', text: l.text });
  else {
    const kinds = new Map<string, number>();
    for (const p of view.players.filter((p) => members.has(p.id))) for (const [src, vp] of p.vp_sources) kinds.set(src.kind, (kinds.get(src.kind) ?? 0) + vp);
    const names: Record<string, string> = { Mission: 'missions', CapitalTaken: 'held rival capitals' };
    const text = [...kinds].filter(([, vp]) => vp > 0).map(([k, vp]) => `${vp} from ${names[k] ?? k}`).join(', ');
    if (text) facts.push({ tone: 'neutral', text: `${own ? 'Your' : 'Their'} VP: ${text}.` });
  }
  facts.push({ tone: 'neutral', text: nearRule(n.stance) });
  return facts;
}


/**
 * What an alarm means now, in the order it matters (a war, a treaty, a lost city; the race alarms have `holdFacts` and
 * `nearFacts`). `shared`: a coalition member after the first, whose War facts the first block already states.
 */
export function alarmFacts(view: PlayerView, a: Alarm, shared = false): AlarmFact[] {
  const name = (t: TeamId) => empireTitle(view, t);
  const theirAllies = a.kind === 'war' ? (view.diplomacy?.relations ?? [])
    .filter((r) => r.state === 'Alliance' && (r.a === a.team || r.b === a.team))
    .map((r) => (r.a === a.team ? r.b : r.a)).filter((t) => t !== view.team) : [];
  const facts: AlarmFact[] = [];
  if ((a.kind === 'war' || a.kind === 'warByYou') && shared) {
    if (a.broke) facts.push({ tone: 'bad', text: a.broke.text });
    if (theirAllies.length) facts.push({ tone: 'neutral', text: `Allied with ${listEmpires(theirAllies.map(name))}, who may be called to join their war.` });
  } else if (a.kind === 'war' || a.kind === 'warByYou') {
    facts.push({ tone: 'bad', strong: true, text: a.surprise ? 'War is in effect now.' : `War is in effect from turn ${a.effectiveTurn}, the turn you are planning.` });
    // The report's line when it says more than that (who they attacked, where).
    if (!a.line.text.endsWith('declared war on you')) facts.push({ tone: 'bad', text: a.line.text });
    // The report's details for a war are how it started: a surprise war, a turn played out at Peace, allies defending.
    for (const d of a.line.details.filter((d) => !d.startsWith('Declared by'))) facts.push({ tone: 'neutral', text: d });
    facts.push({ tone: 'neutral', text: 'At War, both sides can attack and enter each other’s territory.' });
    if (a.broke) facts.push({ tone: 'bad', text: a.broke.text });
    if (theirAllies.length) facts.push({ tone: 'neutral', text: `Allied with ${listEmpires(theirAllies.map(name))}, who may be called to join their war.` });
  } else if (a.kind === 'peaceImposed') {
    facts.push(...(a.terms ?? []), { tone: 'neutral', text: `The war is over from turn ${a.effectiveTurn}.` }, ...a.line.details.map((text): AlarmFact => ({ tone: 'neutral', text })));
    const continuing = peaceScope(view, { from: view.team, to: a.team }).reason;
    if (continuing) facts.push({ tone: 'neutral', text: continuing });
  } else if (a.kind === 'peaceDeclined' || a.kind === 'peaceExpired') {
    facts.push(...peaceOfferFacts(view, a));
  } else if (a.kind === 'allyWar') {
    facts.push({ tone: 'bad', strong: true, text: `You are now at War with ${withThe(name(a.enemy!))} too.` });
    if (a.citiesSafe) facts.push({ tone: 'good', text: 'None of your cities was attacked.' });
    const where = closestCities(view, a.enemy!, a.team);
    if (where) facts.push({ tone: 'neutral', ...where });
    for (const d of a.line.details) facts.push({ tone: 'neutral', text: d });
  } else {
    facts.push({ tone: a.line.tone, strong: true, text: a.kind === 'allianceEnded' ? `Both teams return to Peace from turn ${a.effectiveTurn}, unless a separate War began.` : a.line.text });
    facts.push(...(a.terms ?? []));
    // A capture's details are a combined assault's battles, then the capture rule (always last).
    for (const d of a.line.details) facts.push({ tone: a.kind === 'alliance' && d.startsWith('Each empire') ? 'bad' : 'neutral', text: d });
    if (a.kind === 'peace') {
      const continuing = peaceScope(view, { from: view.team, to: a.team }).reason;
      if (continuing) facts.push({ tone: 'neutral', text: continuing });
    }
    if (a.kind === 'cityLost' && a.vpLost) facts.push({ tone: 'bad', strong: true, text: a.vpLost });
    // "Retake" is said once: the VP line already says to retake the city.
    if (a.kind === 'cityLost' && !a.vpLost) facts.push({ tone: 'neutral', text: 'Retake it to win back its territory and yields.' });
    if (a.kind === 'allianceEnded' && !a.line.details.length) facts.push({ tone: 'neutral', text: 'Shared sight and border passage stop unless a separate treaty grants them.' });
    if (a.kind === 'callJoined') facts.push({ tone: 'neutral', text: `The answering team is now at War with ${withThe(name(a.enemy!))}.` });
  }
  return facts;
}

/** An alarm's kicker: what happened, in a few words ("Declaration of war", "A rival reached the VP target"). */
export function alarmKicker(a: Alarm): string {
  const race = a.hold ?? a.near;
  if (a.hold?.held === 0) return 'Hold ended';
  if (a.kind === 'victoryHold') return { self: 'You reached the VP target', ally: 'An ally reached the VP target', rival: 'A rival reached the VP target' }[race!.stance];
  if (a.kind === 'victoryNear') return { self: 'You are close to victory', ally: 'An ally is close to victory', rival: 'A rival is close to victory' }[race!.stance];
  if (a.peaceOffer?.demands) return a.kind === 'peaceDeclined' ? 'Demands declined' : 'Demands unanswered';
  // You dictated it: nobody signed.
  if (a.kind === 'peace' && a.dictated) return 'Peace imposed';
  return ALARM_KICKER[a.kind];
}
const ALARM_KICKER: Record<Exclude<AlarmKind, 'victoryHold' | 'victoryNear'>, string> = {
  war: 'Declaration of war', warByYou: 'Declaration of war', peaceImposed: 'Peace imposed', peace: 'Peace signed',
  peaceDeclined: 'Peace offer declined', peaceExpired: 'Peace offer unanswered',
  alliance: 'Alliance formed', allianceEnded: 'Alliance ended', callJoined: 'Call to arms answered',
  callDeclined: 'Call to arms declined', breach: 'A treaty broken', cityLost: 'A city is lost', allyWar: 'You join the war',
};
