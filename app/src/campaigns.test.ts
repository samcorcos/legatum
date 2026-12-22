import { expect, it } from 'vitest';
import { addCampaignOrders, campaignOf, campaignOffer, campaignPhase, campaignsOf, nearestReinforcement, phaseLabel, restoreCampaignOrders, setCampaign } from './campaigns';
import { loadWasmModule } from './wasmClient';
import { FixtureClient, refreshVision, spawnUnit } from './test/fixtureEngine';
import { coreFixture } from './test/coreFixture';
import { wallsFixture } from './test/wallsFixture';
import { fromOffset } from './hex';
import { setUnitOrder, unitsNeedingOrders, UNIT_ACTIONS } from './orders';
import { campaignArrowsFor, pendingMarksFor } from './map/orderMarks';
import { inTheWay } from './ui/Campaigns';
import type { Order } from './types';

function army() {
  const setup = wallsFixture();
  const f = setup.fixture;
  const horses = [[5, 6], [6, 6], [5, 7]].map(([c, r]) => spawnUnit(f, 0, 'Horseman', fromOffset(c!, r!), false).id);
  refreshVision(f);
  const client = new FixtureClient();
  client.load(coreFixture(f));
  return { client, view: client.view(0), horses, city: setup.open };
}

it('offers a campaign on the third unit ordered at one enemy city, and joining hands them to the planner', async () => {
  await loadWasmModule();
  const { client, view, horses, city } = army();
  const target = view.cities.find((c) => c.id === city)!;
  const at = (ids: number[]): Order[] => ids.map((unit) => ({ type: 'MoveUnit', unit, to: target.pos }));
  // Early in the game the offer never shows; from turn 100 (or the Medieval era) it does.
  expect(campaignOffer(view, at(horses), [])).toBeNull();
  const late = { ...view, turn: 100 };
  expect(campaignOffer(late, at(horses.slice(0, 2)), [])).toBeNull();
  expect(campaignOffer(late, at(horses), [])?.city.id).toBe(city);
  expect(campaignOffer(late, at(horses), [], false)).toBeNull();
  // Not now holds it back for those units; another unit sent there asks again.
  expect(campaignOffer(late, at(horses), [{ city, units: horses }])).toBeNull();
  expect(campaignOffer(late, at(horses), [{ city, units: horses.slice(0, 2) }])?.units.map((u) => u.id)).toEqual(horses);
  // A unit still marching on an earlier order counts, as long as it has no other order this turn.
  const marching = { ...late, units: late.units.map((u) => u.id === horses[2] ? { ...u, goto: target.pos } : u) };
  expect(campaignOffer(marching, at(horses.slice(0, 2)), [])?.units.map((u) => u.id)).toEqual(horses);
  expect(campaignOffer(marching, [...at(horses.slice(0, 2)), { type: 'SleepUnit', unit: horses[2]! }], [])).toBeNull();

  // Launch: the moves give way to membership; the members no longer ask for orders.
  const joined = setCampaign(at(horses), view, horses, city);
  expect(joined).toEqual(horses.map((unit) => ({ type: 'SetCampaign', unit, city })));
  expect(campaignsOf(view, joined).map((c) => [c.city, c.members.map((u) => u.id)])).toEqual([[city, horses]]);
  expect(unitsNeedingOrders(view, joined).some((u) => horses.includes(u.id))).toBe(false);
  expect(campaignPhase(campaignsOf(view, joined)[0]!).phase).toBe('March');
  expect([...pendingMarksFor(view, joined, []).entries()].filter(([, m]) => m === 'campaign').map(([u]) => u).sort((a, b) => a - b)).toEqual(horses);
  expect(campaignArrowsFor(view, joined)).toEqual([expect.objectContaining({ to: target.pos, label: `Campaign against ${target.name}`, tag: 'Marching' })]);

  // Ready: the planner orders every member, and its orders keep them in the campaign.
  const planned = await addCampaignOrders(view, joined);
  const moves = planned.filter((o) => UNIT_ACTIONS.has(o.type));
  expect(moves.length).toBeGreaterThan(0);
  for (const u of view.units.filter((x) => horses.includes(x.id))) expect(campaignOf(u, planned)).toBe(city);

  client.endTurn({ 0: planned });
  const next = client.view(0);
  expect(next.campaigns?.map((c) => c.city)).toEqual([city]);
  expect(next.units.filter((u) => horses.includes(u.id)).every((u) => u.campaign === city)).toBe(true);

  // A manual order takes that unit out at Ready; the rest are planned again.
  const own = setUnitOrder([], { type: 'SleepUnit', unit: horses[0]! });
  expect(campaignOf(next.units.find((u) => u.id === horses[0])!, own)).toBeNull();
  const second = await addCampaignOrders(next, own);
  expect(second).toContainEqual({ type: 'SetCampaign', unit: horses[0], city: null });
  expect(second).toContainEqual({ type: 'SleepUnit', unit: horses[0] });
  // Call off: every member leaves, and no planner order is left behind.
  const off = setCampaign(second, next, horses, null);
  expect(off.filter((o) => o.type === 'SetCampaign')).toHaveLength(3);
  expect(off.filter((o) => UNIT_ACTIONS.has(o.type))).toEqual([{ type: 'SleepUnit', unit: horses[0] }]);
});

