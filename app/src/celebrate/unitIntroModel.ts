import type { Event, Faction, PlayerView, UnitKind } from '../types';
import { itemName, itemSummary, itemDescription, UNIT_KINDS, FACTIONS, UNIT_STATS, unitStatsFor, NO_CLASS_BONUS, RULES, unitClass, unitEraTier } from '../data';
import { hasUnlimitedAirRange, isAircraft, strikeRange } from '../airText';
import { unitArtSlug } from '../unitArt';
import type { Moment } from './moments';

export type UnitIntroId = string;
export interface UnitIntroCard { id: UnitIntroId; kind: UnitKind; faction: Faction }
/** Reuse the existing art identity, including faction replacements; films may arrive later. */
export const unitIntroId = (kind: UnitKind, faction: Faction): UnitIntroId | null =>
  unitArtSlug(kind, faction);
const eligibleIds = new Set(FACTIONS.flatMap(faction => UNIT_KINDS.map(kind => unitIntroId(kind, faction)).filter(id => id !== null)));
const validHistory = (value: unknown): value is string => {
  if (typeof value !== 'string') return false;
  const match = /^(\d+):([a-z-]+)$/.exec(value);
  return !!match?.[2] && eligibleIds.has(match[2]);
};
const key = (owner: number, id: UnitIntroId) => `${owner}:${id}`;
/** UI history travels with exported saves. Older saves baseline their existing units, without a backlog. */
export function baselineUnitIntros(views: PlayerView[], saved: unknown = []): string[] {
  const seen = new Set(Array.isArray(saved) ? saved.filter(validHistory) : []);
  for (const view of views) {
    const faction = view.players.find(p => p.id === view.me)?.faction;
    if (!faction) continue;
    for (const unit of [...view.units, ...(view.aircraft ?? [])].filter(u => u.owner === view.me)) {
      const id = unitIntroId(unit.kind, faction);
      if (id) seen.add(key(view.me, id));
    }
  }
  return [...seen];
}
const sentence = (text: string) => text.trim().replace(/[.!]$/, '');
/** The lead line sits above the stats, so the text below them drops any sentence that repeats it. */
const withoutLead = (description: string, lead: string) =>
  description.split(/(?<=\.)\s+/).filter(part => sentence(part) !== sentence(lead)).join(' ');
export function unitIntroCopy(card: UnitIntroCard) {
  const item = { kind: 'Unit' as const, unit: card.kind };
  const stats = unitStatsFor(card.faction, card.kind);
  const base = UNIT_STATS[card.kind];
  // Shared unit text names the standard move count; a faction bonus (Germany's armour) must not contradict the stat row.
  const moves = (text: string) => stats.moves === base.moves ? text : text.replaceAll(`${base.moves} moves`, `${stats.moves} moves`);
  const full = itemDescription(item, card.faction);
  // The stat row already shows strength and moves, so a standard unit's card keeps only the rule text.
  const description = card.id === 'keshig' ? 'Each turn it shoots or charges, never both. A shot never moves it.'
    : isAircraft(card.kind) ? stats.blurb : full.startsWith(`${stats.strength} strength`) ? base.blurb : full;
  const summary = moves(itemSummary(item, card.faction));
  // This card has no class line, so the rule stands here. Ranged units get no class bonus in any era.
  const cls = unitClass(card.kind);
  const noClassBonus = (cls === 'Melee' || cls === 'Mounted') && unitEraTier(card.kind) >= RULES.triangleEndsAtEraTier;
  return { name: itemName(item, card.faction), summary, description: [withoutLead(moves(description), summary), noClassBonus && NO_CLASS_BONUS].filter(Boolean).join(' '), stats, aircraft: isAircraft(card.kind), strikeRange: !isAircraft(card.kind) ? null : hasUnlimitedAirRange(card.kind) ? 'Map' : strikeRange(card.kind), guide: card.kind === 'Settler' ? 'cities' as const : card.kind === 'Scout' ? 'start' as const : 'combat' as const };
}
/** Only successful, resolved acquisitions, never unlocks, orders, or a newly visible rival. */
export function unitIntroMoments(events: Event[], before: PlayerView | null, after: PlayerView, history: string[]): Moment[] {
  if (!before) return [];
  const faction = after.players.find(p => p.id === after.me)?.faction;
  if (!faction) return [];
  const result: Moment[] = [];
  events.forEach((event, eventIndex) => {
    const kind = event.type === 'UnitUpgraded' ? event.to :
      (event.type === 'ProductionCompleted' || event.type === 'ItemBought') && event.item.kind === 'Unit' ? event.item.unit : null;
    if (!kind || !('owner' in event) || event.owner !== after.me) return;
    const id = unitIntroId(kind, faction);
    if (!id || history.includes(key(after.me, id))) return;
    const beforeUnits = isAircraft(kind) ? before.aircraft ?? [] : before.units;
    const afterUnits = isAircraft(kind) ? after.aircraft ?? [] : after.units;
    const unit = afterUnits.find(u => u.owner === after.me && u.kind === kind &&
      (event.type === 'UnitUpgraded' ? u.id === event.unit && beforeUnits.some(old => old.id === u.id && old.kind !== kind) : !beforeUnits.some(old => old.id === u.id)));
    if (!unit) return;
    history.push(key(after.me, id));
    const card = { id, kind, faction };
    result.push({ id: `unit-intro:${after.turn}:${after.me}:${id}`, eventIndex, tier: 'major', owner: after.me, faction,
      partner: false, at: 'pos' in unit ? unit.pos : after.cities.find(city => city.id === unit.city)?.pos ?? null, title: unitIntroCopy(card).name, effect: '', lore: '', details: [], deltas: [], unitIntro: card });
  });
  return result;
}

const ONLINE_MEMORY = 'legatum.unit-intros.v1';
/** Stable protocol game id, never a seed or seat credential. Browser-local guest history survives rejoin. */
export function onlineUnitIntros(gameId: string | null, owner: number, seen?: string[]): string[] {
  if (!gameId) return [];
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(ONLINE_MEMORY) ?? '{}');
    const records = raw && typeof raw === 'object' && !Array.isArray(raw) ? raw as Record<string, unknown> : {};
    const identity = JSON.stringify([gameId, owner]);
    if (seen) {
      const entries = Object.entries(records).filter(([k]) => k !== identity).slice(-63);
      localStorage.setItem(ONLINE_MEMORY, JSON.stringify(Object.fromEntries([...entries, [identity, baselineUnitIntros([], seen)]])));
    }
    return baselineUnitIntros([], seen ?? records[identity]);
  } catch { return baselineUnitIntros([], seen); }
}
