// The deal being drafted on a deal table (Civ 6's two-column trade screen): the agreement, the Gold, Gold a turn and
// strategic resources on either side, their live answer, the forecasts and why it cannot be sent. Shared by the
// desktop plate (celebrate/DealTable.tsx) and the phone page (mobile/pages/race/DealPage.tsx), which differ only in
// how they draw it. Pure apart from React state: no JSX.
import { useState } from 'react';
import {
  clampDealGold, clampDealGpt, clampDealResource, dealsOn, freeExportableResource, freeGold, freeGpt, giftRecipient, MAX_DEAL_RESOURCE, mutuallyRevealedResources,
  offerGoldForecast, offerGptForecast, offerResourcesForecast, theirExportableResource, withDealTerms, type DealForecast,
} from './deals';
import { actionLines, type ForYou } from './diplomacyTerms';
import { queueDiplomacy, relationWith, treatyLabel, withoutOrdersTo } from './diplomacy';
import { isNoGoldPlayer } from './data';
import { empireHeadName } from './empires';
import { replacesText } from './offerStatus';
import { DEAL_KINDS, firstDealKind, joinWarText, proposeAction, unavailableReason } from './quickTrade';
import { thousands } from './score';
import { useGame } from './store';
import type { DiplomaticAction, PlayerView, Resource, ResourceTerm, TeamId, TreatyKind } from './types';
import { acceptsAt, useDealQuote, type DealQuote } from './ui/dealQuotes';

export interface SideResource { resource: Resource; amount: number; max: number; forecast?: DealForecast }
export interface AddableResource { resource: Resource; spare: number }

/** Their answer to the terms on the table, in words (pillar 5: no guessing). `strong` leads in bold. */
export type DealVerdict = { tone: 'muted' | 'yes' | 'no'; strong?: string; text: string; retry?: true };

/** How the deal table names the other side: its people, plural ("the Mongols"). */
export function dealName(view: PlayerView, team: TeamId): string {
  return empireHeadName(view, team);
}

/** `dealName` to start a sentence ("The Mongols"). */
export function dealSubject(view: PlayerView, team: TeamId): string {
  return dealName(view, team).replace(/^the /, 'The ');
}

export function dealVerdict(view: PlayerView, team: TeamId, kind: TreatyKind, gold: number, gpt: number, hasResources: boolean, quote: DealQuote): DealVerdict | null {
  const name = dealName(view, team);
  const they = dealSubject(view, team);
  if (kind === 'Trade' && gold === 0 && gpt === 0 && !hasResources) return { tone: 'muted', text: 'Add Gold, Gold a turn, or a strategic resource to see their price.' };
  if (quote.status === 'none') {
    const text = quote.reason === 'human' ? `${they} answer for themselves: a player leads them.`
      : quote.reason === 'unsupported' ? `Live price quotes aren’t available for ${name} in this mode.`
        : quote.reason === 'gpt' ? 'This game can’t price Gold a turn. Remove it to see their answer.'
          : quote.reason === 'resources' ? 'This game can’t price strategic resources or Trade deals here.'
            : null;
    return text ? { tone: 'muted', text } : null;
  }
  if (quote.status === 'asking') return { tone: 'muted', text: `Asking ${name}…` };
  if (quote.status === 'failed') return { tone: 'muted', text: 'No reply yet.', retry: true };
  const q = quote.quote;
  const treaty = treatyLabel(kind);
  // A refusal leads with what they won't do and gives the engine's reason when it has one.
  const refusal = (line: string): DealVerdict => (q.reason ? { tone: 'no', strong: line, text: q.reason } : { tone: 'no', text: line });
  if (q.no_answer) return refusal(`${they} won’t answer any ${treaty} offer this turn.`);
  if (!q.acceptable) return refusal(`${they} won’t agree to ${treaty} at any price right now.`);
  const price = q.gold > 0 ? `you pay ${thousands(q.gold)} Gold` : q.gold < 0 ? `they pay you up to ${thousands(-q.gold)} Gold` : 'no Gold either way';
  const withTerms = hasResources ? ', with the terms on the table' : gpt !== 0 ? ', with the Gold a turn on the table' : '';
  if (acceptsAt(q, gold)) return { tone: 'yes', strong: `${they} would accept these terms now.`, text: `Their price: ${price}${withTerms}.` };
  return { tone: 'no', strong: `${they} want more.`, text: `They accept if ${price}${withTerms}.` };
}

function normalizeResources(list: readonly ResourceTerm[] | undefined): ResourceTerm[] {
  return (list ?? []).map((t) => ({ resource: t.resource, amount: clampDealResource(t.amount) })).filter((t) => t.amount !== 0);
}

const termsKey = (gold: number, gpt: number, resources: readonly ResourceTerm[]) =>
  `${gold}:${gpt}:${[...resources].sort((a, b) => a.resource.localeCompare(b.resource)).map((t) => `${t.resource}=${t.amount}`).join(',')}`;

