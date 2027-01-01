// @vitest-environment happy-dom
// This Turn's own list, pressed as a player would, over the real engine: what Cancel does there to a stopped mission (#5028).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { key, LATE, missionSave } from '../../e2e/missionSave';
import { isDeedBuild } from '../data';
import { cancelMission, stopMission } from '../missions/actions';
import { missionTree } from '../missions/catalog';
import { cityAfterMission, cityChoices, missionNode } from '../missions/model';
import { beginIn } from '../missions/plan';
import { productionQueue, setProductionQueue } from '../orders';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import type { ProductionItem } from '../types';
import { TurnMore } from './SeatBar';

// The browser's own URL here cannot name a file, so the save is read from the app's folder.
vi.mock('../../e2e/autosave', async () => {
  const { readFileSync } = await import('node:fs'), { gunzipSync } = await import('node:zlib'), { currentSave } = await import('../test/currentSave.mjs');
  return { readSaveFile: (name: string) => currentSave(gunzipSync(readFileSync(`e2e/saves/${name}`)).toString('utf8')), seedSave: () => undefined };
});

const s = () => useGame.getState(), scout: ProductionItem = { kind: 'Unit', unit: 'Scout' };
const text = missionTree('Mongols')!.missions.find((m) => m.great_deed !== undefined)!;
let root: Root, box: HTMLDivElement, host: number, station: ProductionItem;
function List() {
  const view = useGame((x) => x.views![0]!);
  return <TurnMore view={view} open showOrders setShowOrders={() => undefined} />;
}
const queue = () => { const d = s().views![0]!.cities.find((c) => c.id === host)!.detail!; return productionQueue(s().orders[0]!, host, d.producing, d.production_queue); };
const edit = (items: ProductionItem[]) => act(() => s().editOrders((o, v) => { const d = v.cities.find((c) => c.id === host)!.detail!; return setProductionQueue(o, host, items, [d.producing!, ...d.production_queue ?? []]); }));
const cancels = () => [...box.querySelectorAll<HTMLButtonElement>('#pending-orders .x')];
const node = () => missionNode(s().views![0]!, 0, text, s().orders[0]);

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  client.load((JSON.parse(missionSave({ faction: 'Mongols', missions: { [key(text.chapter - 1, 1)]: LATE[key(2, 1)]! } })) as { game: string }).game);
  const v = client.view(0), begun = beginIn([], v, text, cityChoices(v, missionNode(v, 0, text, [])).find((c) => !c.blocker)!.city);
  const found = v.cities.filter((c) => c.owner === 0).flatMap((c) => (cityAfterMission(v, c, begun).detail?.options ?? []).filter((o) => isDeedBuild(o.item)).map((o) => ({ id: c.id, item: o.item })))[0]!;
  host = found.id; station = found.item;
  client.endTurn({ 0: setProductionQueue(begun, host, [station, scout, scout]) });
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'game', client, humans: [0], views: [client.view(0)], seat: 0, ready: [false], orders: [[]], missionStops: [[]], errors: [[]] });
  box = document.body.appendChild(document.createElement('div'));
  root = createRoot(box);
  act(() => root.render(<List />));
});
afterEach(() => {
  act(() => { root.unmount(); s().stopResolving(); });
  box.remove();
  vi.unstubAllGlobals();
});

it('the queue a stopped mission releases has no Cancel of its own, and Keep going gives the landmark back once', () => {
  expect(queue()).toEqual([station, scout, scout]);
  act(() => stopMission(node()));
  expect(queue()).toEqual([scout, scout]);
  // One row: the stop. Its Cancel is Keep going.
  expect(cancels()).toHaveLength(1);
  expect(box.querySelector('.orders-toggle b')?.textContent).toBe('1');
  act(() => cancels()[0]!.click());
  expect(s().orders[0]).toEqual([]);
  expect(s().missionStops[0]).toEqual([]);
  // An edit of that queue has a Cancel, which goes back to the release, not to the landmark.
  act(() => stopMission(node()));
  edit([scout, scout, scout]);
  expect(cancels()).toHaveLength(2);
  act(() => cancels().at(-1)!.click());
  expect(queue()).toEqual([scout, scout]);
  expect(cancels()).toHaveLength(1);
  expect(s().errors[0]).toEqual([]);
  act(() => cancelMission(node()));
  expect(queue()).toEqual([station, scout, scout]);
  expect(s().client!.validate(0, s().orders[0]!)).toEqual([]);
});
