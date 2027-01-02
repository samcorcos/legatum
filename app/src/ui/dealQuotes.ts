// AI deal prices for the Diplomacy screens ("What would it take?", the deal table's live answer,
// and the Diplomacy and Trade sections). Both local WASM and online hosts use the shared
// `GameClient.dealQuote` / `dealQuoteCapabilities` contract.
import { useEffect, useMemo, useRef, useState } from 'react';
import type { GameClient, QueryResult } from '../client';
import { aiDealTarget, aiDealTargetForTerms, ASKING_FOR_PRICE, buildQuickTradeRows, NO_HOST_REPLY, TRADE_TREATIES, type TradeRow } from '../quickTrade';
import { thousands } from '../score';
import { useGame } from '../store';
import type { DealSuggestion, Order, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';

/** Explicit lifecycle of a single AI deal quote. */
export type QuoteState =
  | { readonly status: 'asking' }
  | { readonly status: 'done'; readonly quote: DealSuggestion }
  | { readonly status: 'failed' };

/** A price, while it is asked, or why there is none. */
export type DealQuote =
  | QuoteState
  /** No price can be asked here: a human empire, no engine, an AI policy without live quotes, or a host that can't count Gold a turn or resources. */
  | { readonly status: 'none'; readonly reason: 'human' | 'no_quotes' | 'unsupported' | 'gpt' | 'resources' };

/** Online prices wait this long after the last change before asking, so typing asks once. */
const ASK_DELAY_MS = 250;

/** Online resource trade quantity changes wait this long before probing the host. */
const RESOURCE_QTY_DELAY_MS = 200;

/**
 * Re-renders when host deal quotes arrive (`forecastTick`), and retries any timed-out
 * quotes once when `view`, `client`, or deal-quote availability changes (never re-asking
 * succeeded or in-flight quotes).
 */
export function useQuoteRetry(view: PlayerView | undefined): { readonly tick: number; readonly retry: boolean } {
  const client = useGame((s) => s.client);
  const tick = useGame((s) => s.forecastTick);
  const deals = !!client?.dealQuoteCapabilities().deals;
  const last = useRef<{ view: PlayerView | undefined; client: GameClient | null; deals: boolean }>({ view: undefined, client: null, deals: false });
  const retry = last.current.view !== view || last.current.client !== client || last.current.deals !== deals;
  useEffect(() => { last.current = { view, client, deals }; }, [view, client, deals]);
  return { tick, retry };
}

/**
 * Online games: debounce rapid quantity edits in Buy/Sell before querying the host so typing
 * never issues a batch of GPT probes for each intermediate digit.
 */
export function useResourceQuoteOptions(
  view: PlayerView,
  quantity = 1,
): { readonly tick: number; readonly retry: boolean; readonly waiting: boolean } {
  const client = useGame((s) => s.client);
  const remote = client?.kind === 'remote' && !view.finished;
  const [settled, setSettled] = useState(quantity);
  useEffect(() => {
    if (!remote || settled === quantity) return;
    const timer = setTimeout(() => setSettled(quantity), RESOURCE_QTY_DELAY_MS);
    return () => clearTimeout(timer);
  }, [remote, quantity, settled]);
  const { tick, retry } = useQuoteRetry(view);
  return { tick, retry, waiting: remote && quantity !== settled };
}

/**
 * The price AI empire `team` puts on our `kind` offer when it already carries `goldPerTurn`
 * (positive: we pay it) and optional strategic `resources` (positive: we supply): the lump Gold at
 * which it accepts (`quote.gold`, positive: we pay). `retry` asks again after a failed online ask.
 */
export function useDealQuote(
  view: PlayerView,
  team: TeamId,
  kind: TreatyKind | null,
  goldPerTurn: number,
  resources: readonly ResourceTerm[] = [],
  food = 0,
): [DealQuote, () => void] {
  const client = useGame((s) => s.client);
  const forecastTick = useGame((s) => s.forecastTick);
  const target = aiDealTargetForTerms(view, team, resources, food);
  const needsTradeQuote = food !== 0 || resources.length > 0 || kind === 'Trade';
  const caps = client?.dealQuoteCapabilities();
  const remote = client?.kind === 'remote';
  const resKey = resources.map((r) => `${r.resource}:${r.amount}`).join(',');
  const sig = target && kind ? `${view.me}:${view.turn}:${target.id}:${kind}:${goldPerTurn}:${resKey}:${food}` : '';
  const [settled, setSettled] = useState<{ client: GameClient | null; sig: string }>(() => ({ client: null, sig: '' }));
  const [retryEpoch, setRetryEpoch] = useState(0);
  const retryActiveRef = useRef(false);
  const retryOnce = retryActiveRef.current;
  useEffect(() => { retryActiveRef.current = false; }, [retryEpoch, forecastTick, client, sig]);
  useEffect(() => {
    if (!remote || !sig) return;
    if (settled.client === client && settled.sig === sig) return;
    const timer = setTimeout(() => setSettled({ client, sig }), ASK_DELAY_MS);
    return () => clearTimeout(timer);
  }, [remote, client, sig, settled]);
  const retry = () => {
    if (!sig) return;
    setSettled({ client, sig });
    retryActiveRef.current = true;
    setRetryEpoch((n) => n + 1);
  };
  const debouncing = remote && (settled.client !== client || settled.sig !== sig);
  const firstAi = target ? aiDealTarget(view, team)?.id : undefined;
  const teammateBlocked = !!target && target.id !== firstAi && !caps?.teammates;
  const result = useMemo<QueryResult<DealSuggestion> | null>(() => {
    if (!target || !kind || view.finished || !client || !caps) return null;
    if (!caps.deals) return null;
    if (needsTradeQuote && !caps.trade) return null;
    if (goldPerTurn !== 0 && !caps.gpt) return null;
    if (teammateBlocked) return null;
    if (debouncing) return { status: 'asking' };
    return client.dealQuote(view.me, target.id, kind, goldPerTurn, resources, food, retryOnce);
  }, [
    client, caps?.deals, caps?.gpt, caps?.trade, caps?.teammates,
    view, target?.id, kind, goldPerTurn, resKey, food,
    needsTradeQuote, teammateBlocked, debouncing, forecastTick, retryOnce, retryEpoch,
  ]);

  if (!target) return [{ status: 'none', reason: 'human' }, retry];
  if (!kind || view.finished || !client || !caps) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (!caps.deals) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (needsTradeQuote && !caps.trade) return [{ status: 'none', reason: 'resources' }, retry];
  if (goldPerTurn !== 0 && !caps.gpt) return [{ status: 'none', reason: 'gpt' }, retry];
  if (teammateBlocked) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (!result || result.status === 'asking') return [{ status: 'asking' }, retry];
  if (result.status === 'no_reply') return [{ status: 'failed' }, retry];
  if (result.status === 'unsupported') {
    return [{ status: 'none', reason: needsTradeQuote ? 'resources' : goldPerTurn !== 0 ? 'gpt' : 'no_quotes' }, retry];
  }
  if (result.value.unavailable) return [{ status: 'none', reason: 'unsupported' }, retry];
  return [{ status: 'done', quote: result.value }, retry];
}

/** Whether they take an offer of `gold` (positive: we pay) given its price. */
export const acceptsAt = (quote: DealSuggestion, gold: number): boolean =>
  quote.acceptable && !quote.no_answer && !quote.unavailable && gold >= quote.gold;

/** A price in a few words, from the player's side, and its tone. */
export function priceSummary(row: TradeRow): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'willing' && row.gold !== null) {
    if (row.gold < 0) return { tone: 'gain', headline: `+${thousands(-row.gold)} Gold`, detail: 'They pay you' };
    if (row.gold === 0 && row.upkeep && row.waiver) return { tone: 'free', headline: 'No upkeep for now', detail: `Later, ${row.upkeep} Gold a turn` };
    if (row.gold === 0 && row.upkeep) return { tone: 'cost', headline: `−${row.upkeep} Gold a turn`, detail: 'Upkeep while allied' };
    if (row.gold === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
    return { tone: 'cost', headline: `−${thousands(row.gold)} Gold`, detail: row.upkeep ? 'You pay when they accept' : 'You pay' };
  }
  if (row.status === 'queued') return { tone: 'muted', headline: row.reason ?? 'Offer queued', detail: 'Sent when you end the turn' };
  if (row.status === 'unaffordable' && row.gold !== null) return { tone: 'muted', headline: `−${thousands(row.gold)} Gold`, detail: row.reason ?? 'Not enough Gold' };
  if (row.status === 'wont_pay') return { tone: 'muted', headline: 'Won’t pay Gold', detail: row.reason ?? undefined };
  if (row.status === 'human') return { tone: 'muted', headline: 'Human player', detail: 'Make a deal to ask' };
  if (row.status === 'no_answer') return { tone: 'muted', headline: 'No answer', detail: row.reason ?? undefined };
  if (row.status === 'refused') {
    const detail = row.reason && row.reason !== 'Would not accept right now.' ? row.reason : undefined;
    return { tone: 'muted', headline: 'Refuses', detail };
  }
  if (row.status === 'no_quotes' && row.reason === ASKING_FOR_PRICE) return { tone: 'muted', headline: ASKING_FOR_PRICE };
  if (row.status === 'no_quotes' && row.reason === NO_HOST_REPLY) return { tone: 'muted', headline: 'No price yet', detail: NO_HOST_REPLY };
  if (row.status === 'no_quotes') return { tone: 'muted', headline: 'No price', detail: row.reason ?? undefined };
  if (row.settlesCities) return { tone: 'muted', headline: row.settlesCities, detail: row.reason ?? undefined };
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/** Every agreement's row for each met empire, asking online hosts once per agreement. */
export function useTradeRows(view: PlayerView, orders: Order[]): Map<TreatyKind, TradeRow[]> {
  const client = useGame((s) => s.client), errors = useGame((s) => s.errors[s.seat]);
  const { tick, retry } = useQuoteRetry(view);
  return useMemo(
    () => new Map(TRADE_TREATIES.map((k) => [k, buildQuickTradeRows(view, orders, client, 'buy', k, errors, retry)])),
    [view, orders, errors, client, tick, retry],
  );
}
