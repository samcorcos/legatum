// AI deal prices for the Diplomacy screens ("What would it take?", the deal table's live answer,
// and the Diplomacy and Trade sections). Local games ask the engine at once; online games ask the
// host (`requestDealGold`) and show each price when it arrives.
import { useEffect, useMemo, useRef, useState } from 'react';
import { aiDealTargetForTerms, ASKING_FOR_PRICE, buildQuickTradeRows, canQuoteDeal, NO_HOST_REPLY, TRADE_TREATIES, type ResourceQuote, type TradeRow } from '../quickTrade';
import { thousands } from '../score';
import { useGame } from '../store';
import type { DealSuggestion, Order, PlayerView, ResourceTerm, TeamId, TreatyKind } from '../types';

/** Explicit lifecycle of a single host-requested AI deal quote. */
export type QuoteState =
  | { readonly status: 'asking' }
  | { readonly status: 'done'; readonly quote: DealSuggestion }
  | { readonly status: 'failed'; readonly attempt?: object };

/** A price, while it is asked, or why there is none. */
export type DealQuote =
  | QuoteState
  /** No price can be asked here: a human empire, no engine, an AI policy without live quotes, or a host that can't count Gold a turn or resources. */
  | { readonly status: 'none'; readonly reason: 'human' | 'no_quotes' | 'unsupported' | 'gpt' | 'resources' };

/** Online prices wait this long after the last change before asking, so typing asks once. */
const ASK_DELAY_MS = 250;

/** Upper bound on cached host quote entries retained within a single turn. */
export const MAX_QUOTE_CACHE_ENTRIES = 64;

/** Scope for cached and in-flight host deal quotes: changing client, requesting player, or turn invalidates prior quotes. */
export interface QuoteScope {
  readonly client: object | null;
  readonly player: number;
  readonly turn: number;
}

export function sameQuoteScope(a: QuoteScope, b: QuoteScope): boolean {
  return a.client === b.client && a.player === b.player && a.turn === b.turn;
}

/** Scope-bound, bounded cache of host quote states. Moving to a new client, requesting player, or turn discards prior entries. */
export interface TurnQuoteCache {
  readonly scope: QuoteScope;
  readonly entries: ReadonlyMap<string, QuoteState>;
}

export function emptyQuoteCache(scope: QuoteScope): TurnQuoteCache {
  return { scope, entries: new Map() };
}

export function getCachedQuote(cache: TurnQuoteCache, scope: QuoteScope, key: string): QuoteState | undefined {
  return sameQuoteScope(cache.scope, scope) ? cache.entries.get(key) : undefined;
}

export function setCachedQuote(
  cache: TurnQuoteCache,
  scope: QuoteScope,
  key: string,
  state: QuoteState,
  maxEntries = MAX_QUOTE_CACHE_ENTRIES,
): TurnQuoteCache {
  const next = sameQuoteScope(cache.scope, scope) ? new Map(cache.entries) : new Map<string, QuoteState>();
  // Re-insert so recently touched entries stay newest under bounded eviction.
  next.delete(key);
  next.set(key, state);
  while (next.size > maxEntries) {
    const oldest = next.keys().next().value;
    if (oldest === undefined) break;
    next.delete(oldest);
  }
  return { scope, entries: next };
}

