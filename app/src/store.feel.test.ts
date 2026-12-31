import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from './store';
import { FixtureClient } from './test/fixtureEngine';
import { coopVsAiSetup } from './gameSetup';
import { FakeSocket } from './test/fakeSocket';
import { feel, playTurnFeedback } from './feel';
import { addWaypointSelected, cancelSelected, disbandSelected, foundCitySelected, issueMapMove, moveSelected, rangedSelected, readySelected, toggleMoveSelected } from './commands';
import { setProductionQueue, toggleBuy } from './orders';
import type { PlayerView, ProductionItem } from './types';
import { hexAt, neighbors, tileIndex } from './hex';
import { knownLegalSite } from './settlement';

vi.mock('./client', async (original) => ({
  ...await original<typeof import('./client')>(), createClient: async () => new FixtureClient(),
}));
vi.mock('./feel', async (original) => ({
  ...await original<typeof import('./feel')>(),
  playTurnFeedback: vi.fn(), cancelTurnFeedback: vi.fn(),
  feel: { select: vi.fn(), commit: vi.fn(), commitAttack: vi.fn(), purchase: vi.fn(), queue: vi.fn(), invalid: vi.fn(), ready: vi.fn() },
}));

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => {
  useGame.getState().leaveOnline();
  useGame.setState(useGame.getInitialState(), true);
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function localGame() {
  await useGame.getState().startGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  return useGame.getState().client as FixtureClient;
}

function selectFutureSettler(client: FixtureClient) {
  const view = structuredClone(client.view(0));
  const settler = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  view.tiles.forEach((tile) => { tile.explored = true; tile.visible = true; tile.terrain = 'Grassland'; });
  const site = view.tiles.map((_, i) => hexAt(i, view.width)).find((hex) => knownLegalSite(view, hex))!;
  settler.kind = 'Settler'; settler.military = false; settler.pos = site;
  vi.spyOn(client, 'validate').mockReturnValue([]);
  useGame.setState({ views: [view] });
  useGame.getState().select({ kind: 'unit', id: settler.id });
  return { view, settler };
}

it('acknowledges found and Ready intent once, without a selection tick for automatic advance', async () => {
  selectFutureSettler(await localGame());
  vi.mocked(feel.select).mockClear();
  foundCitySelected();
  expect(feel.commit).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(120);
  expect(feel.select).not.toHaveBeenCalled();
  readySelected();
  expect(feel.ready).toHaveBeenCalledWith(true);
});

it('advances past a stacked escort after Found City, never selecting a unit on the new city\'s tile', async () => {
  const client = await localGame();
  const { view, settler } = selectFutureSettler(client);
  const escort = view.units.find((u) => u.owner === 0 && u.id !== settler.id)!;
  escort.pos = { ...settler.pos };
  useGame.setState({ views: [view] });
  useGame.getState().select({ kind: 'unit', id: settler.id });

  foundCitySelected();
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'FoundCity', unit: settler.id });
  expect(useGame.getState().selection).toBeNull();
  await vi.advanceTimersByTimeAsync(200);
  const selected = useGame.getState().selection;
  expect(selected?.kind === 'unit' && [settler.id, escort.id].includes(selected.id)).toBe(false);
  expect(useGame.getState().orders[0]).toHaveLength(1);
});

it('pairs invalid orders with the visible validation reason instead of commit feedback', async () => {
  const client = await localGame();
  const unit = client.view(0).units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  useGame.getState().select({ kind: 'unit', id: unit.id });
  vi.spyOn(client, 'validate').mockReturnValue([{ index: 0, message: 'That tile cannot be reached.' }]);
  moveSelected({ q: 0, r: 0 });
  expect(feel.invalid).toHaveBeenCalledTimes(1);
  expect(feel.commit).not.toHaveBeenCalled();
  expect(useGame.getState().error).toBe('That tile cannot be reached.');
});