export interface DealDraft {
  kind: TreatyKind | null; setKind(k: TreatyKind): void;
  /** From your side: positive you pay, negative they pay. */
  gold: number; setGold(n: number): void;
  gpt: number; setGpt(n: number): void;
  resources: ResourceTerm[]; setResource(resource: Resource, signedAmount: number): void;
  quote: DealQuote; retry(): void;
  action: DiplomaticAction | undefined;
  /** Your Gold and Gold a turn free after the other queued orders (an order to this empire is replaced, so not counted). */
  freeGold: number; freeGpt: number;
  forecasts: DealForecast[];
  /** The Gold and Gold a turn forecasts on their own, for a table that says each under its term (a lease's is on its `SideResource`). */
  goldForecast: DealForecast | null; gptForecast: DealForecast | null;
  /** Why the agreement cannot be offered at all. */
  engineBlocked: string | null;
  /** Why these terms cannot be sent (the first reason). */
  blocked: string | null;
  supplyError: boolean;
  deals: boolean;
  /** Gold and Gold a turn can be on the table: both sides use Gold (as a gift needs, `canGiftTo`). */
  goldBoth: boolean;
  /** Each agreement's chip, with why it is off. */
  kinds: { kind: TreatyKind; why: string | null }[];
  ours: SideResource[]; theirs: SideResource[]; ourAddable: AddableResource[]; theirAddable: AddableResource[];
  consequences: ForYou[]; joins: string | null; replaces: string | null;
  canAsk: boolean;
  /** Their price in Gold from your side when they would agree (negative: they pay you); null while not known. */
  price: number | null;
  /** Their price is more Gold than you have free after the other queued orders: What would it take? can't meet it
   * (the phone then says so instead of showing it; the desktop's error under the Gold says it after the tap). */
  overBudget: boolean;
  /** Their answer at these terms: yes, they want more, no; null while it is not known. */
  answer: 'yes' | 'more' | 'no' | null;
  verdict: DealVerdict | null;
  /** What would it take?: set the Gold to their price. */
  takeIt(): void;
  /** Queue the offer; false when it cannot be sent. */
  propose(): boolean;
}

/** Why agreements can't be offered, once per reason, with the agreements it rules out. At War the reason names none: it rules out all but Peace. */
export function kindReasons(kinds: DealDraft['kinds']): { kinds: TreatyKind[]; text: string }[] {
  const whys = new Map<string, TreatyKind[]>();
  for (const k of kinds) if (k.why) whys.set(k.why, [...(whys.get(k.why) ?? []), k.kind]);
  return [...whys].map(([why, ks]) => ({ kinds: ks, text: /^At War\b/.test(why) ? why : `${ks.map(treatyLabel).join(', ')}: ${why}` }));
}

