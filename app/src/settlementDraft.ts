// Limited wars (Beta): the settlement being drafted on the peace table, desktop and phone.
import { useMemo, useState } from 'react';
import { queueDiplomacy } from './diplomacy';
import { backlash, ours, settlementSpeaker, type Backlash } from './limitedWars';
import { useGame } from './store';
import type { CityId, ClaimView, DiplomaticAction, Order, PeaceProposal, PlayerView, WarFront } from './types';

export type SettlementAnswer = 'yes' | 'no' | 'human' | 'unknown';

export interface SettlementDraft {
  front: WarFront;
  held: ClaimView[]; lost: ClaimView[]; others: ClaimView[];
  cities: CityId[];
  toggle(city: CityId): void;
  answer: SettlementAnswer;
  backlash: Backlash[];
  action: DiplomaticAction | undefined;
  blocked: string | null;
  /** The table shows their open offer exactly: there is nothing new to send. */
  unchanged: boolean;
  propose(): boolean;
}

/** The settlement on the table with `team`: it opens on their offer, else on each side keeping what it holds. */
export function useSettlementDraft(view: PlayerView, front: WarFront, offer?: PeaceProposal): SettlementDraft {
  const client = useGame((s) => s.client);
  const queued = useGame((s) => (s.orders[s.seat] ?? []).find((o): o is Extract<Order, { type: 'ProposeSettlement' }> => o.type === 'ProposeSettlement' && o.to === front.enemy));
  const all = front.cities ?? [];
  const theirs = offer?.settlement?.cities;
  const [cities, setCities] = useState<CityId[]>(() => queued?.cities
    ?? (theirs ? theirs.filter((id) => all.some((c) => c.city === id)) : all.filter((c) => c.kept).map((c) => c.city)));
  const held = all.filter((c) => c.holder !== c.legal && ours(view, c.holder));
  const lost = all.filter((c) => c.holder !== c.legal && !ours(view, c.holder));
  const others = all.filter((c) => c.holder === c.legal);
  const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === front.enemy);
  const lead = settlementSpeaker(view, front.enemy);
  const key = [...cities].sort((a, b) => a - b).join(',');
  const answer = useMemo<SettlementAnswer>(() => {
    if (!lead) return 'human';
    const says = client?.settlementAnswer?.(view.me, lead.id, cities);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, lead?.id, key]);
  const blocked = view.finished ? 'The game is over' : action?.blocked_reason ?? (action ? null : 'Peace can’t be offered now');
  // A plain Peace offer moves no city.
  const unchanged = !!offer && [...(theirs ?? [])].sort((a, b) => a - b).join(',') === key;
  return {
    front, held, lost, others, cities, answer, action, blocked, unchanged,
    toggle: (city) => setCities((now) => (now.includes(city) ? now.filter((c) => c !== city) : [...now, city])),
    backlash: backlash(view, front, cities),
    propose: () => {
      if (blocked || unchanged) return false;
      const order: Order = { type: 'ProposeSettlement', to: front.enemy, cities: [...cities].sort((a, b) => a - b) };
      useGame.getState().editOrders((orders) => queueDiplomacy(orders, order, view));
      return true;
    },
  };
}