it('clears a stale validation banner on cancel, advances to any remaining invalid order, and preserves unrelated errors', async () => {
  const client = await localGame();
  const units = client.view(0).units.filter((u) => u.owner === 0);
  const [firstUnit, secondUnit] = units;
  expect(firstUnit).toBeDefined();
  expect(secondUnit).toBeDefined();

  // 1. Canceling a single invalid order (e.g. closed-border move) clears the stale warning banner.
  useGame.getState().select({ kind: 'unit', id: firstUnit!.id });
  const validateSpy = vi.spyOn(client, 'validate').mockReturnValue([{ index: 0, message: 'Cannot enter closed borders.' }]);
  moveSelected({ q: 0, r: 0 });
  expect(useGame.getState().error).toBe('Cannot enter closed borders.');

  validateSpy.mockReturnValue([]);
  cancelSelected();
  expect(useGame.getState().orders[0]).toHaveLength(0);
  expect(useGame.getState().errors[0]).toHaveLength(0);
  expect(useGame.getState().error).toBeNull();

  // 2. When two orders are invalid and the one shown in the banner is canceled, the banner updates to the remaining error.
  validateSpy.mockImplementation((_player, orders) => orders.map((order, index) => ({
    index,
    message: order.type === 'MoveUnit' && order.unit === firstUnit!.id
      ? 'Cannot enter closed borders.'
      : 'That tile cannot be reached.',
  })));
  useGame.getState().select({ kind: 'unit', id: secondUnit!.id });
  moveSelected({ q: 0, r: 0 });
  useGame.getState().select({ kind: 'unit', id: firstUnit!.id });
  moveSelected({ q: 0, r: 0 });
  expect(useGame.getState().error).toBe('Cannot enter closed borders.');

  cancelSelected();
  expect(useGame.getState().errors[0]).toEqual([{ index: 0, message: 'That tile cannot be reached.' }]);
  expect(useGame.getState().error).toBe('That tile cannot be reached.');

  // 3. An unrelated non-validation top-level error is preserved when editing/canceling orders.
  useGame.setState({ error: 'Could not save game.' });
  useGame.getState().select({ kind: 'unit', id: secondUnit!.id });
  cancelSelected();
  expect(useGame.getState().orders[0]).toHaveLength(0);
  expect(useGame.getState().errors[0]).toHaveLength(0);
  expect(useGame.getState().error).toBe('Could not save game.');
});

it('refuses selecting an occupation-locked unit with a toast notice, and refuses its move, shot, auto-fire, or disband', async () => {
  const client = await localGame();
  const view = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === 0 && u.military)!;
  const city = view.cities.find((c) => c.owner === 0)!;
  unit.pos = city.pos;
  unit.occupation_lock = 1;
  useGame.setState({ views: [view], selection: null });
  useGame.getState().select({ kind: 'unit', id: unit.id });
  expect(useGame.getState().selection).toBeNull();
  expect(feel.invalid).toHaveBeenCalledTimes(1);
  expect(useGame.getState().error).toMatch(/ is garrisoning .+: it cannot leave or shoot until Peace with .+\.$/);
  // Even if state directly holds the unit, move/disband commands refuse and queue nothing.
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  moveSelected({ q: unit.pos.q + 1, r: unit.pos.r });
  expect(useGame.getState().orders[0] ?? []).toEqual([]);
  expect(feel.invalid).toHaveBeenCalledTimes(2);
  expect(useGame.getState().error).toMatch(/ is garrisoning .+ and cannot leave until Peace with .+\.$/);
  toggleMoveSelected();
  disbandSelected();
  expect(useGame.getState().orders[0] ?? []).toEqual([]);
  expect(useGame.getState().mode).toBe('normal');
  expect(feel.invalid).toHaveBeenCalledTimes(4);
});

it('uses purchase only after local Buy validation, and never when cancelling or rejecting a Buy', async () => {
  const client = await localGame();
  client.endTurn({});
  client.debugState().players[0].gold = 10000;
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === 0)!;
  useGame.setState({ views: [view] });
  useGame.getState().editOrders((o) => setProductionQueue(o, city.id, [{ kind: 'Building', building: 'Granary' }]));
  useGame.getState().editOrders((o) => toggleBuy(o, city.id, { kind: 'Unit', unit: 'Spearman' }), 'purchase');
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  useGame.getState().editOrders((o) => toggleBuy(o, city.id, { kind: 'Unit', unit: 'Spearman' }));
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  vi.spyOn(client, 'validate').mockReturnValue([{ index: 1, message: 'Not enough Gold' }]);
  useGame.getState().editOrders((o) => toggleBuy(o, city.id, { kind: 'Unit', unit: 'Spearman' }), 'purchase');
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  expect(feel.invalid).toHaveBeenCalledTimes(1);
});