it('tells the campaign orders from the player\'s in a list the host hands back', async () => {
  await loadWasmModule();
  const { client, view, horses, city } = army();
  client.endTurn({ 0: await addCampaignOrders(view, setCampaign([], view, horses, city)) });
  const next = client.view(0);
  const inCampaign = (orders: Order[]) => next.units.filter((u) => horses.includes(u.id) && campaignOf(u, orders) === city).map((u) => u.id);
  const handedBack = (orders: Order[]) => JSON.parse(JSON.stringify(orders)) as Order[];

  // Ready with one member held back by hand: only the other two march with the campaign, before and after.
  const sent = await addCampaignOrders(next, [{ type: 'SleepUnit', unit: horses[0]! }]);
  const held = handedBack(sent);
  expect(inCampaign(held)).toEqual([]);
  expect(await restoreCampaignOrders(next, held)).toBe(true);
  expect(inCampaign(held)).toEqual(horses.slice(1));
  // Ready again sends the same orders, once each.
  const texts = (orders: Order[]) => orders.map((o) => JSON.stringify(o)).sort();
  expect(texts(await addCampaignOrders(next, held))).toEqual(texts(sent));

  // Sent before Ready: a member's order the planner would not give is the player's, so that member still leaves.
  const byHand = handedBack([{ type: 'SleepUnit', unit: horses[0]! }]);
  expect(await restoreCampaignOrders(next, byHand)).toBe(false);
  expect(inCampaign(byHand)).toEqual(horses.slice(1));
});

it('sends a member that stands in its own city instead of keeping it as the garrison', async () => {
  await loadWasmModule();
  const setup = wallsFixture();
  const f = setup.fixture;
  const home = f.cities.find((c) => c.id === setup.own)!;
  const keeper = spawnUnit(f, 0, 'Horseman', home.pos, false).id;
  const horses = [[5, 6], [6, 6]].map(([c, r]) => spawnUnit(f, 0, 'Horseman', fromOffset(c!, r!), false).id);
  refreshVision(f);
  const client = new FixtureClient();
  client.load(coreFixture(f));
  const view = client.view(0);
  const members = [keeper, ...horses];
  const joined = setCampaign([], view, members, setup.open);
  const planned = await addCampaignOrders(view, joined);
  const own = planned.filter((o) => UNIT_ACTIONS.has(o.type) && 'unit' in o && o.unit === keeper);
  expect(own.some((o) => o.type === 'MoveUnit' || o.type === 'MoveUnitPath')).toBe(true);
});