/** Transition a quote entry explicitly back into `asking` so retries display loading instead of stale failure. */
export function retryCachedQuote(
  cache: TurnQuoteCache,
  scope: QuoteScope,
  key: string,
  maxEntries = MAX_QUOTE_CACHE_ENTRIES,
): TurnQuoteCache {
  return setCachedQuote(cache, scope, key, { status: 'asking' }, maxEntries);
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
  const scope = useMemo<QuoteScope>(() => ({ client: client ?? null, player: view.me, turn: view.turn }), [client, view.me, view.turn]);
  const [cache, setCache] = useState<TurnQuoteCache>(() => emptyQuoteCache(scope));
  const cacheRef = useRef(cache);
  cacheRef.current = cache;
  const inFlight = useRef<{ scope: QuoteScope; pending: Map<string, number> }>({ scope, pending: new Map() });
  const nextReqId = useRef(1);
  const activeContext = useRef({ mounted: true, scope });
  activeContext.current.scope = scope;
  useEffect(() => {
    activeContext.current.mounted = true;
    return () => { activeContext.current.mounted = false; };
  }, []);
  useEffect(() => {
    if (!sameQuoteScope(inFlight.current.scope, scope)) inFlight.current = { scope, pending: new Map() };
    setCache((c) => {
      if (sameQuoteScope(c.scope, scope)) return c;
      const next = emptyQuoteCache(scope);
      cacheRef.current = next;
      return next;
    });
  }, [scope]);
  useEffect(() => {
    const requestDealGold = client?.requestDealGold;
    if (!online || !requestDealGold) return;
    const reqScope = scope;
    const reqClient = client;
    if (!sameQuoteScope(inFlight.current.scope, reqScope)) inFlight.current = { scope: reqScope, pending: new Map() };
    const reqPending = inFlight.current.pending;
    for (const s of view.standings) {
      const to = s.team === view.team ? undefined : aiDealTargetForTerms(view, s.team)?.id;
      if (to === undefined) continue;
      const k = `${reqScope.turn}:${kind}:${to}`;
      const existing = getCachedQuote(cacheRef.current, reqScope, k);
      if (reqPending.has(k) || existing?.status === 'done') continue;
      const reqId = nextReqId.current++;
      reqPending.set(k, reqId);
      // Mark asking immediately so retrying a previously failed quote shows loading instead of stale failure.
      setCache((c) => {
        const next = retryCachedQuote(c, reqScope, k);
        cacheRef.current = next;
        return next;
      });
      requestDealGold.call(reqClient, reqScope.player, to, kind).then(
        (q) => {
          if (inFlight.current.pending !== reqPending || reqPending.get(k) !== reqId) return;
          reqPending.delete(k);
          if (!activeContext.current.mounted || !sameQuoteScope(activeContext.current.scope, reqScope)) return;
          setCache((c) => {
            const next = setCachedQuote(c, reqScope, k, { status: 'done', quote: q });
            cacheRef.current = next;
            return next;
          });
        },
        () => {
          if (inFlight.current.pending !== reqPending || reqPending.get(k) !== reqId) return;
          reqPending.delete(k);
          if (!activeContext.current.mounted || !sameQuoteScope(activeContext.current.scope, reqScope)) return;
          setCache((c) => {
            const next = setCachedQuote(c, reqScope, k, { status: 'failed' });
            cacheRef.current = next;
            return next;
          });
        },
      );
    }
  }, [online, client, scope, view, kind]);
  return useMemo(
    () => (online ? (to: number) => hostQuoteValue(getCachedQuote(cache, scope, `${scope.turn}:${kind}:${to}`)) : undefined),
    [online, cache, scope, kind],
  );
}

/** Resource prices kept per turn: every resource, side and probed Gold a turn, for every empire. */
const MAX_RESOURCE_QUOTES = 1024;

/**
 * Online games: the host's prices for resource Trades, as `buildResourceTradeRows` asks for them.
 * A price not known yet reads as "asking" and is requested after the render; its answer renders again,
 * which may ask for the next one. Answers are kept for the turn while Sell or Buy stays open (Treaties
 * drops them). A failed ask is tried again when the view changes.
 * Returns undefined in local games (they ask the engine directly) and when the host cannot answer.
 */
export function useHostResourceQuotes(view: PlayerView, goldPerTurn: boolean, quantity = 1): ResourceQuote | undefined {
  const client = useGame((s) => s.client);
  const online = !!client && typeof client.suggestTradeGold !== 'function' && typeof client.requestDealGold === 'function'
    && !!client.canQuoteDealTrade?.() && (!goldPerTurn || !!client.canQuoteDealGpt?.()) && !view.finished;
  const quote = useRequestedQuotes(view, online, MAX_RESOURCE_QUOTES);
  // Never show the old price during a run of keystrokes or issue a batch of GPT probes for each digit.
  const [settled, setSettled] = useState(quantity);
  useEffect(() => {
    if (!online || settled === quantity) return;
    const timer = setTimeout(() => setSettled(quantity), 200);
    return () => clearTimeout(timer);
  }, [online, quantity, settled]);
  return useMemo<ResourceQuote | undefined>(() => quote && ((to, gpt, ...goods) =>
    quantity === settled ? quote(to, 'Trade', gpt, ...goods) : undefined), [quote, quantity, settled]);
}

