// Where the notes behind “Keep going” live: beside the orders, in the store, the pending-order save and a guest's browser.
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { key, LATE, missionSave } from '../../e2e/missionSave';
import { cancelWar } from '../cancelWar';
import { undoNotice } from '../notice';
import { setProductionQueue, toggleBuy } from '../orders';
import { autosavesSettled, listAutosaves, readPendingOrders, resetAutosaveStoreForTests } from '../platform/autosaveStore';
import { parseAutosave, saveFile, useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import { pendingDecisions } from '../turnFlow';
import { pendingSpend } from '../ui/productionPurchases';
import type { Order, ProductionItem } from '../types';
import { beginMission, cancelMission, stopMission } from './actions';
import { missionTree } from './catalog';
import { cityAfterMission, cityChoices, missionNode, missionOrder, type Slot } from './model';
import { beginIn, withoutMission } from './plan';
import { onlineStops, readStops, type MissionStop } from './stops';

vi.mock('../client', async (orig) => ({ ...(await orig<typeof import('../client')>()), createClient: async () => new FixtureClient() }));

const memory = () => { const m = new Map<string, string>(); return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, v); }, removeItem: (k: string) => { m.delete(k); } }; };
const s = () => useGame.getState(), view = () => s().views![0]!, orders = () => s().orders[0]!, notes = () => s().missionStops[0]!;
const scout: ProductionItem = { kind: 'Unit', unit: 'Scout' };
const tree = missionTree('Mongols')!.missions, deed = tree.find((m) => m.great_deed !== undefined)!, canal = { chapter: 3, route: 1 };
const node = (m: Slot) => missionNode(view(), 0, tree.find((t) => t.chapter === m.chapter && t.route === m.route)!, orders());
const reload = () => useGame.setState(useGame.getInitialState(), true);

/** The Mongols' save a turn on, with the Station's mission and the Grand Canal's under way. */
const underWay = (edit = (game: string) => game) => {
  const client = new FixtureClient();
  client.load(edit((JSON.parse(missionSave({ faction: 'Mongols', missions: { [key(1, 1)]: LATE[key(2, 1)]!, [key(2, 2)]: LATE[key(2, 1)]! } })) as { game: string }).game));
  let list: Order[] = [];
  for (const m of [canal, deed]) {
    const v = client.view(0), text = tree.find((t) => t.chapter === m.chapter && t.route === m.route)!;
    list = beginIn(list, v, m, cityChoices(v, missionNode(v, 0, text, list), list).find((c) => !c.blocker)!.city);
  }
  client.endTurn({ 0: list });
  return client;
};
/** Queues of the player's own in every city, the Station among them. */
const plan = () => {
  const v = view(), mine = v.cities.filter((c) => c.owner === 0 && c.detail && !c.detail.governed);
  const station = mine.flatMap((c) => cityAfterMission(v, c, []).detail!.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === 'YamRelayStation').map((o) => ({ id: c.id, item: o.item })))[0]!;
  s().editOrders((o) => mine.filter((c) => c.id !== station.id).slice(0, 4).reduce((list, c) => setProductionQueue(list, c.id, [scout, scout]), setProductionQueue(o, station.id, [station.item, scout])));
  return orders();
};
const plain = (o: Order[]) => o.every((x) => x.type !== 'PursueMission' || Object.keys(x).sort().join() === 'chapter,city,route,type');

beforeEach(() => {
  resetAutosaveStoreForTests();
  vi.stubGlobal('indexedDB', new IDBFactory());
  vi.stubGlobal('localStorage', memory());
  vi.stubGlobal('sessionStorage', memory());
  reload();
});
afterEach(async () => {
  s().leaveOnline();
  await autosavesSettled();
  reload();
  vi.unstubAllGlobals();
});
const load = async () => {
  const save = JSON.parse(missionSave({ faction: 'Mongols' })) as Parameters<ReturnType<typeof s>['loadSave']>[0];
  await s().loadSave({ ...save, game: underWay().save() });
  expect(s().error).toBeNull();
};

