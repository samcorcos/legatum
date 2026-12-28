// The Victory race in words, for every surface that draws it (the desktop race panel and Score ledger, the phone's
// Race page): an empire's relation as its race row says it, the hold countdown's wording, and what each empire scores
// with, one line per way to score. Pure: no JSX, no store.
import { MISSION_ICON } from './missions/model';
import { relationWith, warDeclaration } from './diplomacy';
import { declaredWarTeams, UNKNOWN_EMPIRE } from './empires';
import { RULES } from './data';
import { pluralName, upperFirst } from './plural';
import { withThe } from './resources';
import type { Faction, Order, OrderError, PlayerView } from './types';
import { type Progress, type VpEmpire, type VpModel, type VpRow } from './vpModel';

/** What a race row says about the relation with its empire: a pin on the roundel, the words in its tooltip and name. */
export interface RowRelation { kind: 'war' | 'peace' | 'alliance'; declared?: boolean; isNew?: boolean; text: string; title: string }

/** A seat's relation with a rival team, as both the desktop race row and the phone's race rows show it. */
export function rowRelation(
  view: PlayerView,
  row: VpRow,
  orders: readonly Order[],
  errors: readonly OrderError[],
  newWars?: readonly { kind: string; team?: number }[],
): RowRelation | null {
  if (row.isMine || row.team === view.team) return null;
  const relation = relationWith(view, row.team);
  const declaredWar = relation?.state !== 'War' && declaredWarTeams(orders, errors).includes(row.team);
  if (declaredWar) {
    // A surprise war starts this turn; one that breaks an Alliance starts next turn (the War plate says the same).
    const war = warDeclaration(view, row.team);
    const starts = 'action' in war && war.action.effective_turn > view.turn ? `It starts on turn ${war.action.effective_turn}.` : 'It starts this turn.';
    return { kind: 'war', declared: true, text: 'War declared', title: `Your declaration of War. ${starts}` };
  }
  const state = relation?.state ?? 'War';
  // An Alliance offer queued this turn shows on the empire's row too (the coalition strip queues them).
  if (state === 'Peace' && orders.some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === row.team)) {
    return { kind: 'peace', text: 'Alliance offered', title: 'At Peace. Your Alliance offer, which they answer next turn' };
  }
  const isNew = state === 'War' && !!newWars?.some((a) => a.kind === 'war' && a.team === row.team);
  const guarantee = !relation?.security && (relation?.guarantee_until ?? 0) > view.turn ? ` ≤${relation!.guarantee_until - 1}` : '';
  return {
    kind: state.toLowerCase() as RowRelation['kind'], isNew,
    text: `${state}${isNew ? ' · new' : ''}${guarantee}`,
    title: relation?.security ? `Alliance protected until turn ${relation.security.protected_until}` : relation?.guarantee_until ? `Peace guaranteed through turn ${relation.guarantee_until - 1}` : state,
  };
}

/** Whether a rival's name takes a plural verb: several peoples, or one named in the plural ("Mongols win"). Read from the name, which still lists a fallen team-mate; `members` doesn't. */
export const rowIsPlural = (row: Pick<VpRow, 'label' | 'unmet'>) => !row.unmet && pluralName(row.label);

/** When a hold wins, in words: "in 7 turns", "in 1 turn", "this turn". */
export const holdWhen = (left: number): string => (left === 0 ? 'this turn' : `in ${left} turn${left === 1 ? '' : 's'}`);

/** The countdown wording, one place: "You win in 7 turns" / "Rome wins in 1 turn" / "The Mongols win this turn". */
export function holdWords(row: VpRow): string {
  const wins = rowIsPlural(row) ? 'win' : 'wins';
  // An unmet holder's name is not public: only its VP is.
  return `${row.isMine ? (row.members.length > 1 ? 'Your team wins' : 'You win') : `${upperFirst(row.unmet ? UNKNOWN_EMPIRE : withThe(row.label))} ${wins}`} ${holdWhen(row.hold!.left)}`;
}

/** The countdown with the fact first, for a narrow strip that must never cut it: "Wins in 7 turns", "You win in 1 turn". */
export function holdHeadline(row: VpRow): string {
  return `${row.isMine ? (row.members.length > 1 ? 'Your team wins' : 'You win') : 'Wins'} ${holdWhen(row.hold!.left)}`;
}

/** One way an empire scores, in words: its icon, what it is, what it holds or has done, its VP, and your own progress. */
export interface LedgerLine {
  key: string;
  kind: 'goal' | 'work' | 'capital' | 'age' | 'mission';
  icon: string;
  label: string;
  value: string;
  vp: number;
  /** Your own faction goal under way: the meter only you can see. */
  progress?: Progress;
}