/** Only ask about treaties reached by the advisor's plan, never the entire standings. */
export function useAdvisorQuotes(view: PlayerView | undefined) {
  const client = useGame((s) => s.client);
  const online = !!view && !view.finished && !client?.suggestDealGold && canQuoteDeal(client);
  return useRequestedQuotes(view, online, MAX_QUOTE_CACHE_ENTRIES);
}

function useRequestedQuotes(view: PlayerView | undefined, online: boolean, limit: number) {
  const client = useGame((s) => s.client);
  const scope = useMemo<QuoteScope>(() => ({ client: client ?? null, player: view?.me ?? -1, turn: view?.turn ?? -1 }), [client, view?.me, view?.turn]);
  const [cache, setCache] = useState<TurnQuoteCache>(() => emptyQuoteCache(scope));
  const wanted = useRef(new Map<string, { scope: QuoteScope; to: number; kind: TreatyKind; terms: [number?, ResourceTerm[]?, number?] }>());
  // Asks still waiting for an answer. Another client, player or turn starts a new batch, and the old one's answers are dropped.
  const inFlight = useRef<{ scope: QuoteScope; keys: Set<string> }>({ scope, keys: new Set() });
  // A new view can retry a failure immediately. Never render the previous failure first:
  // even a single frame of unpriced advice records the tip as seen.
  const attempt = useMemo(() => ({}), [view, online]);
  useEffect(() => {
    if (!online || !sameQuoteScope(inFlight.current.scope, scope)) inFlight.current = { scope, keys: new Set() };
  }, [scope, online]);
  // After every render: send what that render found missing.
  useEffect(() => {
    if (!wanted.current.size) return;
    const requests = [...wanted.current];
    wanted.current.clear();
    if (!online) return;
    const batch = inFlight.current;
    for (const [key, ask] of requests) {
      if (batch.keys.has(key) || !sameQuoteScope(ask.scope, scope)) continue;
      batch.keys.add(key);
      const settle = (state: QuoteState) => {
        if (inFlight.current !== batch) return;
        batch.keys.delete(key);
        setCache((c) => setCachedQuote(c, scope, key, state, limit));
      };
      client!.requestDealGold!(scope.player, ask.to, ask.kind, ...ask.terms).then(
        (quote) => settle({ status: 'done', quote }),
        () => settle({ status: 'failed', attempt }),
      );
    }
  });
  return useMemo(() => (online ? (to: number, kind: TreatyKind, ...terms: [number?, ResourceTerm[]?, number?]) => {
    const [gpt = 0, resources = [], food = 0] = terms;
    const key = `${kind}:${to}:${gpt}:${food}:${resources.map((r) => `${r.resource}:${r.amount}`).join(',')}`;
    const state = getCachedQuote(cache, scope, key);
    if (!state || (state.status === 'failed' && state.attempt !== attempt)) {
      wanted.current.set(key, { scope, to, kind, terms });
      return undefined;
    }
    return hostQuoteValue(state);
  } : undefined), [online, cache, scope, attempt]);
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
  const target = aiDealTargetForTerms(view, team, resources, food);
  const needsTradeQuote = food !== 0 || resources.length > 0 || kind === 'Trade';
  const local = typeof client?.suggestDealGold === 'function';
  const localTrade = typeof client?.suggestTradeGold === 'function';
  const online = !local && canQuoteDeal(client);
  const gptOk = goldPerTurn === 0 || local || !!client?.canQuoteDealGpt?.();
  const resKey = resources.map((r) => `${r.resource}:${r.amount}`).join(',');
  const localQuote = useMemo(
    () => {
      if (!target || !kind || view.finished) return null;
      if (needsTradeQuote) {
        if (!localTrade) return null;
        return food ? client!.suggestTradeGold!(view.me, target.id, kind, goldPerTurn, [...resources], food)
          : client!.suggestTradeGold!(view.me, target.id, kind, goldPerTurn, [...resources]);
      }
      return local ? client!.suggestDealGold!(view.me, target.id, kind, goldPerTurn) : null;
    },
    [local, localTrade, needsTradeQuote, client, view, target?.id, kind, goldPerTurn, resKey, food],
  );
  const scope = useMemo<QuoteScope>(() => ({ client: client ?? null, player: view.me, turn: view.turn }), [client, view.me, view.turn]);
  const canPrice = !needsTradeQuote || !!client?.canQuoteDealTrade?.();
  const key = target && kind && canPrice ? `${scope.turn}:${target.id}:${kind}:${goldPerTurn}:${resKey}:${food}` : null;
  const [cache, setCache] = useState<TurnQuoteCache>(() => emptyQuoteCache(scope));
  const cacheRef = useRef(cache);
  cacheRef.current = cache;
  const [tries, setTries] = useState(0);
  useEffect(() => {
    setCache((c) => {
      if (sameQuoteScope(c.scope, scope)) return c;
      const next = emptyQuoteCache(scope);
      cacheRef.current = next;
      return next;
    });
  }, [scope]);
  useEffect(() => {
    if (!online || !gptOk || !key || !target || !kind || view.finished || !client?.requestDealGold) return;
    const reqScope = scope;
    const reqClient = client;
    const existing = getCachedQuote(cacheRef.current, reqScope, key);
    if (existing?.status === 'done' || existing?.status === 'failed') return;
    if (!existing) {
      setCache((c) => {
        const next = setCachedQuote(c, reqScope, key, { status: 'asking' });
        cacheRef.current = next;
        return next;
      });
    }
    let live = true;
    const timer = setTimeout(() => {
      const request = needsTradeQuote
        ? reqClient.requestDealGold!(reqScope.player, target.id, kind, goldPerTurn, resources, food)
        : reqClient.requestDealGold!(reqScope.player, target.id, kind, goldPerTurn);
      request.then(
        (q) => {
          if (!live) return;
          setCache((c) => {
            const next = setCachedQuote(c, reqScope, key, { status: 'done', quote: q });
            cacheRef.current = next;
            return next;
          });
        },
        () => {
          if (!live) return;
          setCache((c) => {
            const next = setCachedQuote(c, reqScope, key, { status: 'failed' });
            cacheRef.current = next;
            return next;
          });
        },
      );
    }, ASK_DELAY_MS);
    return () => { live = false; clearTimeout(timer); };
  }, [online, gptOk, key, tries, scope, client, target?.id, kind, goldPerTurn, view.finished]);
  const retry = () => {
    if (!key) return;
    setCache((c) => {
      const next = retryCachedQuote(c, scope, key);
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
  if (!canPrice) return [{ status: 'none', reason: 'resources' }, retry];
  if (!online) return [{ status: 'none', reason: 'no_quotes' }, retry];
  if (!gptOk) return [{ status: 'none', reason: 'gpt' }, retry];
  const state = key ? getCachedQuote(cache, scope, key) : undefined;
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
  const quotes: Partial<Record<TreatyKind, ((to: number) => DealSuggestion | null | undefined) | undefined>> = {
    OpenBorders: useHostQuotes(view, 'OpenBorders'),
    Peace: useHostQuotes(view, 'Peace'),
    Alliance: useHostQuotes(view, 'Alliance'),
  };
  return useMemo(
    () => new Map(TRADE_TREATIES.map((k) => [k, buildQuickTradeRows(view, orders, client, 'buy', k, quotes[k], errors)])),
    [view, orders, errors, client, quotes.OpenBorders, quotes.Peace, quotes.Alliance],
  );
}
