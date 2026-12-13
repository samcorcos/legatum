// The naming ceremony (core `rules::battle_record`): the turn after a unit takes its third veteran promotion, it
// earns a name drawn from its battle record, and a held card announces it. An aircraft's third air promotion earns it a
// nose-art name of its people the same way.
import type { BattleRecord, Event, Faction, Hex, NameDeed, PlayerView, UnitKind } from '../types';
import type { Moment } from './moments';

export interface NamingCard {
  unit: number; kind: UnitKind; faction?: Faction;
  /** The name it carries now (a rename queued later replaces it on the map and the unit card). */
  name: string; deed: NameDeed; place: string; level: number;
  record: BattleRecord; at: Hex;
  /** A based aircraft: its name is a nose-art name of its people (core `battle_record::earned_air_name`). */
  air?: boolean;
}

/** One held ceremony card per own unit named this turn. */
export function namingMoments(events: readonly Event[], after: PlayerView): Moment[] {
  const faction = after.players.find((p) => p.id === after.me)?.faction;
  const out: Moment[] = [];
  events.forEach((e, eventIndex) => {
    if (e.type !== 'UnitNamed' || e.owner !== after.me) return;
    const unit = after.units.find((u) => u.id === e.unit && u.owner === after.me);
    const plane = unit ? undefined : after.aircraft?.find((a) => a.id === e.unit && a.owner === after.me);
    const named = unit ?? plane;
    if (!named) return;
    const at = unit ? unit.pos : after.cities.find((c) => c.id === plane!.city)?.pos ?? e.at;
    const naming: NamingCard = {
      unit: named.id, kind: named.kind, faction, name: named.name ?? e.name, deed: e.deed, place: e.place,
      level: named.level ?? 0, record: named.record ?? {}, at, ...(plane ? { air: true } : {}),
    };
    out.push({ id: `naming:${after.turn}:${after.me}:${named.id}`, eventIndex, tier: 'major', owner: after.me,
      faction: faction ?? 'Rome', partner: false, at, title: naming.name, effect: '', lore: '', details: [], deltas: [], naming });
  });
  return out;
}
