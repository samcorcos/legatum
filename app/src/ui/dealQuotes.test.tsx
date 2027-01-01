// @vitest-environment happy-dom
import { act, StrictMode } from 'react';
import { cleanup, render, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { dealPrice } from '../quickTrade';
import { useGame } from '../store';
import { useDealDraft } from '../dealDraft';
import type { DealSuggestion, PlayerView, TreatyKind } from '../types';
import {
  emptyQuoteCache,
  getCachedQuote,
  hostQuoteValue,
  MAX_QUOTE_CACHE_ENTRIES,
  retryCachedQuote,
  setCachedQuote,
  useAdvisorQuotes,
  useDealQuote,
  useHostResourceQuotes,
  useHostQuotes,
  type DealQuote,
  type QuoteScope,
} from './dealQuotes';

let client: FixtureClient;
let view: PlayerView;

beforeEach(async () => {
  deliberateClicks();
  useGame.setState(useGame.getInitialState(), true);
  client = new FixtureClient();
  const setup = await client.standardSetup('700041', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  meetAll(client.debugState());
  view = client.view(0);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function makeOnlineClient(requestDealGold: ReturnType<typeof vi.fn>) {
  return Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    suggestDealGold: undefined,
    requestDealGold,
    canQuoteDeals: () => true,
    canQuoteDealGpt: () => true,
  });
}

describe('TurnQuoteCache & QuoteState', () => {
  it('evicts entries when turn, client, or requesting player changes and bounds entries within a scope', () => {
    const clientA = { id: 'a' };
    const clientB = { id: 'b' };
    const scope1: QuoteScope = { client: clientA, player: 0, turn: 1 };
    const scope2: QuoteScope = { client: clientA, player: 0, turn: 2 };
    const scopeOtherClient: QuoteScope = { client: clientB, player: 0, turn: 1 };
    const scopeOtherPlayer: QuoteScope = { client: clientA, player: 2, turn: 1 };
    let cache = emptyQuoteCache(scope1);
    const quote: DealSuggestion = { acceptable: true, gold: 40, affordable: true };
    cache = setCachedQuote(cache, scope1, '1:Peace:1', { status: 'done', quote });
    expect(getCachedQuote(cache, scope1, '1:Peace:1')).toEqual({ status: 'done', quote });
    // Reading under a different turn, client, or requesting player invalidates immediately.
    expect(getCachedQuote(cache, scope2, '1:Peace:1')).toBeUndefined();
    expect(getCachedQuote(cache, scopeOtherClient, '1:Peace:1')).toBeUndefined();
    expect(getCachedQuote(cache, scopeOtherPlayer, '1:Peace:1')).toBeUndefined();

    // Writing on a new turn discards every entry from turn 1.
    cache = setCachedQuote(cache, scope2, '2:Peace:1', { status: 'asking' });
    expect(cache.scope).toEqual(scope2);
    expect(cache.entries.size).toBe(1);
    expect(cache.entries.has('1:Peace:1')).toBe(false);

    // Bounded within a single scope (evicts oldest entries past maxEntries).
    let bounded = emptyQuoteCache(scope2);
    for (let i = 0; i < MAX_QUOTE_CACHE_ENTRIES + 10; i++) {
      bounded = setCachedQuote(bounded, scope2, `k:${i}`, { status: 'done', quote });
    }
    expect(bounded.entries.size).toBe(MAX_QUOTE_CACHE_ENTRIES);
    expect(getCachedQuote(bounded, scope2, 'k:0')).toBeUndefined();
    expect(getCachedQuote(bounded, scope2, `k:${MAX_QUOTE_CACHE_ENTRIES + 9}`)).toEqual({ status: 'done', quote });
  });

  it('transitions failed quotes explicitly to asking on retry and adapts hostQuoteValue cleanly', () => {
    const scope: QuoteScope = { client: {}, player: 0, turn: 3 };
    const quote: DealSuggestion = { acceptable: true, gold: 25, affordable: true };
    let cache = setCachedQuote(emptyQuoteCache(scope), scope, '3:Peace:1', { status: 'failed' });
    expect(hostQuoteValue(getCachedQuote(cache, scope, '3:Peace:1'))).toBeNull();

    cache = retryCachedQuote(cache, scope, '3:Peace:1');
    expect(getCachedQuote(cache, scope, '3:Peace:1')).toEqual({ status: 'asking' });
    expect(hostQuoteValue(getCachedQuote(cache, scope, '3:Peace:1'))).toBeUndefined();

    cache = setCachedQuote(cache, scope, '3:Peace:1', { status: 'done', quote });
    expect(hostQuoteValue(getCachedQuote(cache, scope, '3:Peace:1'))).toEqual(quote);
  });
});

it('keeps another road network’s harvest available when drafting a second sale', () => {
  const buyer = view.players.find((p) => p.team === 1)!;
  view.diplomacy.commercial_partners = [buyer.id];
  view.diplomacy.exportable_food = [[buyer.id, 4]];
  // The engine takes both offers: each buyer's roads carry a harvest of their own.
  useGame.setState({ client: Object.assign(Object.create(client) as typeof client, { validate: () => [] }), views: [view], seat: 0, humans: [0], ready: [false], errors: [[]],
    orders: [[{ type: 'ProposeTreaty', kind: 'Trade', to: 2, food_per_turn: 4 }]] });
  const { result } = renderHook(() => useDealDraft(view, 1, { kind: 'Trade' }));
  expect(result.current.ourFood?.spare).toBe(4);
  act(() => result.current.ourFood!.setAmount(4));
  expect(result.current.blocked).toBeNull();
  act(() => result.current.ourFood!.setAmount(5));
  expect(result.current.blocked).toBe('You can supply up to 4 Food a turn.');
});

it('requests online treaty prices from the connected AI teammate', () => {
  const a = view.players.find((p) => p.team === 1)!;
  a.is_human = false;
  const b = view.players.find((p) => p.team === 2)!;
  b.team = 1;
  b.is_human = false;
  view.diplomacy.commercial_partners = [b.id];
  const requestDealGold = vi.fn(() => new Promise<DealSuggestion>(() => {}));
  useGame.setState({ client: makeOnlineClient(requestDealGold), views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  renderHook(() => useHostQuotes(view, 'Alliance'));
  expect(requestDealGold).toHaveBeenCalledWith(view.me, b.id, 'Alliance');
  expect(requestDealGold).not.toHaveBeenCalledWith(view.me, a.id, 'Alliance');
});

describe('useHostQuotes', () => {
  it('shows loading (undefined) rather than stale failure (null) while retrying a failed host quote, and clears on turn advance', async () => {
    const ai = view.players.find((p) => p.team === 1)!;
    const pendingForAi: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const requestDealGold = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingForAi.push({ resolve, reject });
    }));
    const online = makeOnlineClient(requestDealGold);
    useGame.setState({ client: online, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestLookup: ((to: number) => DealSuggestion | null | undefined) | undefined;
    function Probe({ v, kind }: { v: PlayerView; kind: TreatyKind }) {
      latestLookup = useHostQuotes(v, kind);
      return null;
    }

    const aiCalls = () => requestDealGold.mock.calls.filter(([, to]) => to === ai.id).length;
    const mounted = render(<Probe v={view} kind="OpenBorders" />);
    expect(aiCalls()).toBe(1);
    expect(latestLookup?.(ai.id)).toBeUndefined();

    // First ask fails -> reports null (failed).
    await act(async () => { pendingForAi.shift()!.reject(new Error('timeout')); });
    expect(latestLookup?.(ai.id)).toBeNull();

    // Re-asking on the same turn transitions immediately to asking (undefined), NOT stale null.
    mounted.rerender(<Probe v={{ ...view }} kind="OpenBorders" />);
    expect(aiCalls()).toBe(2);
    expect(latestLookup?.(ai.id)).toBeUndefined();

    // Retry succeeds -> reports the quote.
    const answer: DealSuggestion = { acceptable: true, gold: 30, affordable: true };
    await act(async () => { pendingForAi.shift()!.resolve(answer); });
    expect(latestLookup?.(ai.id)).toEqual(answer);

    // Advancing to the next turn evicts turn-1 cache and asks fresh.
    mounted.rerender(<Probe v={{ ...view, turn: view.turn + 1 }} kind="OpenBorders" />);
    expect(aiCalls()).toBe(3);
    expect(latestLookup?.(ai.id)).toBeUndefined();
  });

  it('scopes pending and completed requests to client and player so switching A -> B never hangs or inherits A’s quote', async () => {
    const ai = view.players.find((p) => p.team === 1)!;
    const pendingA: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const pendingB: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const reqA = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingA.push({ resolve, reject });
    }));
    const reqB = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingB.push({ resolve, reject });
    }));
    const clientA = makeOnlineClient(reqA);
    const clientB = makeOnlineClient(reqB);
    useGame.setState({ client: clientA, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestLookup: ((to: number) => DealSuggestion | null | undefined) | undefined;
    const seenDuringRender: Array<DealSuggestion | null | undefined> = [];
    function Probe({ v, kind }: { v: PlayerView; kind: TreatyKind }) {
      latestLookup = useHostQuotes(v, kind);
      seenDuringRender.push(latestLookup?.(ai.id));
      return null;
    }

    // Pending A -> B switch on the same turn, treaty, and target: B must issue its own request right away.
    const mounted = render(<Probe v={view} kind="OpenBorders" />);
    expect(reqA.mock.calls.filter(([, to]) => to === ai.id)).toHaveLength(1);
    expect(latestLookup?.(ai.id)).toBeUndefined();

    act(() => { useGame.setState({ client: clientB }); });
    expect(reqB.mock.calls.filter(([, to]) => to === ai.id)).toHaveLength(1);
    expect(latestLookup?.(ai.id)).toBeUndefined();

    // A's late reply arrives after B started: ignored, and must NOT clear B's in-flight request.
    const quoteA: DealSuggestion = { acceptable: true, gold: 15, affordable: true };
    await act(async () => { pendingA.shift()!.resolve(quoteA); });
    expect(latestLookup?.(ai.id)).toBeUndefined();

    // Rerendering on B while B is still pending does not re-issue B's request.
    mounted.rerender(<Probe v={{ ...view }} kind="OpenBorders" />);
    expect(reqB.mock.calls.filter(([, to]) => to === ai.id)).toHaveLength(1);

    // B's reply arrives and populates B's quote.
    const quoteB: DealSuggestion = { acceptable: true, gold: 75, affordable: true };
    await act(async () => { pendingB.shift()!.resolve(quoteB); });
    expect(latestLookup?.(ai.id)).toEqual(quoteB);

    // Completed B -> C switch on the same turn: must immediately return undefined (not quoteB) and ask C.
    const pendingC: Array<{ resolve: (q: DealSuggestion) => void }> = [];
    const reqC = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve) => {
      if (to === ai.id) pendingC.push({ resolve });
    }));
    const clientC = makeOnlineClient(reqC);
    seenDuringRender.length = 0;
    act(() => { useGame.setState({ client: clientC }); });
    // Even on the very first render after switching clients, B's completed quote is never read.
    expect(seenDuringRender[0]).toBeUndefined();
    expect(latestLookup?.(ai.id)).toBeUndefined();
    expect(reqC.mock.calls.filter(([, to]) => to === ai.id)).toHaveLength(1);

    const quoteC: DealSuggestion = { acceptable: true, gold: 95, affordable: true };
    await act(async () => { pendingC.shift()!.resolve(quoteC); });
    expect(latestLookup?.(ai.id)).toEqual(quoteC);
  });

  it('ignores a late A1 rejection or success after switching A -> B -> A and resolving A2', async () => {
    const ai = view.players.find((p) => p.team === 1)!;
    const pendingA: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const pendingB: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const reqA = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingA.push({ resolve, reject });
    }));
    const reqB = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingB.push({ resolve, reject });
    }));
    const clientA = makeOnlineClient(reqA);
    const clientB = makeOnlineClient(reqB);
    useGame.setState({ client: clientA, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestLookup: ((to: number) => DealSuggestion | null | undefined) | undefined;
    function Probe({ v, kind }: { v: PlayerView; kind: TreatyKind }) {
      latestLookup = useHostQuotes(v, kind);
      return null;
    }

    // Round 1: start A1, switch A -> B -> A (same client/player/turn), resolve A2 at 75 Gold, then REJECT A1.
    const mounted = render(<Probe v={view} kind="OpenBorders" />);
    expect(pendingA).toHaveLength(1);
    const a1Reject = pendingA.shift()!;

    act(() => { useGame.setState({ client: clientB }); });
    expect(pendingB).toHaveLength(1);
    pendingB.shift();

    act(() => { useGame.setState({ client: clientA }); });
    expect(pendingA).toHaveLength(1);
    const a2 = pendingA.shift()!;

    const quoteA2: DealSuggestion = { acceptable: true, gold: 75, affordable: true };
    await act(async () => { a2.resolve(quoteA2); });
    expect(latestLookup?.(ai.id)).toEqual(quoteA2);

    await act(async () => { a1Reject.reject(new Error('stale timeout')); });
    expect(latestLookup?.(ai.id)).toEqual(quoteA2);

    // Round 2 (next turn): start A1, switch A -> B -> A (same client/player/turn), resolve A2 at 75 Gold, then RESOLVE A1 at 15 Gold.
    const nextTurnView: PlayerView = { ...view, turn: view.turn + 1 };
    mounted.rerender(<Probe v={nextTurnView} kind="OpenBorders" />);
    expect(pendingA).toHaveLength(1);
    const a1Success = pendingA.shift()!;

    act(() => { useGame.setState({ client: clientB }); });
    expect(pendingB).toHaveLength(1);
    pendingB.shift();

    act(() => { useGame.setState({ client: clientA }); });
    expect(pendingA).toHaveLength(1);
    const a2Next = pendingA.shift()!;

    await act(async () => { a2Next.resolve(quoteA2); });
    expect(latestLookup?.(ai.id)).toEqual(quoteA2);

    const staleQuoteA1: DealSuggestion = { acceptable: true, gold: 15, affordable: true };
    await act(async () => { a1Success.resolve(staleQuoteA1); });
    expect(latestLookup?.(ai.id)).toEqual(quoteA2);
  });
});

