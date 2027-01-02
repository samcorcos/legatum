// @vitest-environment happy-dom
// What each empire pays or asks: for an agreement on its page in Diplomacy, and for a material on that material's page in Trade.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll, connectForTrade } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
import { useGame } from '../store';
import { DiplomacySection, TradeSection } from '../test/sections';
import { PeaceTalks } from '../negotiation/PeaceTalks';
import { treatyLabel } from '../diplomacy';
import type { TradeItem } from '../quickTrade';
import type { DealSuggestion, TreatyKind } from '../types';

let container: HTMLDivElement, root: Root, client: FixtureClient;

async function start({
  deals = true,
  gold = 120,
  quotes,
  warWith = [] as number[],
  unmet = [] as number[],
}: {
  deals?: boolean;
  gold?: number;
  quotes?: (from: number, to: number, kind: TreatyKind) => DealSuggestion;
  warWith?: number[];
  unmet?: number[];
} = {}) {
  client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = deals;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  if (deals) connectForTrade(s);
  if (unmet.length > 0) {
    s.diplomacy!.contacts = (s.diplomacy!.contacts ?? []).filter((pair) => {
      const [a, b] = pair;
      return !(a === 0 && unmet.includes(b)) && !(b === 0 && unmet.includes(a));
    });
  }
  for (const enemyTeam of warWith) {
    const rel = s.diplomacy!.relations.find(
      (r) => (r.a === 0 && r.b === enemyTeam) || (r.b === 0 && r.a === enemyTeam),
    );
    if (rel) rel.state = 'War';
  }
  for (const p of s.players) p.gold = gold;
  // No world market: each empire's price stands by itself.
  const view = { ...client.view(0), market: undefined };
  const dealQuote = vi.fn((from: number, to: number, kind: TreatyKind) => ({
    status: 'done' as const,
    value: (quotes ?? (() => ({ acceptable: false, gold: 0, affordable: false })))(from, to, kind),
  }));
  const stubClient = Object.assign(
    Object.create(Object.getPrototypeOf(client)),
    client,
    { dealQuote },
  );
  useGame.setState({
    client: stubClient,
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    ready: [false],
    seat: 0,
    diplomacyTeam: 1,
    diplomacyTakeover: null,
  });
  return { view, dealQuote };
}

