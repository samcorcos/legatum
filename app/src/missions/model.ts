// A mission tree as data, for the desktop page, the phone page, the sidebar and the city panels: each mission's words
// joined to where it stands, with this turn's order laid over it. Pure. The rules are the engine's: what is locked,
// which cities fit and why not, and how far each deed is all come in the view.
import { factionGoalDeed, factionGoalRule, factionGoalVp } from '../data';
import type { CityId, DeedProgress, Faction, MissionCity, MissionStatus, MissionView, Order, PlayerId, PlayerView } from '../types';
import { CHAPTERS, ROUTES, missionText, type MissionText, type MissionTreeText } from './catalog';

/** The first chapter whose missions score only while their city is held (the tree's `held`, for the map, which draws before the words load). */
const HELD_FROM = 3;
export interface Slot { chapter: number; route: number }
export type PursueMission = Extract<Order, { type: 'PursueMission' }>;

/** A mission's mark wherever a point or a city wears one. */
export const MISSION_ICON = 'mark-campaign';
export const sameSlot = (a: Slot, b: Slot): boolean => a.chapter === b.chapter && a.route === b.route;
/** The beta is on: missions score in place of Age cards and faction goals. */
export const missionsOn = (view: Pick<PlayerView, 'rule_experiments'> | null | undefined): boolean => !!view?.rule_experiments?.missions;

/** What a people's great deed (its old faction goal) scores by itself: nothing in a missions game, where it is only a deed. */
export const goalVpIn = (view: Pick<PlayerView, 'rule_experiments'> | null | undefined, faction: Faction): number => (missionsOn(view) ? 0 : factionGoalVp(faction));
/** The great deed's rule, without the VP it does not score in a missions game. */
export const goalRuleIn = (view: Pick<PlayerView, 'rule_experiments'> | null | undefined, faction: Faction): string => (missionsOn(view) ? factionGoalDeed(faction) : factionGoalRule(faction));
/** The mission under way that asks for the people's great deed. */
const deedMission = (view: Pick<PlayerView, 'missions' | 'me' | 'players'>) => {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return view.missions?.filter((m) => m.player === view.me && m.status === 'active')
    .map((m) => missionText(faction, m.chapter, m.route)).find((t) => t?.great_deed !== undefined);
};
/** What the great deed is for in a missions game: the mission under way that asks for it, by name. */
export function forMission(view: Pick<PlayerView, 'missions' | 'me' | 'players'>): string {
  const name = deedMission(view)?.name;
  return `Counts toward your mission${name ? `: ${name}` : ''}`;
}
/** Whether the people's own act (its old faction goal) can be ordered at all: in a missions game, only while a mission under way asks for it. */
export const greatDeedOpen = (view: Pick<PlayerView, 'rule_experiments' | 'missions' | 'me' | 'players'>): boolean => !missionsOn(view) || !!deedMission(view);

/** The World Age now, 1-based: the newest one any empire has entered. */
export const worldAge = (view: Pick<PlayerView, 'eras'>): number => Math.max(1, ...(view.eras ?? []).map((e) => e.era));
export const viewOf = (view: PlayerView, player: PlayerId, slot: Slot): MissionView | undefined =>
  view.missions?.find((m) => m.player === player && sameSlot(m, slot));

/** This turn's order for a mission, if one is given. */
export const missionOrder = (orders: readonly Order[], slot: Slot): PursueMission | undefined =>
  orders.find((o): o is PursueMission => o.type === 'PursueMission' && sameSlot(o, slot));

/** One order a mission: a new one takes the old one's place. */
export const withMission = (orders: readonly Order[], slot: Slot, city: CityId | null): Order[] =>
  [...withoutMission(orders, slot), { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city }];
export const withoutMission = (orders: readonly Order[], slot: Slot): Order[] =>
  orders.filter((o) => !(o.type === 'PursueMission' && sameSlot(o, slot)));

export type NodeState = MissionStatus | 'unknown';
export interface MissionNode extends Slot {
  text: MissionText;
  /** `unknown`: another empire's mission that is not begun. */
  state: NodeState;
  view?: MissionView;
  order?: PursueMission;
  /** 0 to 100, for a mission under way whose deeds you can see. */
  percent: number;
  done: number;
}

export const percentOf = (deeds: readonly DeedProgress[] | undefined): number => !deeds?.length ? 0
  : Math.floor(deeds.reduce((n, d) => n + (d.done ? 100 : Math.min(99, (Math.max(0, d.have) * 100) / Math.max(1, d.need))), 0) / deeds.length);

export function missionNode(view: PlayerView, player: PlayerId, text: MissionText, orders: readonly Order[] = []): MissionNode {
  const v = viewOf(view, player, text);
  return { chapter: text.chapter, route: text.route, text, state: v?.status ?? 'unknown', view: v,
    order: player === view.me ? missionOrder(orders, text) : undefined,
    percent: percentOf(v?.deeds), done: v?.deeds?.filter((d) => d.done).length ?? 0 };
}

