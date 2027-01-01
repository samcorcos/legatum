// Missions through real engine turns, in a late save: what the app shows from the click is what the engine then does.
import { describe, expect, it } from 'vitest';
import { key, LATE, missionSave } from '../../e2e/missionSave';
import { cityRows } from '../citiesOverview';
import { cityPlansFor } from '../map/orderMarks';
import { isDeedBuild, sameItem } from '../data';
import { isReplacedOrder, productionQueue, queueAfterBuild, setProductionQueue, toggleBuy } from '../orders';
import { RemoteClient } from '../remote';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order, PlayerView, ProductionItem } from '../types';
import { tombOnAfterOrders, tombSiteAt, tombStatus } from '../goalCities';
import { cityAfterOrders } from '../tombForecast';
import { strategyTip } from '../ui/advisorTips';
import { goldAfterPurchases, pendingSpend } from '../ui/productionPurchases';
import { whereToBuild } from '../whereToBuild';
import { yamRelayHint } from '../wonderLocks';
import { goalDialogOrder, goalRow } from '../goalActionModel';
import { missionTree } from './catalog';
import { decodeOrders } from '../orderDecoding';
import { tombReadout } from '../factionReadouts';
import { coloniaView } from '../goalCities';
import { settlementScores } from '../settlement';
import { cityAfterMission, cityChoices, deedToStart, landmarkOrdered, missionNode, missionOrder, missionsLaid, sameSlot, standingView, type Slot } from './model';
import { beginIn, isMissionRelease, stopIn, withoutMission, withoutOrderAt } from './plan';
import { liveStops, readStops, type MissionStop } from './stops';