beforeEach(() => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

/** An empire's page, with what it would agree to, and the negotiating table. */
const agreements = (team = 1) => act(() => { useGame.setState({ diplomacyTeam: team }); root.render(<><DiplomacySection /><PeaceTalks /></>); });
/** A material's page on this side, with what each empire pays or asks, and the negotiating table. */
const trade = (kind: TradeItem, side: 'buy' | 'sell', amount?: number) => act(() => { useGame.setState({ marketDraft: { kind, side, amount } }); root.render(<><TradeSection /><PeaceTalks /></>); });
/** What this empire would agree to, on its page. */
const cellOf = (team: number, kind: TreatyKind): HTMLElement | undefined => {
  if (useGame.getState().diplomacyTeam !== team) agreements(team);
  return [...container.querySelectorAll('[data-testid=leader-agree] li')].find((li) => li.querySelector('.leader-agree-kind')!.textContent === treatyLabel(kind))?.querySelector<HTMLElement>('[data-testid="trade-cell"]') ?? undefined;
};
const table = () => document.querySelector<HTMLElement>('[data-testid=deal-table]');
const priceRows = () => [...container.querySelectorAll<HTMLElement>('[data-testid="empire-price"]')];
const rowOf = (team: number) => priceRows().find((r) => Number(r.dataset.team) === team)!;
const within = (at: Element, name: RegExp) => [...at.querySelectorAll<HTMLButtonElement>('button')].find((b) => name.test(b.getAttribute('aria-label') ?? b.textContent!))!;
const press = (name: RegExp, at: Element = container) => act(() => within(at, name).click());

it('asks empires for a material only where the game has deals', async () => {
  for (const deals of [false, true]) {
    const { view } = await start({ deals });
    useGame.setState({ views: [{ ...view, stockpiles: [stockRow('Iron', 20)] }] });
    trade('Iron', 'buy');
    expect(!!container.querySelector('[data-testid=trade-empires]')).toBe(deals);
  }
});

it('an empire’s page has its price for each agreement, read from their side', async () => {
  const { view, dealQuote } = await start({
    quotes: (_f, to, kind) => kind === 'OpenBorders' && view.players.find((p) => p.id === to)!.team === 1
      ? { acceptable: true, gold: -25, affordable: true }
      : kind === 'Alliance' ? { acceptable: true, gold: 120, affordable: true } : { acceptable: false, gold: 0, affordable: false },
  });
  agreements();
  expect(dealQuote.mock.calls.some(([, , kind]) => kind === 'Alliance')).toBe(true);
  expect(cellOf(1, 'OpenBorders')!.textContent).toContain('+25 Gold');
  expect(cellOf(1, 'OpenBorders')!.textContent).toContain('They pay you');
  expect(cellOf(1, 'Alliance')!.textContent).toContain('−120 GoldYou pay when they accept');
  // At Peace already: Peace is not on offer.
  expect(cellOf(1, 'Peace')).toBeUndefined();
  // A refusal is said in place, not offered as a button to a deal they turn down.
  expect(cellOf(2, 'OpenBorders')!.tagName).toBe('SPAN');
  expect(cellOf(2, 'OpenBorders')!.textContent).toBe('Refuses');
});

it('an Alliance that asks no Gold shows its upkeep, never Free', async () => {
  const { view } = await start({ quotes: (_f, to) => ({ acceptable: true, gold: view.players.find((p) => p.id === to)!.team === 1 ? 0 : view.players.find((p) => p.id === to)!.team === 2 ? -25 : 500, affordable: view.players.find((p) => p.id === to)!.team < 3 }) });
  agreements();
  const upkeep = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === 1 && a.order.kind === 'Alliance')!.upkeep!;
  expect(upkeep).toBeGreaterThan(0);
  expect(cellOf(1, 'Alliance')!.textContent).toBe(`−${upkeep} Gold a turnUpkeep while allied`);
  expect(cellOf(2, 'Alliance')!.textContent).toBe(`+25 GoldThey pay youYou pay ${upkeep} Gold a turn`);
  // A price you can't afford still names the upkeep.
  expect(cellOf(3, 'Alliance')!.textContent).toContain(`You pay ${upkeep} Gold a turn`);
  // Open Borders costs nothing to keep.
  expect(cellOf(1, 'OpenBorders')!.textContent).toContain('Free');
  // While a War waives the upkeep, no cell shows it as a cost now.
  act(() => useGame.setState({ views: [{ ...view, diplomacy: { ...view.diplomacy, upkeep_waivers: [[1, 3], [2, 3]] } }] }));
  expect(cellOf(1, 'Alliance')!.textContent).toMatch(new RegExp(`^No upkeep for nowLater, ${upkeep} Gold a turnOne of you is at War with [^.]+$`));
  expect(cellOf(1, 'Alliance')!.classList).not.toContain('cost');
  expect(cellOf(2, 'Alliance')!.textContent).toMatch(new RegExp(`They pay youNo upkeep for now: one of you is at War with .+\\. Later, you pay ${upkeep} Gold a turn\\.$`));
  expect(cellOf(2, 'Alliance')!.querySelector('.upkeep')).toBeNull();
  // Read aloud, the note about the waiver ends with one period.
  expect(cellOf(2, 'Alliance')!.getAttribute('aria-label')).toMatch(new RegExp(`Later, you pay ${upkeep} Gold a turn\\. Open the deal$`));
});

