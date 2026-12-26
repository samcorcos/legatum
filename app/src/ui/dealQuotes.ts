// AI deal prices for the Diplomacy screens ("What would it take?", the deal table's live answer,
// the leader screen and Quick deals). Local games ask the engine at once; online games ask the
// host (`requestDealGold`) and show each price when it arrives.
import { useEffect, useMemo, useRef, useState } from 'react';
import { aiDealTarget, aiDealTargetForTerms, ASKING_FOR_PRICE, buildQuickTradeRows, canQuoteDeal, NO_HOST_REPLY, TRADE_TREATIES, type TradeRow } from '../quickTrade';
import { thousands } from '../score';
import { useGame } from '../store';
import type { DealSuggestion, Order, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';

/** Explicit lifecycle of a single host-requested AI deal quote. */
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

/** Upper bound on cached host quote entries retained within a single turn. */
export const MAX_QUOTE_CACHE_ENTRIES = 64;

/** Turn-scoped, bounded cache of host quote states. Moving to a new turn discards all prior turns. */
export interface TurnQuoteCache {
  readonly turn: number;
  readonly entries: ReadonlyMap<string, QuoteState>;
}

export function emptyQuoteCache(turn: number): TurnQuoteCache {
  return { turn, entries: new Map() };
}

export function getCachedQuote(cache: TurnQuoteCache, turn: number, key: string): QuoteState | undefined {
  return cache.turn === turn ? cache.entries.get(key) : undefined;
}

export function setCachedQuote(
  cache: TurnQuoteCache,
  turn: number,
  key: string,
  state: QuoteState,
  maxEntries = MAX_QUOTE_CACHE_ENTRIES,
): TurnQuoteCache {
  const next = cache.turn === turn ? new Map(cache.entries) : new Map<string, QuoteState>();
  // Re-insert so recently touched entries stay newest under bounded eviction.
  next.delete(key);
  next.set(key, state);
  while (next.size > maxEntries) {
    const oldest = next.keys().next().value;
    if (oldest === undefined) break;
    next.delete(oldest);
  }
  return { turn, entries: next };
}

/** Transition a quote entry explicitly back into `asking` so retries display loading instead of stale failure. */
export function retryCachedQuote(
  cache: TurnQuoteCache,
  turn: number,
  key: string,
  maxEntries = MAX_QUOTE_CACHE_ENTRIES,
): TurnQuoteCache {
  return setCachedQuote(cache, turn, key, { status: 'asking' }, maxEntries);
}

/** Adapt explicit `QuoteState` to `buildQuickTradeRows`'s `hostQuote` boundary (`undefined` = asking, `null` = failed). */
export function hostQuoteValue(state: QuoteState | undefined): DealSuggestion | null | undefined {
  if (!state || state.status === 'asking') return undefined;
  if (state.status === 'failed') return null;
  return state.quote;
}

/**
 * Online games: the host's prices for `kind` from every AI empire this turn, asked once each.
 * Returns undefined in local games (they ask the engine directly) and when the host cannot answer.
 */
export function useHostQuotes(view: PlayerView, kind: TreatyKind): ((to: number) => DealSuggestion | null | undefined) | undefined {
  const client = useGame((s) => s.client);
  const online = !!client && typeof client.suggestDealGold !== 'function' && canQuoteDeal(client);
  const [cache, setCache] = useState<TurnQuoteCache>(() => emptyQuoteCache(view.turn));
  const cacheRef = useRef(cache);
  cacheRef.current = cache;
  const inFlight = useRef<{ turn: number; keys: Set<string> }>({ turn: view.turn, keys: new Set() });
  const activeContext = useRef({ mounted: true, turn: view.turn, client });
  activeContext.current.turn = view.turn;
  activeContext.current.client = client;
  useEffect(() => {
    activeContext.current.mounted = true;
    return () => { activeContext.current.mounted = false; };
  }, []);
  useEffect(() => {
    if (inFlight.current.turn !== view.turn) inFlight.current = { turn: view.turn, keys: new Set() };
    setCache((c) => (c.turn === view.turn ? c : emptyQuoteCache(view.turn)));
  }, [view.turn]);
  useEffect(() => {
    const requestDealGold = client?.requestDealGold;
    if (!online || !requestDealGold) return;
    const reqTurn = view.turn;
    const reqClient = client;
    if (inFlight.current.turn !== reqTurn) inFlight.current = { turn: reqTurn, keys: new Set() };
    for (const s of view.standings) {
      const to = s.team === view.team ? undefined : aiDealTarget(view, s.team)?.id;
      if (to === undefined) continue;
      const k = `${reqTurn}:${kind}:${to}`;
      const existing = getCachedQuote(cacheRef.current, reqTurn, k);
      if (inFlight.current.keys.has(k) || existing?.status === 'done') continue;
      inFlight.current.keys.add(k);
      // Mark asking immediately so retrying a previously failed quote shows loading instead of stale failure.
      setCache((c) => {
        const next = retryCachedQuote(c, reqTurn, k);
        cacheRef.current = next;
        return next;
      });
      requestDealGold.call(reqClient, view.me, to, kind).then(
        (q) => {
          if (inFlight.current.turn === reqTurn) inFlight.current.keys.delete(k);
          if (!activeContext.current.mounted || activeContext.current.turn !== reqTurn || activeContext.current.client !== reqClient) return;
          setCache((c) => setCachedQuote(c, reqTurn, k, { status: 'done', quote: q }));
        },
        () => {
          if (inFlight.current.turn === reqTurn) inFlight.current.keys.delete(k);
          if (!activeContext.current.mounted || activeContext.current.turn !== reqTurn || activeContext.current.client !== reqClient) return;
          setCache((c) => setCachedQuote(c, reqTurn, k, { status: 'failed' }));
        },
      );
    }
  }, [online, client, view, kind]);
  return useMemo(
    () => (online ? (to: number) => hostQuoteValue(getCachedQuote(cache, view.turn, `${view.turn}:${kind}:${to}`)) : undefined),
    [online, cache, view.turn, kind],
  );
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
): [DealQuote, () => void] {
  const client = useGame((s) => s.client);
  const target = aiDealTargetForTerms(view, team, resources);
  const needsTradeQuote = resources.length > 0 || kind === 'Trade';
  const local = typeof client?.suggestDealGold === 'function';
  const localTrade = typeof client?.suggestTradeGold === 'function';
  const online = !local && canQuoteDeal(client);
  const gptOk = goldPerTurn === 0 || local || !!client?.canQuoteDealGpt?.();
  const resKey = resources.map((r) => `${r.resource}:${r.amount}`).join(',');
  const localQuote = useMemo(
    () => {
      if (!target || !kind || view.finished) return null;
      if (needsTradeQuote) {
        return localTrade ? client!.suggestTradeGold!(view.me, target.id, kind, goldPerTurn, [...resources]) : null;
      }
      return local ? client!.suggestDealGold!(view.me, target.id, kind, goldPerTurn) : null;
    },
    [local, localTrade, needsTradeQuote, client, view, target?.id, kind, goldPerTurn, resKey],
  );
  const key = target && kind && !needsTradeQuote ? `${view.turn}:${target.id}:${kind}:${goldPerTurn}` : null;
  const [cache, setCache] = useState<TurnQuoteCache>(() => emptyQuoteCache(view.turn));
  const cacheRef = useRef(cache);
  cacheRef.current = cache;
  const [tries, setTries] = useState(0);
  useEffect(() => {
    setCache((c) => (c.turn === view.turn ? c : emptyQuoteCache(view.turn)));
  }, [view.turn]);
  useEffect(() => {
    if (!online || !gptOk || !key || !target || !kind || view.finished || !client?.requestDealGold) return;
    const existing = getCachedQuote(cacheRef.current, view.turn, key);
    if (existing?.status === 'done' || existing?.status === 'failed') return;
    if (!existing) {
      setCache((c) => setCachedQuote(c, view.turn, key, { status: 'asking' }));
    }
    let live = true;
    const reqTurn = view.turn;
    const timer = setTimeout(() => {
      client.requestDealGold!(view.me, target.id, kind, goldPerTurn).then(
        (q) => { if (live) setCache((c) => setCachedQuote(c, reqTurn, key, { status: 'done', quote: q })); },
        () => { if (live) setCache((c) => setCachedQuote(c, reqTurn, key, { status: 'failed' })); },
      );
    }, ASK_DELAY_MS);
    return () => { live = false; clearTimeout(timer); };
  }, [online, gptOk, key, tries, client, view.finished]);
  const retry = () => {
    if (!key) return;
    setCache((c) => {
      const next = retryCachedQuote(c, view.turn, key);
      cacheRef.current = next;
      return next;
    });
    setTries((n) => n + 1);
  };
  if (!target) return [{ status: 'none', reason: 'human' }, retry];
  if (!kind || view.finished) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (localQuote) {
    return localQuote.unavailable
      ? [{ status: 'none', reason: 'unsupported' }, retry]
      : [{ status: 'done', quote: localQuote }, retry];
  }
  if (needsTradeQuote) return [{ status: 'none', reason: 'resources' }, retry];
  if (!online) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (!gptOk) return [{ status: 'none', reason: 'gpt' }, retry];
  const state = key ? getCachedQuote(cache, view.turn, key) : undefined;
  if (!state || state.status === 'asking') return [{ status: 'asking' }, retry];
  if (state.status === 'failed') return [{ status: 'failed' }, retry];
  if (state.quote.unavailable) return [{ status: 'none', reason: 'unsupported' }, retry];
  return [state, retry];
}

/** Whether they take an offer of `gold` (positive: we pay) given its price. */
export const acceptsAt = (quote: DealSuggestion, gold: number): boolean =>
  quote.acceptable && !quote.no_answer && !quote.unavailable && gold >= quote.gold;

/** A price in a few words, from the player's side, and its tone. */
export function priceSummary(row: TradeRow): { tone: 'gain' | 'cost' | 'free' | 'muted'; headline: string; detail?: string } {
  if (row.status === 'willing' && row.gold !== null) {
    if (row.gold < 0) return { tone: 'gain', headline: `+${thousands(-row.gold)} Gold`, detail: 'They pay you' };
    if (row.gold === 0 && row.upkeep) return { tone: 'cost', headline: `−${row.upkeep} Gold a turn`, detail: 'Upkeep while allied' };
    if (row.gold === 0) return { tone: 'free', headline: 'Free', detail: 'No Gold either way' };
    return { tone: 'cost', headline: `−${thousands(row.gold)} Gold`, detail: row.upkeep ? 'You pay when they accept' : 'You pay' };
  }
  if (row.status === 'queued') return { tone: 'muted', headline: 'Offer queued', detail: 'Sent when you end the turn' };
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
  return { tone: 'muted', headline: 'Not now', detail: row.reason ?? undefined };
}

/** Every agreement's row for each met empire, asking online hosts once per agreement. */
export function useTradeRows(view: PlayerView, orders: Order[]): Map<TreatyKind, TradeRow[]> {
  const client = useGame((s) => s.client);
  const quotes: Partial<Record<TreatyKind, ((to: number) => DealSuggestion | null | undefined) | undefined>> = {
    OpenBorders: useHostQuotes(view, 'OpenBorders'),
    Peace: useHostQuotes(view, 'Peace'),
    Alliance: useHostQuotes(view, 'Alliance'),
  };
  return useMemo(
    () => new Map(TRADE_TREATIES.map((k) => [k, buildQuickTradeRows(view, orders, client, 'buy', k, quotes[k])])),
    [view, orders, client, quotes.OpenBorders, quotes.Peace, quotes.Alliance],
  );
}