/** The tree's 12 missions, chapter by chapter, each row in branch order. */
export function missionRows(view: PlayerView, tree: MissionTreeText, player: PlayerId, orders: readonly Order[] = []): MissionNode[][] {
  return CHAPTERS.map((chapter) => ROUTES.map((route) => missionNode(view, player, tree.branches[route - 1]!.missions[chapter - 1]!, orders)));
}

/** The rows as the tree draws them: a chapter each, and under them the finish, which other missions of its chapter open. */
export function treeRows(rows: MissionNode[][]): MissionNode[][] {
  return rows.flatMap((row) => {
    const last = row.filter((n) => n.text.needs.some((x) => x.chapter === n.chapter));
    return last.length ? [row.filter((n) => !last.includes(n)), last] : [row];
  });
}
/** `won`: the mission it leaves scores. `open`: done once, then lost, so the way stays open but wears no gold. */
export interface TreeLink { from: number; to: number; way: 'won' | 'open' | 'shut'; either: boolean }
/** The arrows into a drawn row, by branch. */
export const linksInto = (row: readonly MissionNode[], all: readonly MissionNode[]): TreeLink[] => row.flatMap((n) => n.text.needs.flatMap((x) => {
  const from = all.find((a) => sameSlot(a, x));
  return from ? [{ from: from.route, to: n.route, way: from.state === 'scored' ? 'won' : from.state === 'lost' ? 'open' : 'shut', either: n.text.either }] : [];
}));
/** The missions this one opens, by name. */
export const opensNext = (tree: MissionTreeText, slot: Slot): string[] =>
  tree.branches.flatMap((b) => b.missions).filter((m) => m.needs.some((x) => sameSlot(x, slot))).map((m) => m.name);
/** The first mission still to be done before this one can begin. */
export function openerOf(view: PlayerView, node: MissionNode): MissionText | null {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const first = node.text.needs.find((x) => { const s = viewOf(view, view.me, x)?.status; return s !== 'scored' && s !== 'lost'; });
  return first ? missionText(faction, first.chapter, first.route) : null;
}

/** Your own missions as the sidebar, the phone and the advisor need them. */
export interface MissionSummary {
  /** Under way, nearest to done first. */
  active: MissionNode[];
  /** Ordered this turn, not under way yet. */
  beginning: MissionNode[];
  /** Can be begun now in some city of yours, and no order is given: the prompt. */
  ready: MissionNode[];
  scored: MissionNode[];
}
export function missionSummary(view: PlayerView, orders: readonly Order[] = []): MissionSummary {
  const me = view.players.find((p) => p.id === view.me);
  const nodes = (view.missions ?? []).filter((m) => m.player === view.me).flatMap((m) => {
    const text = missionText(me?.faction, m.chapter, m.route);
    return text ? [missionNode(view, view.me, text, orders)] : [];
  });
  return {
    active: nodes.filter((n) => n.state === 'active').sort((a, b) => b.percent - a.percent || a.chapter - b.chapter || a.route - b.route),
    beginning: nodes.filter((n) => n.state !== 'active' && n.order?.city != null),
    ready: nodes.filter((n) => (n.state === 'available' || n.state === 'lost') && !n.order && cityChoices(view, n, orders).some((c) => !c.blocker)),
    scored: nodes.filter((n) => n.state === 'scored'),
  };
}

export interface CityChoice extends MissionCity { name: string; population: number }

/** Your cities for a mission: the engine's list, with a city another order this turn already takes marked busy. */
export function cityChoices(view: PlayerView, node: MissionNode, orders: readonly Order[] = []): CityChoice[] {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const taken = new Map(orders.flatMap((o) => o.type === 'PursueMission' && o.city !== null && !sameSlot(o, node)
    ? [[o.city, missionText(faction, o.chapter, o.route)?.name ?? 'another mission'] as const] : []));
  const all = (node.view?.cities ?? []).flatMap((c): CityChoice[] => {
    const city = view.cities.find((x) => x.id === c.city);
    if (!city) return [];
    const other = taken.get(c.city);
    return [{ ...c, name: city.name, population: city.population, ...(other && !c.blocker ? { blocker: `Already has a mission: ${other}`, deeds: undefined } : {}) }];
  });
  return [...all.filter((c) => !c.blocker), ...all.filter((c) => c.blocker)];
}

/** The missions a city hosts now, or will from this turn's orders, whoever owns it. */
export function missionAt(view: PlayerView, city: CityId, orders: readonly Order[] = []): { text: MissionText; view?: MissionView; begins: boolean } | null {
  const order = orders.find((o): o is PursueMission => o.type === 'PursueMission' && o.city === city);
  const me = view.players.find((p) => p.id === view.me);
  if (order) {
    const text = missionText(me?.faction, order.chapter, order.route);
    if (text) return { text, view: viewOf(view, view.me, order), begins: true };
  }
  // A mission this turn's order moves away or stops is no longer the city's.
  const m = view.missions?.find((x) => x.status === 'active' && x.city === city && !(x.player === view.me && missionOrder(orders, x)));
  const text = m && missionText(view.players.find((p) => p.id === m.player)?.faction, m.chapter, m.route);
  return m && text ? { text, view: m, begins: false } : null;
}
/** The missions that score only while this city is held. */
export function missionsHeldBy(view: PlayerView, city: CityId): { text: MissionText; player: PlayerId }[] {
  return (view.missions ?? []).flatMap((m) => {
    const text = m.status === 'scored' && m.city === city ? missionText(view.players.find((p) => p.id === m.player)?.faction, m.chapter, m.route) : null;
    return text?.held ? [{ text, player: m.player }] : [];
  });
}