it('a price opens the deal table filled in with it, and Propose deal queues that offer', async () => {
  await start({ quotes: (_f, _t, kind) => kind === 'Alliance' ? { acceptable: true, gold: 60, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  agreements();
  act(() => (cellOf(1, 'Alliance') as HTMLButtonElement).click());
  expect(table()).toBeTruthy();
  expect(table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.getAttribute('aria-pressed')).toBe('true');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('60');
  expect(table()!.querySelector('[data-testid=deal-verdict]')!.getAttribute('data-verdict')).toBe('yes');
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-propose]')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 60 }]);
  // The cell now shows the queued offer, with its own Cancel.
  expect(cellOf(1, 'Alliance')!.dataset.status).toBe('queued');
  // Refused, it says so and why, and no longer looks accepted.
  act(() => useGame.setState({ errors: [[{ index: 0, message: 'Not enough Gold.' }]] }));
  expect(cellOf(1, 'Alliance')!.classList).toContain('refused');
  expect(cellOf(1, 'Alliance')!.textContent).toMatch(/Can’t be sent.*Not enough Gold\.$/);
  expect(cellOf(1, 'Alliance')!.textContent).not.toContain('✓');
  act(() => cellOf(1, 'Alliance')!.querySelector<HTMLButtonElement>('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('at War, the Peace price opens the deal table on Peace', async () => {
  await start({ warWith: [1], quotes: (_f, _t, kind) => kind === 'Peace' ? { acceptable: true, gold: -40, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  agreements();
  act(() => (cellOf(1, 'Peace') as HTMLButtonElement).click());
  expect(table()!.querySelector('h1')!.textContent).toMatch(/^Peace with /);
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('40');
});

it('at War, the deal table is about Peace: no other agreement can be signed, so none is shown', async () => {
  await start({ warWith: [1], quotes: (_f, _t, kind) => kind === 'Peace' ? { acceptable: true, gold: -40, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  agreements();
  act(() => (cellOf(1, 'Peace') as HTMLButtonElement).click());
  expect(table()!.querySelectorAll('[data-testid^=deal-kind-]')).toHaveLength(0);
  expect(table()!.textContent).not.toContain('make Peace first');
});

it('at Peace, a reason only one agreement has stays on its own button', async () => {
  await start({ quotes: () => ({ acceptable: true, gold: 60, affordable: true }) });
  agreements();
  act(() => (cellOf(1, 'Alliance') as HTMLButtonElement).click());
  expect(table()!.querySelector('[data-testid=deal-kinds-why]')).toBeNull();
  // Peace is no choice for two empires already at Peace.
  expect(table()!.querySelector('[data-testid=deal-kind-Peace]')).toBeNull();
});

it('leaves empires you have not met out of who buys a material', async () => {
  const { view } = await start({ unmet: [2, 3] });
  useGame.setState({ views: [{ ...view, stockpiles: [stockRow('Iron', 20)], diplomacy: { ...view.diplomacy, spare_supply: { [view.me]: { Iron: 20 } } } }] });
  trade('Iron', 'sell');
  expect(rowOf(1)).toBeTruthy();
  for (const team of [2, 3]) expect(rowOf(team)).toBeUndefined();
});

it('online games fill prices from the host as they arrive, asking once each', async () => {
  const { view } = await start({ gold: 100 });
  const cache = new Map<string, { status: 'asking' } | { status: 'done'; value: DealSuggestion } | { status: 'no_reply' }>();
  const sent: Array<[number, number, TreatyKind]> = [];
  const dealQuote = vi.fn((from: number, to: number, kind: TreatyKind) => {
    const key = `${to}:${kind}`;
    const existing = cache.get(key);
    if (existing) return existing;
    sent.push([from, to, kind]);
    cache.set(key, { status: 'asking' });
    return { status: 'asking' as const };
  });
  const bump = () => useGame.setState((s) => ({ forecastTick: s.forecastTick + 1 }));
  const online = Object.assign(Object.create(Object.getPrototypeOf(useGame.getState().client)), useGame.getState().client, {
    kind: 'remote' as const,
    dealQuote,
    dealQuoteCapabilities: () => ({ deals: true, gpt: false, trade: false, teammates: true }),
  });
  useGame.setState({ client: online });
  agreements();
  const team1 = view.players.find((p) => p.team === 1)!.id;
  const team2 = view.players.find((p) => p.team === 2)!.id;
  expect(sent.every(([from]) => from === view.me)).toBe(true);
  const asked = sent.length;
  expect(cellOf(1, 'OpenBorders')!.textContent).toContain('Asking for a price…');
  act(() => { cache.set(`${team1}:OpenBorders`, { status: 'done', value: { acceptable: true, gold: -30, affordable: true } }); bump(); });
  expect(sent.length).toBe(asked);
  expect(cellOf(1, 'OpenBorders')!.textContent).toContain('+30 Gold');
  agreements(2);
  act(() => { cache.set(`${team2}:OpenBorders`, { status: 'no_reply' }); bump(); });
  expect(cellOf(2, 'OpenBorders')!.textContent).toContain('No price yet');
  expect(cellOf(2, 'OpenBorders')!.textContent).toContain('No reply yet.');
});

it('lists who pays most first, at once or a turn, and offers or takes it back with one click', async () => {
  const { view } = await start({ gold: 120 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  const patchedView = {
    ...view,
    stockpiles: [stockRow('Iron', 20)],
    diplomacy: {
      ...view.diplomacy,
      spare_supply: {
        [view.me]: { Iron: 20 },
        [t1]: { Iron: 0 },
        [t2]: { Iron: 0 },
      },
    },
  };
  const dealQuote = vi.fn((_from: number, to: number, _kind: TreatyKind, gpt = 0) => {
    // Team 2 pays more than Team 1 in both lump Gold and 30-turn GPT.
    if (to === t2) {
      const lumpBase = -80;
      return { status: 'done' as const, value: { acceptable: gpt >= -5, gold: lumpBase - 16 * gpt, affordable: true } };
    }
    if (to === t1) {
      const lumpBase = -45;
      return { status: 'done' as const, value: { acceptable: gpt >= -2, gold: lumpBase - 16 * gpt, affordable: true } };
    }
    return { status: 'done' as const, value: { acceptable: false, gold: 0, affordable: false } };
  });
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }),
    views: [patchedView],
  });
  trade('Iron', 'sell');
  expect(priceRows().slice(0, 2).map((r) => Number(r.dataset.team))).toEqual([2, 1]);
  expect(rowOf(2).textContent).toContain('Pays 80 Gold');
  expect(rowOf(1).textContent).toContain('Pays 45 Gold');
  // A turn: the search finds the exact rate each would pay.
  press(/^Gold a turn/);
  expect(rowOf(2).textContent).toContain('Pays 5 Gold a turn');
  expect(rowOf(1).textContent).toContain('Pays 2 Gold a turn');
  press(/^Offer /, rowOf(2));
  expect(useGame.getState().orders[0]).toEqual([
    { type: 'ProposeTreaty', to: 2, kind: 'Trade', gold_per_turn: -5, resources: [{ resource: 'Iron', amount: 10 }] },
  ]);
  expect(rowOf(2).dataset.status).toBe('queued');
  press(/^Cancel the offer/, rowOf(2));
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('lists who has the material, the cheapest first, and Change terms opens the table filled in', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  const patchedView = {
    ...view,
    stockpiles: [stockRow('Iron', 0)],
    diplomacy: {
      ...view.diplomacy,
      spare_supply: {
        [view.me]: { Iron: 0 },
        [t1]: { Iron: 20 },
        [t2]: { Iron: 10 },
      },
    },
  };
  const dealQuote = vi.fn((_from: number, to: number) => {
    if (to === t1) return { status: 'done' as const, value: { acceptable: true, gold: 90, affordable: true } };
    if (to === t2) return { status: 'done' as const, value: { acceptable: true, gold: 55, affordable: true } };
    return { status: 'done' as const, value: { acceptable: false, gold: 0, affordable: false } };
  });
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }),
    views: [patchedView],
  });
  trade('Iron', 'buy');
  expect(priceRows().map((r) => Number(r.dataset.team))).toEqual([2, 1]);
  expect(rowOf(2).textContent).toContain('Asks 55 Gold');
  press(/^Change the terms/, rowOf(2));
  expect(table()).toBeTruthy();
  expect(table()!.querySelector('.nt-pact[aria-pressed=true]')).toBeNull();
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('55');
  expect(table()!.querySelector('[data-testid=deal-they-give]')!.textContent).toContain('Irononce');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('10');
});

it('says which queued Trade another material or the other direction would replace', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const patchedView = {
    ...view,
    stockpiles: [stockRow('Iron', 20), stockRow('Coal', 20)],
    diplomacy: {
      ...view.diplomacy,
      spare_supply: {
        [view.me]: { Iron: 20, Coal: 20 },
        [t1]: { Iron: 10, Coal: 0 },
      },
    },
  };
  const dealQuote = vi.fn((_from: number, _to: number, _kind: TreatyKind, _gpt = 0, resources?: { amount: number }[]) => ({
    status: 'done' as const,
    value: {
      acceptable: true,
      gold: (resources?.[0]?.amount ?? 1) > 0 ? -40 : 60,
      affordable: true,
    },
  }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }),
    views: [patchedView],
    orders: [[{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -40, resources: [{ resource: 'Iron', amount: 10 }] }]],
  });
  trade('Iron', 'sell');
  expect(rowOf(1).dataset.status).toBe('queued');
  for (const [kind, side] of [['Coal', 'sell'], ['Iron', 'buy']] as const) {
    trade(kind, side);
    expect(rowOf(1).dataset.status).toBe('willing');
    expect(rowOf(1).textContent).toContain('Replaces your queued sell Iron Trade offer');
  }
});

it('says when a one-click resource offer would end their waiting offer', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const proposals = [{ id: 1, from: 1, to: view.team, proposer: t1, kind: 'Alliance' as const, created_turn: view.turn, respond_by: view.turn + 1, relation_version: 0 }];
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote: () => ({ status: 'done' as const, value: { acceptable: true, gold: -40, affordable: true } }) }),
    views: [{ ...view, stockpiles: [stockRow('Iron', 20)], diplomacy: { ...view.diplomacy, proposals, spare_supply: { [view.me]: { Iron: 20 }, [t1]: { Iron: 10 } } } }],
    orders: [[]],
  });
  trade('Iron', 'sell');
  expect(rowOf(1).textContent).toContain('Ends their Alliance offer to you');
});

