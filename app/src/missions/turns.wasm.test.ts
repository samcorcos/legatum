// Missions through real engine turns, in a late save: what the app shows from the click is what the engine then does.
import { describe, expect, it } from 'vitest';
import { key, LATE, missionSave } from '../../e2e/missionSave';
import { cityRows } from '../citiesOverview';
import { cityPlansFor } from '../map/orderMarks';
import { isDeedBuild, sameItem } from '../data';
import { productionQueue, queueAfterBuild, setProductionQueue, toggleBuy } from '../orders';
import { RemoteClient } from '../remote';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order, PlayerView, ProductionItem } from '../types';
import { tombOnAfterOrders } from '../goalCities';
import { cityAfterOrders } from '../tombForecast';
import { strategyTip } from '../ui/advisorTips';
import { goldAfterPurchases, pendingSpend } from '../ui/productionPurchases';
import { whereToBuild } from '../whereToBuild';
import { yamRelayHint } from '../wonderLocks';
import { goalDialogOrder, goalRow } from '../goalActionModel';
import { missionTree } from './catalog';
import { cityAfterMission, deedToStart, missionNode, missionsLaid } from './model';
import { beginIn, isMissionRelease, stopIn, withoutMission, withoutOrderAt } from './plan';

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
  const deedGame = (faction: 'Mongols' | 'Egypt' | 'India' | 'Byzantium') => {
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
    const after = client.view(0), stopped = stopIn([], after, text), city = after.cities.find((c) => c.id === host)!;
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
    expect(withoutMission(stopped, after, text)).toEqual([]);
    expect(client.validate(0, stopped)).toEqual([]);
    client.endTurn({ 0: stopped });
    expect(cityOf(client.view(0), host)).toMatchObject({ producing: scout });
    expect(queueOf(client.view(0), host, []).some(isDeedBuild)).toBe(false);
  });

  it('stopping or moving Egypt’s mission ends the Royal Tomb’s work in every forecast (#5028)', () => {
    const { client, text } = deedGame('Egypt'), v = client.view(0), [id, next] = at(v, text).cities!.filter((c) => !c.blocker).map((c) => c.city), begun = beginIn([], v, text, id!);
    client.endTurn({ 0: goalDialogOrder(missionsLaid(v, begun), 'Tomb', null)!.edit(begun) });
    const after = client.view(0), stopped = stopIn([], after, text), city = after.cities.find((c) => c.id === id)!;
    expect(tombOnAfterOrders(after, [])).toBe(true);
    expect(tombOnAfterOrders(after, stopped)).toBe(false);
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
