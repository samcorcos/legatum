// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { PeaceTalks } from '../celebrate/PeaceTalks';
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

const tradeRows = () => [...container.querySelectorAll<HTMLLIElement>('[data-testid="trade-row"]')];

it('shows Trade tab when deals are enabled and hides it when deals are off', async () => {
  await start({ deals: false });
  render();
  expect(tabButton('Trade')).toBeUndefined();

  act(() => root.unmount());
  root = createRoot(container);
  await start({ deals: true });
  render();
  expect(tabButton('Trade')).toBeTruthy();
});

it('ranks met empires in Buy mode by lowest Gold cost and allows one-click Offer and Cancel', async () => {
  const { view } = await start({
    gold: 100,
    quotes: (_from, to, kind) => {
      if (kind !== 'OpenBorders') return { acceptable: false, gold: 0, affordable: false };
      const team = view.players.find((p) => p.id === to)?.team;
      if (team === 1) return { acceptable: true, gold: 60, affordable: true }; // You pay 60
      if (team === 2) return { acceptable: true, gold: -30, affordable: true }; // They pay 30
      if (team === 3) return { acceptable: true, gold: 0, affordable: true }; // Free
      if (team === 4) return { acceptable: true, gold: 180, affordable: false }; // Unaffordable
      if (team === 5) return { acceptable: false, gold: 0, affordable: false, no_answer: true };
      return { acceptable: false, gold: 0, affordable: false };
    },
  });
  render();

  act(() => tabButton('Trade')!.click());
  expect(container.querySelector('[data-testid="quick-trade"]')).toBeTruthy();

  const rows = tradeRows();
  const teamOrder = rows.map((r) => Number(r.dataset.team));
  // Expected Buy ranking: team 2 (-30) -> team 3 (0) -> team 1 (+60) -> team 4 (unaffordable +180) -> team 5 (no_answer) -> refused
  expect(teamOrder.slice(0, 5)).toEqual([2, 3, 1, 4, 5]);
  expect(rows[0].querySelector('[data-testid="trade-price"]')?.textContent).toContain('+30 Gold');
  expect(rows[1].querySelector('[data-testid="trade-price"]')?.textContent).toContain('Free');
  expect(rows[2].querySelector('[data-testid="trade-price"]')?.textContent).toContain('60 Gold');
  expect(rows[3].dataset.status).toBe('unaffordable');
  expect(rows[4].dataset.status).toBe('no_answer');

  // One-click Offer on team 2 queues ProposeTreaty with gold: -30.
  act(() => (rows[0].querySelector('[data-testid="trade-offer"]') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([
    { type: 'ProposeTreaty', to: 2, kind: 'OpenBorders', gold: -30 },
  ]);
  expect(container.querySelector('[data-testid="trade-queued"]')?.textContent).toContain('You ask 30 Gold');

  // Cancel removes the queued order.
  act(() => (container.querySelector('[data-testid="trade-queued"] button') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('ranks buyers in Sell mode by highest Gold offer and shows empty-buyers banner when none will pay', async () => {
  const { view } = await start({
    gold: 100,
    quotes: (_from, to, kind) => {
      if (kind === 'Alliance') return { acceptable: true, gold: 50, affordable: true };
      const team = view.players.find((p) => p.id === to)?.team;
      if (team === 1) return { acceptable: true, gold: -20, affordable: true };
      if (team === 2) return { acceptable: true, gold: -70, affordable: true };
      if (team === 3) return { acceptable: true, gold: 0, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    },
  });
  render();

  act(() => tabButton('Trade')!.click());
  act(() => (container.querySelector('[data-testid="trade-side-sell"]') as HTMLButtonElement).click());

  const rows = tradeRows();
  // Highest Gold offer first: team 2 (+70), then team 1 (+20), then wont_pay team 3 (Free)
  expect(rows.slice(0, 3).map((r) => Number(r.dataset.team))).toEqual([2, 1, 3]);
  expect(rows[0].dataset.status).toBe('willing');
  expect(rows[1].dataset.status).toBe('willing');
  expect(rows[2].dataset.status).toBe('wont_pay');
  expect(rows[2].querySelector('[data-testid="trade-price"]')?.textContent).toContain('Accepts for free');

  // Switch to Alliance where nobody pays Gold -> empty buyers banner appears.
  act(() => (container.querySelector('[data-testid="trade-kind-Alliance"]') as HTMLButtonElement).click());
  expect(container.querySelector('[data-testid="trade-no-buyers"]')?.textContent).toContain(
    'No quoted offers pay Gold for Alliance right now.',
  );
});

it('Adjust opens the Inbox deal builder pre-filled with the quoted Gold', async () => {
  const { view } = await start({
    gold: 200,
    quotes: (_from, to, kind) => {
      const team = view.players.find((p) => p.id === to)?.team;
      if (team === 2 && kind === 'OpenBorders') return { acceptable: true, gold: 45, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    },
  });
  render();

  act(() => tabButton('Trade')!.click());
  const row = tradeRows().find((r) => Number(r.dataset.team) === 2)!;
  act(() => (row.querySelector('[data-testid="trade-open"]') as HTMLButtonElement).click());

  expect(tabButton('Inbox')?.getAttribute('aria-selected')).toBe('true');
  expect(useGame.getState().diplomacyTeam).toBe(2);
  expect(
    container.querySelector<HTMLInputElement>('[data-testid="deal-gold"] input[aria-label="Gold you pay"]')?.value,
  ).toBe('45');
});

it('Peace trade opens Peace Talks pre-filled with the quoted Gold', async () => {
  const { view } = await start({
    gold: 200,
    warWith: [1],
    quotes: (_from, to, kind) => {
      const team = view.players.find((p) => p.id === to)?.team;
      if (team === 1 && kind === 'Peace') return { acceptable: true, gold: -55, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    },
  });
  render(true);

  act(() => tabButton('Trade')!.click());
  act(() => (container.querySelector('[data-testid="trade-kind-Peace"]') as HTMLButtonElement).click());

  const row = tradeRows().find((r) => Number(r.dataset.team) === 1)!;
  expect(row.dataset.status).toBe('willing');
  act(() => (row.querySelector('[data-testid="trade-offer"]') as HTMLButtonElement).click());

  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'terms', team: 1, gold: -55 });
  expect(container.querySelector('[data-testid="peace-talks"]')?.textContent).toContain('55 Gold');
});

it('hides unmet empires from the Trade list and counts them in the footer', async () => {
  await start({ unmet: [2, 3] });
  render();
  act(() => tabButton('Trade')!.click());

  const teams = tradeRows().map((r) => Number(r.dataset.team));
  expect(teams).not.toContain(2);
  expect(teams).not.toContain(3);
  expect(container.querySelector('[data-testid="trade-unmet"]')?.textContent).toContain('2 empires not met yet');
});

it('allows offering an affordable replacement deal to the same empire', async () => {
  const { view } = await start({
    gold: 100,
    quotes: (_from, to, kind) => {
      const team = view.players.find((p) => p.id === to)?.team;
      if (team === 1 && kind === 'OpenBorders') return { acceptable: true, gold: 80, affordable: true };
      if (team === 1 && kind === 'Alliance') return { acceptable: true, gold: 50, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    },
  });
  useGame.setState({
    orders: [[{ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 80 }]],
  });
  render();

  act(() => tabButton('Trade')!.click());
  act(() => (container.querySelector('[data-testid="trade-kind-Alliance"]') as HTMLButtonElement).click());

  const row = tradeRows().find((r) => Number(r.dataset.team) === 1)!;
  expect(row.dataset.status).toBe('willing');
  expect(row.querySelector('[data-testid="trade-offer"]')).toBeTruthy();

  act(() => (row.querySelector('[data-testid="trade-offer"]') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([
    { type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 50 },
  ]);
});

it('does not claim unavailable or human quotes are refusals in Sell mode', async () => {
  await start({ gold: 100 });
  const currentClient = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(currentClient)), currentClient, { suggestDealGold: undefined }),
  });
  render();

  act(() => tabButton('Trade')!.click());
  act(() => (container.querySelector('[data-testid="trade-side-sell"]') as HTMLButtonElement).click());

  const banner = container.querySelector('[data-testid="trade-no-buyers"]')?.textContent ?? '';
  expect(banner).toContain('No quoted offers pay Gold for Open Borders right now.');
  expect(banner).not.toContain('No met empire will pay Gold');
});

it('online games fill Trade prices from the host as they arrive', async () => {
  const { view } = await start({ gold: 100 });
  const pending = new Map<number, { resolve: (q: DealSuggestion) => void; reject: (e: Error) => void }>();
  const requestDealGold = vi.fn((_from: number, to: number, _kind: TreatyKind) =>
    new Promise<DealSuggestion>((resolve, reject) => { pending.set(to, { resolve, reject }); }));
  // An online client: no local engine quotes, so it asks the host.
  const online = Object.assign(Object.create(Object.getPrototypeOf(useGame.getState().client)), useGame.getState().client, {
    suggestDealGold: undefined, requestDealGold, canQuoteDeals: () => true,
  });
  useGame.setState({ client: online });
  render();
  act(() => tabButton('Trade')!.click());
  const teamOf = (id: number) => view.players.find((p) => p.id === id)!.team;
  expect(requestDealGold).toHaveBeenCalled();
  expect(requestDealGold.mock.calls.every(([from, , kind]) => from === view.me && kind === 'OpenBorders')).toBe(true);
  const asked = requestDealGold.mock.calls.length;
  expect(tradeRows().filter((r) => r.dataset.status === 'no_quotes').every((r) => r.textContent?.includes('Asking for a price…') && !r.textContent?.includes('No live quote'))).toBe(true);

  const [first, second] = [...pending.keys()];
  await act(async () => pending.get(first)!.resolve({ acceptable: true, gold: -30, affordable: true }));
  await act(async () => pending.get(second)!.reject(new Error('No answer from the host')));
  expect(requestDealGold.mock.calls.length).toBe(asked); // nothing is asked twice
  const row = (id: number) => tradeRows().find((r) => Number(r.dataset.team) === teamOf(id))!;
  expect(row(first).querySelector('[data-testid="trade-price"]')?.textContent).toContain('+30 Gold');
  expect(row(second).textContent).toContain('No price yet');
  expect(row(second).textContent).toContain('No reply from the host.');
  // A failed ask is asked again after switching treaties and back.
  act(() => (container.querySelector('[data-testid="trade-kind-Peace"]') as HTMLButtonElement).click());
  act(() => (container.querySelector('[data-testid="trade-kind-OpenBorders"]') as HTMLButtonElement).click());
  expect(requestDealGold.mock.calls.filter(([, to, kind]) => to === second && kind === 'OpenBorders')).toHaveLength(2);
});
