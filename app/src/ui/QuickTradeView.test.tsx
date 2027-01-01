// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll, connectForTrade } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
import { useGame } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { PeaceTalks } from '../negotiation/PeaceTalks';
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
  const view = client.view(0);
  const suggestDealGold = vi.fn(
    quotes ?? (() => ({ acceptable: false, gold: 0, affordable: false })),
  );
  const stubClient = Object.assign(
    Object.create(Object.getPrototypeOf(client)),
    client,
    { suggestDealGold },
  );
  useGame.setState({
    client: stubClient,
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    ready: [false],
    seat: 0,
    diplomacyOpen: true,
    diplomacyTeam: 1,
    diplomacyTakeover: null,
  });
  return { view, suggestDealGold };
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

const render = (withPeaceTalks = false) =>
  act(() =>
    root.render(
      <>
        <DiplomacyPanel />
        {withPeaceTalks && <PeaceTalks />}
      </>,
    ),
  );

const tabButton = (name: string) =>
  [...container.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
    (b) => b.textContent?.trim() === name,
  );

const tradeRows = () => [...container.querySelectorAll<HTMLTableRowElement>('[data-testid="trade-row"]')];
const rowOf = (team: number) => tradeRows().find((r) => Number(r.dataset.team) === team)!;
/** The grid's cell for `team` and `kind`, in the column order Open Borders, Peace, Alliance. */
const cellOf = (team: number, kind: TreatyKind) =>
  rowOf(team).querySelectorAll<HTMLElement>('[data-testid="trade-cell"]')[['OpenBorders', 'Peace', 'Alliance'].indexOf(kind)];
const table = () => document.querySelector<HTMLElement>('[data-testid=deal-table]');

it('shows Quick deals when deals are enabled and hides it when deals are off', async () => {
  await start({ deals: false });
  render();
  expect(tabButton('Quick deals')).toBeUndefined();
  act(() => root.unmount());
  root = createRoot(container);
  await start({ deals: true });
  render();
  expect(tabButton('Quick deals')).toBeTruthy();
});

it('one grid: every met empire’s price for each agreement, read from their side', async () => {
  const { view, suggestDealGold } = await start({
    quotes: (_f, to, kind) => kind === 'OpenBorders' && view.players.find((p) => p.id === to)!.team === 1
      ? { acceptable: true, gold: -25, affordable: true }
      : kind === 'Alliance' ? { acceptable: true, gold: 120, affordable: true } : { acceptable: false, gold: 0, affordable: false },
  });
  render();
  act(() => tabButton('Quick deals')!.click());
  expect(container.querySelector('[data-testid=quick-trade]')!.textContent).toContain('Click a price to open that deal.');
  expect(suggestDealGold.mock.calls.some(([, , kind]) => kind === 'Alliance')).toBe(true);
  expect(cellOf(1, 'OpenBorders').textContent).toContain('+25 Gold');
  expect(cellOf(1, 'OpenBorders').textContent).toContain('They pay you');
  expect(cellOf(1, 'Alliance').textContent).toContain('−120 GoldYou pay when they accept');
  // At Peace already: Peace is not on offer, and the reason stands in place.
  expect(cellOf(1, 'Peace').tagName).toBe('SPAN');
  expect(cellOf(1, 'Peace').textContent).toContain('Already at Peace.');
  // A refusal is said in place, not offered as a button to a deal they turn down.
  expect(cellOf(2, 'OpenBorders').tagName).toBe('SPAN');
  expect(cellOf(2, 'OpenBorders').textContent).toBe('Refuses');
});