describe('useDealQuote', () => {
  it('immediately displays asking (loading) on retry instead of stale failure, and resets cache across turns', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const pending: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const requestDealGold = vi.fn(() => new Promise<DealSuggestion>((resolve, reject) => {
      pending.push({ resolve, reject });
    }));
    const online = makeOnlineClient(requestDealGold);
    useGame.setState({ client: online, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestQuote: DealQuote = { status: 'asking' };
    let latestRetry = () => {};
    function Probe({ v }: { v: PlayerView }) {
      const [q, r] = useDealQuote(v, 1, 'OpenBorders', 0);
      latestQuote = q;
      latestRetry = r;
      return null;
    }

    const mounted = render(<Probe v={view} />);
    expect(latestQuote).toEqual({ status: 'asking' });

    await act(async () => { vi.advanceTimersByTime(300); });
    expect(requestDealGold).toHaveBeenCalledTimes(1);

    // Failure -> explicit failed state.
    await act(async () => { pending.shift()!.reject(new Error('offline')); });
    expect(latestQuote).toEqual({ status: 'failed' });

    // Clicking retry transitions synchronously to asking BEFORE the debounce timer fires.
    act(() => { latestRetry(); });
    expect(latestQuote).toEqual({ status: 'asking' });

    await act(async () => { vi.advanceTimersByTime(300); });
    expect(requestDealGold).toHaveBeenCalledTimes(2);
    const quote: DealSuggestion = { acceptable: true, gold: 45, affordable: true };
    await act(async () => { pending.shift()!.resolve(quote); });
    expect(latestQuote).toEqual({ status: 'done', quote });

    // Next turn discards turn-1 cached answer and re-asks cleanly.
    mounted.rerender(<Probe v={{ ...view, turn: view.turn + 1 }} />);
    expect(latestQuote).toEqual({ status: 'asking' });
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(requestDealGold).toHaveBeenCalledTimes(3);
  });

  it('invalidates cached and in-flight quotes immediately on client switch A -> B, including late A replies', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const pendingA: Array<{ resolve: (q: DealSuggestion) => void }> = [];
    const pendingB: Array<{ resolve: (q: DealSuggestion) => void }> = [];
    const reqA = vi.fn(() => new Promise<DealSuggestion>((resolve) => { pendingA.push({ resolve }); }));
    const reqB = vi.fn(() => new Promise<DealSuggestion>((resolve) => { pendingB.push({ resolve }); }));
    const clientA = makeOnlineClient(reqA);
    const clientB = makeOnlineClient(reqB);
    useGame.setState({ client: clientA, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestQuote: DealQuote = { status: 'asking' };
    const seenDuringRender: DealQuote[] = [];
    function Probe({ v }: { v: PlayerView }) {
      const [q] = useDealQuote(v, 1, 'OpenBorders', 0);
      latestQuote = q;
      seenDuringRender.push(q);
      return null;
    }

    render(<Probe v={view} />);
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(reqA).toHaveBeenCalledTimes(1);
    expect(latestQuote).toEqual({ status: 'asking' });

    // Switch to client B while A's request is still pending.
    act(() => { useGame.setState({ client: clientB }); });
    expect(latestQuote).toEqual({ status: 'asking' });
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(reqB).toHaveBeenCalledTimes(1);

    // Late A reply after B started must be discarded.
    const quoteA: DealSuggestion = { acceptable: true, gold: 20, affordable: true };
    await act(async () => { pendingA.shift()!.resolve(quoteA); });
    expect(latestQuote).toEqual({ status: 'asking' });

    // B's reply arrives.
    const quoteB: DealSuggestion = { acceptable: true, gold: 65, affordable: true };
    await act(async () => { pendingB.shift()!.resolve(quoteB); });
    expect(latestQuote).toEqual({ status: 'done', quote: quoteB });

    // Completed B -> C switch on the same turn immediately invalidates reads (never returns quoteB).
    const pendingC: Array<{ resolve: (q: DealSuggestion) => void }> = [];
    const reqC = vi.fn(() => new Promise<DealSuggestion>((resolve) => { pendingC.push({ resolve }); }));
    const clientC = makeOnlineClient(reqC);
    seenDuringRender.length = 0;
    act(() => { useGame.setState({ client: clientC }); });
    expect(seenDuringRender[0]).toEqual({ status: 'asking' });
    expect(latestQuote).toEqual({ status: 'asking' });
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(reqC).toHaveBeenCalledTimes(1);
    const quoteC: DealSuggestion = { acceptable: true, gold: 90, affordable: true };
    await act(async () => { pendingC.shift()!.resolve(quoteC); });
    expect(latestQuote).toEqual({ status: 'done', quote: quoteC });
  });
});

describe('online advisor treaty prices', () => {
  it('withholds on the first render after a same-turn retry, including a disconnect', async () => {
    let connected = true;
    let reject!: (e: Error) => void;
    const ask = vi.fn(() => new Promise<DealSuggestion>((_, fail) => { reject = fail; }));
    const online = makeOnlineClient(ask);
    online.canQuoteDeals = () => connected;
    useGame.setState({ client: online });
    const renders: Array<DealSuggestion | null | undefined> = [];
    const { rerender } = renderHook((v) => {
      const quote = useAdvisorQuotes(v);
      if (quote) renders.push(quote(1, 'Peace'));
    }, { initialProps: view });
    await act(async () => reject(new Error('timeout')));
    expect(renders.at(-1)).toBeNull();
    renders.length = 0;
    rerender({ ...view });
    expect(renders).toEqual([undefined]);
    connected = false;
    rerender(view);
    await act(async () => reject(new Error('disconnected')));
    connected = true;
    renders.length = 0;
    rerender({ ...view });
    expect(renders).toEqual([undefined]);
    expect(ask).toHaveBeenCalledTimes(3);
  });

  it('holds only the requested tips, ignores stale replies and falls back on timeout', async () => {
    const pending: Array<(q: DealSuggestion) => void> = [];
    const ask = vi.fn(() => new Promise<DealSuggestion>((resolve) => pending.push(resolve)));
    const online = makeOnlineClient(ask);
    useGame.setState({ client: online });
    const rival = view.players.find((p) => p.alive && !p.is_human && p.team !== view.team)!;
    view.economy.gold = 100;
    const { result, rerender } = renderHook(({ v, kind }: { v: PlayerView; kind: TreatyKind }) =>
      dealPrice(online, v, [], rival.team, kind, useAdvisorQuotes(v)),
    { initialProps: { v: view, kind: 'Peace' as TreatyKind }, wrapper: StrictMode });
    expect(result.current).toBe('refused');
    expect(ask.mock.calls).toEqual([[view.me, rival.id, 'Peace']]);
    const v = { ...view, turn: view.turn + 1 };
    rerender({ v, kind: 'Peace' });
    const price = { acceptable: true, affordable: true, gold: 10 };
    await act(async () => pending[0]!(price));
    expect(result.current).toBe('refused');
    await act(async () => pending[1]!(price));
    expect(result.current).toBe(10);
    rerender({ v, kind: 'Alliance' });
    expect(ask).toHaveBeenLastCalledWith(view.me, rival.id, 'Alliance');
    await act(async () => pending[2]!({ ...price, acceptable: false }));
    expect(result.current).toBe('refused');
    ask.mockRejectedValueOnce(new Error('timeout'));
    await act(async () => rerender({ v: { ...v, turn: v.turn + 1 }, kind: 'Peace' }));
    expect(result.current).toBeNull();
    expect(ask).toHaveBeenCalledTimes(4);
  });
});

describe('useHostResourceQuotes', () => {
  it('only asks for the settled Food amount and ignores a late quote for the old amount', async () => {
    vi.useFakeTimers();
    const replies: ((q: DealSuggestion) => void)[] = [];
    const request = vi.fn(() => new Promise<DealSuggestion>((resolve) => replies.push(resolve)));
    useGame.setState({ client: Object.assign(makeOnlineClient(request), { suggestTradeGold: undefined, canQuoteDealTrade: () => true }) });
    const { result, rerender } = renderHook((food) =>
      useHostResourceQuotes(view, true, Math.abs(food))?.(1, -2, [], food), { initialProps: 1 });
    rerender(2);
    rerender(3);
    expect(request).toHaveBeenCalledTimes(1);
    act(() => { vi.advanceTimersByTime(201); });
    expect(request).toHaveBeenLastCalledWith(view.me, 1, 'Trade', -2, [], 3);
    expect(request).toHaveBeenCalledTimes(2);
    await act(async () => replies[0]({ acceptable: true, gold: 9, affordable: true }));
    expect(result.current).toBeUndefined();
    await act(async () => replies[1]({ acceptable: true, gold: 0, affordable: true }));
    expect(result.current?.gold).toBe(0);
    rerender(-3);
    expect(result.current).toBeUndefined();
    expect(request).toHaveBeenLastCalledWith(view.me, 1, 'Trade', -2, [], -3);
  });

  it('asks again after a client switch dropped the first answer, and never twice at once', async () => {
    const onlineClient = () => {
      const pending: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
      const request = vi.fn(() => new Promise<DealSuggestion>((resolve, reject) => { pending.push({ resolve, reject }); }));
      return { pending, request, client: Object.assign(makeOnlineClient(request), { suggestTradeGold: undefined, canQuoteDealTrade: () => true }) };
    };
    const a = onlineClient();
    const b = onlineClient();
    const terms = [{ resource: 'Iron' as const, amount: 1 }];
    useGame.setState({ client: a.client });
    const { result, rerender } = renderHook(({ ask }: { ask: boolean }) => {
      const quote = useHostResourceQuotes(view, false);
      return ask ? quote?.(1, 0, terms) : 'idle';
    }, { initialProps: { ask: true }, wrapper: StrictMode });
    expect(a.request).toHaveBeenCalledTimes(1);
    rerender({ ask: true });
    expect(a.request).toHaveBeenCalledTimes(1);

    // Switch away with nothing on show, lose A's answer, and come back on the same turn.
    rerender({ ask: false });
    act(() => { useGame.setState({ client: b.client }); });
    await act(async () => { a.pending[0]!.reject(new Error('gone')); });
    act(() => { useGame.setState({ client: a.client }); });
    rerender({ ask: true });
    expect(result.current).toBeUndefined();
    expect(a.request).toHaveBeenCalledTimes(2);
    expect(b.request).not.toHaveBeenCalled();

    const quote: DealSuggestion = { acceptable: true, gold: -40, affordable: true };
    await act(async () => { a.pending[1]!.resolve(quote); });
    expect(result.current).toEqual(quote);
    expect(a.request).toHaveBeenCalledTimes(2);
  });
});