it('offers units sent at a city a campaign already attacks the chance to join it', async () => {
  await loadWasmModule();
  const { view, horses, city } = army();
  const late = { ...view, turn: 100 };
  const target = late.cities.find((c) => c.id === city)!;
  // Two horses are already in the campaign; the third is sent at the same city by hand.
  const members = { ...late, units: late.units.map((u) => horses.slice(0, 2).includes(u.id) ? { ...u, campaign: city } : u) };
  const offer = campaignOffer(members, [{ type: 'MoveUnit', unit: horses[2]!, to: target.pos }], []);
  expect(offer?.joining?.members.map((u) => u.id)).toEqual(horses.slice(0, 2));
  expect(offer?.units.map((u) => u.id)).toEqual([horses[2]]);
  // A member given its own order toward the city is leaving: it is not offered back.
  expect(campaignOffer(members, [{ type: 'MoveUnit', unit: horses[0]!, to: target.pos }], [])).toBeNull();
});

it('counts a war declared this turn: the offer shows and a visible defender is in the way', async () => {
  await loadWasmModule();
  const setup = wallsFixture();
  const f = setup.fixture;
  const horses = [[5, 6], [6, 6], [5, 7]].map(([c, r]) => spawnUnit(f, 0, 'Horseman', fromOffset(c!, r!), false).id);
  const target = f.cities.find((c) => c.id === setup.open)!;
  spawnUnit(f, target.owner, 'Spearman', target.pos, false);
  refreshVision(f);
  const client = new FixtureClient();
  client.load(coreFixture(f));
  const base = client.view(0);
  const team = base.players.find((p) => p.id === target.owner)!.team;
  // At Peace with the owner, with a declaration that opens this turn.
  const view = { ...base, turn: 100, diplomacy: { ...base.diplomacy!,
    relations: base.diplomacy!.relations.map((r) => (r.a === team || r.b === team) && (r.a === base.team || r.b === base.team) ? { ...r, state: 'Peace' as const } : r),
    actions: [...(base.diplomacy!.actions ?? []).filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === team)),
      { order: { type: 'DeclareWar' as const, against: team }, effective_turn: 100, blocked_reason: null } as never] } };
  const city = view.cities.find((c) => c.id === setup.open)!;
  const moves: Order[] = horses.map((unit) => ({ type: 'MoveUnit', unit, to: city.pos }));
  expect(campaignOffer(view, moves, [])).toBeNull();
  expect(inTheWay(view, moves, city)).toHaveLength(0);
  const declared: Order[] = [{ type: 'DeclareWar', against: team }, ...moves];
  expect(campaignOffer(view, declared, [])?.city.id).toBe(setup.open);
  expect(inTheWay(view, declared, city).map((u) => u.kind)).toEqual(['Spearman']);
});

it('flags a ranged army after losing its last capturer and leaves other orders alone', async () => {
  await loadWasmModule();
  const { view, horses, city } = army();
  view.units = view.units.filter((u) => horses.includes(u.id));
  view.units[0]!.kind = 'Archer';
  const joined = setCampaign([], view, horses.slice(0, 2), city);
  const label = (orders: Order[]) => phaseLabel(campaignsOf(view, orders)[0]!);
  expect(label(joined)).toBe('Marching');
  const left = setCampaign(joined, view, [horses[1]!], null);
  const orders: Order[] = [...left, { type: 'SleepUnit', unit: horses[1]! }];
  expect(label(orders)).toBe('Needs a melee unit');
  const target = view.cities.find((c) => c.id === city)!;
  const idle = nearestReinforcement(view, orders, target.pos)!;
  expect(idle.id).toBe(horses[2]);
  expect(label(setCampaign(orders, view, [idle.id], city))).toBe('Marching');
  expect(nearestReinforcement(view, [...orders, { type: 'SleepUnit', unit: idle.id }], target.pos)).toBeUndefined();
});