describe('through real turns', () => {
  const game = () => { const c = new FixtureClient(); c.load((JSON.parse(missionSave()) as { game: string }).game); return c; };
  const cityOf = (v: PlayerView, id: number) => v.cities.find((c) => c.id === id)!.detail!;
  /** A mission that can begin, in a city busy with something else that has work to do for it. */
  const pick = (v: PlayerView) => {
    for (const m of v.missions!) if (m.player === v.me && m.status === 'available') for (const c of m.cities ?? []) {
      const d = v.cities.find((x) => x.id === c.city)?.detail;
      if (!c.blocker && c.next && d?.producing && !sameItem(d.producing, c.next)) return { slot: { chapter: m.chapter, route: m.route }, city: c.city, next: c.next, old: d.producing };
    }
    throw new Error('no mission of the save can begin in a busy city');
  };
  const at = (v: PlayerView, s: { chapter: number; route: number }) => v.missions!.find((m) => m.player === v.me && m.chapter === s.chapter && m.route === s.route)!;

  const canalGame = () => {
    const client = new FixtureClient();
    const save = missionSave({ faction: 'Mongols', missions: { [key(2, 1)]: LATE[key(2, 1)]! } });
    client.load(JSON.parse(save).game);
    return client;
  };
  it('a guest can place the wonder from the host view without advancing a turn', () => {
    const host = canalGame(), socket = new FakeSocket('ws://host/ws');
    const guest = new RemoteClient(0, 'Guest', socket.url, () => socket);
    guest.connect();
    try {
      socket.open();
      socket.push({ type: 'welcome', seat: 0, game_id: 'canal', orders: [] });
      socket.push({ type: 'view', view: host.view(0) });
      const view = guest.view(), slot = { chapter: 3, route: 1 };
      const id = at(view, slot).cities!.find((c) => !c.blocker && c.wonders?.length)!.city;
      const orders = beginIn([], view, slot, id);
      const city = cityAfterMission(view, view.cities.find((c) => c.id === id)!, orders);
      const item = city.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal')!.item;
      guest.syncOrders(setProductionQueue(orders, id, [item]));
      guest.setReady(true);
      const sent = socket.sent.find((m) => m.type === 'orders')!.orders as Order[];
      expect(host.validate(0, sent)).toEqual([]);
      host.endTurn({ 0: sent });
      expect(cityOf(host.view(0), id).producing).toEqual(item);
    } finally { guest.disconnect(); }
  });

  it('places the Grand Canal on the turn its mission begins, including after a move', () => {
    const client = canalGame();
    const v = client.view(0), slot = { chapter: 3, route: 1 };
    const [a, b] = at(v, slot).cities!.filter((c) => !c.blocker && c.wonders?.length);
    const choose = (view: PlayerView, id: number) => {
      const orders = beginIn([], view, slot, id);
      const city = view.cities.find((c) => c.id === id)!;
      const options = cityAfterMission(view, city, orders).detail!.options;
      const item = options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal')!.item;
      let picked = setProductionQueue(orders, id, [item]);
      const row = cityRows(view, picked).find((c) => c.id === id)!;
      expect(row.build?.cost).toBe(400);
      expect(row.build?.turns).toBeGreaterThan(0);
      expect(cityPlansFor(view, picked).get(id)?.city.detail?.options.some((o) => sameItem(o.item, item))).toBe(true);
      if (id === b!.city) {
        const release = picked.findIndex((o) => isMissionRelease(picked, view, o));
        expect(release).toBeGreaterThan(0);
        expect(client.validate(0, withoutOrderAt(picked, view, release))).toEqual([]);
        const unit = cityOf(view, a!.city).options.find((o) => o.item.kind === 'Unit' && !o.resource_blocker)!.item;
        picked = setProductionQueue(picked, a!.city, [unit]);
        expect(client.validate(0, picked)).toEqual([]);
        const edit = picked.findIndex((o) => o.type === 'SetProductionQueue' && o.city === a!.city);
        expect(isMissionRelease(picked, view, picked[edit]!)).toBe(false);
        picked = withoutOrderAt(picked, view, edit);
      }
      expect(client.validate(0, picked)).toEqual([]);
      expect(client.validate(0, withoutMission(JSON.parse(JSON.stringify(picked)), view, slot))).toEqual([]);
      client.endTurn({ 0: picked });
      expect(cityOf(client.view(0), id).producing).toEqual(item);
    };
    choose(v, a!.city);
    choose(client.view(0), b!.city);
  });

  /** The people's great-deed mission, open in the late save. */
  const deedGame = (faction: 'Mongols' | 'Egypt' | 'India' | 'Byzantium' | 'Rome') => {
    const text = missionTree(faction)!.missions.find((m) => m.great_deed !== undefined)!;
    const client = new FixtureClient();
    client.load((JSON.parse(missionSave({ faction, missions: { [key(text.chapter - 1, 1)]: LATE[key(2, 1)]! } })) as { game: string }).game);
    return { client, text };
  };
  const landmark = (v: PlayerView, id: number, orders: Order[]) => cityAfterMission(v, v.cities.find((c) => c.id === id)!, orders).detail!.options.find((o) => isDeedBuild(o.item));

  it('the Yam Relay Station can start on the turn its mission begins, for a guest too, and goes with a cancelled mission (#5028)', () => {
    const { client: host, text } = deedGame('Mongols'), socket = new FakeSocket('ws://host/ws');
    const guest = new RemoteClient(0, 'Guest', socket.url, () => socket);
    guest.connect();
    try {
      socket.open();
      socket.push({ type: 'welcome', seat: 0, game_id: 'yam', orders: [] });
      socket.push({ type: 'view', view: host.view(0) });
      const view = guest.view(), id = at(view, text).cities!.find((c) => !c.blocker)!.city;
      expect(landmark(view, id, [])).toBeUndefined();
      const begun = beginIn([], view, text, id), option = landmark(view, id, begun)!;
      expect(deedToStart(view, missionNode(view, 0, text, begun), begun)).toMatchObject({ city: { id }, item: option.item });
      const orders = setProductionQueue(begun, id, [option.item]);
      expect(deedToStart(view, missionNode(view, 0, text, orders), orders)).toBeNull();
      expect(withoutMission(orders, view, text).some((o) => o.type === 'SetProductionQueue' && o.queue.some(isDeedBuild))).toBe(false);
      expect(host.validate(0, withoutMission(orders, view, text))).toEqual([]);
      guest.syncOrders(orders);
      guest.setReady(true);
      const sent = socket.sent.find((m) => m.type === 'orders')!.orders as Order[];
      expect(host.validate(0, sent)).toEqual([]);
      host.endTurn({ 0: sent });
      const after = host.view(0);
      expect(cityOf(after, id).producing).toEqual(option.item);
      // Stopping it takes the landmark out of the list at once.
      expect(landmark(after, id, [])).toBeDefined();
      expect(landmark(after, id, stopIn([], after, text))).toBeUndefined();
    } finally { guest.disconnect(); }
  });

  const queueOf = (v: PlayerView, id: number, orders: Order[]) => { const d = cityOf(v, id); return productionQueue(orders, id, d.producing, d.production_queue); };
  const standingOf = (v: PlayerView, id: number) => queueOf(v, id, []);
  /** As the city panel edits a queue. */
  const edit = (orders: Order[], v: PlayerView, id: number, queue: ProductionItem[]) => setProductionQueue(orders, id, queue, standingOf(v, id));
  const build = (orders: Order[], v: PlayerView, id: number, item: ProductionItem) => { const q = queueOf(v, id, orders); return edit(orders, v, id, queueAfterBuild(q, q[0] ?? null, item)); };
  const scout: ProductionItem = { kind: 'Unit', unit: 'Scout' };
  /** A save in which the Mongols can begin the Station's mission now: its text, a city for it, another city that can build the Station, and the Station's item in each. */
  const yam = () => {
    const { client, text } = deedGame('Mongols'), v = client.view(0), home = at(v, text).cities!.find((c) => !c.blocker)!.city;
    const begun = beginIn([], v, text, home);
    const can = v.cities.filter((c) => c.owner === 0 && landmark(v, c.id, begun)).map((c) => c.id), host = can.find((id) => id === home) ?? can[0]!, other = can.find((id) => id !== host)!;
    return { client, text, v, home, begun, host, other, item: landmark(v, host, begun)!.item, there: landmark(v, other, begun)!.item };
  };

  it('a cancelled mission gives back the build its landmark replaced, and keeps every other edit (#5028)', () => {
    const { text, v, home, host, item } = yam(), [a, b, c] = [{ kind: 'Building', building: 'Forge' }, { kind: 'Building', building: 'Bank' }, { kind: 'Building', building: 'University' }] as ProductionItem[];
    const saved = (o: Order[]) => JSON.parse(JSON.stringify(o)) as Order[];
    const mine = edit([], v, host, [a!, b!, c!]);
    const begun = beginIn(mine, v, text, home), ordered = build(begun, v, host, item), line = queueOf(v, host, begun);
    expect(queueOf(v, host, ordered)).toEqual([item, ...line.slice(1)]);
    expect(withoutMission(saved(ordered), v, text)).toEqual(mine);
    // An edit made since stays, and so does what the landmark replaced.
    const edited = edit(edit(saved(ordered), v, host, [...queueOf(v, host, ordered), scout]), v, host, [...queueOf(v, host, ordered), scout].filter((x) => !sameItem(x, c!)));
    expect(queueOf(v, host, withoutMission(saved(edited), v, text))).toEqual([a, b, scout]);
    // The replaced build queued again by hand is there once.
    const again = edit(ordered, v, host, [...queueOf(v, host, ordered), a!]);
    expect(queueOf(v, host, withoutMission(again, v, text))).toEqual([b, c, a]);
    // A landmark that only joined the queue leaves nothing behind.
    expect(queueOf(v, host, withoutMission(edit(begun, v, host, [...line, item]), v, text))).toEqual([a, b, c]);
    // Moved to another city first, then cancelled.
    const elsewhere = at(v, text).cities!.find((x) => !x.blocker && x.city !== home);
    if (elsewhere) expect(queueOf(v, host, withoutMission(beginIn(saved(edited), v, text, elsewhere.city), v, text))).toEqual([a, b, scout]);
    // With nothing ordered before it, the city goes back to what it was making.
    const plain = build(beginIn([], v, text, home), v, host, item);
    expect(withoutMission(plain, v, text)).toEqual([]);
  });

  it('a full queue is full again after the landmark’s mission is cancelled (#5028)', () => {
    const { client, text, v, home, host, item } = yam(), full = Array.from({ length: 50 }, () => scout), mine = edit([], v, host, full);
    const ordered = build(beginIn(mine, v, text, home), v, host, item);
    expect(queueOf(v, host, ordered)).toHaveLength(50);
    expect(withoutMission(ordered, v, text)).toEqual(mine);
    // The engine takes the list as it stands, what the landmark replaced included, and builds the landmark.
    expect(client.validate(0, ordered)).toEqual([]);
    client.endTurn({ 0: ordered });
    expect(cityOf(client.view(0), host).producing).toEqual(item);
  });

  it('a landmark bought on the turn its mission begins reserves its Gold, for a guest too (#5028)', () => {
    const { client: host, text, v: dealt, home, begun, host: id, item } = yam();
    const price = landmark(dealt, id, begun)!.buy_cost!, purse = (v: PlayerView): PlayerView => ({ ...v, economy: { ...v.economy, gold: price + 146 } });
    const socket = new FakeSocket('ws://host/ws'), guest = new RemoteClient(0, 'Guest', socket.url, () => socket);
    guest.connect();
    try {
      socket.open();
      socket.push({ type: 'welcome', seat: 0, game_id: 'yam', orders: [] });
      socket.push({ type: 'view', view: host.view(0) });
      for (const v of [host.view(0), guest.view()].map(purse)) {
        const orders = toggleBuy(beginIn([], v, text, home), id, item);
        expect(pendingSpend(v, orders).gold).toBe(146);
        expect(goldAfterPurchases(v, orders)).toBe(146);
        expect(pendingSpend(v, withoutMission(orders, v, text)).gold).toBe(price + 146);
        // Nothing is left for it to start.
        expect(deedToStart(v, missionNode(v, 0, text, orders), orders)).toBeNull();
      }
    } finally { guest.disconnect(); }
  });

  it('a landmark ordered or bought in one city is offered in no other, and the others say where it is (#5028)', () => {
    const { client, text, v, begun, host, other, item, there } = yam(), name = v.cities.find((c) => c.id === host)!.name, second = v.cities.find((c) => c.id === other)!;
    const queued = build(begun, v, host, item), bought = toggleBuy(begun, host, item);
    expect(client.validate(0, build(queued, v, other, there)).length).toBeGreaterThan(0);
    for (const orders of [queued, bought]) {
      expect(landmark(v, other, orders)).toBeUndefined();
      expect(landmark(v, host, orders)).toBeDefined();
      expect(missionsLaid(v, orders).cities.filter((c) => c.detail?.options.some((o) => isDeedBuild(o.item))).map((c) => c.id)).toEqual([host]);
      expect(deedToStart(v, missionNode(v, 0, text, orders), orders)).toBeNull();
    }
    expect(yamRelayHint(v, cityAfterMission(v, second, queued), queued)).toBe(`The Yam Relay Station is already being built in ${name}.`);
    expect(yamRelayHint(v, cityAfterMission(v, second, bought), bought)).toBe(`You are buying the Yam Relay Station in ${name}.`);
    // The next turn too, with no mission order: bought here, it can't start there.
    client.endTurn({ 0: begun });
    const after = client.view(0), now = toggleBuy([], host, landmark(after, host, [])!.item);
    expect(landmark(after, other, [])).toBeDefined();
    expect(landmark(after, other, now)).toBeUndefined();
  });

  it('stopping the mission ends the landmark in every forecast, as the engine does (#5028)', () => {
    const { client, text, v, begun, host, other, item } = yam();
    client.endTurn({ 0: edit(begun, v, host, [item, scout, scout]) });
    const notes: MissionStop[] = [], after = client.view(0), stopped = stopIn([], after, text, notes), city = after.cities.find((c) => c.id === host)!;
    expect(cityOf(after, host).producing).toEqual(item);
    expect(queueOf(after, host, stopped)).toEqual([scout, scout]);
    const d = cityAfterMission(after, city, stopped).detail!, option = cityOf(after, host).options.find((o) => sameItem(o.item, scout))!;
    expect(d).toMatchObject({ producing: scout, production_queue: [scout], production_cost: option.cost, turns_to_complete: option.turns });
    expect(missionsLaid(after, stopped).cities.some((c) => c.detail?.options.some((o) => isDeedBuild(o.item)))).toBe(false);
    expect(landmark(after, other, stopped)).toBeUndefined();
    // Its own line in the turn's list is the mission's, and an edit of that queue can be cancelled.
    const release = stopped.findIndex((o) => isMissionRelease(stopped, after, o));
    expect(release).toBeGreaterThan(0);
    const changed = edit(stopped, after, host, [scout]);
    expect(queueOf(after, host, withoutOrderAt(changed, after, changed.length - 1))).toEqual([scout, scout]);
    // Keep going gives it back.
    expect(withoutMission(stopped, after, text, notes)).toEqual([]);
    expect(notes).toEqual([]);
    expect(client.validate(0, stopped)).toEqual([]);
    client.endTurn({ 0: stopped });
    expect(cityOf(client.view(0), host)).toMatchObject({ producing: scout });
    expect(queueOf(client.view(0), host, []).some(isDeedBuild)).toBe(false);
  });

  /** As an order list comes back from a save. */
  const reload = (orders: Order[]) => decodeOrders(JSON.parse(JSON.stringify(orders)));
  /** The notes beside them, as a save gives them back; always a copy, which the plan may change. */
  const again = (stops: MissionStop[], orders: Order[]) => readStops(JSON.parse(JSON.stringify(stops)), orders);

  it('“Keep going” gives back a landmark under construction after its queue was edited, in the turn that follows too (#5028)', () => {
    for (const [saved, kept] of [[(o: Order[]) => o, (s: MissionStop[]) => [...s]], [reload, again]] as const) {
      const { client, text, v, begun, host, item } = yam();
      client.endTurn({ 0: edit(begun, v, host, [item, scout]) });
      const notes: MissionStop[] = [], after = client.view(0), edited = edit([], after, host, [item, scout, scout]), stopped = stopIn(edited, after, text, notes);
      expect(queueOf(after, host, stopped)).toEqual([scout, scout]);
      const back = withoutMission(saved(stopped), after, text, kept(notes, stopped));
      expect(back).toEqual(edited);
      // An edit made while it was stopped stays too.
      expect(queueOf(after, host, withoutMission(edit(saved(stopped), after, host, [scout, scout, scout]), after, text, kept(notes, stopped)))).toEqual([item, scout, scout, scout]);
      // Each copy of a build is its own: the player's order stands, with the landmark back in front.
      const settler: ProductionItem = { kind: 'Unit', unit: 'Settler' };
      for (const mine of [[scout, settler, scout], [settler, scout, scout], [scout, scout, settler], [settler, scout], [scout, settler, scout, settler], []])
        expect(queueOf(after, host, withoutMission(edit(saved(stopped), after, host, mine), after, text, kept(notes, stopped)))).toEqual([item, ...mine]);
      // Without the notes (an online guest in another browser), what the turn began with is back.
      expect(queueOf(after, host, withoutMission(stopped, after, text))).toEqual([item, scout, scout]);
      expect(client.validate(0, stopped)).toEqual([]);
      client.endTurn({ 0: back });
      expect(standingOf(client.view(0), host)).toEqual([item, scout, scout]);
      expect(at(client.view(0), text).status).toBe('active');
    }
  });

  it('“Keep going” gives back a landmark ordered or bought that same turn, and the Royal Tomb’s work (#5028)', () => {
    const { client, text, begun, host, item } = yam();
    client.endTurn({ 0: begun });
    const after = client.view(0);
    for (const orders of [build([], after, host, item), edit([], after, host, [...standingOf(after, host), item]), toggleBuy([], host, item)]) {
      const notes: MissionStop[] = [], stopped = stopIn(orders, after, text, notes);
      expect(landmarkOrdered(after, stopped)).toBeNull();
      expect(withoutMission(reload(stopped), after, text, again(notes, stopped))).toEqual(orders);
      // With that city's queue edited since, the landmark is back beside the edit.
      const now = withoutMission(edit(reload(stopped), after, host, [...queueOf(after, host, stopped), scout]), after, text, again(notes, stopped));
      expect(landmarkOrdered(after, now)?.city.id).toBe(host);
      expect(queueOf(after, host, now)).toEqual([...queueOf(after, host, orders), scout]);
      expect(client.validate(0, now)).toEqual([]);
    }
    const egypt = deedGame('Egypt'), w = egypt.client.view(0);
    egypt.client.endTurn({ 0: beginIn([], w, egypt.text, at(w, egypt.text).cities!.find((c) => !c.blocker)!.city) });
    const next = egypt.client.view(0), tomb = goalDialogOrder(next, 'Tomb', null)!.edit([]);
    const notes: MissionStop[] = [], halted = stopIn(tomb, next, egypt.text, notes);
    expect(halted.some((o) => o.type === 'Action')).toBe(false);
    expect(withoutMission(reload(halted), next, egypt.text, again(notes, halted))).toEqual(tomb);
  });

  it('“Keep going” leaves another mission’s move and its release alone (#5028)', () => {
    const { client, slot, deed } = both(), v = client.view(0), [a, b, c] = at(v, slot).cities!.filter((x) => !x.blocker && x.wonders?.length).map((x) => x.city);
    const canal = (orders: Order[], x: PlayerView, id: number) => cityAfterMission(x, x.cities.find((y) => y.id === id)!, orders).detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal')!.item;
    const home = at(v, deed).cities!.find((x) => !x.blocker && x.city !== a && x.city !== (c ?? b))!.city;
    let orders = beginIn(beginIn([], v, slot, a!), v, deed, home);
    orders = edit(orders, v, a!, [canal(orders, v, a!)]);
    const host = v.cities.find((x) => x.id !== a && landmark(v, x.id, orders))!.id, item = landmark(v, host, orders)!.item;
    orders = edit(orders, v, host, [item]);
    expect(client.validate(0, orders)).toEqual([]);
    client.endTurn({ 0: orders });
    const after = client.view(0), to = [b!, c].find((x) => x !== undefined && x !== home)!;
    const moved = beginIn([], after, slot, to);
    expect(moved.some((o) => isMissionRelease(moved, after, o))).toBe(true);
    const notes: MissionStop[] = [], halted = stopIn(moved, after, deed, notes);
    expect(withoutMission(reload(halted), after, deed, again(notes, halted))).toEqual(moved);
    // Given the other way round, the move and its release stay, and the landmark is back.
    const other: MissionStop[] = [], last = withoutMission(beginIn(stopIn([], after, deed, other), after, slot, to, other), after, deed, other);
    expect(last).toEqual(moved);
    expect(client.validate(0, last)).toEqual([]);
    // The move taken back after an edit gives the city its wonder again.
    const undone = withoutMission(edit(moved, after, a!, [scout]), after, slot);
    expect(queueOf(after, a!, undone)).toEqual([...standingOf(after, a!), scout]);
  });

  /** The Mongols with the Station's mission and the Grand Canal's both open, or another people alike. */
  const both = (faction = 'Mongols') => {
    const deed = missionTree(faction as 'Mongols')!.missions.find((m) => m.great_deed !== undefined)!, client = new FixtureClient();
    client.load((JSON.parse(missionSave({ faction, missions: { [key(1, 1)]: LATE[key(2, 1)]!, [key(2, 2)]: LATE[key(2, 1)]! } })) as { game: string }).game);
    return { client, deed, slot: { chapter: 3, route: 1 } };
  };

  it('cancelling the Grand Canal restores the build it replaced and keeps later queue edits (#5095)', () => {
    const client = canalGame(), v = client.view(0), slot = { chapter: 3, route: 1 };
    const id = at(v, slot).cities!.find((c) => !c.blocker && c.wonders?.length)!.city;
    const mine = edit([], v, id, [scout]), begun = beginIn(mine, v, slot, id);
    const city = cityAfterMission(v, v.cities.find((c) => c.id === id)!, begun);
    const canal = city.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal')!.item;
    const ordered = build(begun, v, id, canal);
    expect(queueOf(v, id, ordered)).toEqual([canal]);
    expect(withoutMission(ordered, v, slot)).toEqual(mine);
    const edited = edit(ordered, v, id, [canal, scout]);
    expect(queueOf(v, id, withoutMission(JSON.parse(JSON.stringify(edited)), v, slot))).toEqual([scout, scout]);
  });

  it('taking back a mission leaves earlier purchases in order and gives each Scout the same unit number (#5125)', () => {
    const { client, slot } = both('Egypt'), { client: twin } = both('Egypt'), v = client.view(0);
    const buys = toggleBuy(toggleBuy([], 28, scout), 1, scout);
    const before = beginIn(edit(buys, v, 31, [scout]), v, { chapter: 4, route: 2 }, 31);
    const begun = beginIn(before, v, slot, 28);
    expect(client.validate(0, begun)).toEqual([]);
    const after = withoutMission(begun, v, slot);
    client.endTurn({ 0: before });
    twin.endTurn({ 0: after });
    expect(twin.view(0).units).toEqual(client.view(0).units);
    expect(after).toEqual(before);
  });

  it('moves the Grand Canal before the destination buys a Scout, even after a source queue edit', () => {
    const client = canalGame(), slot = { chapter: 3, route: 1 };
    client.endTurn({ 0: beginIn([], client.view(0), slot, 14) });
    const v = client.view(0), buys = toggleBuy(toggleBuy([], 28, scout), 1, scout);
    const mine = edit(buys, v, 14, [...standingOf(v, 14), scout]);
    const moved = beginIn(mine, v, slot, 28);
    const city = cityAfterMission(v, v.cities.find((c) => c.id === 28)!, moved);
    const canal = city.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal')!.item;
    const orders = build(moved, v, 28, canal);
    expect(orders.filter((o) => o.type === 'BuyItem')).toEqual(buys);
    expect(client.validate(0, orders)).toEqual([]);
    client.endTurn({ 0: orders });
    expect(cityOf(client.view(0), 28).producing).toEqual(canal);
  });

  it('moves a mission before the destination buys its queued Market', () => {
    const { client, slot } = both('Egypt'), market: ProductionItem = { kind: 'Building', building: 'Market' };
    client.endTurn({ 0: beginIn(edit([], client.view(0), 35, [market]), client.view(0), slot, 28) });
    const v = client.view(0), mine = edit(toggleBuy([], 35, market), v, 28, [...standingOf(v, 28), scout]);
    expect(queueOf(v, 35, mine)).toContainEqual(market);
    expect(client.validate(0, beginIn(mine, v, slot, 35))).toEqual([]);
  });

  let stops = 0, landmarks = 0, pairs = 0, reordered = 0;
  it.each([['Mongols', 1], ['Mongols', 2], ['Mongols', 3], ['Mongols', 4], ['Egypt', 5], ['Egypt', 6], ['Russia', 7], ['Russia', 8]] as const)('begin, move, stop, edit and undo in any sequence: “Keep going” gives back the same orders and the same queues (%s, walk %i)', (faction, seed) => {
    let n = seed * 7919;
    const roll = (k: number) => { n = (n * 1103515245 + 12345) % 2147483648; return Math.floor((n / 2147483648) * k); };
    const any = <T,>(list: readonly T[]): T | undefined => list[roll(list.length)];
    // Two copies of one game: in the second, every mission is stopped and kept going before the turn ends.
    const { client } = both(faction), { client: twin } = both(faction), tree = missionTree(faction)!.missions;
    for (let turn = 0; turn < 4; turn++) {
      const v = client.view(0), mine = v.cities.filter((c) => c.owner === 0 && c.detail && !c.detail.governed);
      const own = v.missions!.filter((m) => m.player === 0);
      /** One build moved, added or taken out anywhere in a queue, as the city panel can. */
      const shuffled = (queue: ProductionItem[]): ProductionItem[] => {
        const q = [...queue], [x] = roll(3) ? q.splice(roll(q.length), 1) : [any([scout, { kind: 'Unit', unit: 'Settler' } as ProductionItem])];
        if (x && roll(4)) q.splice(roll(q.length + 1), 0, x);
        return q;
      };
      const append = (o: Order[], id: number) => edit(o, v, id, [...queueOf(v, id, o), scout]);
      const begin = (o: Order[], among: readonly Slot[], s: MissionStop[] = []) => {
        const m = any(among), c = m && any(cityChoices(v, missionNode(v, 0, tree.find((t) => t.chapter === m.chapter && t.route === m.route)!, o), o).filter((x) => !x.blocker && x.city !== (missionOrder(o, m)?.city ?? at(v, m).city)));
        return c ? beginIn(o, v, m!, c.city, s) : o;
      };
      let notes: MissionStop[] = [];
      const acts: ((o: Order[], s: MissionStop[]) => Order[])[] = [
        (o, s) => begin(o, own.filter((m) => m.status === 'available' || m.status === 'active'), s),
        (o, s) => begin(o, own.filter((m) => tree.some((t) => t.great_deed !== undefined && t.chapter === m.chapter && t.route === m.route)), s),
        (o, s) => { const m = any(own.filter((x) => x.status === 'active')); return m ? stopIn(o, v, m, s) : o; },
        (o, s) => { const m = any(own.filter((x) => missionOrder(o, x))); return m ? withoutMission(o, v, m, s) : o; },
        (o) => { const c = any(mine.filter((x) => landmark(v, x.id, o))), item = c && landmark(v, c.id, o)!.item; return item ? build(o, v, c.id, item) : o; },
        (o) => { const c = any(mine.filter((x) => landmark(v, x.id, o)?.buy_cost)), item = c && landmark(v, c.id, o)!.item; return item ? toggleBuy(o, c.id, item) : o; },
        (o) => { const c = any(mine)!, w = any(cityAfterMission(v, c, o).detail!.options.filter((x) => x.item.kind === 'Wonder' && !isDeedBuild(x.item))); return w ? build(o, v, c.id, w.item) : o; },
        (o) => { const row = goalRow(v, o); return row && 'dialog' in row && row.dialog && !row.why ? goalDialogOrder(missionsLaid(v, o), row.dialog, null)?.edit(o) ?? o : o; },
        (o) => append(o, any(mine)!.id),
        (o) => { const c = any(mine)!, q = queueOf(v, c.id, o), i = roll(q.length); return edit(o, v, c.id, q.filter((_, j) => j !== i)); },
        (o, s) => (o.length ? withoutOrderAt(o, v, roll(o.length), s) : o),
        // Cancel in This Turn, which hides what belongs to a mission's own row.
        (o, s) => { const rows = o.flatMap((x, j) => (isReplacedOrder(o, j) || isMissionRelease(o, v, x) ? [] : [j])); return rows.length ? withoutOrderAt(o, v, any(rows)!, s) : o; },
        (o) => { const c = any(mine)!; return edit(o, v, c.id, shuffled(queueOf(v, c.id, o))); },
      ];
      // Two missions begin as soon as they can, so that there are two to stop.
      let orders = own.filter((m) => m.status === 'available').reduce((o, m) => (own.filter((x) => x.status === 'active' || missionOrder(o, x)).length < 2 ? begin(o, [m]) : o), [] as Order[]);
      for (let step = 0; step < 14; step++) {
        const i = roll(acts.length), noted = [...notes], next = acts[i]!(orders, noted), errors = client.validate(0, next);
        // A choice the engine refuses is not the walk's subject, except where the app alone made the orders.
        if (errors.length) { expect({ act: i, errors }).not.toMatchObject({ act: 2 }); expect(i).not.toBe(3); continue; }
        orders = next;
        notes = liveStops(noted, orders);
        const working = orders;
        for (const m of own.filter((x) => x.status === 'active' && missionOrder(working, x)?.city !== null)) {
          const held = [...notes], stopped = stopIn(working, v, m, held);
          stops += 1;
          expect(withoutMission(stopped, v, m, [...held])).toEqual(working);
          expect(withoutMission(reload(stopped), v, m, again(held, stopped))).toEqual(working);
          // Queues put in another order while it is stopped, with copies of one build: the player's order stands, what the stop took out is back once, and what it put in goes.
          const list = (q: ProductionItem[]) => q.map((x) => JSON.stringify(x));
          const minus = (a: string[], b: string[]) => { const rest = [...b]; return a.filter((x) => { const i = rest.indexOf(x); if (i >= 0) rest.splice(i, 1); return i < 0; }); };
          for (const c of mine) {
            const before = queueOf(v, c.id, working), after = queueOf(v, c.id, stopped), edited = shuffled(shuffled([...after, ...(roll(2) ? after.slice(0, 2) : [scout, scout])]));
            if (before.some((x) => x.kind === 'Project')) continue;
            const now = list(queueOf(v, c.id, withoutMission(edit(reload(stopped), v, c.id, edited), v, m, again(held, stopped))));
            const had = list(before), left = list(after), lost = minus(had, left), put = minus(left, had);
            expect([...now].sort()).toEqual([...minus(list(edited), put), ...lost].sort());
            // Where the stop itself put the queue in another order, that order goes back too.
            if (minus(had, lost).join() !== minus(left, put).join()) continue;
            reordered += 1;
            const own = list(edited).filter((x) => !put.includes(x));
            let at = 0;
            for (const x of now) if (x === own[at]) at += 1;
            expect(at).toBe(own.length);
          }
          // Cancelling what This Turn shows of that city's queue ends where it began.
          for (const c of mine) {
            const kept = again(held, stopped), changed = append(reload(stopped), c.id), at = changed.findLastIndex((o) => o.type === 'SetProductionQueue' && o.city === c.id);
            // An edit that ends at the mission's own release has no row: a Cancel would change nothing.
            if (isMissionRelease(changed, v, changed[at]!)) { expect(queueOf(v, c.id, withoutOrderAt(changed, v, at, kept))).toEqual(queueOf(v, c.id, changed)); continue; }
            const back = withoutOrderAt(changed, v, at, kept), q = queueOf(v, c.id, withoutMission(back, v, m, kept));
            expect(q.filter(isDeedBuild).length).toBeLessThan(2);
            if (!working.some((o) => 'city' in o && o.city === c.id) && !held.some((x) => !sameSlot(x, m))) expect(q).toEqual(standingOf(v, c.id));
          }
          // Edits made while it is stopped end where they do without the stop.
          for (const c of mine) {
            if (queueOf(v, c.id, working).some((x) => x.kind === 'Project')) continue;
            const late = withoutMission(append(reload(stopped), c.id), v, m, again(held, stopped)), plain = append(working, c.id);
            if (!client.validate(0, plain).length) expect(client.validate(0, late)).toEqual([]);
            for (const x of mine) expect(queueOf(v, x.id, late)).toEqual(queueOf(v, x.id, plain));
            expect(late.filter((o) => o.type !== 'SetProductionQueue').map((o) => JSON.stringify(o)).sort()).toEqual(plain.filter((o) => o.type !== 'SetProductionQueue').map((o) => JSON.stringify(o)).sort());
          }
        }
        // Two missions stopped and kept going in any order, and edits to any city between: the same orders, and the same queues.
        const two = own.filter((x) => x.status === 'active' && missionOrder(working, x)?.city !== null);
        for (const edits of two.length > 1 ? [false, true] : []) {
          const held = [...notes];
          let now = working, plain = working;
          const toggle = (m: Slot) => { now = reload(missionOrder(now, m)?.city === null ? withoutMission(now, v, m, held) : stopIn(now, v, m, held)); };
          for (let k = 0; k < 8; k++) {
            if (edits && roll(3) === 0) {
              const c = any(mine.filter((x) => !queueOf(v, x.id, working).some((y) => y.kind === 'Project')));
              if (c) { now = append(now, c.id); plain = append(plain, c.id); }
            } else toggle(any(two)!);
            expect(held.length).toBe(now.filter((o) => o.type === 'PursueMission' && o.city === null).length);
            if (!client.validate(0, plain).length) expect(client.validate(0, now)).toEqual([]);
          }
          for (const m of two) if (missionOrder(now, m)?.city === null) toggle(m);
          pairs += 1;
          if (!edits) expect(now).toEqual(working);
          for (const x of mine) expect(queueOf(v, x.id, now)).toEqual(queueOf(v, x.id, plain));
          expect(now.filter((o) => o.type !== 'SetProductionQueue').map((o) => JSON.stringify(o)).sort()).toEqual(plain.filter((o) => o.type !== 'SetProductionQueue').map((o) => JSON.stringify(o)).sort());
        }
        // A mission begun or moved, then taken back, leaves no trace either. A city's queue may only stand elsewhere in the list, as after any edit to it.
        const parts = (o: Order[]) => [o.filter((x) => x.type !== 'SetProductionQueue'), o.filter((x) => x.type === 'SetProductionQueue').map((x) => JSON.stringify(x)).sort()];
        for (const m of own.filter((x) => !missionOrder(working, x))) {
          const held = [...notes], begun = begin(working, [m], held);
          if (begun !== working) expect(parts(withoutMission(reload(begun), v, m, again(held, begun)))).toEqual(parts(working));
        }
        if (landmarkOrdered(v, orders)) landmarks += 1;
      }
      const resumed = own.filter((m) => m.status === 'active' && missionOrder(orders, m)?.city !== null)
        .reduce((o, m) => { const stopped = stopIn(o, v, m, notes); return withoutMission(reload(stopped), v, m, notes); }, orders);
      client.endTurn({ 0: orders });
      twin.endTurn({ 0: resumed });
      const [x, y] = [client.view(0), twin.view(0)];
      for (const c of x.cities.filter((z) => z.owner === 0 && z.detail)) expect(standingOf(y, c.id)).toEqual(standingOf(x, c.id));
      expect(y.missions).toEqual(x.missions);
    }
  }, 60_000);
  it('the walks met what they are for: stops, two at a time, landmarks and queues put in another order', () => {
    expect(Math.min(stops / 100, pairs / 20, landmarks / 10, reordered / 100), JSON.stringify({ stops, pairs, landmarks, reordered })).toBeGreaterThanOrEqual(1);
  });

  it('two missions stopped and kept going many times leave orders no larger, which the engine and an online host take (#5028)', async () => {
    const { client, slot, deed } = both(), v = client.view(0), free = (m: Slot) => at(v, m).cities!.filter((c) => !c.blocker).map((c) => c.city);
    const a = free(slot)[0]!, b = free(deed).find((c) => c !== a)!;
    client.endTurn({ 0: beginIn(beginIn([], v, slot, a), v, deed, b) });
    const after = client.view(0), mine = after.cities.filter((c) => c.owner === 0 && c.detail && !c.detail.governed);
    expect([slot, deed].map((m) => at(after, m).status)).toEqual(['active', 'active']);
    const host = mine.find((c) => landmark(after, c.id, []))!.id;
    let full = mine.reduce((o, c) => edit(o, after, c.id, [...queueOf(after, c.id, o).filter((x) => x.kind !== 'Project'), ...Array.from({ length: 50 }, () => scout)].slice(0, 49)), [] as Order[]);
    full = edit(full, after, host, [landmark(after, host, full)!.item, ...queueOf(after, host, full)]);
    expect(client.validate(0, full)).toEqual([]);
    const size = (o: unknown) => JSON.stringify(o).length, bare = stopIn(stopIn(full, after, slot), after, deed);
    const notes: MissionStop[] = [];
    let orders = full, most = 0;
    for (let i = 0; i < 60; i++) {
      // Stop one, stop the other, keep the first going, keep the other going.
      const m = [slot, deed][i % 2]!;
      orders = missionOrder(orders, m)?.city === null ? withoutMission(orders, after, m, notes) : stopIn(orders, after, m, notes);
      const on = [slot, deed].filter((x) => missionOrder(orders, x)?.city !== null);
      if (on.length === 2) expect(orders).toEqual(full);
      // As large as without any history, with no field the engine does not know.
      if (on.length === 0) expect(size(orders)).toBe(size(bare));
      if (on.length === 1) expect(size(orders)).toBe(size(stopIn(full, after, on[0] === slot ? deed : slot)));
      for (const o of orders) if (o.type === 'PursueMission') expect(Object.keys(o).sort()).toEqual(['chapter', 'city', 'route', 'type']);
      expect(notes).toHaveLength(2 - on.length);
      // Flat: a note holds orders and nothing of the other note.
      expect(JSON.stringify(notes)).not.toMatch(/"(undo|stops)"/);
      most = Math.max(most, size(notes));
      if (i < 4) expect(client.validate(0, orders)).toEqual([]);
    }
    expect(most).toBeLessThan(2 * size(full));
    // The online host reads the same message a guest sends.
    const both2 = stopIn(stopIn(full, after, slot), after, deed);
    const { BrowserHost } = (await import('../wasm-pkg/legatum.js')) as unknown as { BrowserHost: new (save: string) => { connect(local: boolean, now: number): number; receive(conn: number, text: string, now: number): void; drain(now: number): string; free(): void } };
    const room = new BrowserHost(client.save()), conn = room.connect(true, 1);
    const told = () => (JSON.parse(room.drain(1)) as { texts: string[] }[]).flatMap((x) => x.texts.map((t) => JSON.parse(t) as { type: string; game_id?: string; token?: string; errors?: unknown[]; message?: string }));
    room.receive(conn, JSON.stringify({ type: 'game_take', seat: 0 }), 1);
    room.receive(conn, JSON.stringify({ type: 'join', seat: 0, name: 'Ada', token: told().find((m) => m.token)!.token }), 1);
    const game_id = told().find((m) => m.type === 'welcome')!.game_id;
    for (const sent of [both2, orders]) {
      room.receive(conn, JSON.stringify({ type: 'orders', game_id, turn: after.turn, orders: sent }), 1);
      const heard = told();
      expect(heard.filter((m) => m.type === 'error')).toEqual([]);
      expect(heard.find((m) => m.type === 'validation')).toMatchObject({ errors: [] });
    }
    room.free();
  }, 60_000);

  it('a stop that makes room for a mission begun before it goes ahead of it, when another stop is undone (#5028)', () => {
    const { client } = both('Egypt'), open = (v: PlayerView, status: string) => v.missions!.filter((m) => m.player === 0 && m.status === status);
    const begin = (o: Order[], v: PlayerView, notes?: MissionStop[]) => {
      for (const m of open(v, 'available')) {
        const c = missionOrder(o, m) ? undefined : cityChoices(v, missionNode(v, 0, missionTree('Egypt')!.missions.find((t) => t.chapter === m.chapter && t.route === m.route)!, o), o).find((x) => !x.blocker && !open(v, 'active').some((y) => y.city === x.city));
        if (c) return beginIn(o, v, m, c.city, notes);
      }
      throw new Error('no mission can begin');
    };
    const v = client.view(0);
    client.endTurn({ 0: begin(begin([], v), v) });
    const after = client.view(0), [a, b] = open(after, 'active'), notes: MissionStop[] = [];
    const orders = withoutMission(stopIn(begin(stopIn([], after, a!, notes), after, notes), after, b!, notes), after, a!, notes);
    expect(orders.filter((o) => o.type === 'PursueMission').map((o) => o.city === null)).toEqual([true, false]);
    expect(client.validate(0, orders)).toEqual([]);
  });

  it('a laid view read without the orders is the turn’s own again (#5028)', () => {
    const { v, begun, host } = yam(), laid = missionsLaid(v, begun);
    expect(missionsLaid(laid, [])).toBe(v);
    expect(standingView(laid)).toBe(v);
    expect(landmark(laid, host, [])).toBeUndefined();
  });

  it('Rome’s Colonia Victrix opens and closes with its mission (#5028)', () => {
    const { client, text } = deedGame('Rome'), v = client.view(0), id = at(v, text).cities!.find((c) => !c.blocker)!.city, begun = beginIn([], v, text, id);
    expect(coloniaView(v, [])).toBe(v);
    expect(v.actions?.colonia ?? null).toBeNull();
    expect(coloniaView(v, begun).actions?.colonia).toBeTruthy();
    // The Settle lens asks the engine which sites count, for a veteran who can found it.
    const veteran = { ...v.units.find((u) => u.owner === 0 && u.military)!, kind: 'Spearman' as const, level: 3, hp: 100 };
    const scored = (x: PlayerView) => settlementScores({ ...x, units: [...x.units.filter((u) => u.id !== veteran.id), veteran] }, veteran, []).some((s) => s.colonia);
    expect([scored(coloniaView(v, [])), scored(coloniaView(v, begun))]).toEqual([false, true]);
    client.endTurn({ 0: begun });
    const after = client.view(0);
    expect(after.actions?.colonia).toBeTruthy();
    expect(coloniaView(after, []).actions?.colonia).toBeTruthy();
    expect(coloniaView(after, stopIn([], after, text)).actions?.colonia).toBeNull();
  });

  it('stopping or moving Egypt’s mission ends the Royal Tomb’s work in every forecast (#5028)', () => {
    const { client, text } = deedGame('Egypt'), v = client.view(0), [id, next] = at(v, text).cities!.filter((c) => !c.blocker).map((c) => c.city), begun = beginIn([], v, text, id!);
    client.endTurn({ 0: goalDialogOrder(missionsLaid(v, begun), 'Tomb', null)!.edit(begun) });
    const after = client.view(0), stopped = stopIn([], after, text), city = after.cities.find((c) => c.id === id)!;
    expect(tombOnAfterOrders(after, [])).toBe(true);
    expect(tombOnAfterOrders(after, stopped)).toBe(false);
    // The count beside the treasury, on the tile, the banner and the race row goes with it.
    const now = missionsLaid(after, stopped);
    expect([tombReadout(after), tombReadout(now)]).toEqual([expect.objectContaining({ title: 'Royal Tomb · 1 of 15 turns' }), null]);
    expect([tombSiteAt(after, after.tomb_sites![0]!.city), tombSiteAt(now, after.tomb_sites![0]!.city)]).toEqual([expect.anything(), undefined]);
    expect([after, now].map((x) => tombStatus(x.players[0]!)?.working ?? false)).toEqual([true, false]);
    // A pause ordered by hand gives the engine's own numbers (tombForecast.test.ts): a stop frees the city just the same.
    const paused: Order[] = [{ type: 'Action', action: { action: 'Tomb', build: false } }];
    expect(cityAfterOrders(after, city, stopped).detail!.yields).toEqual(cityAfterOrders(after, city, paused).detail!.yields);
    expect(cityAfterOrders(after, city, stopped).detail!.yields.total).not.toEqual(city.detail!.yields.total);
    expect(tombOnAfterOrders(after, withoutMission(stopped, after, text))).toBe(true);
    if (next !== undefined) {
      const moved = beginIn([], after, text, next);
      expect(tombOnAfterOrders(after, moved)).toBe(false);
      expect(goalRow(after, moved)).toMatchObject({ label: 'Build the Royal Tomb' });
    }
    client.endTurn({ 0: stopped });
    expect(client.view(0).actions?.tomb?.working ?? false).toBe(false);
  });

  it('India’s Imperial Diwan is treated alike, with the reason in the other cities’ lists (#5028)', () => {
    const { client, text } = deedGame('India'), v = client.view(0), id = at(v, text).cities!.find((c) => !c.blocker)!.city;
    const diwan: ProductionItem = { kind: 'Building', building: 'ImperialDiwan' };
    // As if every city had its Revenue Office: the engine then offers the Diwan in each.
    const ready: PlayerView = { ...v, economy: { ...v.economy, gold: 1000 }, deed_preview: { ...v.deed_preview!, builds: v.cities.flatMap((c) => c.owner === 0 && c.detail ? [{ city: c.id, options: [{ option: { ...c.detail.options[0]!, item: diwan, buy_cost: 600, buy_quote: null }, other_sites: [] }] }] : []) } };
    const begun = beginIn([], ready, text, id), other = ready.cities.find((c) => c.owner === 0 && c.detail && c.id !== id)!, name = ready.cities.find((c) => c.id === id)!.name;
    expect(landmark(ready, other.id, begun)).toBeDefined();
    for (const [orders, reason] of [[build(begun, ready, id, diwan), `The Imperial Diwan is already being built in ${name}`], [toggleBuy(begun, id, diwan), `You are buying the Imperial Diwan in ${name}`]] as const) {
      expect(landmark(ready, other.id, orders)).toBeUndefined();
      expect(cityAfterMission(ready, other, orders).detail!.unavailable.filter((u) => isDeedBuild(u.item))).toMatchObject([{ item: diwan, reason }]);
      expect(whereToBuild(ready, diwan, orders).sites.find((x) => x.cityId === other.id)).toMatchObject({ state: 'elsewhere' });
      expect(withoutMission(orders, ready, text)).toEqual([]);
    }
    expect(pendingSpend(ready, toggleBuy(begun, id, diwan)).gold).toBe(400);
  });

  it('the card and the advisor send the player to the city that can start the landmark (#5028)', () => {
    const { client, text, begun, v, host, item } = yam(), key = `tip:missionDeed:${text.chapter}-${text.route}`, rest = `tip:missionRest:${text.chapter}-${text.route}`;
    const city = deedToStart(v, missionNode(v, 0, text, begun), begun)!.city;
    const tip = (x: PlayerView, orders: Order[], selection: { kind: string; id: number } | null = null) => strategyTip({ ...x, turn: Math.max(x.turn, 30) }, {}, false, selection, orders);
    expect(tip(v, begun)).toMatchObject({ id: key, title: `Start the Yam Relay Station for “${text.name}”`, current: 0,
      steps: [{ instruction: `Click ${city.name}.` }, { instruction: 'Choose the Yam Relay Station.', target: { kind: 'control', name: 'landmark' } }] });
    expect(tip(v, begun, { kind: 'city', id: city.id })).toMatchObject({ id: key, current: 1 });
    client.endTurn({ 0: begun });
    const after = client.view(0);
    expect(tip(after, [])?.id).toBe(key);
    // Once it is on its way the mission is not at rest either.
    for (const orders of [build([], after, host, item), toggleBuy([], host, item)]) expect([key, rest]).not.toContain(tip(after, orders)?.id);
  });

  it('the advisor points at the Royal Tomb’s own button (#5028)', () => {
    const { text, client } = deedGame('Egypt'), v = client.view(0), begun = beginIn([], v, text, at(v, text).cities!.find((c) => !c.blocker)!.city);
    const tip = (orders: Order[]) => strategyTip({ ...v, turn: Math.max(v.turn, 30) }, {}, false, null, orders);
    expect(tip(begun)).toMatchObject({ id: `tip:missionDeed:${text.chapter}-${text.route}`, title: `Build the Royal Tomb for “${text.name}”`, steps: [{ instruction: 'Click Build the Royal Tomb.', target: { kind: 'control', name: 'greatDeed' } }] });
    expect(tip(goalDialogOrder(missionsLaid(v, begun), 'Tomb', null)!.edit(begun))?.id ?? '').not.toMatch(/missionDeed|missionRest/);
  });

  it('the Royal Tomb can start on the turn its mission begins (#5028)', () => {
    const { client, text } = deedGame('Egypt'), v = client.view(0);
    expect(goalRow(v, [])).toBeNull();
    const id = at(v, text).cities!.find((c) => !c.blocker)!.city, begun = beginIn([], v, text, id);
    expect(goalRow(v, begun)).toMatchObject({ kind: 'Tomb', dialog: 'Tomb', why: null });
    const orders = goalDialogOrder(missionsLaid(v, begun), 'Tomb', null)!.edit(begun);
    expect(client.validate(0, orders)).toEqual([]);
    expect(withoutMission(orders, v, text)).toEqual([]);
    client.endTurn({ 0: orders });
    expect(client.view(0).actions?.tomb).toMatchObject({ working: true, turns: 1 });
  });

  it('what the city shows from the click is what the engine then does', () => {
    const c = game(), v = c.view(0), p = pick(v), orders = beginIn([], v, p.slot, p.city);
    expect(c.validate(0, orders)).toEqual([]);
    c.endTurn({ 0: orders });
    const after = c.view(0);
    expect(at(after, p.slot)).toMatchObject({ status: 'active', city: p.city });
    const d = cityOf(after, p.city), line = [d.producing, ...d.production_queue ?? []];
    // Its item is being made, or is finished already; the old build is still in the queue.
    expect(line.some((x) => x && sameItem(x, p.old)) || p.old.kind === 'Project').toBe(true);
    expect(sameItem(d.producing, at(after, p.slot).next ?? null) || !at(after, p.slot).next).toBe(true);
  });
  it('the app and the engine put the mission’s item in the queue alike', () => {
    const c = game(), v = c.view(0), p = pick(v);
    const line = (x: PlayerView) => { const d = cityOf(x, p.city); return [d.producing, ...d.production_queue ?? []]; };
    // A queue with the mission's item and the build under way in it, each more than once.
    const queue = [p.old, p.next, p.old, ...(p.next.kind === 'Unit' ? [p.next] : [])].filter((x, i) => i === 0 || x.kind === 'Unit');
    const mine = setProductionQueue([], p.city, queue, [p.old]);
    const app = beginIn(mine, v, p.slot, p.city), engine = [...mine, { type: 'PursueMission' as const, ...p.slot, city: p.city }];
    expect(c.validate(0, app)).toEqual([]);
    c.endTurn({ 0: app });
    const other = game();
    other.endTurn({ 0: engine });
    expect(line(c.view(0))).toEqual(line(other.view(0)));
  });
  it('a build picked by hand after it comes first, and the mission stays', () => {
    const c = game(), v = c.view(0), p = pick(v), begun = beginIn([], v, p.slot, p.city);
    // The old build can be short of supplies once interrupted. Pick a fresh, resource-free unit.
    const manual = { kind: 'Unit', unit: 'Scout' } as const;
    const orders = setProductionQueue(begun, p.city, [manual, p.next], [p.old]);
    expect(c.validate(0, orders)).toEqual([]);
    c.endTurn({ 0: orders });
    expect(at(c.view(0), p.slot).status).toBe('active');
    expect(cityOf(c.view(0), p.city).producing).toEqual(manual);
  });
  it('stopping frees the city, and the mission can begin again', () => {
    const c = game(), v = c.view(0), running = v.missions!.find((m) => m.player === 0 && m.status === 'active')!;
    const orders = stopIn([], v, running);
    expect(c.validate(0, orders)).toEqual([]);
    c.endTurn({ 0: orders });
    expect(at(c.view(0), running)).toMatchObject({ status: 'available' });
  });
});