it('an Alliance that asks no Gold shows its upkeep, never Free', async () => {
  const { view } = await start({ quotes: (_f, to) => ({ acceptable: true, gold: view.players.find((p) => p.id === to)!.team === 1 ? 0 : view.players.find((p) => p.id === to)!.team === 2 ? -25 : 500, affordable: view.players.find((p) => p.id === to)!.team < 3 }) });
  render();
  act(() => tabButton('Quick deals')!.click());
  const upkeep = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === 1 && a.order.kind === 'Alliance')!.upkeep!;
  expect(upkeep).toBeGreaterThan(0);
  expect(cellOf(1, 'Alliance').textContent).toBe(`−${upkeep} Gold a turnUpkeep while allied`);
  expect(cellOf(2, 'Alliance').textContent).toBe(`+25 GoldThey pay youYou pay ${upkeep} Gold a turn`);
  // A price you can't afford still names the upkeep.
  expect(cellOf(3, 'Alliance').textContent).toContain(`You pay ${upkeep} Gold a turn`);
  // Open Borders costs nothing to keep.
  expect(cellOf(1, 'OpenBorders').textContent).toContain('Free');
  // While a War waives the upkeep, no cell shows it as a cost now.
  act(() => useGame.setState({ views: [{ ...view, diplomacy: { ...view.diplomacy, upkeep_waivers: [[1, 3], [2, 3]] } }] }));
  expect(cellOf(1, 'Alliance').textContent).toMatch(new RegExp(`^No upkeep for nowLater, ${upkeep} Gold a turnOne of you is at War with [^.]+$`));
  expect(cellOf(1, 'Alliance').classList).not.toContain('cost');
  expect(cellOf(2, 'Alliance').textContent).toMatch(new RegExp(`They pay youNo upkeep for now: one of you is at War with .+\\. Later, you pay ${upkeep} Gold a turn\\.$`));
  expect(cellOf(2, 'Alliance').querySelector('.upkeep')).toBeNull();
  // Read aloud, the note about the waiver ends with one period.
  expect(cellOf(2, 'Alliance').getAttribute('aria-label')).toMatch(new RegExp(`Later, you pay ${upkeep} Gold a turn\\. Open the deal$`));
});

