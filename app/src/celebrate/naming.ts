// The naming ceremony (core `rules::battle_record`): the turn after a unit takes its third veteran promotion, it
// earns a name drawn from its battle record, and a held card announces it.
import type { BattleRecord, Event, Faction, Hex, NameDeed, PlayerView, UnitKind } from '../types';
import type { Moment } from './moments';

export interface NamingCard {
  unit: number; kind: UnitKind; faction?: Faction;
  /** The name it carries now (a rename queued later replaces it on the map and the unit card). */
  name: string; deed: NameDeed; place: string; level: number;
  record: BattleRecord; at: Hex;
}

/** One held ceremony card per own unit named this turn. */
export function namingMoments(events: readonly Event[], after: PlayerView): Moment[] {
  const faction = after.players.find((p) => p.id === after.me)?.faction;
  const out: Moment[] = [];
  events.forEach((e, eventIndex) => {
    if (e.type !== 'UnitNamed' || e.owner !== after.me) return;
    const unit = after.units.find((u) => u.id === e.unit && u.owner === after.me);
    if (!unit) return;
    const naming: NamingCard = {
      unit: unit.id, kind: unit.kind, faction, name: unit.name ?? e.name, deed: e.deed, place: e.place,
      level: unit.level ?? 0, record: unit.record ?? {}, at: unit.pos,
    };
    out.push({ id: `naming:${after.turn}:${after.me}:${unit.id}`, eventIndex, tier: 'major', owner: after.me,
      faction: faction ?? 'Rome', partner: false, at: unit.pos, title: naming.name, effect: '', lore: '', details: [], deltas: [], naming });
  });
  return out;
}