it('blocks selling what an open outgoing proposal promises before quoting, and quotes the eligible AI seat on a 2-AI team', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!;
  const t2 = view.players.find((p) => p.team === 2)!;
  const team1SecondSeat = { ...t1, id: 99, name: 'Cyrus', alive: true, is_human: false };
  const patchedView = {
    ...view,
    players: [...view.players, team1SecondSeat],
    stockpiles: [stockRow('Iron', 10), stockRow('Niter', 0)],
    diplomacy: {
      ...view.diplomacy,
      commercial_partners: [...(view.diplomacy.commercial_partners ?? []), team1SecondSeat.id],
      proposals: [
        {
          id: 9,
          kind: 'Trade' as const,
          from: 0,
          to: 1,
          proposer: view.me,
          created_turn: 1,
          respond_by: 3,
          relation_version: 0,
          resources: [{ resource: 'Iron' as const, amount: 10 }],
        },
      ],
      spare_supply: {
        [view.me]: { Iron: 10 },
        // Team 1 seat 1 has no Niter; seat 99 has 20.
        [t1.id]: { Iron: 0 },
        [team1SecondSeat.id]: { Niter: 20 },
        [t2.id]: { Iron: 0 },
      },
    },
  };
  const dealQuote = vi.fn(() => ({ status: 'done' as const, value: { acceptable: true, gold: 50, affordable: true } }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }),
    views: [patchedView],
  });
  // Our 10 Iron are promised to Team 1, so nobody is asked for a price.
  trade('Iron', 'sell');
  expect(container.querySelector('[data-testid=trade-empires]')!.textContent).toContain('already promised in an open offer');
  expect(within(container, /^Offer /)).toBeUndefined();
  expect(dealQuote).not.toHaveBeenCalled();

  // Only Team 1's other seat has Niter: that seat is asked.
  act(() => useGame.setState({ views: [{ ...patchedView, diplomacy: { ...patchedView.diplomacy, proposals: [] } }] }));
  trade('Niter', 'buy');
  expect(rowOf(1).dataset.status).toBe('willing');
  expect(rowOf(1).textContent).toContain('20 to sell');
  expect(dealQuote).toHaveBeenCalledWith(view.me, team1SecondSeat.id, 'Trade', 0, [{ resource: 'Niter', amount: -10 }], 0, expect.any(Boolean));
});