it('a stop’s note stands beside the orders, and goes with the stop, the turn and the game (#5028)', async () => {
  await load();
  const before = plan();
  stopMission(node(deed));
  stopMission(node(canal));
  expect(notes().map((n) => n.chapter)).toEqual([deed.chapter, canal.chapter]);
  expect(plain(orders())).toBe(true);
  expect(JSON.stringify(orders())).not.toContain('"had"');
  // Undo on the map's notice takes the second stop and its note back together.
  const stopped = orders();
  undoNotice();
  expect(notes()).toHaveLength(1);
  stopMission(node(canal));
  expect(orders()).toEqual(stopped);
  expect(notes()).toHaveLength(2);
  cancelMission(node(deed));
  expect(notes().map((n) => n.chapter)).toEqual([canal.chapter]);
  cancelMission(node(canal));
  expect(notes()).toEqual([]);
  expect(orders()).toEqual(before);
  // Beginning it elsewhere ends the stop too, and Undo brings both back.
  stopMission(node(deed));
  const halted = orders(), note = notes();
  s().editOrders((o) => o.filter((x) => x.type !== 'PursueMission'));
  expect(notes()).toEqual([]);
  s().editOrders(() => before);
  stopMission(node(deed));
  expect(orders()).toEqual(halted);
  expect(notes()).toEqual(note);
  // Stopping the Station frees a slot for the newest pair. Begin one before ending the turn.
  const choice = pendingDecisions(view(), orders(), s().errors[0]).find((d) => d.kind === 'mission')!;
  const mission = node(choice.slot);
  const city = cityChoices(view(), mission, orders()).find((c) => !c.blocker)!;
  expect(beginMission(mission, city, 'Mongols')).toBe(true);
  expect(notes()).toEqual(note);
  await s().toggleReady();
  await vi.waitFor(() => expect(view().turn).toBe(205), { timeout: 20_000 });
  expect(s().missionStops).toEqual([[]]);
  await autosavesSettled();
}, 60_000);

it('a turn kept in the browser or in a file comes back with its notes (#5028)', async () => {
  await load();
  const before = plan();
  stopMission(node(deed));
  stopMission(node(canal));
  const stopped = orders(), kept = notes(), file = JSON.parse(JSON.stringify(saveFile(s().client!, s().views!))) as ReturnType<typeof saveFile>;
  await autosavesSettled();
  const [record] = await listAutosaves(), campaign = record!.id.slice(0, record!.id.lastIndexOf(':'));
  await vi.waitFor(async () => expect((await readPendingOrders(campaign, view().turn))?.stops).toBeDefined(), { timeout: 3000 });
  const pending = (await readPendingOrders(campaign, view().turn))!;
  expect(JSON.parse(pending.text)).toEqual([stopped]);
  expect(JSON.parse(pending.stops!)).toEqual([kept]);
  for (const open of [() => s().continueAutosave(record!, parseAutosave(record!.text)!), () => s().loadSave(file)]) {
    reload();
    await open();
    expect(s().error).toBeNull();
    expect(orders()).toEqual(stopped);
    expect(notes()).toEqual(kept);
    cancelMission(node(canal));
    cancelMission(node(deed));
    expect(orders()).toEqual(before);
  }
  // A file whose notes are damaged still gives the orders.
  reload();
  await s().loadSave({ ...file, missionStops: [[{ chapter: deed.chapter }]] as never });
  expect(orders()).toEqual(stopped);
  expect(notes()).toEqual([]);
  await autosavesSettled();
}, 60_000);

it('a guest who reloads in the same browser keeps the landmark it ordered that turn; another turn or game does not (#5028)', () => {
  const game = underWay(), sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket { constructor(url: string) { super(url); sockets.push(this); } });
  const join = (held: Order[], id = 'g1') => {
    useGame.setState({ net: { status: { mode: 'server' as const, has_game: true, turn: 204, seats: [], is_local: false }, mySeat: null, seats: [], conn: 'closed' } });
    sessionStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: 0, name: 'Ben', gameId: id, token: 'seat-token', room: '' }));
    s().joinSeat(0, 'Ben');
    const socket = sockets.at(-1)!;
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: id, orders: held });
    socket.push({ type: 'view', view: game.view(0) });
    return socket;
  };
  const socket = join([]), before = plan();
  stopMission(node(deed));
  stopMission(node(canal));
  // What the host has been sent is orders alone.
  const sent = (socket.sent.filter((m) => m.type === 'orders').at(-1) as unknown as { orders: Order[] }).orders, kept = notes();
  expect(sent).toEqual(orders());
  expect(plain(sent)).toBe(true);
  s().leaveOnline();
  reload();
  join(sent);
  expect(notes()).toEqual(kept);
  const list = orders(), held = [...notes()];
  expect(withoutMission(withoutMission(list, view(), deed, held), view(), canal, held)).toEqual(before);
  expect(missionOrder(list, deed)?.city).toBeNull();
  expect(onlineStops('g1', 0, view().turn + 1, list)).toEqual([]);
  expect(onlineStops('g2', 0, view().turn, list)).toEqual([]);
  expect(onlineStops('g1', 1, view().turn, list)).toEqual([]);
});