/** The seal a mission's city wears on the map: dashed while the mission is under way, whole while it scores for holding the city. */
export function missionSeal(view: Pick<PlayerView, 'missions'>, city: CityId): { of: PlayerId; dashed: boolean } | null {
  const here = view.missions?.filter((m) => m.city === city) ?? [];
  const m = here.find((x) => x.status === 'active') ?? here.find((x) => x.status === 'scored' && x.chapter >= HELD_FROM);
  return m ? { of: m.player, dashed: m.status === 'active' } : null;
}

/** A city panel's lines: the mission it hosts, and each one that scores while it is held. */
export function cityMissionLines(view: PlayerView, city: CityId, orders: readonly Order[] = []): string[] {
  if (!missionsOn(view)) return [];
  const at = missionAt(view, city, orders), mine = at?.view?.player === view.me || at?.begins;
  const deeds = at?.view?.deeds;
  return [
    ...(at ? [`${mine ? 'Mission' : 'A rival mission'}: ${at.text.name}${at.begins ? ', begins this turn' : deeds?.length ? `, ${deeds.filter((d) => d.done).length} of ${deeds.length} done` : ''}`] : []),
    ...missionsHeldBy(view, city).map((m) => `${m.text.name}: ${m.text.vp} VP while ${m.player === view.me ? 'you hold' : 'its empire holds'} this city`),
  ];
}

/** What you can do with a chapter's missions as its Age opens it: `open` are those whose mission above is done. */
export function chapterRule(open: readonly MissionText[], all: readonly MissionText[]): string {
  if (!open.length) return 'Finish the missions that lead to them first.';
  return open.length === all.length ? 'Begin any of them, each in a different city.' : `You can begin ${open.map((m) => m.name).join(' and ')}.`;
}
/** Your missions among these that are no longer locked. */
export const openMissions = (view: PlayerView, missions: readonly MissionText[]): MissionText[] =>
  missions.filter((m) => view.missions?.some((v) => v.player === view.me && v.chapter === m.chapter && v.route === m.route && v.status !== 'locked'));

/** What moving or stopping gives up: "the 2 deeds already done". Null when nothing is done yet. */
export function lostProgress(node: MissionNode): string | null {
  const deeds = node.view?.deeds ?? [];
  if (node.done) return node.done === 1 ? 'the deed already done' : `the ${node.done} deeds already done`;
  const begun = deeds.some((d) => d.have > 0);
  return begun ? 'the progress on its deeds' : null;
}

/** Where a mission stands, in a few words, for its node and its rows. */
export function stateWords(node: MissionNode, mine: boolean): string {
  if (node.order) return node.order.city === null ? 'Stops this turn' : node.state === 'active' ? 'Moves this turn' : 'Begins this turn';
  switch (node.state) {
    case 'active': return node.view?.deeds?.length ? `${node.done} of ${node.view.deeds.length} done` : 'Under way';
    case 'scored': return 'Done';
    case 'lost': return 'Lost';
    case 'available': return 'Can begin';
    case 'locked': return 'Locked';
    case 'unknown': return mine ? '' : 'Not begun';
  }
}
/** Yours to act on now: under way, or some city of yours can begin it. The tree lights these and nothing else. */
export const isYourMove = (view: PlayerView, node: MissionNode): boolean => !!node.order || node.state === 'active'
  || ((node.state === 'available' || node.state === 'lost') && cityChoices(view, node).some((c) => !c.blocker));
/** What is left of a mission under way: "Build a Bank, and 1 more". */
export function deedsLeft(node: MissionNode, mine: boolean): string | null {
  const words = mine ? node.text.deeds : node.text.rival_deeds, left = words.filter((_, i) => node.view?.deeds?.[i] && !node.view.deeds[i]!.done);
  return left.length ? `${left[0]}${left.length > 1 ? `, and ${left.length - 1} more` : ''}` : null;
}
export const cityOf = (view: PlayerView, m: MissionView | undefined): string | null =>
  (m?.city !== undefined ? view.cities.find((c) => c.id === m.city)?.name : undefined) ?? m?.city_name ?? null;

/** Whose trees this seat can open: yours, then every empire you have met. */
export function treeOwners(view: PlayerView, unmet: (team: number) => boolean): PlayerId[] {
  return view.players.filter((p) => p.id === view.me || (p.alive && !unmet(p.team))).sort((a, b) => Number(b.id === view.me) - Number(a.id === view.me) || a.id - b.id).map((p) => p.id);
}
