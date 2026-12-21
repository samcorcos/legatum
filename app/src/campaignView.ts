// Campaigns in words: what the offer, the army card, This turn's row and the dispatch say, with no JSX. Shared by the
// desktop campaign cards (ui/Campaigns.tsx) and the phone's (mobile/campaigns/), so the two never disagree. The rules
// themselves (who is in a campaign, its phase, the offer) are campaigns.ts.
import { create } from 'zustand';
import { CAMPAIGN_GATHER_RADIUS, PREPARED_PERCENT, campaignPhase, hostileOwner, type Campaign } from './campaigns';
import { itemName, pluralUnit } from './data';
import { atWar } from './diplomacy';
import { distance } from './hex';
import { useGame } from './store';
import type { CityView, Event, Order, PlayerView, UnitView } from './types';

export function campaignUnitName(view: PlayerView, u: UnitView): string {
  return itemName({ kind: 'Unit', unit: u.kind }, view.players.find((p) => p.id === u.owner)?.faction);
}

/** "3 Horse Archers, 1 Horseman", most numerous first. */
export function armyWords(view: PlayerView, units: UnitView[]): string {
  const counts = new Map<string, number>();
  for (const u of units) counts.set(campaignUnitName(view, u), (counts.get(campaignUnitName(view, u)) ?? 0) + 1);
  return [...counts.entries()].sort((a, b) => b[1] - a[1]).map(([n, k]) => `${k} ${k > 1 ? pluralUnit(n) : n}`).join(', ');
}

/** A city's health and Walls together, as the army sees what it must break. */
export const cityDefence = (c: CityView) => ({ now: c.hp + (c.walls_hp ?? 0), max: c.max_hp + (c.walls_max_hp ?? 0) });

/** Enemy military the army can see within 2 tiles of the city (War declared this turn counts). */
export function inTheWay(view: PlayerView, orders: readonly Order[], city: CityView): UnitView[] {
  return view.units.filter((u) => u.military && u.owner !== view.me && hostileOwner(view, orders, u.owner) && distance(u.pos, city.pos) <= 2);
}

/** The campaign's stage in a sentence: marching, how many are in place, or the prepared assault's turns left. */
export function stageLine(c: Campaign): string {
  const { phase, inPlace } = campaignPhase(c);
  const name = c.target?.name ?? 'the city';
  const prepared = c.record?.prepared_left ?? 0;
  if (phase === 'March') return `Marching on ${name}.`;
  if (phase === 'Gather') return `${inPlace} of ${c.members.length} within ${CAMPAIGN_GATHER_RADIUS} tiles of ${name}. With all of them there, attacks get +${PREPARED_PERCENT}%.`;
  return prepared > 0 ? `Prepared assault: +${PREPARED_PERCENT}% on attacks for ${prepared} more turn${prepared === 1 ? '' : 's'} of fighting.` : `Attacking ${name}.`;
}

/** The city's Walls in a few words, for the offer. */
export const wallsWords = (city: CityView): string => (city.walls_breached ? 'Walls broken' : !city.walls ? 'No Walls' : `Walls level ${city.walls_level ?? 1}`);

/** The nearest known city within `range` tiles, if any. */
function nearestCity(view: PlayerView, at: { q: number; r: number }, range: number): CityView | null {
  return view.cities.filter((c) => distance(c.pos, at) <= range).sort((a, b) => distance(a.pos, at) - distance(b.pos, at) || a.id - b.id)[0] ?? null;
}

/** "In Agra", "Near Agra" (within 3 tiles) or "4 tiles away" (from the target). */
export function whereIs(view: PlayerView, at: { q: number; r: number }, city: CityView): string {
  const home = view.cities.find((c) => distance(c.pos, at) === 0);
  if (home) return `In ${home.name}`;
  const near = nearestCity(view, at, 3);
  if (near) return `Near ${near.name}`;
  const n = distance(at, city.pos);
  return `${n} ${n === 1 ? 'tile' : 'tiles'} away`;
}

/** Rows the offer lists at most; a larger army shows the rest as a count. */
export const OFFER_UNIT_ROWS = 3;

/**
 * The units an offer would send, grouped by kind and where they stand ("3 Horsemen · Near Agra", "Rifleman · In
 * Therapne"), so a unit sent there by mistake shows as itself, not hidden in a count. `health`: the one hurt unit's
 * health, or how many of a group are hurt. Past `OFFER_UNIT_ROWS` groups, the rest are one line.
 */
export function offerGroups(view: PlayerView, units: UnitView[], city: CityView) {
  const groups = new Map<string, { name: string; where: string; us: UnitView[] }>();
  for (const u of units) {
    const name = campaignUnitName(view, u), where = whereIs(view, u.pos, city), key = `${name}|${where}`;
    groups.set(key, { name, where, us: [...(groups.get(key)?.us ?? []), u] });
  }
  const all = [...groups.values()];
  const shown = all.length > OFFER_UNIT_ROWS ? all.slice(0, OFFER_UNIT_ROWS - 1) : all;
  const rest = all.slice(shown.length).flatMap((g) => g.us);
  const hurt = (us: UnitView[]) => us.filter((u) => u.hp < 100);
  return {
    rows: shown.map(({ name, where, us }) => {
      const h = hurt(us);
      return { key: `${name}|${where}`, kind: us[0]!.kind, label: us.length > 1 ? `${us.length} ${pluralUnit(name)}` : name, where,
        health: h.length === 0 ? null : us.length === 1 ? `${us[0]!.hp} health` : `${h.length} hurt`, hurt: h.length > 0 };
    }),
    rest: rest.length ? { label: `And ${armyWords(view, rest)}`, hurt: hurt(rest).length } : null,
  };
}

/** The nearest enemy city at War to the army (by its first unit's distance), if any is known. */
export function nextTarget(view: PlayerView, army: UnitView[]): CityView | null {
  const from = army[0]!.pos;
  return view.cities.filter((c) => c.owner !== view.me && atWar(view, c.owner))
    .sort((a, b) => distance(a.pos, from) - distance(b.pos, from) || a.id - b.id)[0] ?? null;
}

export type CampaignDispatch = Extract<Event, { type: 'CampaignEnded' | 'CampaignStalled' }>;

/** How many of this turn report's dispatches the player has closed. */
const useDispatchSeen = create<{ report: unknown; n: number }>(() => ({ report: null, n: 0 }));

/** The dispatch on screen now, if any: they wait for the turn report to close, then show one at a time. */
export function useOpenDispatch(): { e: CampaignDispatch; close: () => void } | null {
  const me = useGame((s) => s.views?.[s.seat]?.me);
  const report = useGame((s) => s.report);
  const events = useGame((s) => s.report?.events[s.seat]);
  const reportOpen = useGame((s) => s.reportOpen);
  const seen = useDispatchSeen();
  if (me === undefined || !report || !events || reportOpen) return null;
  const all = events.filter((e): e is CampaignDispatch => ((e.type === 'CampaignEnded' && e.reason === 'Taken') || e.type === 'CampaignStalled') && e.owner === me);
  const done = seen.report === report ? seen.n : 0;
  const e = all[done];
  return e ? { e, close: () => useDispatchSeen.setState({ report, n: done + 1 }) } : null;
}