async function onlineGame(): Promise<{ socket: FakeSocket; view: PlayerView }> {
  const client = await localGame();
  const view = client.view(0);
  useGame.setState(useGame.getInitialState(), true);
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket {
    constructor(url: string) { super(url); sockets.push(this); }
  });
  const status = { mode: 'server' as const, has_game: true, turn: 1, seats: [], is_local: false };
  useGame.setState({ net: { status, mySeat: null, seats: [], conn: 'closed' } });
  useGame.getState().joinSeat(0, 'Ada');
  const socket = sockets[0];
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket.push({ type: 'view', view });
  return { socket, view };
}

it('applies online feedback only with the new view, using the server-filtered event list', async () => {
  const { socket, view } = await onlineGame();
  socket.push({ type: 'turn', turn: 2, events: [{ type: 'TechResearched', player: 0, tech: 'BronzeWorking' }],
    hash: '2', finished: false, winner: null });
  expect(playTurnFeedback).not.toHaveBeenCalled();
  socket.push({ type: 'view', view: { ...view, turn: 2 } });
  // The technology's own sound waits for its card (#4451).
  expect(playTurnFeedback).toHaveBeenCalledWith(['turnResolved'], expect.any(Function), { techComplete: 'sting.major' });
});

it('waits for the exact online Buy validation and ignores stale and cancelled requests', async () => {
  const { socket } = await onlineGame();
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit: 1 }]);
  useGame.getState().editOrders((o) => [...o, { type: 'BuyItem', city: 1, item: { kind: 'Unit', unit: 'Spearman' } }], 'purchase');
  expect(feel.purchase).not.toHaveBeenCalled();
  socket.push({ type: 'validation', errors: [] }); // The older Hold request.
  expect(feel.purchase).not.toHaveBeenCalled();
  socket.push({ type: 'validation', errors: [] });
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  useGame.getState().editOrders(() => [{ type: 'BuyItem', city: 2, item: { kind: 'Unit', unit: 'Spearman' } }], 'purchase');
  useGame.getState().editOrders(() => []);
  socket.push({ type: 'validation', errors: [] });
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  socket.push({ type: 'validation', errors: [] });
  useGame.getState().editOrders(() => [{ type: 'BuyItem', city: 3, item: { kind: 'Unit', unit: 'Spearman' } }], 'purchase');
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Buy is blocked' }] });
  expect(feel.purchase).toHaveBeenCalledTimes(1);
  expect(feel.invalid).toHaveBeenCalledTimes(1);
  expect(useGame.getState().error).toBe('Buy is blocked');
});

it('keeps a still-valid online warning through edits and clears it on server-validated cancellation', async () => {
  const { socket } = await onlineGame();
  useGame.getState().editOrders(() => [{ type: 'BuyItem', city: 3, item: { kind: 'Unit', unit: 'Spearman' } }], 'purchase');
  const errors = [{ index: 0, message: 'Buy is blocked' }];
  socket.push({ type: 'validation', errors });
  expect(useGame.getState().error).toBe('Buy is blocked');

  // Editing another order must not clear the still-valid warning on the transient empty client errors.
  useGame.getState().editOrders((o) => [...o, { type: 'SleepUnit', unit: 1 }]);
  socket.push({ type: 'validation', errors });
  expect(useGame.getState().errors[0]).toEqual(errors);
  expect(useGame.getState().error).toBe('Buy is blocked');

  // Canceling the invalid order clears the warning once the server confirms the current order list is valid.
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit: 1 }]);
  socket.push({ type: 'validation', errors: [] });
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().error).toBeNull();
});

