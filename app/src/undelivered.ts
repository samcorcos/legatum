// Trade that doesn't arrive (#3695; user, 2026-12-28): what a running deal promises you, held up by a blocked road or by
// a seller that can't supply it. The core says only that nothing passes, never what blocks the road or where, so
// neither does this.
import { empireIfMet } from './empires';
import { dealsOn, roadTo } from './deals';
import { feel } from './feel';
import { listEmpires } from './resources';
import { useGame } from './store';
import type { PlayerId, PlayerView, SupplyView, TeamId } from './types';

export interface UndeliveredTrade {
  partner: PlayerId;
  team: TeamId;
  /** "4 Coal", "6 Gold a turn", "3 Food a turn". */
  goods: string[];
  /** No open road reaches them. False: the road is open and they can't supply it. */
  blocked: boolean;
  /** You send them something too, which stays with you while the road is blocked. */
  sending: boolean;
}

const partnerName = (view: PlayerView, id: PlayerId): string => listEmpires([empireIfMet(view, id)]);

/** Every partner whose goods for you don't arrive this turn, strategic resources first. */
export function undeliveredTrades(view: PlayerView): UndeliveredTrade[] {
  const out = new Map<PlayerId, UndeliveredTrade>();
  const d = view.diplomacy;
  const blocked = new Set(d?.blocked_partners ?? []);
  const live = <T extends { from: PlayerId; to: PlayerId; turns_left: number }>(deals: readonly T[] | undefined) =>
    (deals ?? []).filter((x) => x.turns_left > 0);
  const all = [...live(d?.resource_deals), ...live(d?.gpt_deals), ...live(d?.food_deals)];
  const add = (partner: PlayerId, goods: string) => {
    const team = view.players.find((p) => p.id === partner)?.team;
    if (team === undefined) return;
    const row = out.get(partner) ?? { partner, team, goods: [], blocked: blocked.has(partner), sending: all.some((x) => x.from === view.me && x.to === partner) };
    row.goods.push(goods);
    out.set(partner, row);
  };
  for (const s of view.supply ?? []) for (const u of s.undelivered ?? []) add(u.from, `${u.amount} ${s.resource}`);
  const sum = (deals: readonly { from: PlayerId; to: PlayerId; n: number }[], unit: string) => {
    for (const from of blocked) {
      const n = deals.filter((x) => x.from === from && x.to === view.me).reduce((t, x) => t + x.n, 0);
      if (n > 0) add(from, `${n} ${unit} a turn`);
    }
  };
  sum(live(d?.gpt_deals).map((x) => ({ ...x, n: x.gold_per_turn })), 'Gold');
  sum(live(d?.food_deals).map((x) => ({ ...x, n: x.food_per_turn })), 'Food');
  return [...out.values()];
}

/** "4 Coal not arriving", "4 Coal and 6 Gold a turn not arriving". */
export const undeliveredTitle = (t: UndeliveredTrade): string =>
  `${t.goods.length < 2 ? t.goods.join('') : `${t.goods.slice(0, -1).join(', ')} and ${t.goods[t.goods.length - 1]}`} not arriving`;

/** On the partner's own page: whether running deals with them pass, and whether a new one could. A running deal is judged by
 *  what the core says of its road, a new one by the roads you know. */
export function tradeRoadLines(view: PlayerView, team: TeamId): string[] {
  if (!dealsOn(view)) return [];
  const blocked = (view.diplomacy.blocked_partners ?? []).filter((id) => view.players.find((p) => p.id === id)?.team === team);
  if (blocked.length) return blocked.map((id) => `The road to ${partnerName(view, id)} is blocked. Deliveries and payments pause until a road is open.`);
  return roadTo(view, team) ? [] : ['No known road for a new deal. It must connect your cities through peaceful territory.'];
}

/** Opens the deal with that partner. */
export const openTrade = (team: TeamId) => {
  useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: team, reportOpen: false, techOpen: false });
  feel.select();
};

/** Why, and what it means for you. */
export function undeliveredWhy(view: PlayerView, t: UndeliveredTrade): string {
  const who = partnerName(view, t.partner);
  if (!t.blocked) return `Your deal with ${who} is still on, but they can't supply it now, so you don't have it.`;
  return t.sending ? `The road to ${who} is blocked. Neither side gets its shipment.` : `The road to ${who} is blocked, so you can't use this shipment.`;
}

/** The same for one resource, on its own supply tip: "4 Coal from Byzantium isn't arriving: the road is blocked." */
export const undeliveredLines = (view: PlayerView, s: SupplyView): string[] => (s.undelivered ?? []).map((u) =>
  `${u.amount} ${s.resource} from ${partnerName(view, u.from)} isn't arriving: ${u.road_blocked ? 'the road is blocked' : "they can't supply it now"}.`);
