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
  expect(cellOf(1, 'Alliance').textContent).toContain('−120 Gold');
  // At Peace already: Peace is not on offer, and the reason stands in place.
  expect(cellOf(1, 'Peace').tagName).toBe('SPAN');
  expect(cellOf(1, 'Peace').textContent).toContain('Already at Peace.');
  // A refusal is said in place, not offered as a button to a deal they turn down.
  expect(cellOf(2, 'OpenBorders').tagName).toBe('SPAN');
  expect(cellOf(2, 'OpenBorders').textContent).toBe('Refuses');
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
  act(() => cellOf(1, 'Alliance').querySelector<HTMLButtonElement>('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('at War, the Peace price opens the deal table on Peace', async () => {
  await start({ warWith: [1], quotes: (_f, _t, kind) => kind === 'Peace' ? { acceptable: true, gold: -40, affordable: true } : { acceptable: false, gold: 0, affordable: false } });
  render(true);
  act(() => tabButton('Quick deals')!.click());
  act(() => (cellOf(1, 'Peace') as HTMLButtonElement).click());
  expect(table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Peace]')!.getAttribute('aria-pressed')).toBe('true');
  expect(table()!.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')!.value).toBe('40');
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