export function useDealDraft(view: PlayerView, team: TeamId, init: { kind?: TreatyKind | null; gold?: number; gpt?: number; resources?: ResourceTerm[]; phone?: boolean } = {}): DealDraft {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const [kind, setKind] = useState<TreatyKind | null>(() => {
    const asked = init.kind ? proposeAction(view, team, init.kind) : undefined;
    return asked && !asked.blocked_reason ? init.kind! : firstDealKind(view, team);
  });
  // Gold only when both sides use it: an Inca table opens without it.
  const [gold, setGold] = useState(() => (!isNoGoldPlayer(view) && giftRecipient(view, team) !== null ? clampDealGold(init.gold ?? 0) : 0));
  const [gpt, setGpt] = useState(() => clampDealGpt(init.gpt ?? 0));
  const [resources, setResources] = useState<ResourceTerm[]>(() => normalizeResources(init.resources));
  const [quote, retry] = useDealQuote(view, team, kind, gpt, resources);
  const action = kind ? proposeAction(view, team, kind) : undefined;
  const rest = withoutOrdersTo(view, orders, team);
  const goldForecast = offerGoldForecast(view, gold, rest);
  const gptForecast = offerGptForecast(view, gpt, rest);
  const resForecasts = offerResourcesForecast(view, team, resources, rest);
  const emptyTradeError = kind === 'Trade' && gold === 0 && gpt === 0 && resources.length === 0
    ? 'Add Gold, Gold a turn, or a strategic resource to propose a Trade deal.' : null;
  const engineBlocked = !kind ? 'You can’t offer an agreement to them right now.' : action?.blocked_reason ?? (!action ? `${treatyLabel(kind)} is unavailable now.` : null);
  const blocked = engineBlocked ?? emptyTradeError ?? goldForecast?.error ?? gptForecast?.error ?? resForecasts.find((f) => f.error)?.error ?? null;
  const deals = dealsOn(view);
  const goldBoth = !isNoGoldPlayer(view) && giftRecipient(view, team) !== null;
  const setResource = (resource: Resource, signedAmount: number) => {
    const clamped = clampDealResource(signedAmount);
    setResources((prev) => [...prev.filter((t) => t.resource !== resource), ...(clamped !== 0 ? [{ resource, amount: clamped }] : [])]);
  };
  const revealed = deals ? mutuallyRevealedResources(view, team, resources) : [];
  const inDeal = new Set(resources.map((t) => t.resource));
  // One forecast per lease, in the draft's order.
  const leaseForecast = (t: ResourceTerm) => resForecasts[resources.indexOf(t)];
  const ours = resources.filter((t) => t.amount > 0)
    .map((t) => ({ resource: t.resource, amount: t.amount, forecast: leaseForecast(t), max: Math.min(MAX_DEAL_RESOURCE, Math.max(t.amount, freeExportableResource(view, rest, t.resource), 1)) }));
  const theirs = resources.filter((t) => t.amount < 0).map((t) => {
    const otherTerms = resources.filter((x) => x.resource !== t.resource);
    return { resource: t.resource, amount: -t.amount, forecast: leaseForecast(t), max: Math.min(MAX_DEAL_RESOURCE, Math.max(-t.amount, theirExportableResource(view, team, t.resource, otherTerms), 1)) };
  });
  const ourAddable = revealed.filter((r) => !inDeal.has(r)).map((r) => ({ resource: r, spare: freeExportableResource(view, rest, r) })).filter((r) => r.spare > 0);
  const theirAddable = revealed.filter((r) => !inDeal.has(r)).map((r) => ({ resource: r, spare: theirExportableResource(view, team, r, resources) })).filter((r) => r.spare > 0);
  const kinds = DEAL_KINDS.filter((k) => deals || (k !== 'OpenBorders' && k !== 'Trade')).map((k) => {
    const a = proposeAction(view, team, k);
    return { kind: k, why: !a || a.blocked_reason ? unavailableReason(view, team, k, relationWith(view, team), a, init.phone) : null };
  });
  const consequences = action && !action.blocked_reason ? actionLines(action, view) : [];
  const joins = joinWarText(action, view);
  const queuedTrade = action && kind === 'Trade' ? orders.find((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Trade') : undefined;
  const queuedKey = queuedTrade && queuedTrade.type === 'ProposeTreaty' ? termsKey(queuedTrade.gold ?? 0, queuedTrade.gold_per_turn ?? 0, queuedTrade.resources ?? []) : null;
  const replaces = action && !action.blocked_reason
    ? (replacesText(view, orders, action.order) ?? (queuedKey !== null && queuedKey !== termsKey(gold, gpt, resources) ? 'Replaces your queued Trade offer' : null))
    : null;
  const supplyError = resForecasts.some((f) => !!f.error);
  const priced = quote.status === 'done' && quote.quote.acceptable && !quote.quote.no_answer && !emptyTradeError && !supplyError;
  const price = priced && quote.status === 'done' ? quote.quote.gold : null;
  // They want Gold, and one side uses none: no Gold can go on the table to meet it.
  const noGoldPrice = !goldBoth && price !== null && price > 0;
  const overBudget = !noGoldPrice && price !== null && price > 0 && price > freeGold(view, rest);
  const canAsk = priced && !noGoldPrice;
  const answer = quote.status !== 'done' || supplyError ? null : priced && !noGoldPrice ? (acceptsAt(quote.quote, gold) ? 'yes' : 'more') : 'no';
  const noGoldVerdict: DealVerdict = { tone: 'no', text: `They want Gold for these terms, but ${isNoGoldPlayer(view) ? 'you use no Gold' : `you can’t give Gold to ${dealName(view, team)}`}.` };
  const verdict = kind && !engineBlocked && !supplyError
    ? (noGoldPrice ? noGoldVerdict : dealVerdict(view, team, kind, gold, gpt, resources.length > 0, quote)) : null;
  return {
    kind, setKind, gold, setGold: (n) => setGold(clampDealGold(n)), gpt, setGpt: (n) => setGpt(clampDealGpt(n)), resources, setResource,
    quote, retry, action, freeGold: freeGold(view, rest), freeGpt: freeGpt(view, rest),
    forecasts: [goldForecast, gptForecast, ...resForecasts].filter((f): f is DealForecast => !!f), goldForecast, gptForecast,
    engineBlocked, blocked, supplyError, deals, goldBoth, kinds, ours, theirs, ourAddable, theirAddable, consequences, joins, replaces, canAsk, price, overBudget, answer, verdict,
    takeIt: () => { if (price !== null) setGold(clampDealGold(price)); },
    propose: () => {
      if (!action || blocked) return false;
      useGame.getState().editOrders((current) => queueDiplomacy(current, withDealTerms(action.order, gold, gpt, resources), view));
      return true;
    },
  };
}
