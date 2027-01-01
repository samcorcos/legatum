// @vitest-environment happy-dom
// A refused order stays in the list until it is cancelled, and nothing that shows it may say that it happens. One rule for every
// order to another empire or the market, on every screen that words one: what a screen adds for the refused order holds no check
// mark and no promise, and it gives the reason and a way to take the order back (#4798).
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { otherTeam, sameDiplomaticAction } from './diplomacy';
import { EmpireCities } from './map/EmpireCities';
import EmpireDiplomacy from './map/EmpireDiplomacy';
import EmpireTrade from './map/EmpireTrade';
import { GREAT_DEED } from './data';
import { useEmpirePanel } from './map/empirePanelShown';
import { missionTree } from './missions/catalog';
import { MissionsPage } from './missions/MissionsPage';
import { missionsLaid } from './missions/model';
import { SidebarMissions } from './missions/SidebarMissions';
import { useMissionsUi } from './missions/state';
import { describeOrder, orderTitle } from './orders';
import { coalitionTarget } from './rivalWin';
import { useGame } from './store';
import { coreFixture } from './test/coreFixture';
import { FixtureClient } from './test/fixtureEngine';
import { marketState } from './test/marketState';
import type { Faction, Order, PlayerView } from './types';
import { CitiesOverview } from './ui/CitiesOverview';
import { CityPanel } from './ui/CityPanel';
import { topics } from './ui/commandTopics';
import { DiplomacyPanel } from './ui/DiplomacyPanel';
import { GiftControl } from './ui/GiveGold';
import { QuickTradeView } from './ui/QuickTradeView';
import { CoalitionStrip, RivalWin } from './ui/RivalWin';
import { ForeignCityActions } from './ui/ForeignCityActions';
import { TurnMore } from './ui/SeatBar';
import { TileCard } from './ui/TileCard';
import { UnitPanel } from './ui/UnitPanel';
import { VpTrack } from './ui/VpTrack';
import { ImposeAlerts, QueuedWars } from './ui/WarPeaceAlerts';
import { WorldMarket } from './ui/WorldMarket';

let host: HTMLDivElement, root: Root, client: FixtureClient;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  client = new FixtureClient();
  // Two rivals of one people: "Rome · Bo" and "Rome · Leonidas".
  client.load(coreFixture(marketState({ rivalHuman: true, change: (s) => { s.players[2]!.faction = 'Rome'; } })));
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

const WHY = 'The reason given', FROM = 1, TO = 2;
const offer = (id: number, from: number, to: number, kind = 'Trade') => ({ id, from, to, kind, gold: 40, gold_per_turn: 0, members: [0, from || to], needs: [to], respond_by: 122, resources: [{ resource: 'Coal', amount: -10 }] });
/** The turn they all start from. Rome · Leonidas leads the race. */
const start = (edit?: (v: PlayerView) => void): PlayerView => {
  const v = structuredClone(client.view(0));
  const s = v.standings.find((x) => x.team === TO)!;
  s.vp = 9; s.fought = true;
  edit?.(v);
  return v;
};
const relation = (v: PlayerView, team: number) => v.diplomacy.relations.find((r) => r.a === 0 && r.b === team)!;
const can = (v: PlayerView, order: Order) => { v.diplomacy.actions = v.diplomacy.actions.filter((a) => !sameDiplomaticAction(a.order, order)); v.diplomacy.actions.push({ order, effective_turn: 121, cost: 0, blocked_reason: null } as never); };
const declareWar = (): Order => client.view(0).diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === TO)!.order;
const incoming = (v: PlayerView) => { v.diplomacy.proposals = [offer(901, FROM, 0) as never]; for (const accept of [true, false]) can(v, { type: 'RespondToProposal', proposal: 901, accept }); };
const call = (v: PlayerView) => { v.diplomacy.calls = [{ id: 903, team: 0, ally: FROM, target: TO, created_turn: 119, respond_by: 122, alliance_version: 1, war_version: 1 }]; for (const accept of [true, false]) can(v, { type: 'RespondToProposal', proposal: 903, accept }); };
const pact = (members: number[]) => (v: PlayerView) => { v.diplomacy.pact = { target: TO, members, strength: 10, target_strength: 100, launch_percent: 100 }; };

