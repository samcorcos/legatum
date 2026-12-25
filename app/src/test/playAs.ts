import type { Faction, PlayerView } from '../types';

/** The view with this player leading `faction`. Whoever led it takes their old one, so no two empires share a name. */
export function playAs<V extends Pick<PlayerView, 'players'>>(view: V, id: number, faction: Faction): V {
  const old = view.players.find((p) => p.id === id)!.faction;
  return { ...view, players: view.players.map((p) => (p.id === id ? { ...p, faction } : p.faction === faction ? { ...p, faction: old } : p)) };
}