it('online games price Sell and Buy from the host, in lump Gold and Gold a turn', async () => {
  const { view } = await start({ gold: 500 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  // Positive: what that AI pays for 10 Iron, in lump Gold.
  const pays = { [t1]: 45, [t2]: 200 } as Record<number, number>;
  let failing = false;
  const cache = new Map<string, { status: 'asking' } | { status: 'done'; value: DealSuggestion } | { status: 'no_reply' }>();
  const sent: Array<[number, number, TreatyKind, number, readonly { resource: string; amount: number }[]]> = [];
  const dealQuote = vi.fn((from: number, to: number, kind: TreatyKind, gpt = 0, resources: readonly { resource: string; amount: number }[] = [], food = 0, retry = false) => {
    const key = `${to}:${kind}:${gpt}:${food}:${resources.map((r) => `${r.resource}:${r.amount}`).join(',')}`;
    const existing = cache.get(key);
    if (existing && !(existing.status === 'no_reply' && retry)) return existing;
    sent.push([from, to, kind, gpt, resources]);
    cache.set(key, { status: 'asking' });
    queueMicrotask(() => {
      cache.set(
        key,
        failing
          ? { status: 'no_reply' }
          : { status: 'done', value: { acceptable: true, gold: ((resources[0]?.amount ?? 1) < 0 ? 60 : -(pays[to] ?? 0)) - 24 * gpt, affordable: true } },
      );
      useGame.setState((s) => ({ forecastTick: s.forecastTick + 1 }));
    });
    return { status: 'asking' as const };
  });
  const prev = useGame.getState().client!;
  const patched = {
    ...view,
    stockpiles: [stockRow('Iron', 20)],
    diplomacy: { ...view.diplomacy, spare_supply: { [view.me]: { Iron: 20 }, [t1]: { Iron: 10 }, [t2]: { Iron: 0 } } },
  };
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, {
      kind: 'remote' as const,
      dealQuote,
      dealQuoteCapabilities: () => ({ deals: true, gpt: true, trade: true, teammates: true }),
    }),
    views: [patched],
  });
  const rest = () => act(() => new Promise((r) => setTimeout(r, 250)));
  const settle = async (n = 1) => { for (let i = 0; i < n; i++) await act(async () => {}); };
  trade('Iron', 'sell');
  expect(rowOf(1).textContent).toContain('Asking for a price…');
  await settle();
  expect(rowOf(1).textContent).toContain('Pays 45 Gold');
  expect(rowOf(2).textContent).toContain('Pays 200 Gold');
  expect(priceRows().slice(0, 2).map((r) => Number(r.dataset.team))).toEqual([2, 1]);
  expect(sent[0]).toEqual([view.me, expect.any(Number), 'Trade', 0, [{ resource: 'Iron', amount: 10 }]]);
  expect(new Set(sent.map((c) => c[1])).size).toBe(sent.length);

  // Each answer may ask for the next rate; a good first guess keeps it to a few asks an empire.
  sent.length = 0;
  press(/^Gold a turn/);
  // An amount is asked about once it stands still.
  await rest();
  await settle(30);
  expect(rowOf(1).textContent).toContain('Pays 1 Gold a turn');
  expect(rowOf(2).textContent).toContain('Pays 8 Gold a turn');
  expect(sent.filter((c) => c[1] === t2).length).toBeLessThanOrEqual(4);

  // Known prices are not asked again.
  sent.length = 0;
  press(/^Gold at once/);
  press(/^Gold a turn/);
  await settle();
  expect(sent).toHaveLength(0);

  // A failed ask says so, and is tried again when the view changes.
  failing = true;
  cache.clear();
  act(() => useGame.setState({ views: [{ ...patched, turn: patched.turn + 1 }] }));
  await settle(2);
  press(/^Gold a turn/);
  await settle(2);
  expect(rowOf(2).textContent).not.toMatch(/Pays \d/);
  failing = false;
  act(() => useGame.setState({ views: [{ ...patched, turn: patched.turn + 1 }] }));
  await settle(12);
  expect(rowOf(2).textContent).toContain('Pays 8 Gold a turn');

  // Buying asks the host the other way round.
  trade('Iron', 'buy');
  await settle();
  expect(rowOf(1).textContent).toContain('Asks 60 Gold');
  expect(rowOf(2)).toBeUndefined();
  expect(sent.at(-1)![4]).toEqual([{ resource: 'Iron', amount: -10 }]);
});

