// @vitest-environment happy-dom
import { act } from 'react';
import { cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import type { DealSuggestion, PlayerView, TreatyKind } from '../types';
import {
  emptyQuoteCache,
  getCachedQuote,
  hostQuoteValue,
  MAX_QUOTE_CACHE_ENTRIES,
  retryCachedQuote,
  setCachedQuote,
  useDealQuote,
  useHostQuotes,
  type DealQuote,
} from './dealQuotes';

let client: FixtureClient;
let view: PlayerView;

beforeEach(async () => {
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

describe('TurnQuoteCache & QuoteState', () => {
  it('evicts prior-turn entries on turn advance and bounds entries within a turn', () => {
    let cache = emptyQuoteCache(1);
    const quote: DealSuggestion = { acceptable: true, gold: 40, affordable: true };
    cache = setCachedQuote(cache, 1, '1:Peace:1', { status: 'done', quote });
    expect(getCachedQuote(cache, 1, '1:Peace:1')).toEqual({ status: 'done', quote });
    // Reading for a new turn returns undefined even before a write occurs.
    expect(getCachedQuote(cache, 2, '1:Peace:1')).toBeUndefined();

    // Writing on a new turn discards every entry from turn 1.
    cache = setCachedQuote(cache, 2, '2:Peace:1', { status: 'asking' });
    expect(cache.turn).toBe(2);
    expect(cache.entries.size).toBe(1);
    expect(cache.entries.has('1:Peace:1')).toBe(false);

    // Bounded within a single turn (evicts oldest entries past maxEntries).
    let bounded = emptyQuoteCache(2);
    for (let i = 0; i < MAX_QUOTE_CACHE_ENTRIES + 10; i++) {
      bounded = setCachedQuote(bounded, 2, `k:${i}`, { status: 'done', quote });
    }
    expect(bounded.entries.size).toBe(MAX_QUOTE_CACHE_ENTRIES);
    expect(getCachedQuote(bounded, 2, 'k:0')).toBeUndefined();
    expect(getCachedQuote(bounded, 2, `k:${MAX_QUOTE_CACHE_ENTRIES + 9}`)).toEqual({ status: 'done', quote });
  });

  it('transitions failed quotes explicitly to asking on retry and adapts hostQuoteValue cleanly', () => {
    const quote: DealSuggestion = { acceptable: true, gold: 25, affordable: true };
    let cache = setCachedQuote(emptyQuoteCache(3), 3, '3:Peace:1', { status: 'failed' });
    expect(hostQuoteValue(getCachedQuote(cache, 3, '3:Peace:1'))).toBeNull();

    cache = retryCachedQuote(cache, 3, '3:Peace:1');
    expect(getCachedQuote(cache, 3, '3:Peace:1')).toEqual({ status: 'asking' });
    expect(hostQuoteValue(getCachedQuote(cache, 3, '3:Peace:1'))).toBeUndefined();

    cache = setCachedQuote(cache, 3, '3:Peace:1', { status: 'done', quote });
    expect(hostQuoteValue(getCachedQuote(cache, 3, '3:Peace:1'))).toEqual(quote);
  });
});

describe('useHostQuotes', () => {
  it('shows loading (undefined) rather than stale failure (null) while retrying a failed host quote, and clears on turn advance', async () => {
    const ai = view.players.find((p) => p.team === 1)!;
    const pendingForAi: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const requestDealGold = vi.fn((_from: number, to: number) => new Promise<DealSuggestion>((resolve, reject) => {
      if (to === ai.id) pendingForAi.push({ resolve, reject });
    }));
    const online = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
      suggestDealGold: undefined,
      requestDealGold,
      canQuoteDeals: () => true,
    });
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
});

describe('useDealQuote', () => {
  it('immediately displays asking (loading) on retry instead of stale failure, and resets cache across turns', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const pending: Array<{ resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }> = [];
    const requestDealGold = vi.fn(() => new Promise<DealSuggestion>((resolve, reject) => {
      pending.push({ resolve, reject });
    }));
    const online = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
      suggestDealGold: undefined,
      requestDealGold,
      canQuoteDeals: () => true,
      canQuoteDealGpt: () => true,
    });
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
});
