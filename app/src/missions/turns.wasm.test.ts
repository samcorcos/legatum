// Missions through real engine turns, in a late save: what the app shows from the click is what the engine then does.
import { describe, expect, it } from 'vitest';
import { key, LATE, missionSave } from '../../e2e/missionSave';
import { cityRows } from '../citiesOverview';
import { cityPlansFor } from '../map/orderMarks';
import { sameItem } from '../data';
import { setProductionQueue } from '../orders';
import { RemoteClient } from '../remote';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order, PlayerView } from '../types';
import { goalDialogOrder, goalRow } from '../goalActionModel';
import { missionTree } from './catalog';
import { cityAfterMission, deedToStart, isDeedBuild, missionNode, missionsLaid } from './model';
import { beginIn, isWonderRelease, stopIn, withoutMission, withoutOrderAt } from './plan';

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
        const release = picked.findIndex((o) => isWonderRelease(picked, view, o));
        expect(release).toBeGreaterThan(0);
        expect(client.validate(0, withoutOrderAt(picked, view, release))).toEqual([]);
        const unit = cityOf(view, a!.city).options.find((o) => o.item.kind === 'Unit' && !o.resource_blocker)!.item;
        picked = setProductionQueue(picked, a!.city, [unit]);
        expect(client.validate(0, picked)).toEqual([]);
        const edit = picked.findIndex((o) => o.type === 'SetProductionQueue' && o.city === a!.city);
        expect(isWonderRelease(picked, view, picked[edit]!)).toBe(false);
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
  const deedGame = (faction: 'Mongols' | 'Egypt') => {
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
      expect(deedToStart(view, missionNode(view, 0, text, begun), begun)).toEqual({ city: view.cities.find((c) => c.id === id)!.name, item: option.item });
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