it('a damaged note is dropped by itself, and the pending orders stay (#5028)', async () => {
  await load();
  plan();
  stopMission(node(deed));
  stopMission(node(canal));
  const list = orders(), kept = JSON.parse(JSON.stringify(notes())) as MissionStop[], file = JSON.parse(JSON.stringify(saveFile(s().client!, s().views!))) as ReturnType<typeof saveFile>;
  expect(readStops(kept, list)).toEqual(kept);
  const city = kept[0]!.cities[0]!.city, item = { kind: 'Wonder', building: 'YamRelayStation' };
  const bad: unknown[] = [
    ...[{ type: 'Action' }, { type: 'Action', action: { action: 'Tomb' } }, { type: 'Action', action: { action: 'RetireVeteran' } }, { type: 'Action', action: { action: 'Nothing' } },
      { type: 'PursueMission', chapter: 1 }, { type: 'MoveUnit' }, null, 'Action'].map((order) => ({ ...kept[0]!, gone: [{ at: 0, order }] })),
    ...[{ type: 'SetProductionQueue', city }, { type: 'SetProductionQueue', city, queue: [{ kind: 'Unit' }] }, { type: 'SetProductionQueue', city, queue: [{ kind: 'Unit', unit: 'Dragon' }] }, { type: 'SetProductionQueue', city, queue: [item] },
      { type: 'SetProductionQueue', city: city + 1, queue: [] }, { type: 'SetProduction', city }, { type: 'BuyItem', city }, { type: 'BuyTile', city, tile: {} }].flatMap((order) => [
      { ...kept[0]!, cities: [{ city, had: [{ at: 0, order }], left: [] }] }, { ...kept[0]!, cities: [{ city, had: [], left: [order] }] }]),
    ...[-1, 1.5, null, '0'].map((at) => ({ ...kept[0]!, gone: [{ at, order: { type: 'Action', action: { action: 'CallTheWild' } } }] })),
    { ...kept[0]!, cities: null }, { ...kept[0]!, gone: undefined }, { ...kept[0]!, chapter: 'x' }, null, 3,
  ];
  for (const note of bad) expect(readStops([note, kept[1]], list), JSON.stringify(note)).toEqual([kept[1]]);
  for (const value of [null, {}, 'x', [[]]]) expect(readStops(value, list)).toEqual([]);
  reload();
  await s().loadSave({ ...file, missionStops: [[{ ...kept[0]!, gone: [{ at: 0, order: { type: 'Action' } }] }, kept[1]]] as never });
  expect(orders()).toEqual(list);
  expect(notes()).toEqual([kept[1]]);
  cancelMission(node(deed));
  expect(missionOrder(orders(), deed)).toBeUndefined();
  expect(s().errors[0]).toEqual([]);
  await autosavesSettled();
}, 60_000);