type Mission = NonNullable<ReturnType<typeof missionTree>>['missions'][number];
const missionOf = (people: Faction, like: (m: Mission) => boolean = () => true) => missionTree(people)!.missions.find(like)!;
/** Your people, with this mission open in your city or under way there, and the others locked. */
const missions = (people: Faction, m: Mission, active = false) => (v: PlayerView) => {
  const city = v.cities.find((c) => c.owner === v.me)!.id, deeds = m.deeds.map(() => ({ have: 0, need: 4, done: false }));
  v.players.find((p) => p.id === v.me)!.faction = people;
  v.missions = missionTree(people)!.missions.map((x) => ({ player: v.me, chapter: x.chapter, route: x.route, ...(x === m ? { status: active ? 'active' : 'available', cities: [{ city, deeds }], ...(active ? { city, deeds } : {}) } : { status: 'locked' }) })) as never;
  useMissionsUi.setState({ slot: { chapter: m.chapter, route: m.route } });
};
const BERLIN = 0, pursue = (m: Mission, city: number | null = BERLIN): Order => ({ type: 'PursueMission', chapter: m.chapter, route: m.route, city });
const plainMission = () => missionOf('Germany', (m) => m.wonder === undefined && m.great_deed === undefined && m.gift === undefined);

/** Each kind of order, and the turn it is given in. */
const ORDERS: Record<string, [Order | (() => Order), ((v: PlayerView) => void)?]> = {
  'declare War': [declareWar],
  'leave an Alliance': [{ type: 'BreakTreaty', with: TO, agreement: 'Security' }, (v) => { Object.assign(relation(v, TO), { state: 'Alliance', security: { id: 1, started_turn: 100, protected_until: 110 } }); can(v, { type: 'BreakTreaty', with: TO, agreement: 'Security' }); }],
  'close borders': [{ type: 'BreakTreaty', with: TO, agreement: 'OpenBorders' }, (v) => { v.diplomacy.open_borders = [[0, TO]]; can(v, { type: 'BreakTreaty', with: TO, agreement: 'OpenBorders' }); }],
  'offer an Alliance': [{ type: 'ProposeTreaty', to: TO, kind: 'Alliance' }],
  'offer Open Borders': [{ type: 'ProposeTreaty', to: TO, kind: 'OpenBorders', gold: 30 }],
  'offer a trade': [{ type: 'ProposeTreaty', to: TO, kind: 'Trade', gold: 30, resources: [{ resource: 'Iron', amount: -10 }] }],
  'make a counter-offer': [{ type: 'ProposeTreaty', to: FROM, kind: 'Trade', gold: 30, resources: [{ resource: 'Iron', amount: -10 }] }, incoming],
  'answer with an Alliance': [{ type: 'ProposeTreaty', to: FROM, kind: 'Alliance' }, incoming],
  'answer with Open Borders': [{ type: 'ProposeTreaty', to: FROM, kind: 'OpenBorders', gold: 30 }, incoming],
  'answer by imposing a Peace': [{ type: 'ProposeSettlement', to: FROM, cities: [], impose: true, concession: { payer: FROM, recipient: 0, gold: 70 } } as Order, incoming],
  'impose a Peace': [{ type: 'ProposeSettlement', to: TO, cities: [], impose: true, concession: { payer: TO, recipient: 0, gold: 70 } } as Order],
  'accept a trade': [{ type: 'RespondToProposal', proposal: 901, accept: true }, incoming],
  'decline a trade': [{ type: 'RespondToProposal', proposal: 901, accept: false }, incoming],
  'join a War': [{ type: 'RespondToProposal', proposal: 903, accept: true }, call],
  'decline a call to arms': [{ type: 'RespondToProposal', proposal: 903, accept: false }, call],
  'withdraw an offer': [{ type: 'WithdrawProposal', proposal: 902 }, (v) => { v.diplomacy.proposals = [offer(902, 0, TO) as never]; can(v, { type: 'WithdrawProposal', proposal: 902 }); }],
  'join the coalition': [{ type: 'Coalition', against: TO, join: true }, pact([FROM])],
  'leave the coalition': [{ type: 'Coalition', against: TO, join: false }, pact([0, FROM])],
  'give Gold': [{ type: 'GiveGold', to: TO, amount: 50 }],
  'buy at the market': [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }],
  'sell at the market': [{ type: 'MarketSell', kind: 'Iron', amount: 10 }],
  'sell every turn': [{ type: 'SetSellAbove', kind: 'Iron', above: 50 }],
  'keep a stock': [{ type: 'SetStandingBuy', kind: 'Iron', rule: { keep: 200, price: 90 } }],
  'begin a mission': [() => pursue(plainMission()), (v) => missions('Germany', plainMission())(v)],
};