it('opens a material nobody sells, lists its known deposits without naming an empire not met, and shows a seller with no road on the map', async () => {
  const { view } = await start({ gold: 500, unmet: [1] });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const tiles = view.tiles.map((t, idx) =>
    idx === 10
      ? { ...t, explored: true, visible: true, resource: 'Oil' as const, owner: null, improvement: null }
      : idx === 11
        ? { ...t, explored: true, visible: true, resource: 'Oil' as const, owner: t1, improvement: null }
        : t,
  );
  const patched = {
    ...view,
    stockpiles: [stockRow('Oil', 0)],
    tiles,
    diplomacy: {
      ...view.diplomacy,
      commercial_partners: [],
      spare_supply: { [t1]: { Iron: 20 } },
    },
  };
  useGame.setState({ views: [patched] });
  trade('Oil', 'buy');
  expect(container.querySelector('.ed-title h3')!.textContent).toBe('Oil');
  expect(container.textContent).toContain('No empire you have met has Oil to sell.');
  const deposits = [...container.querySelectorAll('details')].find((d) => /^Known Oil on the map/.test(d.textContent!))!;
  expect(deposits.textContent).toContain('Unclaimed');
  expect(deposits.textContent).toContain('Unknown empire');
  expect(deposits.textContent).not.toContain(view.players.find((p) => p.id === t1)!.faction);
  expect(within(deposits, /^Show on map/)).toBeTruthy();

  // A met seller with no road to them offers Show on map.
  const withSeller = {
    ...patched,
    diplomacy: {
      ...patched.diplomacy,
      met: [1],
      spare_supply: { [t1]: { Oil: 20 } },
    },
  };
  act(() => { useGame.setState({ views: [withSeller] }); });
  expect(rowOf(1).textContent).toContain('20 to sell');
  expect(within(rowOf(1), /^Show .+ on the map/)).toBeTruthy();
});