/**
 * Each way an empire scores, as lines: its faction goals (scored, then its own if not yet), world wonders held or under
 * way, rival capitals and Ages. An unmet empire has none: only its VP is public.
 */
/** How a held goal is lost: the Reserve below its Gold (core `goals::spec`), the rest when their city or work is taken. */
function lostHow(faction: Faction | undefined): string {
  if (faction === 'Switzerland') return `lost below ${RULES.factionGoals.Switzerland.target.toLocaleString('en-US')} Gold`;
  return 'can be lost';
}

/** Who holds a goal, after "held by": "you", "Rome", "the Mongols". */
function holderWords(e: VpEmpire | undefined): string {
  if (!e) return 'another empire';
  if (e.isMe) return 'you';
  return e.unmet ? UNKNOWN_EMPIRE : withThe(e.name);
}

export function ledgerLines(model: VpModel, e: VpEmpire): LedgerLine[] {
  if (e.unmet) return [];
  const lines: LedgerLine[] = [];
  const goals = e.held.filter((s) => s.kind === 'goal');
  const g = e.goal;
  const ownScored = goals.some((s) => s.id === g.id);
  for (const s of goals) lines.push({ key: s.id, kind: 'goal', icon: s.icon, label: s.only && s.only !== e.id ? 'Held goal' : 'Faction goal', value: `${s.name}${s.live || s.held ? ` · held, ${lostHow(s.faction)}` : ' · done'}`, vp: s.vp });
  const missions = model.missions.filter((s) => s.owners.includes(e.id));
  for (const s of missions) lines.push({ key: s.id, kind: 'mission', icon: s.icon, label: s.name, value: [s.facts[0]?.label, s.terms].filter(Boolean).join(' · '), vp: s.vp });
  if (model.missionsOn && !missions.length) lines.push({ key: 'missions', kind: 'mission', icon: MISSION_ICON, label: 'Missions', value: 'None scored yet', vp: 0 });
  if (!ownScored && !model.missionsOn) {
    const done = g.owners.length > 0;
    const progress = e.isMe && !done ? g.progress : undefined;
    // Your progress line already says it isn't done.
    const status = done ? ` · held by ${holderWords(model.empires.find((x) => x.id === g.owners[0]))}` : progress ? '' : ' · not yet';
    lines.push({ key: g.id, kind: 'goal', icon: g.icon, label: 'Faction goal', value: `${g.name}${status}`, vp: 0, ...(progress ? { progress } : {}) });
  }
  for (const s of model.works) {
    const f = s.facts.find((x) => x.id === e.id);
    if (s.owners.includes(e.id)) lines.push({ key: s.id, kind: 'work', icon: s.icon, label: 'World wonder', value: f?.label ?? s.name, vp: s.vp });
    else if (f?.label) lines.push({ key: s.id, kind: 'work', icon: s.icon, label: 'World wonder', value: `Building ${f.label}`, vp: 0 });
  }
  if (!model.missionsOn && !model.works.some((s) => s.owners.includes(e.id) || s.facts.some((f) => f.id === e.id && f.label))) lines.push({ key: 'work', kind: 'work', icon: 'vp', label: 'World wonder', value: 'None', vp: 0 });
  const caps = model.capitals.find((c) => c.owner === e.id)?.names ?? [];
  lines.push({ key: 'caps', kind: 'capital', icon: 'city', label: 'Rival capitals', value: caps.length ? caps.join(', ') : 'None held', vp: caps.length });
  const ages = model.eras.filter((s) => s.era!.scored.includes(e.id));
  if (model.eras.length) lines.push({ key: 'ages', kind: 'age', icon: 'milestone-six-techs', label: 'Ages', value: ages.length ? ages.map((s) => s.era!.eraName).join(', ') : 'None scored yet', vp: ages.reduce((n, s) => n + s.vp, 0) });
  return lines;
}

/** An army this many times yours or more reads red (cf. Civ 6's rival list: a threat is visible at a glance). */
export const STRONG_ARMY_RATIO = 1.5;

export interface RivalStats { gold: number; army: number; cities: number; science: number }

/** A team's public numbers: its members' Gold, army, cities and Science per turn added up. */
export function teamStats(view: PlayerView, row: VpRow): RivalStats {
  const members = view.players.filter((p) => row.members.some((m) => m.id === p.id));
  const sum = (f: (p: (typeof members)[number]) => number | undefined) => members.reduce((n, p) => n + (p.alive ? f(p) ?? 0 : 0), 0);
  return { gold: sum((p) => p.gold), army: sum((p) => p.army), cities: sum((p) => p.cities), science: sum((p) => p.science) };
}