/** Every screen that words one of them. */
function useTurn() { const s = useGame((x) => x); return { view: s.views![0]!, orders: s.orders[0]!, errors: s.errors[0]! }; }
const on = (Body: (t: ReturnType<typeof useTurn>) => ReactNode) => function Screen() { return <>{Body(useTurn())}</>; };
const SCREENS: Record<string, [() => ReactNode, Partial<ReturnType<typeof useGame.getState>>?]> = {
  'Empire view, Trade': [on(({ view }) => <EmpireTrade view={view} />)],
  'Empire view, a material': [on(({ view }) => <EmpireTrade view={view} />), { marketDraft: { kind: 'Iron', side: 'sell' } }],
  'Empire view, a material to buy': [on(({ view }) => <EmpireTrade view={view} />), { marketDraft: { kind: 'Iron', side: 'buy' } }],
  'Empire view, Diplomacy': [on(({ view }) => <EmpireDiplomacy view={view} />)],
  'Empire view, an empire': [on(({ view }) => <EmpireDiplomacy view={view} />), { diplomacyTeam: TO }],
  'Diplomacy window': [DiplomacyPanel, { diplomacyOpen: true, diplomacyTeam: TO }],
  'World market': [on((t) => <WorldMarket {...t} />), { marketDraft: { kind: 'Iron' } }],
  'Quick deals': [on(({ view, orders }) => <QuickTradeView view={view} orders={orders} unmetCount={0} onOpenDeal={() => {}} />)],
  'This Turn': [on(({ view }) => <TurnMore view={view} open showOrders setShowOrders={() => {}} />)],
  'Victory race': [on(({ view }) => coalitionTarget(view) && <CoalitionStrip view={view} rival={coalitionTarget(view)!} />)],
  'the alarm': [on(({ view }) => coalitionTarget(view) && <RivalWin view={view} rival={coalitionTarget(view)!} />)],
  'a gift': [on(({ view, orders }) => <GiftControl view={view} to={TO} orders={orders} />)],
};

/** The screens that show what a mission changes. */
const MISSION_SCREENS: typeof SCREENS = {
  'the missions list': [on(({ view }) => <SidebarMissions view={view} />)],
  'the missions page': [on(({ view }) => <MissionsPage view={view} close={() => {}} closeRef={{ current: null }} ledger={null} />)],
  'a city': [on(({ view }) => <CityPanel city={view.cities.find((c) => c.id === BERLIN)!} view={view} />)],
  'a city’s tile': [on(({ view }) => <TileCard view={view} hex={view.cities.find((c) => c.id === BERLIN)!.pos} />)],
  'a unit': [on(({ view }) => <UnitPanel unit={view.units.find((u) => u.owner === view.me)!} view={view} />)],
  'the city list': [CitiesOverview, { citiesOpen: true }],
  'Empire view, Cities': [on(({ view }) => <EmpireCities view={view} />)],
  'the race table': [on(() => <VpTrack />)],
  'the command bar': [function Topics() { return <>{topics(useGame()).map((t, i) => <p key={i}>{JSON.stringify(t)}</p>)}</>; }],
};

