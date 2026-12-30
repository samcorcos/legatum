// Limited wars (Beta): the settlement being drafted on the peace table, desktop and phone.
import { useCallback, useMemo, useState } from 'react';
import { queueDiplomacy } from './diplomacy';
import { actButton, actTitle, backlash, fallenLines, ourAct, ours, settlementSpeaker, type Backlash } from './limitedWars';
import { empireTitle } from './empires';
import { withThe } from './resources';
import { useGame } from './store';
import type { CityId, ClaimView, DiplomaticAction, Order, PeaceProposal, PlayerView, WarFront } from './types';

export type SettlementAnswer = 'yes' | 'no' | 'human' | 'unknown';

export interface SettlementDraft {
  front: WarFront;
  held: ClaimView[]; lost: ClaimView[]; others: ClaimView[];
  cities: CityId[];
  toggle(city: CityId): void;
  /** Put a whole treaty on the table. */
  set(cities: readonly CityId[]): void;
  /** Every city your team occupies at once. */
  keepAll(keep: boolean): void;
  answer: SettlementAnswer;
  /** What they would say to other cities. */
  ask(cities: CityId[]): SettlementAnswer;
  backlash: Backlash[];
  action: DiplomaticAction | undefined;
  blocked: string | null;
  /** The table shows their open offer exactly: there is nothing new to send. */
  unchanged: boolean;
  /** They have no free city: these terms need no signature. */
  impose: boolean;
  /** What these terms are called, and the button that sends them. */
  title: string; button: string;
  /** The empires they put out of the game, a line each. */
  fallen: string[];
  propose(): boolean;
}

const same = (a: readonly CityId[], b: readonly CityId[]) => a.length === b.length && a.every((id) => b.includes(id));

/** The settlement on the table with `team`: it opens on their offer, else on each side keeping what it holds; `first` is a city asked for besides.
 *  `whole` holds all of their offer while it is untouched: they can ask for a free city of yours, which you can never offer. */
export function useSettlementDraft(view: PlayerView, front: WarFront, offer?: PeaceProposal, { first, whole = false }: { first?: CityId; whole?: boolean } = {}): SettlementDraft {
  const client = useGame((s) => s.client);
  const queued = useGame((s) => (s.orders[s.seat] ?? []).find((o): o is Extract<Order, { type: 'ProposeSettlement' }> => o.type === 'ProposeSettlement' && o.to === front.enemy));
  const impose = !!front.impose;
  // An imposed Peace keeps only cities your team occupies.
  const all = (front.cities ?? []).filter((c) => !impose || c.holder !== c.legal);
  const theirs = offer?.settlement?.cities;
  /** What a draft can hold: their exact terms, or cities the front lists. */
  const valid = (next: readonly CityId[]) => (whole && theirs && same(next, theirs) ? [...theirs] : next.filter((id) => all.some((c) => c.city === id)));
  const [cities, setCities] = useState<CityId[]>(() => withCity(first, queued?.cities
    ?? (impose ? all.filter((c) => ours(view, c.holder)).map((c) => c.city) : theirs ? valid(theirs) : all.filter((c) => c.kept).map((c) => c.city))));
  const held = all.filter((c) => c.holder !== c.legal && ours(view, c.holder));
  const lost = all.filter((c) => c.holder !== c.legal && !ours(view, c.holder));
  const others = all.filter((c) => c.holder === c.legal);
  const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === front.enemy);
  const lead = settlementSpeaker(view, front.enemy);
  const key = [...cities].sort((a, b) => a - b).join(',');
  const ask = useCallback((asked: CityId[]): SettlementAnswer => {
    if (!lead) return 'human';
    const says = client?.settlementAnswer?.(view.me, lead.id, asked);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, lead?.id]);
  const blocked = view.finished ? 'The game is over' : impose ? null : action?.blocked_reason ?? (action ? null : 'Peace can’t be offered now');
  // A plain Peace offer moves no city.
  const unchanged = !impose && !!offer && same(cities, theirs ?? []);
  const answer = useMemo(() => (unchanged ? 'unknown' : ask(cities)), [ask, key, unchanged]);
  const act = ourAct(view, { to: front.enemy, cities, impose });
  // A counter-offer that asks for nothing is still named as one.
  const countering = !!offer && !impose;
  const title = countering && act !== 'surrender' ? `Your counter-offer to ${withThe(empireTitle(view, front.enemy))}` : act === 'offer' ? `Peace with ${withThe(empireTitle(view, front.enemy))}` : actTitle(view, front.enemy, act);
  const button = actButton(view, front.enemy, act);
  return {
    title, button, fallen: fallenLines(view, front.enemy, { cities, claims: front.cities ?? [], proposer: view.me }).map((l) => l.text),
    front, held, lost, others, cities, answer, ask, action, blocked, unchanged, impose,
    toggle: (city) => setCities((now) => (now.includes(city) ? now.filter((c) => c !== city) : [...now, city])),
    set: (next) => setCities(valid(next)),
    keepAll: (keep) => setCities((now) => [...now.filter((c) => !held.some((h) => h.city === c)), ...(keep ? held.map((h) => h.city) : [])]),
    backlash: backlash(view, front, cities, impose ? 'at_signing' : 'at_answer'),
    propose: () => {
      if (blocked || unchanged) return false;
      const order: Order = { type: 'ProposeSettlement', to: front.enemy, cities: [...cities].sort((a, b) => a - b), ...(impose && { impose }) };
      useGame.getState().editOrders((orders) => queueDiplomacy(orders, order, view));
      return true;
    },
  };
}

const withCity = (city: CityId | undefined, cities: CityId[]) => (city === undefined || cities.includes(city) ? cities : [...cities, city]);
const lowerThe = (name: string) => name.replace(/^The /, 'the ');

/** Their answer to the cities on the table: an AI empire's is live, a player's is their own. */
export function settlementVerdict(d: SettlementDraft, they: string): { tone: 'yes' | 'no' | 'muted'; text: string } | null {
  if (d.unchanged || d.impose) return null;
  return d.answer === 'yes' ? { tone: 'yes', text: `${they} would sign this now.` }
    : d.answer === 'no' ? { tone: 'no', text: `${they} won’t sign this now.` }
      : d.answer === 'human' ? { tone: 'muted', text: `A player leads ${lowerThe(they)}: they answer for themselves.` } : null;
}