it('Gold a stop gives back can be spent, and “Keep going” then says so on an order and loses none (#5028)', async () => {
  await load();
  const v = view(), isStation = (o: { item: ProductionItem }) => o.item.kind === 'Wonder' && o.item.building === 'YamRelayStation';
  const mine = v.cities.filter((c) => c.owner === 0 && c.detail), host = mine.find((c) => c.detail!.options.some(isStation))!, station = host.detail!.options.find(isStation)!;
  const gold = v.economy!.gold, price = station.buy_cost!, left = () => pendingSpend(v, orders(), s().errors[0]).available({ type: 'UpgradeUnit', unit: -1 }).gold;
  s().editOrders((o) => toggleBuy(o, host.id, station.item));
  expect([s().errors[0], left()]).toEqual([[], gold - price]);
  stopMission(node(deed));
  expect(left()).toBe(gold);
  // Spent in other cities: more than the landmark would leave.
  let spent = 0;
  for (const c of mine) {
    const buy = c.id === host.id ? undefined : c.detail!.options.filter((o) => o.item.kind === 'Unit' && o.buy_cost && !o.resource_blocker && !o.no_room && spent + o.buy_cost <= gold).at(-1);
    if (!buy) continue;
    s().editOrders((o) => toggleBuy(o, c.id, buy.item));
    if (s().errors[0]!.length) s().editOrders((o) => toggleBuy(o, c.id, buy.item)); else spent += buy.buy_cost!;
  }
  expect(spent).toBeGreaterThan(gold - price);
  const bought = orders().filter((o) => o.type === 'BuyItem');
  cancelMission(node(deed));
  // Every purchase is still the same order, so a list that knows its own orders (the Empire view's Undo) still does.
  expect(orders()).toHaveLength(bought.length + 1);
  for (const o of bought) expect(orders()).toContain(o);
  expect(s().errors[0]!.length).toBeGreaterThan(0);
  for (const e of s().errors[0]!) expect(orders()[e.index]).toMatchObject({ type: 'BuyItem' });
  // Cancelling the landmark's purchase makes the turn good again.
  s().editOrders((o) => toggleBuy(o, host.id, station.item));
  expect(orders()).toEqual(bought);
  expect(s().errors[0]).toEqual([]);
  await autosavesSettled();
}, 60_000);

it('a War cancelled while missions are stopped leaves their notes true, wherever its orders stand in the list (#5029)', async () => {
  // Out of its Alliances, the empire may declare War.
  const free = (game: string) => game.replace(/\{"a":0,[^{}]*"security":(\{[^}]*\}|null)[^{}]*\}/g, (r) => r.replace(/"security":\{[^}]*\}/, '"security":null').replace('"Alliance"', '"Peace"'));
  const save = JSON.parse(missionSave({ faction: 'Mongols' })) as Parameters<ReturnType<typeof s>['loadSave']>[0];
  await s().loadSave({ ...save, game: underWay(free).save() });
  expect(s().error).toBeNull();
  const base = plan(), v = view(), check = (list: Order[]) => s().client!.validate(0, list);
  const wars = v.diplomacy.actions.flatMap((a) => (a.order.type === 'DeclareWar' && !a.blocked_reason ? [a.order] : []));
  // An attack only that War allows.
  const found = wars.flatMap((war) => v.units.filter((u) => u.owner === 0 && u.military).flatMap((u) => v.cities.filter((c) => v.players.find((p) => p.id === c.owner)!.team === war.against)
    .map((c): Order[] => [war, { type: 'MoveUnit', unit: u.id, to: c.pos }]))).find((pair) => !check([...base, ...pair]).length && check([...base, pair[1]!]).length)!;
  expect(found).toBeDefined();
  const [war, attack] = found as [Extract<Order, { type: 'DeclareWar' }>, Order];
  for (let at = 0; at <= base.length; at++) for (const later of [0, base.length]) {
    // The War ahead of the attack, each among the cities' own orders.
    const before = [...base.slice(0, at), war, ...base.slice(at, Math.max(at, later)), attack, ...base.slice(Math.max(at, later))];
    useGame.setState({ orders: [before], missionStops: [[]], errors: [[]], notice: null });
    stopMission(node(deed));
    stopMission(node(canal));
    const stopped = orders(), kept = notes();
    cancelWar(war.against);
    expect(orders()).toEqual(stopped.filter((o) => o !== war && o !== attack));
    expect(notes()).toHaveLength(2);
    // Undo brings back the War, its attack and the notes as they were.
    undoNotice();
    expect(orders()).toEqual(stopped);
    expect(notes()).toEqual(kept);
    cancelWar(war.against);
    for (const m of at % 2 ? [deed, canal] : [canal, deed]) cancelMission(node(m));
    // Every order is back, so every city has its queue. Two cities' orders may change places, which the engine doesn't mind.
    const list = (o: Order[]) => o.map((x) => JSON.stringify(x)).sort();
    expect(list(orders()), `War at ${at}, attack at ${later}`).toEqual(list(base));
    expect(notes()).toEqual([]);
    expect(check(orders())).toEqual([]);
  }
  await autosavesSettled();
}, 60_000);