/** Where each one is worded. A new screen or order kind is added here on purpose. */
const LIST = 'Empire view, Diplomacy', PAGE = 'Empire view, an empire', WINDOW = 'Diplomacy window', TRADE = 'Empire view, Trade', SELL = 'Empire view, a material', BUY = 'Empire view, a material to buy', TURN = 'This Turn';
const WHERE: Record<string, string[]> = {
  'declare War': [LIST, PAGE, WINDOW, TURN, 'Victory race'],
  'leave an Alliance': [LIST, PAGE, WINDOW, TURN],
  'close borders': [LIST, PAGE, WINDOW, TURN],
  'offer an Alliance': [LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'offer Open Borders': [TRADE, LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'offer a trade': [TRADE, SELL, BUY, LIST, PAGE, WINDOW, TURN],
  'make a counter-offer': [TRADE, SELL, BUY, LIST, PAGE, WINDOW, TURN],
  'answer with an Alliance': [TRADE, LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'answer with Open Borders': [TRADE, LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'answer by imposing a Peace': [TRADE, LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'impose a Peace': [TRADE, LIST, PAGE, WINDOW, 'Quick deals', TURN],
  'accept a trade': [TRADE, LIST, PAGE, WINDOW, TURN],
  'decline a trade': [TRADE, LIST, PAGE, WINDOW, TURN],
  'join a War': [LIST, PAGE, WINDOW, TURN],
  'decline a call to arms': [LIST, PAGE, WINDOW, TURN],
  'withdraw an offer': [TRADE, LIST, PAGE, WINDOW, TURN],
  'join the coalition': [TURN, 'Victory race', 'the alarm'],
  'leave the coalition': [TURN, 'Victory race', 'the alarm'],
  'give Gold': [TURN, 'a gift'],
  'buy at the market': [TRADE, BUY, 'World market', TURN],
  'sell at the market': [TRADE, SELL, 'World market', TURN],
  'sell every turn': [TRADE, SELL, 'World market', TURN],
  'keep a stock': [TRADE, BUY, 'World market', TURN],
  'begin a mission': [TURN, 'the missions list', 'the missions page', 'a city'],
};

/** Every piece of text on the screen, and its check marks. */
function read(Screen: () => ReactNode, extra: object, view: PlayerView, list: Order[], why?: string) {
  act(() => root.render(null));
  act(() => { useGame.setState({ ...useGame.getInitialState(), client, views: [view], humans: [0], orders: [list], errors: [why ? [{ index: 0, message: why }] : []], ready: [false], seat: 0, ...extra }); });
  act(() => root.render(<Screen />));
  const said: string[] = [], walk = document.createTreeWalker(host, NodeFilter.SHOW_TEXT);
  // The World market's own note and button about an order the form would replace: true of a refused one too.
  const replaces = (n: Node) => n.textContent === 'Keep the old order' || !!n.parentElement!.closest('[data-testid=market-replaces]');
  while (walk.nextNode()) { if (replaces(walk.currentNode)) continue; const t = walk.currentNode.textContent!.replace(/\u00a0/g, ' ').trim(); if (t) said.push(t); }
  return { said, checks: (host.textContent!.match(/✓/g) ?? []).length + host.querySelectorAll('.diplomacy-queued-check').length };
}
/** What `after` says more often than `before`. */
const added = (before: string[], after: string[]) => { const left = [...before]; return after.filter((t) => { const i = left.indexOf(t); if (i >= 0) left.splice(i, 1); return i < 0; }); };
const PROMISE = /when (you end )?the turn|next turn|this turn|\bturn \d|\bstarts?\b|\bbegins?\b|\barrives?\b|takes effect|\bbecomes?\b|^(?:Buying|Selling|Accepting)\b|Takes effect|Your units can/i;
it.each(Object.keys(ORDERS))('a refused order to %s promises nothing, gives its reason and can be cancelled, on every screen that shows it', (name) => {
  const [given, edit] = ORDERS[name]!, order = typeof given === 'function' ? given() : given, view = start(edit);
  // Accepted, no screen calls it refused.
  const shown: string[] = [], wrong: string[] = [], about = otherTeam(view, order) ?? TO;
  for (const [where, [Screen, screen = {}]] of Object.entries(order.type === 'PursueMission' ? { ...SCREENS, ...MISSION_SCREENS } : SCREENS)) {
    const extra = 'diplomacyTeam' in screen ? { ...screen, diplomacyTeam: about } : screen;
    const before = read(Screen, extra, view, []), accepted = read(Screen, extra, view, [order]), refused = read(Screen, extra, view, [order], WHY);
    const says = added(before.said, refused.said), no = added(before.said, accepted.said).filter((t) => /not possible|can’t be sent|can’t buy|can’t sell/i.test(t));
    if (no.length) wrong.push(`${where}, accepted, says: ${no.join(' | ')}`);
    if (!says.length) continue;
    shown.push(where);
    const promise = says.filter((t) => t !== 'Trades this turn' && t !== orderTitle(order, view) && PROMISE.test(t.replace('Can’t begin', ''))), reasons = says.filter((t) => t.includes(WHY)).length;
    if (promise.length) wrong.push(`${where} promises: ${promise.join(' | ')}`);
    if (refused.checks > before.checks) wrong.push(`${where} shows a check mark`);
    if (reasons !== 1) wrong.push(`${where} gives the reason ${reasons} times: ${says.join(' | ')}`);
    const cancels = [...host.querySelectorAll('button, input[type=checkbox]:checked')].filter((b) => /^(Cancel|Keep the offer|Sell extra|Keep a stock)/.test(b.getAttribute('aria-label') ?? (b.textContent || b.closest('label')?.textContent || '').trim()));
    if (!cancels.some((b) => { act(() => (b as HTMLElement).click()); return useGame.getState().orders[0]!.length === 0; })) wrong.push(`${where} has no way to take it back`);
  }
  expect(wrong).toEqual([]);
  expect(shown).toEqual(WHERE[name]);
});

it('calls an order by its whole name, without its terms', () => {
  const titles = Object.values(ORDERS).map(([given, edit]) => { const o = typeof given === 'function' ? given() : given, v = start(edit); expect(describeOrder(o, v).startsWith(orderTitle(o, v))).toBe(true); return orderTitle(o, v); });
  expect(titles).toMatchInlineSnapshot(`
    [
      "Declare War on Rome · Leonidas",
      "Leave the Alliance with Rome · Leonidas",
      "Close borders with Rome · Leonidas",
      "Offer Alliance to Rome · Leonidas",
      "Offer Open Borders to Rome · Leonidas",
      "Offer Trade to Rome · Leonidas",
      "Offer Trade to Rome · Bo",
      "Offer Alliance to Rome · Bo",
      "Offer Open Borders to Rome · Bo",
      "Impose Peace on Rome · Bo",
      "Impose Peace on Rome · Leonidas",
      "Accept Trade offer from Rome · Bo",
      "Decline Trade offer from Rome · Bo",
      "Join Rome · Bo’s war on Rome · Leonidas",
      "Decline Rome · Bo’s call to arms against Rome · Leonidas",
      "Withdraw Trade offer to Rome · Leonidas",
      "Join the coalition against the Romans · Leonidas",
      "Leave the coalition against the Romans · Leonidas",
      "Give 50 Gold to Rome · Leonidas",
      "Buy 10 Iron for 47 Gold",
      "Sell 10 Iron at the world market",
      "Sell all Iron above 50 every turn",
      "Keep at least 200 Iron, for up to 90 Gold each",
      "Berlin: begin the mission “Trap the legions”",
    ]
  `);
});

// Only the sidebar hides the full line where it shows the short one (sidebar.css), so the Empire view's Overview has the full line alone.
it('says a refused War once in the Empire view’s Victory race, and keeps the sidebar’s short line for a short window', () => {
  const view = start(), card = (inPanel: boolean) => { act(() => useEmpirePanel.setState({ shown: inPanel })); const { said } = read(() => <VpTrack inPanel={inPanel} />, {}, view, [declareWar()], WHY); return said.join(' '); };
  const panel = card(true);
  expect(panel.split(WHY)).toHaveLength(2);
  expect(panel).not.toMatch(/1 order not possible|See or cancel/);
  expect(host.querySelector('.lr-coalition-card .diplomacy-queued button')?.textContent).toBe('Cancel War');
  expect(card(false)).toMatch(/1 order not possible ?\. See or cancel/);
});

// The two turning points of a War (#5029): each shows what an accepted order does, so a refused one leaves it as if there were none.
it('a refused War has not started, and a refused Peace leaves the offer to impose one', () => {
  const capital = (v: PlayerView) => v.cities.find((c) => c.owner === v.me)!, them = client.view(0).players.find((p) => p.team === FROM)!.id;
  const war = client.view(0).diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === FROM)!.order;
  const view = start((v) => { v.cities.push({ ...capital(v), id: 999, name: 'Foreign', owner: them }); });
  const Wars = on(({ view: v }) => <><QueuedWars view={v} /><ForeignCityActions view={v} city={v.cities.find((c) => c.id === 999)!} /></>);
  const none = read(Wars, {}, view, []).said, taken = read(Wars, {}, view, [war]).said;
  expect(taken.filter((t) => t === 'Cancel War')).toHaveLength(2);
  expect(read(Wars, {}, view, [war], WHY).said).toEqual(none);

  const beaten = start((v) => { v.diplomacy.limited = { ...v.diplomacy.limited, wars: [{ enemy: TO, impose: true, cities: [] }] } as never; });
  const Peace = on(({ view: v }) => <ImposeAlerts view={v} />), fell = { imposable: [[TO]] }, terms = ORDERS['impose a Peace']![0] as Order;
  const open = read(Peace, fell, beaten, []).said;
  expect(open).toContain('Impose Peace…');
  expect(read(Peace, fell, beaten, [terms]).said).toEqual([]);
  expect(read(Peace, fell, beaten, [terms], WHY).said).toEqual(open);
});

// A mission changes what other screens say of a city, a unit and the race. A refused start, move or stop leaves each as it was (#5240).
it('a refused mission order changes nothing on the city, tile and unit cards, in the command bar, the race and the city lists', () => {
  const tomb = (working: boolean) => ({ working, turns: 3, target: 10, site: BERLIN, tomb: null, blocker: null });
  const egypt = missionOf('Egypt', (m) => m.great_deed !== undefined), sparta = missionOf('Sparta', (m) => m.great_deed !== undefined), wonder = missionOf('Byzantium', (m) => m.wonder !== undefined);
  const site = (v: PlayerView) => { const c = v.cities.find((x) => x.id === BERLIN)!; return { of: v.me, holder: v.me, city: c.id, name: c.name, at: c.pos }; };
  const cases: [Order, (v: PlayerView) => void, Record<string, string>, string[]][] = [
    [pursue(wonder), (v) => {
      missions('Byzantium', wonder)(v);
      const c = v.cities.find((x) => x.id === BERLIN)!, option = { ...c.detail!.options.find((o) => o.item.kind === 'Building')!, item: { kind: 'Wonder', building: 'GreatLibrary', tile: c.pos } };
      Object.assign(v.missions!.find((m) => m.chapter === wonder.chapter && m.route === wonder.route)!.cities![0]!, { wonders: [{ option, other_sites: [] }] });
    }, { 'a city': 'Library of Alexandria' }, ['the command bar']],
    [pursue(sparta), (v) => {
      missions('Sparta', sparta)(v);
      const unit = v.units.find((u) => u.owner === v.me)!.id;
      v.deed_preview = { chapter: sparta.chapter, route: sparta.route, actions: { retire: { veterans: [{ unit, blocker: null }], shrines: [BERLIN], level: 3, retired: 0, target: 3 } } } as never;
    }, { 'a unit': GREAT_DEED.Sparta.unitAction! }, ['the command bar']],
    [pursue(egypt, null), (v) => {
      missions('Egypt', egypt, true)(v);
      v.actions = { ...v.actions!, tomb: tomb(true) } as never; v.tomb_sites = [site(v)] as never;
      Object.assign(v.players.find((p) => p.id === v.me)!, { tomb_work: true, tomb_turns: 3 });
    }, {}, ['a city', 'a city’s tile', 'the city list', 'Empire view, Cities', 'the command bar']],
  ];
  for (const [order, edit, offers, changes] of cases) {
    const view = start(edit);
    for (const where of ['a city', 'a city’s tile', 'a unit', 'the city list', 'Empire view, Cities', 'the race table', 'the command bar']) {
      const [Screen, extra = {}] = MISSION_SCREENS[where]!;
      const none = read(Screen, extra, view, []).said, accepted = read(Screen, extra, view, [order]).said, refused = read(Screen, extra, view, [order], WHY).said;
      const row = host.querySelector('.ms-side-refused')?.textContent ?? '';
      expect(refused.filter((t) => !row.includes(t)), where).toEqual(none.filter((t) => !row.includes(t)));
      if (changes.includes(where)) expect(accepted, where).not.toEqual(none);
      // What only the accepted mission opens: its world wonder among the city's builds, the veteran's own button.
      if (offers[where]) expect([none, accepted, refused].map((said) => said.some((t) => t.includes(offers[where]!))), where).toEqual([false, true, false]);
    }
    // The map draws what this view holds.
    act(() => useGame.setState({ orders: [[order]], errors: [[{ index: 0, message: WHY }]] }));
    expect(missionsLaid(view, useGame.getState().orders[0]!)).toBe(view);
  }
});
