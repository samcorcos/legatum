import { expect, it } from 'vitest';
import { addCampaignOrders, campaignOf, campaignOffer, campaignPhase, campaignsOf, setCampaign } from './campaigns';
import { loadWasmModule } from './wasmClient';
import { FixtureClient, refreshVision, spawnUnit } from './test/fixtureEngine';
import { coreFixture } from './test/coreFixture';
import { wallsFixture } from './test/wallsFixture';
import { fromOffset } from './hex';
import { setUnitOrder, unitsNeedingOrders, UNIT_ACTIONS } from './orders';
import { campaignArrowsFor, pendingMarksFor } from './map/orderMarks';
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
  expect(campaignOffer(view, at(horses.slice(0, 2)), new Set())).toBeNull();
  expect(campaignOffer(view, at(horses), new Set())?.city.id).toBe(city);
  expect(campaignOffer(view, at(horses), new Set([city]))).toBeNull();

  // Launch: the moves give way to membership; the members no longer ask for orders.
  const joined = setCampaign(at(horses), view, horses, city);
  expect(joined).toEqual(horses.map((unit) => ({ type: 'SetCampaign', unit, city })));
  expect(campaignsOf(view, joined).map((c) => [c.city, c.members.map((u) => u.id)])).toEqual([[city, horses]]);
  expect(unitsNeedingOrders(view, joined).some((u) => horses.includes(u.id))).toBe(false);
  expect(campaignPhase(campaignsOf(view, joined)[0]!).phase).toBe('March');
  expect([...pendingMarksFor(view, joined, []).entries()].filter(([, m]) => m === 'campaign').map(([u]) => u).sort((a, b) => a - b)).toEqual(horses);
  expect(campaignArrowsFor(view, joined)).toEqual([expect.objectContaining({ to: target.pos, label: `Campaign of ${target.name}`, tag: 'Marching' })]);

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