it('ignores stale online validation replies and preserves unrelated top-level errors', async () => {
  const { socket } = await onlineGame();
  const buyErrors = [{ index: 0, message: 'Buy is blocked' }];
  useGame.getState().editOrders(() => [{ type: 'BuyItem', city: 3, item: { kind: 'Unit', unit: 'Spearman' } }], 'purchase');
  socket.push({ type: 'validation', errors: buyErrors });
  expect(useGame.getState().error).toBe('Buy is blocked');

  // Two rapid edits: cancel, then re-add the invalid order before the first reply arrives.
  useGame.getState().editOrders(() => []);
  useGame.getState().editOrders(() => [{ type: 'BuyItem', city: 3, item: { kind: 'Unit', unit: 'Spearman' } }]);
  // Stale empty reply for the superseded `[]` list must not clear the warning.
  socket.push({ type: 'validation', errors: [] });
  expect(useGame.getState().error).toBe('Buy is blocked');
  // Current reply for the re-added order confirms the warning stays visible.
  socket.push({ type: 'validation', errors: buyErrors });
  expect(useGame.getState().errors[0]).toEqual(buyErrors);
  expect(useGame.getState().error).toBe('Buy is blocked');

  // An unrelated top-level server error must survive a subsequent empty validation reply.
  socket.push({ type: 'error', message: 'Turn save failed' });
  expect(useGame.getState().error).toBe('Turn save failed');
  useGame.getState().editOrders(() => []);
  socket.push({ type: 'validation', errors: [] });
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().error).toBe('Turn save failed');
});

it('adding to a queue does not repeat a refusal the city panel already shows', async () => {
  const client = await localGame();
  const refusedBuild = { kind: 'Building', building: 'Factory' } as const, wonder = { kind: 'Building', building: 'GreatLibrary' } as const;
  const refused = [{ index: 0, message: 'Queue item 1: Rome cannot start Factory: no Iron to spare' }];
  const validate = vi.spyOn(client, 'validate').mockReturnValue(refused);
  const queue = (items: ProductionItem[]) => useGame.getState().editOrders((o) => setProductionQueue(o, 1, items), 'queue');
  queue([refusedBuild]);
  expect(useGame.getState().error).toBe(refused[0]!.message);
  useGame.setState({ error: null }); // dismissed with ×
  queue([refusedBuild, wonder]);
  expect(useGame.getState().error).toBeNull();
  expect(feel.invalid).toHaveBeenCalledTimes(1);
  // A new refusal is still said.
  validate.mockReturnValue([{ index: 0, message: 'Rome cannot start Great Library: already built' }]);
  queue([wonder]);
  expect(useGame.getState().error).toBe('Rome cannot start Great Library: already built');
});

it('says a refusal again when an edit brings up a different build with the same message', async () => {
  const client = await localGame();
  const farm = (q: number) => ({ kind: 'Improvement', improvement: 'Farm', tile: { q, r: 0 } }) as ProductionItem;
  const message = "Queue item 1: Rome cannot produce Farm: That tile isn't owned by Rome";
  vi.spyOn(client, 'validate').mockReturnValue([{ index: 0, message }]);
  const queue = (items: ProductionItem[]) => useGame.getState().editOrders((o) => setProductionQueue(o, 1, items), 'queue');
  queue([farm(1), farm(2)]);
  useGame.setState({ error: null }); // dismissed with ×
  queue([farm(2)]);
  expect(useGame.getState().error).toBe(message);
  expect(feel.invalid).toHaveBeenCalledTimes(2);
});

// #4442: a right-click beside the 3D board queued a move to the hex that stands for "nowhere". On the flat map the same
// click names a hex past the edge.
it.each([{ q: -9999, r: -9999 }, { q: -1, r: 0 }, { q: 0, r: -1 }])('a click off the map at $q,$r never gives an order or drops one', async (off) => {
  const client = await localGame();
  const { view, settler } = selectFutureSettler(client);
  settler.ranged = 1; settler.range = 2;
  useGame.setState({ views: [view] });
  const to = neighbors(settler.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
  for (const before of [[], [{ type: 'MoveUnit' as const, unit: settler.id, to }]]) {
    useGame.setState({ orders: [before] });
    moveSelected(off);
    moveSelected(off, true);
    addWaypointSelected(off);
    rangedSelected(off);
    issueMapMove({ type: 'MoveUnit', unit: settler.id, to: off });
    expect(useGame.getState().orders[0]).toEqual(before);
  }
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: settler.id });
  expect(feel.commit).not.toHaveBeenCalled();
});
