// The Age score check (user, 2026-11-22: "a scoring sheet you tally up at regular intervals"): the takeover every player
// sees when a World Age begins. The score track shows who is ahead; your own sheet shows each way to score as boxes,
// filled for what you have and empty for what is still open, with one line on how to win the next one.
// Public facts and your own view only. Everything here reads the view; nothing here is a rule.
import type { BuildingKind, Faction, PlayerId, PlayerView } from '../types';
import { BUILDING_NAME, ERA_COUNT, FACTION_GOAL, GREAT_WORK_ICON, GREAT_WORKS, buildingIconName, buildingRequires, techName, effectiveTurnLimit, eraName, factionGoalVp, isGreatWork, theName } from '../data';
import { holdWhen, rowIsPlural } from '../raceView';
import { UNMET_NAME, buildVpModel } from '../vpModel';
import { TWO_VP_FROM_ERA } from '../ageCards';
import { ageCards, cardStatus, priceLabel, scoresByItself, type AgeCardState } from './ageCardText';
import { empireOfPlayer, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { distance } from '../hex';
import { roman } from '../brand/roman';
import { isScoreGame } from '../score';
import { RULES } from '../data';
import { missionsOn } from '../missions/model';
import { listEmpires, withThe } from '../resources';

/** The points one VP adds in a score game (Blitz); undefined in a standard game. */
export const scoreVpOf = (view: Pick<PlayerView, 'players'>): number | undefined => (isScoreGame(view) ? RULES.blitz.score.Vp : undefined);
import { playerColor } from '../theme';

/** How a box on your sheet is filled: kept for good, held (lost with its city or item), new this Age, open, or an Age still to come. */
export type BoxState = 'kept' | 'held' | 'new' | 'open' | 'later';
/**
 * One box on your sheet. It draws the thing that scores (premium pass, user 2026-11-22: "the game needs to feel premium"):
 * an Age's numeral (`mark`), a capital's star (`star`), a wonder's or goal's icon (`icon`). A box worth more than 1 VP
 * spans that many cells (`span`), so the boxes still add up to the VP.
 */
export interface Box { state: BoxState; mark?: string; icon?: string; star?: boolean; span?: number; title: string }

export interface SheetLine {
  key: 'ages' | 'capitals' | 'wonders' | 'goal';
  name: string;
  terms: string;
  boxes: Box[];
  /** The next point, in one bold line. */
  how: string;
  detail: string;
  /** VP you can still score this way (the boxes still empty). */
  open: number;
  /** This line holds the new Age's card. */
  fresh?: boolean;
}

export interface TrackPiece { id: PlayerId; faction: Faction; color: string; name: string; isMine: boolean; /** Not met yet: a "?" piece, no crest. */ unmet: boolean; /** Its team's VP and that team's own target, for the piece's hover text. */ vp: number; target: number; /** "6/10", on the last crest of a group whose target isn't yours: the space's number isn't its VP. */ tag?: string }
export interface TrackSpace { vp: number; pieces: TrackPiece[] }

export interface ScoreCheckCard {
  /** The Age, 1-based as the core numbers it. */
  era: number;
  name: string;
  numeral: string;
  turn: number;
  /** "You reached the Renaissance era first." */
  opener: string;
  target: number;
  /** The last turn: the most VP then wins. */
  turnLimit: number;
  /** A score game (Blitz): the points one VP adds. Absent in a standard game, where VP decide. */
  scoreVp?: number;
  /** Spaces 0..target; the last is for teams at their own target. */
  track: TrackSpace[];
  /** "You: 3 VP, tied 2nd with the Celts and Switzerland." */
  standing: string;
  /** "Leader: the Mongols, 5 VP." or "You lead by 2 VP." */
  leader: string;
  /** A team holding its target, and how soon it wins. */
  hold: string | null;
  lines: SheetLine[];
  /** The Age cards on the table: the new one, and what each unpaid older one costs now. */
  board: AgeBoard;
  /** Shown again from the report: the sheet is the score now, so the header says so rather than "begins". */
  replay?: boolean;
}

/** One Age card as the new-Age screen shows it. */
export interface BoardCard {
  era: number;
  /** "Medieval Age". */
  age: string;
  /** "Tribute". */
  name: string;
  vp: number;
  /** "Pay 600 Gold." */
  rule: string;
  /** What it costs now: "600 Gold". Empty for a card with no price in this view. */
  price: string;
  /** What it cost before this Age began, when that was less: shown struck through. */
  was: string | null;
  /** "You have 468 of 600 Gold", "Ready to pay". */
  status: string;
  ready: boolean;
  /** What it will cost from the next Age, when that is dearer: "760 Gold". */
  later: string | null;
}

/** The new-Age screen's cards: the Age's new card, the older cards still unpaid, and the ones already paid. */
export interface AgeBoard {
  /** The latest Age in the resolved turn (1-based), even when announcing an earlier card. */
  priceEra: number;
  /** The card of the Age that just began; null when this view does not show it. */
  fresh: (BoardCard & { paid: boolean }) | null;
  /** Older cards the viewer has not paid, newest first: each now costs this Age's price. */
  unpaid: BoardCard[];
  /** Older cards already paid: "Classical Age", with the VP kept. */
  paid: { age: string; name: string; vp: number; turn: number }[];
}

/** An empire by name, or "Unknown empire" when this seat has not met it. */
const metName = (view: PlayerView, id: PlayerId) => unmetTeam(view, view.players.find((p) => p.id === id)?.team ?? -1) ? UNKNOWN_EMPIRE : empireOfPlayer(view, id);
/** A row's name in a sentence: "an unknown empire" for one you haven't met. */
const rowName = (r: { unmet: boolean; label: string }) => (r.unmet ? UNKNOWN_EMPIRE : r.label);
/** Rows in a sentence: the empires not met go last and are counted once, "the Celts and 2 unknown empires". */
const rowNames = (rows: { unmet: boolean; label: string }[]): string => {
  const met = rows.filter((r) => !r.unmet), hidden = rows.length - met.length;
  return listEmpires([...met.map((r) => r.label), ...(hidden ? [hidden === 1 ? UNKNOWN_EMPIRE : `${hidden} unknown empires`] : [])]);
};
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const ord = (n: number) => `${n}${n % 10 === 1 && n % 100 !== 11 ? 'st' : n % 10 === 2 && n % 100 !== 12 ? 'nd' : n % 10 === 3 && n % 100 !== 13 ? 'rd' : 'th'}`;
const and = (names: string[]) => names.length <= 1 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`;
const or = (names: string[]) => names.length <= 1 ? names.join('') : `${names.slice(0, -1).join(', ')} or ${names[names.length - 1]}`;
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/**
 * The public score track: spaces 0..target with your target. A target grows with the team's size, so a team with another
 * target stands at its share of it, as its rank goes: beside a pair's 20 spaces, a solo rival at 6 of 10 stands on 12, ahead of
 * the pair at 11, and is tagged "6/10". Only a team at its own target stands on the last space, Win.
 */
export function trackFor(view: PlayerView): { track: TrackSpace[]; target: number } {
  const model = buildVpModel(view);
  const mine = model.rows.find((r) => r.isMine);
  const target = mine?.target ?? model.rows[0]?.target ?? 10;
  const track: TrackSpace[] = Array.from({ length: target + 1 }, (_, vp) => ({ vp, pieces: [] }));
  for (const row of model.rows) {
    const space = track[row.vp >= row.target ? target : Math.max(0, Math.floor((row.vp * target) / row.target))];
    if (!space) continue;
    for (const m of row.members) space.pieces.push({ id: m.id, faction: m.faction, color: playerColor(m.id), name: m.unmet ? UNMET_NAME : empireOfPlayer(view, m.id), isMine: m.isMine, unmet: m.unmet, vp: row.vp, target: row.target });
  }
  for (const { pieces } of track) {
    // Your target's crests first, then each other score as one group with its tag. At 0 every target agrees.
    pieces.sort((a, b) => Number(a.target !== target) - Number(b.target !== target) || a.target - b.target || a.vp - b.vp);
    pieces.forEach((p, i) => {
      const next = pieces[i + 1];
      if (p.target !== target && p.vp > 0 && (next?.vp !== p.vp || next.target !== p.target)) p.tag = `${p.vp}/${p.target}`;
    });
  }
  return { track, target };
}

/**
 * The score check for the viewer when Age `era` (1-based) begins, opened by `first`. `before` is the view of the turn
 * before: an unpaid card's price there is its old price, shown struck through beside what it costs now.
 */
export function scoreCheckFor(view: PlayerView, era: number, first: PlayerId, before: PlayerView | null = null, mode: 'live' | 'replay' = 'live'): ScoreCheckCard {
  const model = buildVpModel(view);
  const mine = model.rows.find((r) => r.isMine);
  const { track, target } = trackFor(view);
  const name = view.eras?.find((e) => e.era === era)?.name ?? `Age ${roman(era)}`;

  const you = mine?.members.length && mine.members.length > 1 ? 'Your team' : 'You';
  let standing = `${you}: ${mine?.vp ?? 0} VP.`;
  let leader = '';
  if (mine) {
    const tied = model.rows.filter((r) => r !== mine && r.vp === mine.vp && r.rank === mine.rank);
    standing = tied.length
      ? `${you}: ${plural(mine.vp, 'VP', 'VP')}, tied ${ord(mine.rank)} with ${rowNames(tied)}.`
      : `${you}: ${plural(mine.vp, 'VP', 'VP')}, ${ord(mine.rank)} of ${model.rows.length}.`;
    const top = model.rows.filter((r) => r.rank === 1);
    const next = model.rows.find((r) => r.rank > 1);
    const firstTop = top[0];
    // A team with a higher target can be behind with as many VP or more: no gap to tell.
    if (top.length === 1 && firstTop === mine) leader = next ? `${you === 'You' ? 'You lead' : 'Your team leads'}${mine.vp > next.vp ? ` by ${mine.vp - next.vp} VP` : ''}.` : '';
    // Tied at the top, the standing line already names the others. A target that isn't yours is named, or fewer VP
    // than yours would seem to lead.
    else if (firstTop && !top.includes(mine)) leader = `${top.length > 1 ? 'Leaders' : 'Leader'}: ${rowNames(top)}, ${firstTop.vp}${firstTop.target === mine.target ? '' : ` of ${firstTop.target}`} VP${top.length > 1 ? ' each' : ''}.`;
  }
  const holding = model.holds[0];
  const hold = holding?.hold
    ? holding.isMine ? `${you} ${you === 'You' ? 'hold' : 'holds'} ${holding.vp} VP and ${you === 'You' ? 'win' : 'wins'} ${holdWhen(holding.hold.left)} if ${you === 'You' ? 'you keep' : 'it keeps'} them.`
      : `${cap(withThe(rowName(holding)))} ${rowIsPlural(holding) ? 'hold' : 'holds'} ${holding.vp} VP and ${rowIsPlural(holding) ? 'win' : 'wins'} ${holdWhen(holding.hold.left)} unless someone stops them.`
    : null;

  const opener = first === view.me ? `You reached the ${name} era first.` : `${cap(withThe(metName(view, first)))} reached the ${name} era first.`;
  // Announce each live card in turn, but use the final view's prices even for the first of two Ages.
  const replay = mode === 'replay';
  const cards = ageCards(view);
  const newest = replay ? Math.max(era, ...cards.map((c) => c.era)) : era;
  return { era, name, replay, numeral: roman(era), turn: view.turn, opener, target, turnLimit: effectiveTurnLimit(view.turn_limit), scoreVp: scoreVpOf(view), track, standing, leader, hold, lines: sheetLines(view, newest), board: ageBoard(view, newest, before, cards) };
}

/** The Age cards on the table when Age `era` begins (or, on a replay, as they stand now). */
export function ageBoard(view: PlayerView, newest: number, before: PlayerView | null = null, cards = ageCards(view)): AgeBoard {
  const old = new Map((before ? ageCards(before) : []).map((c) => [c.era, c]));
  const row = (c: AgeCardState): BoardCard => {
    const price = c.price ? priceLabel(c.price) : '';
    const earlier = old.get(c.era)?.price;
    const was = earlier && c.era !== newest ? priceLabel(earlier) : null;
    const later = c.nextPrice ? priceLabel(c.nextPrice) : null;
    return { era: c.era, age: c.age, name: c.name, vp: c.vp, rule: c.rule, price, was: was && was !== price ? was : null, status: cardStatus(view, c), ready: c.ready, later: later && later !== price ? later : null };
  };
  const fresh = cards.find((c) => c.era === newest);
  return {
    priceEra: cards.at(-1)?.era ?? newest,
    fresh: fresh ? { ...row(fresh), paid: fresh.paidTurn !== null } : null,
    unpaid: cards.filter((c) => c.era < newest && c.paidTurn === null).sort((a, b) => b.era - a.era).map(row),
    paid: cards.filter((c) => c.era < newest && c.paidTurn !== null).map((c) => ({ age: c.age, name: c.name, vp: c.vp, turn: c.paidTurn ?? 0 })),
  };
}

/** The ways to score besides Age cards (rival capitals, world wonders, your faction goal), each with its next step. */
export function otherLines(view: PlayerView): SheetLine[] {
  const me = view.players.find((p) => p.id === view.me);
  if (!me) return [];
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  return [capitalLine(view, team), wonderLine(view), goalLine(view, me.faction)].filter((l): l is SheetLine => !!l);
}

function sheetLines(view: PlayerView, era: number): SheetLine[] {
  const me = view.players.find((p) => p.id === view.me);
  if (!me) return [];
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  return [ageLine(view, era), capitalLine(view, team), wonderLine(view), goalLine(view, me.faction)].filter((l): l is SheetLine => !!l);
}

/** Age cards II..IX: paid, open (the new one marked), or still to come. A card worth 2 VP is a wide box. */
function ageLine(view: PlayerView, newest: number): SheetLine {
  const boxes: Box[] = [];
  const cards = ageCards(view).filter((c) => c.era <= newest);
  const open: AgeCardState[] = [];
  for (let e = 2; e <= ERA_COUNT; e++) {
    const c = cards.find((x) => x.era === e);
    if (!c) { boxes.push({ state: 'later', mark: roman(e), title: `${eraName(e - 1)}: not begun yet`, ...(e >= TWO_VP_FROM_ERA ? { span: 2 } : {}) }); continue; }
    const span = c.vp > 1 ? { span: c.vp } : {};
    if (c.paidTurn !== null) { boxes.push({ state: e === newest ? 'new' : 'kept', mark: roman(e), title: `${c.age}: ${c.name}, paid. ${c.vp} VP, yours for good`, ...span }); continue; }
    boxes.push({ state: e === newest ? 'new' : 'open', mark: roman(e), title: `${c.age}: ${c.name}, ${c.price ? priceLabel(c.price) : 'still open'}`, ...span });
    open.push(c);
  }
  const say = (c: AgeCardState) => scoresByItself(c.kind) ? `${c.name}: ${c.rule.replace(/\.$/, '')}` : `${c.name}: ${c.price ? priceLabel(c.price) : c.rule.replace(/\.$/, '')}`;
  const fresh = open.find((c) => c.era === newest);
  const older = open.filter((c) => c.era !== newest);
  const lead = fresh ?? older[0];
  const how = lead ? `${lead === fresh ? 'New card' : `${lead.age} card`}: ${say(lead)} · ${cardStatus(view, lead)}` : cards.length ? 'Every Age card so far is paid' : 'No Age card yet';
  const rest = lead === fresh ? older : older.slice(1);
  const detail = rest.length
    ? `Also unpaid: ${and(rest.map((c) => `${c.age} (${c.name}, ${c.price ? priceLabel(c.price) : 'open'})`))}.`
    : 'A card never expires. Its price can rise until you start paying.';
  const left = open.reduce((n, c) => n + c.vp, 0);
  const terms = cards.some((c) => c.vp > 1) ? '1 or 2 VP each' : '1 VP each';
  return { key: 'ages', name: 'Age cards', terms, boxes, how, detail, open: left, fresh: cards.some((c) => c.era === newest) };
}

/** Rival original capitals: 1 VP each while you hold it (rules 50; original capitals cannot be razed, rules 160). */
function capitalLine(view: PlayerView, team: Set<PlayerId>): SheetLine {
  const me = view.players.find((p) => p.id === view.me)!;
  const rivals = view.players.filter((p) => !team.has(p.id));
  const held = me.capitals_taken ?? [];
  const done = new Set(held.map(([id]) => id));
  const left = Math.max(0, rivals.length - done.size);
  const boxes: Box[] = [
    ...held.map(([, name]): Box => ({ state: 'held', star: true, title: `${name}: yours while you hold it` })),
    ...Array.from({ length: left }, (): Box => ({ state: 'open', star: true, title: 'A rival capital you do not hold' })),
  ];
  const mineCities = view.cities.filter((c) => c.owner === view.me);
  const targets = view.cities
    .filter((c) => c.original_capital && c.original_capital_of != null && !team.has(c.original_capital_of) && !team.has(c.owner) && !done.has(c.id))
    .map((c) => {
      const from = mineCities.reduce<{ name: string; d: number } | null>((best, m) => { const d = distance(m.pos, c.pos); return !best || d < best.d ? { name: m.name, d } : best; }, null);
      return { city: c, from };
    })
    .filter((t) => t.from)
    .sort((a, b) => a.from!.d - b.from!.d);
  const near = targets[0];
  const firstHeld = held[0];
  const keep = firstHeld ? `Lose ${held.length === 1 ? firstHeld[1] : 'one'} and you lose its 1 VP.` : '';
  const detail = left === 0 ? (keep || 'You hold every rival capital.')
    : near ? `Nearest known: ${near.city.name} (${metName(view, near.city.original_capital_of!)}), ${plural(near.from!.d, 'tile')} from your city ${near.from!.name}.`
    : 'No rival capital on your map yet: explore to find them.';
  return { key: 'capitals', name: 'Rival capitals', terms: '1 VP each', boxes, how: left ? 'Take a rival’s original capital' : 'You hold them all', detail, open: left };
}

/** World wonders: 1 VP to the builder while holding its city. Your built wonder (if held), plus at most one open buildable slot until you complete your empire's wonder. */
function wonderLine(view: PlayerView): SheetLine | null {
  if (missionsOn(view)) return null;
  const me = view.players.find((p) => p.id === view.me)!;
  const known = new Set(view.research.known);
  const landmarkOf = (b: BuildingKind) => view.tiles.find((t) => t.landmark?.building === b);
  const built = (b: BuildingKind) => !!landmarkOf(b) || !!view.great_works?.some((g) => g.completed === b) || view.cities.some((c) => c.great_works?.includes(b));
  const heldVp = me.vp_sources.filter(([s]) => s.kind === 'GreatWork').reduce((sum, [, vp]) => sum + vp, 0);
  const heldKinds = view.tiles.filter((t) => t.landmark && isGreatWork(t.landmark.building) && t.owner === view.me && t.landmark.of === view.me).map((t) => t.landmark!.building);
  const ownWork = view.great_works?.find((g) => g.player === view.me);
  if (heldVp > heldKinds.length && ownWork?.completed && !heldKinds.includes(ownWork.completed)) heldKinds.push(ownWork.completed);
  const heldNames = heldKinds.map((b) => BUILDING_NAME[b]);
  const ownBuilt = !!ownWork?.completed;
  const building = ownWork?.building && !ownBuilt ? ownWork : null;
  const open = ownBuilt ? [] : GREAT_WORKS.filter((b) => known.has(buildingRequires(b, !!view.industry) as never) && !built(b));
  const later = ownBuilt ? [] : GREAT_WORKS.filter((b) => !known.has(buildingRequires(b, !!view.industry) as never) && !built(b));
  const firstOpen = open[0];
  const firstLater = later[0];
  const openBox: Box | null = building
    ? { state: 'open', span: 1, icon: buildingIconName(building.building!, me.faction), title: `${BUILDING_NAME[building.building!]}: under construction` }
    : open.length === 1 && firstOpen
      ? { state: 'open', span: 1, icon: buildingIconName(firstOpen, me.faction), title: `${BUILDING_NAME[firstOpen]}: nobody has built it yet` }
      : open.length > 1
        ? { state: 'open', span: 1, icon: GREAT_WORK_ICON, title: `Your world wonder: build the ${or(open.map((b) => BUILDING_NAME[b]))} (one per empire)` }
        : null;
  const boxes: Box[] = [
    ...Array.from({ length: heldVp }, (_, i): Box => {
      const b = heldKinds[i];
      return { state: 'held', span: 1, icon: b ? buildingIconName(b, me.faction) : GREAT_WORK_ICON, title: `${b ? BUILDING_NAME[b] : 'A world wonder'}: yours while you hold its city` };
    }),
    ...(openBox ? [openBox] : []),
  ];
  const ownSurviving = ownWork?.completed ? !!landmarkOf(ownWork.completed) : false;
  const how = ownBuilt ? (heldVp > 0 ? 'Hold your world wonder' : ownSurviving ? 'Retake your world wonder' : 'One world wonder per empire')
    : building ? `Building ${theName(BUILDING_NAME[building.building!])}${building.turns != null ? `: ${plural(building.turns, 'turn')} left` : ''}`
    : open.length ? `Build the ${or(open.slice(0, 2).map((b) => BUILDING_NAME[b]))}`
    : firstLater ? `Next: ${theName(BUILDING_NAME[firstLater])} (needs ${techName(buildingRequires(firstLater, !!view.industry)!, !!view.industry)})`
    : 'Every world wonder is built';
  const keep = heldNames.length ? `You hold the ${and(heldNames)}: lose its city and you lose its 1 VP.` : '';
  const detail = ownBuilt
    ? (keep ? `${keep} Each empire may build only one; capturing a rival’s wonder denies their 1 VP.`
      : ownSurviving ? 'Each empire may build only one world wonder. Retake your wonder’s city to restore its 1 VP; capturing a rival’s denies theirs.'
      : 'Each empire may build only one world wonder. Capturing a rival’s wonder denies their 1 VP.')
    : (open.length || later.length)
      ? (keep ? `${keep} You can still build one world wonder.` : 'Each empire may build one world wonder; only one of each exists. Its builder scores 1 VP while holding it.')
      : (keep || 'Every world wonder is built. Capturing a rival’s wonder denies their 1 VP.');
  return { key: 'wonders', name: 'World wonders', terms: '1 VP', boxes, how, detail, open: openBox ? 1 : 0 };
}

/** Your faction goal (and any rival's held goal you hold). None for a faction without a goal. */
function goalLine(view: PlayerView, faction: Faction): SheetLine | null {
  if (missionsOn(view)) return null;
  const vp = factionGoalVp(faction);
  const me = view.players.find((p) => p.id === view.me)!;
  const heldRival = me.vp_sources.filter(([s]) => s.kind === 'FactionGoal' && s.of !== view.me);
  if (vp <= 0 && !heldRival.length) return null;
  const g = FACTION_GOAL[faction];
  const model = buildVpModel(view);
  const own = model.goals.find((s) => s.only === view.me);
  const mine = !!own?.owners.includes(view.me);
  const live = !!(g.live || g.held);
  const boxes: Box[] = [
    ...(vp > 0 ? [mine ? { state: live ? 'held' : 'kept', span: vp, icon: g.icon, title: `${g.name}: ${live ? 'yours while it stays done' : 'yours for good'}` } as Box : { state: 'open', span: vp, icon: g.icon, title: `${g.name}: not done yet` } as Box] : []),
    ...heldRival.map(([s, n]): Box => {
      const rival = FACTION_GOAL[view.players.find((p) => s.kind === 'FactionGoal' && p.id === s.of)?.faction ?? faction];
      return { state: 'held', span: n, icon: rival.icon, title: `${rival.name}: yours while you hold it` };
    }),
  ];
  const p = own?.progress;
  const count = p && p.target > 1 ? ` · you ${Math.min(p.value, p.target)} of ${p.target}` : '';
  const how = vp <= 0 ? 'No faction goal' : mine ? (live ? `${g.name}: held` : `${g.name}: done`) : `${g.name}${count}`;
  const held = heldRival.map(([s]) => s.kind === 'FactionGoal' ? model.goals.find((x) => x.only === s.of)?.name : undefined).filter(Boolean) as string[];
  // One sentence, never the name again: the goal's plain ask (user's plain-language rule, 2026-11-22).
  const detail = [vp > 0 && !mine ? (g.ask ?? g.rule)() : vp > 0 && live ? own?.holdNote ?? 'You lose it the turn you stop holding it.' : '', held.length ? `You also hold ${and(held)}.` : '']
    .filter(Boolean).join(' ');
  return { key: 'goal', name: 'Faction goal', terms: `${vp || 2} VP`, boxes, how, detail: detail ? `${detail.replace(/\.?$/, '.')}` : '', open: mine ? 0 : vp };
}