it('re-quotes the selected quantity, preserves queued sales and shows conflicting Food orders', async () => {
  const { view } = await start();
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  view.diplomacy.exportable_food = [[t1, 4], [t2, 5]];
  view.stockpiles = [stockRow('Coal', 40)];
  view.diplomacy.spare_supply = { [view.me]: { Coal: 40 }, [t1]: { Coal: 0 }, [t2]: { Coal: 0 } };
  const dealQuote = vi.fn((_me, to, _kind, _gpt, resources, food) => ({
    status: 'done' as const,
    value: {
      acceptable: true, gold: food ? -51 : resources[0].amount === 10 ? -10 : to === t1 ? -13 : -18, affordable: true,
    },
  }));
  const prev = useGame.getState().client!;
  useGame.setState({ client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }) });
  trade('Coal', 'sell');
  press(/^10 Coal more/);
  expect(rowOf(2).textContent).toContain('Pays 18 Gold');
  press(/^Offer /, rowOf(2));
  expect(useGame.getState().orders[0][0]).toMatchObject({ to: 2, gold: -18, resources: [{ resource: 'Coal', amount: 20 }] });
  press(/^10 Coal more/);
  expect(rowOf(2).textContent).toContain('Replaces your queued');
  trade('Food', 'sell', 2);
  for (const team of [1, 2]) press(/^Offer /, rowOf(team));
  expect(useGame.getState().orders[0]).toEqual([1, 2].map((to) => ({ type: 'ProposeTreaty', kind: 'Trade', to, gold: -51, food_per_turn: 2 })));
  act(() => { useGame.setState({ errors: [[{ index: 1, message: 'Not enough Food for both offers.' }]] }); });
  expect(rowOf(2).querySelector('[role=alert]')?.textContent).toBe('Not enough Food for both offers.');
  expect(rowOf(1).querySelector('[role=alert]')).toBeNull();
  // For another amount the refused offer is named, and a new one can be made.
  press(/^1 Food more/);
  expect(rowOf(2).querySelector('[role=alert]')?.textContent).toContain('Not enough Food');
  expect(within(rowOf(2), /^Offer /)).toBeTruthy();
});

it('carries the amount and price of a purchase of Food to the table, and doesn’t say how much a rival has', async () => {
  const { view } = await start();
  const prev = useGame.getState().client!;
  const dealQuote = vi.fn((_from, _to, _kind, _gpt, _terms, food) => ({
    status: 'done' as const,
    value: { acceptable: true, gold: food === -2 ? 49 : 31, affordable: true },
  }));
  useGame.setState({ client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { dealQuote }) });
  trade('Food', 'buy', 1);
  press(/^1 Food more/);
  expect(rowOf(1).textContent).not.toMatch(/to sell|up to/);
  expect(dealQuote).toHaveBeenCalledWith(view.me, view.players.find((p) => p.team === 1)!.id, 'Trade', 0, [], -2, expect.any(Boolean));
  press(/^Change the terms/, rowOf(1));
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('49');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('2');
});
