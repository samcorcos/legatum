// @vitest-environment happy-dom
import { act, StrictMode } from 'react';
import { cleanup, render, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { buildResourceTradeRows, dealPrice } from '../quickTrade';
import { RemoteClient } from '../remote';
import { useGame } from '../store';
import { useDealDraft } from '../dealDraft';
import type { DealSuggestion, PlayerView, TreatyKind } from '../types';
import {
  useDealQuote,
  useQuoteRetry,
  useResourceQuoteOptions,
  useTradeRows,
  type DealQuote,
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

function connectRemote(
  v: PlayerView,
  welcome: {
    deal_quotes?: boolean;
    deal_quote_gpt?: boolean;
    deal_quote_trade?: boolean;
    deal_quote_teammates?: boolean;
  } = { deal_quotes: true, deal_quote_gpt: true, deal_quote_trade: true, deal_quote_teammates: true },
) {
  const socket = new FakeSocket('ws://host/ws');
  const remote = new RemoteClient(v.me, 'Ada', socket.url, () => socket);
  remote.on({ forecast: () => useGame.setState((s) => ({ forecastTick: s.forecastTick + 1 })) });
  remote.connect();
  socket.open();
  socket.push({ type: 'seat_token', seat: v.me, game_id: 'g1', token: 'tok' });
  socket.push({ type: 'welcome', seat: v.me, game_id: 'g1', orders: [], ...welcome });
  socket.push({ type: 'view', view: v });
  return { remote, socket };
}

const sentQuotes = (socket: FakeSocket) =>
  socket.sent.filter((m) => m.type === 'deal_quote') as Array<{
    type: 'deal_quote';
    req_id: number;
    to: number;
    kind: TreatyKind;
    gold_per_turn?: number;
    resources?: { resource: string; amount: number }[];
    food_per_turn?: number;
  }>;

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

it('requests online treaty prices from the connected AI teammate when host advertises teammates, and skips older hosts safely', () => {
  const a = view.players.find((p) => p.team === 1)!;
  a.is_human = false;
  const b = view.players.find((p) => p.team === 2)!;
  b.team = 1;
  b.is_human = false;
  view.diplomacy.commercial_partners = [b.id];

  const modern = connectRemote(view);
  useGame.setState({ client: modern.remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  const { unmount } = renderHook(() => useTradeRows(view, []));
  expect(sentQuotes(modern.socket).some((m) => m.to === b.id && m.kind === 'Alliance')).toBe(true);
  expect(sentQuotes(modern.socket).some((m) => m.to === a.id && m.kind === 'Alliance')).toBe(false);
  unmount();
  modern.remote.disconnect(false);

  // Older host without `deal_quote_teammates`: never queries the secondary teammate `b.id`.
  const older = connectRemote(view, { deal_quotes: true, deal_quote_gpt: true, deal_quote_trade: true, deal_quote_teammates: false });
  useGame.setState({ client: older.remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  const rows = renderHook(() => useTradeRows(view, []));
  expect(sentQuotes(older.socket).some((m) => m.to === b.id)).toBe(false);
  expect(rows.result.current.get('Alliance')?.find((r) => r.team === 1)).toMatchObject({ status: 'no_quotes' });
  older.remote.disconnect(false);
});

describe('useTradeRows (online)', () => {
  it('shows loading rather than stale failure while retrying a timed-out host quote, and clears on turn advance', () => {
    vi.useFakeTimers();
    const ai = view.players.find((p) => p.team === 1)!;
    view.diplomacy.commercial_partners = [ai.id];
    const { remote, socket } = connectRemote(view);
    useGame.setState({ client: remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    const openBorderRow = (rows: Map<TreatyKind, { team: number; status: string; gold: number | null; reason: string | null }[]>) =>
      rows.get('OpenBorders')?.find((r) => r.team === 1);

    const { result, rerender } = renderHook(({ v }) => useTradeRows(v, []), { initialProps: { v: view } });
    const req1 = sentQuotes(socket).find((m) => m.to === ai.id && m.kind === 'OpenBorders')!;
    expect(req1).toBeDefined();
    expect(openBorderRow(result.current)?.reason).toBe('Asking for a price…');

    // First ask times out -> reports No reply yet.
    act(() => { vi.advanceTimersByTime(8100); });
    expect(openBorderRow(result.current)?.reason).toBe('No reply yet.');

    // Re-asking on a new view on the same turn transitions immediately to asking, NOT stale failure.
    rerender({ v: { ...view } });
    const req2 = sentQuotes(socket).filter((m) => m.to === ai.id && m.kind === 'OpenBorders').at(-1)!;
    expect(req2.req_id).not.toBe(req1.req_id);
    expect(openBorderRow(result.current)?.reason).toBe('Asking for a price…');

    // Retry succeeds -> reports the quote.
    act(() => { socket.push({ type: 'deal_quote', req_id: req2.req_id, quote: { acceptable: true, gold: 30, affordable: true } }); });
    expect(openBorderRow(result.current)).toMatchObject({ status: 'willing', gold: 30 });

    // Advancing to the next turn clears cache and asks fresh.
    const nextView = { ...view, turn: view.turn + 1 };
    act(() => { socket.push({ type: 'view', view: nextView }); });
    rerender({ v: nextView });
    const req3 = sentQuotes(socket).filter((m) => m.to === ai.id && m.kind === 'OpenBorders').at(-1)!;
    expect(req3.req_id).not.toBe(req2.req_id);
    expect(openBorderRow(result.current)?.reason).toBe('Asking for a price…');
    remote.disconnect(false);
  });
});

describe('useDealQuote', () => {
  it('immediately displays asking (loading) on retry instead of stale failure, and resets cache across turns', () => {
    vi.useFakeTimers();
    const { remote, socket } = connectRemote(view);
    useGame.setState({ client: remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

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
    expect(sentQuotes(socket)).toHaveLength(0);

    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(socket)).toHaveLength(1);
    const req1 = sentQuotes(socket)[0]!;

    // Timeout -> explicit failed state.
    act(() => { vi.advanceTimersByTime(8100); });
    expect(latestQuote).toEqual({ status: 'failed' });

    // Clicking retry transitions synchronously to asking and sends a fresh request.
    act(() => { latestRetry(); });
    expect(latestQuote).toEqual({ status: 'asking' });
    expect(sentQuotes(socket)).toHaveLength(2);
    const req2 = sentQuotes(socket)[1]!;
    expect(req2.req_id).not.toBe(req1.req_id);

    const quote: DealSuggestion = { acceptable: true, gold: 45, affordable: true };
    act(() => { socket.push({ type: 'deal_quote', req_id: req2.req_id, quote }); });
    expect(latestQuote).toEqual({ status: 'done', quote });

    // Next turn discards turn-1 cached answer and re-asks cleanly.
    const nextView = { ...view, turn: view.turn + 1 };
    act(() => { socket.push({ type: 'view', view: nextView }); });
    mounted.rerender(<Probe v={nextView} />);
    expect(latestQuote).toEqual({ status: 'asking' });
    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(socket)).toHaveLength(3);
    remote.disconnect(false);
  });

  it('invalidates cached and in-flight quotes immediately on client switch A -> B, including late A replies', () => {
    vi.useFakeTimers();
    const a = connectRemote(view);
    const b = connectRemote(view);
    const c = connectRemote(view);
    useGame.setState({ client: a.remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });

    let latestQuote: DealQuote = { status: 'asking' };
    const seenDuringRender: DealQuote[] = [];
    function Probe({ v }: { v: PlayerView }) {
      const [q] = useDealQuote(v, 1, 'OpenBorders', 0);
      latestQuote = q;
      seenDuringRender.push(q);
      return null;
    }

    render(<Probe v={view} />);
    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(a.socket)).toHaveLength(1);
    expect(latestQuote).toEqual({ status: 'asking' });

    // Switch to client B while A's request is still pending.
    act(() => { useGame.setState({ client: b.remote }); });
    expect(latestQuote).toEqual({ status: 'asking' });
    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(b.socket)).toHaveLength(1);

    // Late A reply after B started must not affect B.
    act(() => { a.socket.push({ type: 'deal_quote', req_id: sentQuotes(a.socket)[0]!.req_id, quote: { acceptable: true, gold: 20, affordable: true } }); });
    expect(latestQuote).toEqual({ status: 'asking' });

    // B's reply arrives.
    const quoteB: DealSuggestion = { acceptable: true, gold: 65, affordable: true };
    act(() => { b.socket.push({ type: 'deal_quote', req_id: sentQuotes(b.socket)[0]!.req_id, quote: quoteB }); });
    expect(latestQuote).toEqual({ status: 'done', quote: quoteB });

    // Completed B -> C switch on the same turn immediately invalidates reads (never returns quoteB).
    seenDuringRender.length = 0;
    act(() => { useGame.setState({ client: c.remote }); });
    expect(seenDuringRender[0]).toEqual({ status: 'asking' });
    expect(latestQuote).toEqual({ status: 'asking' });
    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(c.socket)).toHaveLength(1);
    const quoteC: DealSuggestion = { acceptable: true, gold: 90, affordable: true };
    act(() => { c.socket.push({ type: 'deal_quote', req_id: sentQuotes(c.socket)[0]!.req_id, quote: quoteC }); });
    expect(latestQuote).toEqual({ status: 'done', quote: quoteC });

    a.remote.disconnect(false);
    b.remote.disconnect(false);
    c.remote.disconnect(false);
  });

  it('guards older hosts without deal_quote_teammates when targeting a secondary AI teammate on the Deal table', () => {
    vi.useFakeTimers();
    const firstAi = view.players.find((p) => p.team === 1)!;
    firstAi.is_human = false;
    const secondAi = view.players.find((p) => p.team === 2)!;
    secondAi.team = 1;
    secondAi.is_human = false;
    view.diplomacy.commercial_partners = [secondAi.id];
    view.diplomacy.spare_supply = { [view.me]: { Iron: 20 }, [secondAi.id]: { Iron: 20 } };

    // Older host (`deal_quote_teammates: false`): returns no_quotes and never sends a deal_quote for secondAi.
    const older = connectRemote(view, { deal_quotes: true, deal_quote_gpt: true, deal_quote_trade: true, deal_quote_teammates: false });
    useGame.setState({ client: older.remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
    const oldHook = renderHook(() => useDealQuote(view, 1, 'Trade', 0, [{ resource: 'Iron', amount: -10 }]));
    act(() => { vi.advanceTimersByTime(300); });
    expect(oldHook.result.current[0]).toEqual({ status: 'none', reason: 'no_quotes' });
    expect(sentQuotes(older.socket)).toEqual([]);
    oldHook.unmount();
    older.remote.disconnect(false);

    // Newer host (`deal_quote_teammates: true`): queries secondAi and returns its quote cleanly.
    const modern = connectRemote(view, { deal_quotes: true, deal_quote_gpt: true, deal_quote_trade: true, deal_quote_teammates: true });
    useGame.setState({ client: modern.remote, views: [view], seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
    const newHook = renderHook(() => useDealQuote(view, 1, 'Trade', 0, [{ resource: 'Iron', amount: -10 }]));
    act(() => { vi.advanceTimersByTime(300); });
    expect(sentQuotes(modern.socket)).toHaveLength(1);
    expect(sentQuotes(modern.socket)[0]).toMatchObject({ to: secondAi.id, kind: 'Trade' });
    const q: DealSuggestion = { acceptable: true, gold: 40, affordable: true };
    act(() => { modern.socket.push({ type: 'deal_quote', req_id: sentQuotes(modern.socket)[0]!.req_id, quote: q }); });
    expect(newHook.result.current[0]).toEqual({ status: 'done', quote: q });
    modern.remote.disconnect(false);
  });
});

describe('online advisor treaty prices', () => {
  it('withholds on the first render after a same-turn retry, including a disconnect', () => {
    vi.useFakeTimers();
    const { remote, socket } = connectRemote(view);
    useGame.setState({ client: remote });
    const rival = view.players.find((p) => p.alive && !p.is_human && p.team !== view.team)!;
    const renders: Array<ReturnType<typeof dealPrice>> = [];
    const { rerender } = renderHook((v) => {
      const current = useGame((s) => s.client);
      const { retry } = useQuoteRetry(v);
      renders.push(dealPrice(current, v, [], rival.team, 'Peace', retry));
    }, { initialProps: view });
    expect(renders.at(-1)).toBe('refused');
    expect(sentQuotes(socket)).toHaveLength(1);

    // Timeout -> falls back to null (unpriced advice).
    act(() => { vi.advanceTimersByTime(8100); });
    expect(renders.at(-1)).toBeNull();

    // Same-turn retry on new view immediately withholds ('refused') on first render.
    renders.length = 0;
    rerender({ ...view });
    expect(renders).toEqual(['refused']);
    expect(sentQuotes(socket)).toHaveLength(2);

    // Disconnect clears pending cache; reconnecting withholds immediately on first render.
    act(() => { socket.drop(); });
    expect(renders.at(-1)).toBeNull();
    const reconnected = connectRemote(view);
    useGame.setState({ client: reconnected.remote });
    renders.length = 0;
    rerender({ ...view });
    expect(renders).toEqual(['refused']);
    expect(sentQuotes(reconnected.socket)).toHaveLength(1);
    remote.disconnect(false);
    reconnected.remote.disconnect(false);
  });

  it('holds only the requested tips, ignores stale replies and falls back on timeout', () => {
    vi.useFakeTimers();
    const { remote, socket } = connectRemote(view);
    useGame.setState({ client: remote });
    const rival = view.players.find((p) => p.alive && !p.is_human && p.team !== view.team)!;
    view.economy.gold = 100;
    const { result, rerender } = renderHook(({ v, kind }: { v: PlayerView; kind: TreatyKind }) => {
      const { retry } = useQuoteRetry(v);
      return dealPrice(remote, v, [], rival.team, kind, retry);
    }, { initialProps: { v: view, kind: 'Peace' as TreatyKind }, wrapper: StrictMode });

    expect(result.current).toBe('refused');
    expect(sentQuotes(socket)).toHaveLength(1);
    const req1 = sentQuotes(socket)[0]!;
    expect(req1).toMatchObject({ to: rival.id, kind: 'Peace' });

    // Advance turn before req1 resolves -> stale reply is ignored.
    const v = { ...view, turn: view.turn + 1 };
    act(() => { socket.push({ type: 'view', view: v }); });
    rerender({ v, kind: 'Peace' });
    const req2 = sentQuotes(socket)[1]!;
    const price: DealSuggestion = { acceptable: true, affordable: true, gold: 10 };
    act(() => { socket.push({ type: 'deal_quote', req_id: req1.req_id, quote: price }); });
    expect(result.current).toBe('refused');
    act(() => { socket.push({ type: 'deal_quote', req_id: req2.req_id, quote: price }); });
    expect(result.current).toBe(10);

    // Asking Alliance sends a new quote; refusal stays 'refused'.
    rerender({ v, kind: 'Alliance' });
    const req3 = sentQuotes(socket)[2]!;
    expect(req3).toMatchObject({ to: rival.id, kind: 'Alliance' });
    act(() => { socket.push({ type: 'deal_quote', req_id: req3.req_id, quote: { ...price, acceptable: false } }); });
    expect(result.current).toBe('refused');

    // Timeout on a new turn falls back to null.
    const v3 = { ...v, turn: v.turn + 1 };
    act(() => { socket.push({ type: 'view', view: v3 }); });
    rerender({ v: v3, kind: 'Peace' });
    expect(sentQuotes(socket)).toHaveLength(4);
    act(() => { vi.advanceTimersByTime(8100); });
    expect(result.current).toBeNull();
    remote.disconnect(false);
  });
});

describe('useResourceQuoteOptions', () => {
  it('only asks for the settled Food amount and ignores a late quote for the old amount', () => {
    vi.useFakeTimers();
    const { remote, socket } = connectRemote(view);
    const rival = view.players.find((p) => p.team === 1)!;
    view.diplomacy.commercial_partners = [rival.id];
    view.diplomacy.exportable_food = [[rival.id, 5]];
    useGame.setState({ client: remote, views: [view] });

    const { result, rerender } = renderHook((food) => {
      const opts = useResourceQuoteOptions(view, Math.abs(food));
      return buildResourceTradeRows(view, [], remote, food > 0 ? 'sell' : 'buy', 'Food', 'lump', Math.abs(food), [], opts);
    }, { initialProps: 1 });

    expect(sentQuotes(socket)).toHaveLength(1);
    const req1 = sentQuotes(socket)[0]!;
    expect(req1.food_per_turn).toBe(1);

    rerender(2);
    rerender(3);
    expect(sentQuotes(socket)).toHaveLength(1);
    expect(result.current.find((r) => r.team === 1)?.reason).toBe('Asking for a price…');

    act(() => { vi.advanceTimersByTime(201); });
    expect(sentQuotes(socket)).toHaveLength(2);
    const req2 = sentQuotes(socket)[1]!;
    expect(req2.food_per_turn).toBe(3);

    // Late reply for amount 1 does not price amount 3.
    act(() => { socket.push({ type: 'deal_quote', req_id: req1.req_id, quote: { acceptable: true, gold: -9, affordable: true } }); });
    expect(result.current.find((r) => r.team === 1)?.reason).toBe('Asking for a price…');

    act(() => { socket.push({ type: 'deal_quote', req_id: req2.req_id, quote: { acceptable: true, gold: -25, affordable: true } }); });
    expect(result.current.find((r) => r.team === 1)).toMatchObject({ status: 'willing', gold: -25 });

    // Flipping side keeps the settled amount and asks for -3 immediately.
    rerender(-3);
    expect(sentQuotes(socket)).toHaveLength(3);
    expect(sentQuotes(socket)[2]!.food_per_turn).toBe(-3);
    remote.disconnect(false);
  });
});