it('a price opens the deal table filled in with it, and Propose deal queues that offer', async () => {
  await start({ quotes: (_f, _t, kind) => kind === 'Alliance' ? { acceptable: true, gold: 60, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => (cellOf(1, 'Alliance') as HTMLButtonElement).click());
  expect(table()).toBeTruthy();
  expect(table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.getAttribute('aria-pressed')).toBe('true');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('60');
  expect(table()!.querySelector('[data-testid=deal-verdict]')!.getAttribute('data-verdict')).toBe('yes');
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-propose]')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 60 }]);
  // The cell now shows the queued offer, with its own Cancel.
  expect(cellOf(1, 'Alliance').dataset.status).toBe('queued');
  // Refused, it says so and why, and no longer looks accepted.
  act(() => useGame.setState({ errors: [[{ index: 0, message: 'Not enough Gold.' }]] }));
  expect(cellOf(1, 'Alliance').classList).toContain('refused');
  expect(cellOf(1, 'Alliance').textContent).toMatch(/Can’t be sent.*Not enough Gold\.$/);
  expect(cellOf(1, 'Alliance').textContent).not.toContain('✓');
  act(() => cellOf(1, 'Alliance').querySelector<HTMLButtonElement>('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('at War, the Peace price opens the deal table on Peace', async () => {
  await start({ warWith: [1], quotes: (_f, _t, kind) => kind === 'Peace' ? { acceptable: true, gold: -40, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => (cellOf(1, 'Peace') as HTMLButtonElement).click());
  expect(table()!.querySelector('h1')!.textContent).toMatch(/^Peace with /);
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('40');
});

it('at War, the deal table is about Peace: no other agreement can be signed, so none is shown', async () => {
  await start({ warWith: [1], quotes: (_f, _t, kind) => kind === 'Peace' ? { acceptable: true, gold: -40, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => (cellOf(1, 'Peace') as HTMLButtonElement).click());
  expect(table()!.querySelectorAll('[data-testid^=deal-kind-]')).toHaveLength(0);
  expect(table()!.textContent).not.toContain('make Peace first');
});

it('at Peace, a reason only one agreement has stays on its own button', async () => {
  await start({ quotes: () => ({ acceptable: true, gold: 60, affordable: true }) });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => (cellOf(1, 'Alliance') as HTMLButtonElement).click());
  expect(table()!.querySelector('[data-testid=deal-kinds-why]')).toBeNull();
  // Peace is no choice for two empires already at Peace.
  expect(table()!.querySelector('[data-testid=deal-kind-Peace]')).toBeNull();
});

it('hides unmet empires from the grid and counts them in the footer', async () => {
  await start({ unmet: [2, 3] });
  render();
  act(() => tabButton('Quick deals')!.click());
  const teams = tradeRows().map((r) => Number(r.dataset.team));
  expect(teams).not.toContain(2);
  expect(teams).not.toContain(3);
  expect(container.querySelector('[data-testid="trade-unmet"]')?.textContent).toContain('2 empires not met yet');
});

it('online games fill prices from the host as they arrive, asking once each', async () => {
  const { view } = await start({ gold: 100 });
  const pending = new Map<string, { resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }>();
  const requestDealGold = vi.fn((_from: number, to: number, kind: TreatyKind) =>
    new Promise<DealSuggestion>((resolve, reject) => { pending.set(`${to}:${kind}`, { resolve, reject }); }));
  const online = Object.assign(Object.create(Object.getPrototypeOf(useGame.getState().client)), useGame.getState().client, {
    suggestDealGold: undefined, requestDealGold, canQuoteDeals: () => true,
  });
  useGame.setState({ client: online });
  render();
  act(() => tabButton('Quick deals')!.click());
  const team1 = view.players.find((p) => p.team === 1)!.id;
  const team2 = view.players.find((p) => p.team === 2)!.id;
  expect(requestDealGold.mock.calls.every(([from]) => from === view.me)).toBe(true);
  const asked = requestDealGold.mock.calls.length;
  expect(cellOf(1, 'OpenBorders').textContent).toContain('Asking for a price…');
  await act(async () => pending.get(`${team1}:OpenBorders`)!.resolve({ acceptable: true, gold: -30, affordable: true }));
  await act(async () => pending.get(`${team2}:OpenBorders`)!.reject(new Error('No answer from the host')));
  expect(requestDealGold.mock.calls.length).toBe(asked);
  expect(cellOf(1, 'OpenBorders').textContent).toContain('+30 Gold');
  expect(cellOf(2, 'OpenBorders').textContent).toContain('No price yet');
  expect(cellOf(2, 'OpenBorders').textContent).toContain('No reply yet.');
});

it('Sell tab sorts highest-paying AI offers first, supports Lump vs GPT toggle, and 1-click Propose/Cancel', async () => {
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
  const suggestTradeGold = vi.fn((_from: number, to: number, _kind: TreatyKind, gpt = 0) => {
    // Team 2 pays more than Team 1 in both lump Gold and 30-turn GPT.
    if (to === t2) {
      const lumpBase = -80;
      return { acceptable: gpt >= -5, gold: lumpBase - 16 * gpt, affordable: true };
    }
    if (to === t1) {
      const lumpBase = -45;
      return { acceptable: gpt >= -2, gold: lumpBase - 16 * gpt, affordable: true };
    }
    return { acceptable: false, gold: 0, affordable: false };
  });
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [patchedView],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-sell]')!.click());

  const resRows = () => [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')];
  // Sorted highest-paying first: Team 2 (+80 Gold) before Team 1 (+45 Gold).
  expect(resRows().slice(0, 2).map((r) => Number(r.dataset.team))).toEqual([2, 1]);
  expect(resRows()[0].textContent).toContain('+80 Gold');
  expect(resRows()[1].textContent).toContain('+45 Gold');

  // Toggle to Gold/turn (30t): binary search resolves exact GPT offers (+5 Gold/turn vs +2 Gold/turn).
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=trade-pay-gpt]')!.click());
  expect(resRows()[0].textContent).toContain('+5 Gold/turn');
  expect(resRows()[1].textContent).toContain('+2 Gold/turn');

  // 1-click Propose on the best offer queues the Trade order with GPT and Iron.
  act(() => resRows()[0].querySelector<HTMLButtonElement>('[data-testid=trade-res-propose]')!.click());
  expect(useGame.getState().orders[0]).toEqual([
    { type: 'ProposeTreaty', to: 2, kind: 'Trade', gold_per_turn: -5, resources: [{ resource: 'Iron', amount: 10 }] },
  ]);
  expect(resRows()[0].querySelector('[data-testid=trade-res-queued]')).toBeTruthy();

  // Cancel removes the queued offer cleanly.
  act(() => resRows()[0].querySelector<HTMLButtonElement>('.trade-cancel')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('Buy tab lists rivals with the resource cheapest-first and Customize opens DealTable pre-filled', async () => {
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
  const suggestTradeGold = vi.fn((_from: number, to: number) => {
    if (to === t1) return { acceptable: true, gold: 90, affordable: true };
    if (to === t2) return { acceptable: true, gold: 55, affordable: true };
    return { acceptable: false, gold: 0, affordable: false };
  });
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [patchedView],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-buy]')!.click());

  const resRows = [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')];
  // Only teams with Iron appear, sorted cheapest first: Team 2 (−55 Gold) before Team 1 (−90 Gold).
  expect(resRows.map((r) => Number(r.dataset.team))).toEqual([2, 1]);
  expect(resRows[0].textContent).toContain('−55 Gold');

  // Customize opens DealTable pre-filled with Trade, 55 Gold on our side, and 10 Iron on their side.
  act(() => resRows[0].querySelector<HTMLButtonElement>('[data-testid=trade-res-customize]')!.click());
  expect(table()).toBeTruthy();
  expect(table()!.querySelector('.nt-pact[aria-pressed=true]')).toBeNull();
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('55');
  expect(table()!.querySelector('[data-testid=deal-they-give]')!.textContent).toContain('Irononce');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('10');
});

it('shows replacement notice for different resource or opposite-direction Trade, and preserves exact queued state', async () => {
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
  const suggestTradeGold = vi.fn((_from: number, _to: number, _kind: TreatyKind, _gpt = 0, resources?: { amount: number }[]) => ({
    acceptable: true,
    gold: (resources?.[0]?.amount ?? 1) > 0 ? -40 : 60,
    affordable: true,
  }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [patchedView],
    orders: [[{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -40, resources: [{ resource: 'Iron', amount: 10 }] }]],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-sell]')!.click());

  const rowForTeam1 = () =>
    [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')].find((r) => Number(r.dataset.team) === 1)!;

  // Exact match (Sell 10 Iron to Team 1) stays queued.
  expect(rowForTeam1().dataset.status).toBe('queued');

  // Different resource (Sell 10 Coal to Team 1): not queued, warns it replaces the queued Iron Trade.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=trade-res-coal]')!.click());
  expect(rowForTeam1().dataset.status).toBe('willing');
  expect(rowForTeam1().querySelector('[data-testid=trade-res-replaces]')?.textContent).toContain('Replaces your queued sell Iron Trade offer');

  // Opposite direction (Buy 10 Iron from Team 1): not queued, warns it replaces the queued Sell Iron Trade.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-buy]')!.click());
  expect(rowForTeam1().dataset.status).toBe('willing');
  expect(rowForTeam1().querySelector('[data-testid=trade-res-replaces]')?.textContent).toContain('Replaces your queued sell Iron Trade offer');
});

it('says when a one-click resource offer would end their waiting offer', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const proposals = [{ id: 1, from: 1, to: view.team, proposer: t1, kind: 'Alliance' as const, created_turn: view.turn, respond_by: view.turn + 1, relation_version: 0 }];
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold: () => ({ acceptable: true, gold: -40, affordable: true }) }),
    views: [{ ...view, stockpiles: [stockRow('Iron', 20)], diplomacy: { ...view.diplomacy, proposals, spare_supply: { [view.me]: { Iron: 20 }, [t1]: { Iron: 10 } } } }],
    orders: [[]],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-sell]')!.click());
  const row = [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')].find((r) => Number(r.dataset.team) === 1)!;
  expect(row.querySelector('[data-testid=trade-res-replaces]')?.textContent).toBe('Ends their Alliance offer to you');
});

it('blocks selling what an open outgoing proposal promises before quoting, and quotes the eligible AI seat on a 2-AI team', async () => {
  const { view } = await start({ gold: 200 });
  const t1 = view.players.find((p) => p.team === 1)!;
  const t2 = view.players.find((p) => p.team === 2)!;
  const team1SecondSeat = { ...t1, id: 99, name: 'Cyrus', alive: true, is_human: false };
  const patchedView = {
    ...view,
    players: [...view.players, team1SecondSeat],
    stockpiles: [stockRow('Iron', 10)],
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
  const suggestTradeGold = vi.fn(() => ({ acceptable: true, gold: 50, affordable: true }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [patchedView],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());

  // Sell tab: our 10 Iron are promised in an open proposal to Team 1, so Team 2 is unavailable without calling suggestTradeGold.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-sell]')!.click());
  const team2Row = [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')].find((r) => Number(r.dataset.team) === 2)!;
  expect(team2Row.dataset.status).toBe('unavailable');
  expect(team2Row.textContent).toContain('already promised in an open offer');
  expect(suggestTradeGold).not.toHaveBeenCalled();

  // Buy tab: Team 1 is exposed via seat 99's 20 Niter, and suggestTradeGold quotes seat 99 (not seat 1).
  // Remove the open proposal with Team 1 so Team 1 is legal to buy from.
  act(() => {
    useGame.setState({
      views: [{ ...patchedView, diplomacy: { ...patchedView.diplomacy, proposals: [] } }],
    });
  });
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-buy]')!.click());
  const team1BuyRow = [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')].find((r) => Number(r.dataset.team) === 1)!;
  expect(team1BuyRow.dataset.status).toBe('willing');
  expect(team1BuyRow.textContent).toContain('20 Niter free');
  expect(suggestTradeGold).toHaveBeenCalledWith(view.me, team1SecondSeat.id, 'Trade', 0, [{ resource: 'Niter', amount: -10 }]);
});

it('online games price Sell and Buy from the host, in lump Gold and Gold a turn', async () => {
  const { view } = await start({ gold: 500 });
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  // Positive: what that AI pays for 10 Iron, in lump Gold.
  const pays = { [t1]: 45, [t2]: 200 } as Record<number, number>;
  let failing = false;
  const requestDealGold = vi.fn((_from: number, to: number, _kind: TreatyKind, gpt = 0, resources: readonly { amount: number }[] = []) => failing
    ? Promise.reject(new Error('No answer from the host'))
    : Promise.resolve({ acceptable: true, gold: ((resources[0]?.amount ?? 1) < 0 ? 60 : -(pays[to] ?? 0)) - 24 * gpt, affordable: true }));
  const prev = useGame.getState().client!;
  const patched = {
    ...view,
    stockpiles: [stockRow('Iron', 20)],
    diplomacy: { ...view.diplomacy, spare_supply: { [view.me]: { Iron: 20 }, [t1]: { Iron: 10 }, [t2]: { Iron: 0 } } },
  };
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, {
      suggestDealGold: undefined, suggestTradeGold: undefined, requestDealGold,
      canQuoteDeals: () => true, canQuoteDealTrade: () => true, canQuoteDealGpt: () => true,
    }),
    views: [patched],
  });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  await act(async () => {});
  requestDealGold.mockClear();
  const row = (team: number) => [...container.querySelectorAll<HTMLTableRowElement>('[data-testid=trade-res-row]')].find((r) => Number(r.dataset.team) === team)!;
  const press = (id: string) => act(async () => { container.querySelector<HTMLButtonElement>(`[data-testid=${id}]`)!.click(); });

  act(() => container.querySelector<HTMLButtonElement>('[data-testid=quick-deals-tab-sell]')!.click());
  expect(row(1).textContent).toContain('Asking for a price…');
  expect(container.querySelector('.trade-res-hint')!.textContent).not.toContain('sorted');
  await act(async () => {});
  expect(row(1).textContent).toContain('+45 Gold');
  expect(row(2).textContent).toContain('+200 Gold');
  expect(container.querySelector('.trade-res-hint')!.textContent).toContain('sorted by highest offer first');
  expect(row(2).querySelector('[data-testid=trade-res-propose]')).toBeTruthy();
  expect(requestDealGold.mock.calls[0]).toEqual([view.me, expect.any(Number), 'Trade', 0, [{ resource: 'Iron', amount: 10 }]]);
  expect(new Set(requestDealGold.mock.calls.map((c) => c[1])).size).toBe(requestDealGold.mock.calls.length);

  // Each answer may ask for the next rate; a good first guess keeps it to a few asks an empire.
  requestDealGold.mockClear();
  await press('trade-pay-gpt');
  for (let i = 0; i < 12; i++) await act(async () => {});
  expect(row(1).textContent).toContain('+1 Gold/turn');
  expect(row(2).textContent).toContain('+8 Gold/turn');
  expect(requestDealGold.mock.calls.filter((c) => c[1] === t2).length).toBeLessThanOrEqual(4);

  // Known prices are not asked again.
  requestDealGold.mockClear();
  await press('trade-pay-lump');
  await press('trade-pay-gpt');
  expect(requestDealGold).not.toHaveBeenCalled();

  // Buy asks the host the other way round.
  await press('quick-deals-tab-buy');
  await press('trade-pay-lump');
  await act(async () => {});
  expect(row(1).textContent).toContain('−60 Gold');
  expect(row(2)).toBeUndefined();
  expect(requestDealGold.mock.lastCall![4]).toEqual([{ resource: 'Iron', amount: -10 }]);
  await press('quick-deals-tab-sell');
  await press('trade-pay-gpt');

  // A failed ask says so, and is tried again when the view changes.
  failing = true;
  await act(async () => { useGame.setState({ views: [{ ...patched, turn: patched.turn + 1 }] }); });
  await act(async () => {});
  expect(row(2).textContent).toContain('No price yet');
  failing = false;
  await act(async () => { useGame.setState({ views: [{ ...patched, turn: patched.turn + 1 }] }); });
  for (let i = 0; i < 12; i++) await act(async () => {});
  expect(row(2).textContent).toContain('+8 Gold/turn');
});

it('Find Oil pre-filters Buy to Oil even with 0 sellers, hides unmet deposit owners, and offers Show on map without a road', async () => {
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
    tiles,
    diplomacy: {
      ...view.diplomacy,
      commercial_partners: [],
      spare_supply: { [t1]: { Iron: 20 } },
    },
  };
  useGame.setState({ views: [patched], diplomacyOpen: true, diplomacyTab: 'trade', dealsTab: 'buy', dealsResource: 'Oil' });
  render(true);
  // Oil stays pre-selected as a pill (none for sale) instead of silently falling back to Iron.
  const oilPill = container.querySelector<HTMLButtonElement>('[data-testid=trade-res-oil]')!;
  expect(oilPill).toBeTruthy();
  expect(oilPill.getAttribute('aria-pressed')).toBe('true');
  expect(oilPill.textContent).toContain('None for sale');
  // Known Oil deposits list Unclaimed and hide unmet empire names (Opus #4).
  const deposits = container.querySelector('[data-testid=trade-known-deposits]')!;
  expect(deposits).toBeTruthy();
  expect(deposits.textContent).toContain('Unclaimed');
  expect(deposits.textContent).toContain('Unknown empire');
  expect(deposits.textContent).not.toContain(view.players.find((p) => p.id === t1)!.faction);
  expect(container.querySelector('[data-testid=trade-deposit-show]')).toBeTruthy();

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
  expect(container.textContent).toContain('20 Oil free');
  expect(container.querySelector('[data-testid=trade-res-show-road]')).toBeTruthy();
});

it('re-quotes the selected quantity, preserves queued sales and shows conflicting Food orders', async () => {
  const { view } = await start();
  const t1 = view.players.find((p) => p.team === 1)!.id;
  const t2 = view.players.find((p) => p.team === 2)!.id;
  view.diplomacy.exportable_food = [[t1, 4], [t2, 5]];
  view.stockpiles = [stockRow('Coal', 40)];
  view.diplomacy.spare_supply = { [view.me]: { Coal: 40 }, [t1]: { Coal: 0 }, [t2]: { Coal: 0 } };
  const suggestTradeGold = vi.fn((_me, to, _kind, _gpt, resources, food) => ({
    acceptable: true, gold: food ? -51 : resources[0].amount === 10 ? -10 : to === t1 ? -13 : -18, affordable: true,
  }));
  const prev = useGame.getState().client!;
  useGame.setState({ client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }) });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  const press = (id: string) => act(() => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!.click());
  const more = () => act(() => container.querySelector<HTMLButtonElement>('.trade-res-hint .gold-step:last-of-type')!.click());
  const row = (team: number) => container.querySelector<HTMLTableRowElement>(`[data-testid=trade-res-row][data-team="${team}"]`)!;
  press('quick-deals-tab-sell');
  more();
  expect(row(2).textContent).toContain('+18 Gold');
  press('trade-res-propose');
  expect(useGame.getState().orders[0][0]).toMatchObject({ to: 2, gold: -18, resources: [{ resource: 'Coal', amount: 20 }] });
  more();
  expect(row(2).textContent).toContain('Replaces your queued');
  expect(row(2).textContent).toContain('20 Coal');
  press('trade-res-food');
  more();
  press('trade-res-propose');
  press('trade-res-propose');
  expect(useGame.getState().orders[0]).toEqual([1, 2].map((to) => ({ type: 'ProposeTreaty', kind: 'Trade', to, gold: -51, food_per_turn: 2 })));
  act(() => { useGame.setState({ errors: [[{ index: 1, message: 'Not enough Food for both offers.' }]] }); });
  expect(row(2).querySelector('[role=alert]')?.textContent).toBe('Not enough Food for both offers.');
  expect(row(1).querySelector('[role=alert]')).toBeNull();
  more();
  expect(row(2).querySelector('[data-testid=trade-res-queued]')?.textContent).toContain('2 Food a turn');
  expect(row(2).querySelector('[role=alert]')?.textContent).toContain('Not enough Food');
  expect(row(2).querySelector('[data-testid=trade-res-propose]')).toBeTruthy();
  expect(container.querySelector<HTMLInputElement>('.trade-res-hint input')!.max).toBe('5');
});

it('carries the Buy amount and price into Customize without disclosing rival Food supply', async () => {
  const { view } = await start();
  const prev = useGame.getState().client!;
  const suggestTradeGold = vi.fn((_from, _to, _kind, _gpt, _terms, food) => ({ acceptable: true, gold: food === -2 ? 49 : 31, affordable: true }));
  useGame.setState({ client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }) });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  const press = (id: string) => act(() => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!.click());
  press('quick-deals-tab-buy');
  press('trade-res-food');
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="1 Food more"]')!.click());
  expect(container.querySelector('.trade-spare-tag')).toBeNull();
  expect(suggestTradeGold).toHaveBeenCalledWith(view.me, view.players.find((p) => p.team === 1)!.id, 'Trade', 0, [], -2);
  press('trade-res-customize');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('49');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('2');
});
