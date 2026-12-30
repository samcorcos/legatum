// @vitest-environment happy-dom
// An empire you have not met stays unnamed (`unmetTeam`). Fogged land shows its current owner, and an ally can show you
// a unit, so the cards and the online seat lists meet such an empire before you do.
import { act, type ReactElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { awayLine, awayPlayers } from './awayPlayers';
import { capitalLine, unseated, type CapitalMark } from './capitalMark';
import { declareWarAndAttack } from './commands';
import { withDeclaredWars } from './empires';
import { captureBounty } from './foreignCity';
import { blockerText } from './map/settleAdvice';
import { RaceLayer } from './mobile/pages/race/RaceLayer';
import { RacePage } from './mobile/pages/race/RacePage';
import { seatLine } from './mobile/sheets/TurnExtras';
import { CityLookTray } from './mobile/trays/CityLookTray';
import { undoNotice } from './notice';
import { seatRows } from './onlineSeats';
import { foundCityBlocker, registerLiveView } from './settlement';
import { useGame, type NetState, type State } from './store';
import { FakeSocket } from './test/fakeSocket';
import { playerColor, playerInk, setSeatFactions } from './theme';
import type { CityView, Order, OrderError, PlayerView } from './types';
import { CityPanel } from './ui/CityPanel';
import { DiplomacyPanel } from './ui/DiplomacyPanel';
import { ForeignCityActions } from './ui/ForeignCityActions';
import { TileCard } from './ui/TileCard';

const NAMES = /Swiss|Switzerland|Alpine/;
const hex = { q: 1, r: 1 };
const city = { id: 5, owner: 1, name: 'Thun', pos: hex, visible: false, walls: true, walls_level: 1, population: 3 } as unknown as CityView;

const view = (met: number[], over: Partial<PlayerView> = {}) => ({
  me: 0, team: 0, turn: 9, width: 4, height: 4,
  tiles: Array.from({ length: 16 }, () => ({ explored: true, visible: false, terrain: 'Hills', ruin: false, owner: 1 })),
  units: [], cities: [], research: { known: [], available: [] }, supply: [],
  players: [{ id: 0, team: 0, faction: 'India', name: 'You', era: 1, alive: true }, { id: 1, team: 1, faction: 'Switzerland', name: 'Alice', era: 1, alive: true }],
  diplomacy: { met, relations: [], actions: [], proposals: [] },
  ...over,
}) as unknown as PlayerView;

let host: HTMLElement;
beforeEach(() => {
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ seat: 0, orders: [[]], errors: [[]] });
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.createElement('div');
  document.body.append(host);
});
afterEach(() => {
  useGame.getState().leaveOnline();
  useGame.setState(useGame.getInitialState(), true);
  setSeatFactions([]);
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

/** What the element shows and reads aloud, and the pictures it uses. */
async function shown(element: ReactElement): Promise<string> {
  const root = createRoot(host);
  await act(async () => root.render(element));
  const text = `${host.textContent} ${[...host.querySelectorAll('*')].map((e) => `${e.getAttribute('aria-label') ?? ''} ${e.getAttribute('src') ?? ''}`).join(' ')}`;
  await act(async () => root.unmount());
  return text;
}

it('the tile card names a fogged tile\'s owner only once you have met it', async () => {
  const tile = (met: number[]) => <TileCard view={view(met, { cities: [city] })} hex={hex} />;
  const unmet = await shown(tile([]));
  expect(unmet).toContain('Unknown empire');
  expect(unmet).toContain('Thun · Walls');
  expect(unmet).not.toMatch(NAMES);
  expect(unmet).not.toContain('Peace');
  const met = await shown(tile([1]));
  expect(met).toContain('Switzerland');
  expect(met).toContain('Alpine Redoubt');
  expect(met).toContain('Peace');
});

it('the tile card keeps a resource, a wonder and an ally-spotted unit unnamed', async () => {
  const at = (tile: object, met: number[]) => {
    const v = view(met);
    v.tiles = v.tiles.map((t) => ({ ...t, ...tile })) as PlayerView['tiles'];
    v.units = [{ id: 1, owner: 1, kind: 'Scout', pos: hex, military: true, hp: 100, strength: 5, fortify: 0 }] as unknown as PlayerView['units'];
    return <TileCard view={v} hex={hex} />;
  };
  for (const tile of [{ resource: 'Iron' }, { resource: 'Wheat' }, { wonder: 'MountFuji' }, { landmark: { building: 'GrandCanal' } }]) {
    const unmet = await shown(at(tile, []));
    expect(unmet).toMatch(/an unknown empire/i);
    if ('resource' in tile && tile.resource === 'Wheat') expect(unmet).toContain("In an unknown empire's territory");
    expect(unmet).toContain('Rival Scout');
    expect(unmet).not.toMatch(NAMES);
    const met = await shown(at(tile, [1]));
    expect(met).toContain('Swiss Scout');
    expect(met).not.toMatch(/unknown empire/i);
  }
});

it('the city card, desktop and phone, names the owner only once you have met it', async () => {
  for (const card of [
    (v: PlayerView) => <CityLookTray city={city} view={v} />,
    (v: PlayerView) => <ForeignCityActions city={city} view={v} />,
  ]) {
    const unmet = await shown(card(view([])));
    expect(unmet).toMatch(/Unknown empire|You haven't met this empire yet/);
    expect(unmet).not.toMatch(NAMES);
    expect(unmet).not.toMatch(/Peace|Diplomacy/);
    const met = await shown(card(view([1])));
    expect(met).toMatch(NAMES);
    expect(met).toMatch(/Diplomacy/);
  }
});

it('the cards say nothing of the Walls of Constantinople, the Colonia or the tomb until you meet their empire (#2805)', async () => {
  const breached = { ...city, visible: true, hp: 200, max_hp: 200, strength: 10, walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0, constantinople_walls: true } as unknown as CityView;
  const goal = [{ of: 1, holder: 1, city: 5, at: hex, name: 'Thun' }];
  const cards = async (met: number[]) => {
    const v = view(met, { cities: [breached], colonias: goal, tomb_sites: goal });
    return `${await shown(<TileCard view={v} hex={hex} />)} ${await shown(<CityLookTray city={breached} view={v} />)} ${await shown(<CityPanel city={breached} view={v} />)}`;
  };
  // Playing, then watching through this empire's eyes: a watcher sees no more than it does.
  for (const active of [false, true]) {
    act(() => useGame.setState((st) => ({ observer: { ...st.observer, active, perspective: 0 } })));
    expect(await cards([])).not.toMatch(/Constantinople|Breached|Colonia|Royal Tomb/);
    const met = await cards([1]);
    for (const words of ['Walls of Constantinople', 'Breached', 'Colonia Victrix', 'Royal Tomb']) expect(met).toContain(words);
  }
});

it('a city an ally shows you hides the rules only its people have', async () => {
  const seen = { ...city, visible: true, hp: 200, max_hp: 200, strength: 10, walls_hp: 100, walls_max_hp: 100, capture_bounty: 60 } as CityView;
  const texts = async (met: number[], faction: string, c: CityView) => {
    const v = view(met, { cities: [c] });
    v.players = v.players.map((p) => (p.id === 1 ? { ...p, faction } : p)) as PlayerView['players'];
    return `${await shown(<TileCard view={v} hex={hex} />)} ${await shown(<CityLookTray city={c} view={v} />)} bounty ${captureBounty(v, c)}`;
  };
  const swiss = await texts([], 'Switzerland', seen);
  expect(swiss).toContain('Walls: fires at units within 2 tiles');
  expect(swiss).not.toMatch(NAMES);
  expect(swiss).not.toMatch(/Capture bounty/);
  expect(swiss).toContain('bounty null');
  const met = await texts([1], 'Switzerland', seen);
  for (const line of ['Alpine Redoubt: fires at units within 2 tiles', 'Capture bounty', 'bounty 60']) expect(met).toContain(line);
  const bare = { ...seen, walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0, capture_bounty: null } as unknown as CityView;
  const mongol = await texts([], 'Mongols', bare);
  expect(mongol).toContain("No Walls: can't fire");
  expect(mongol).not.toContain('Mongol');
  expect(await texts([1], 'Mongols', bare)).toContain("Can't fire: the Mongols never build Walls");
});

it('a refused city site and an original capital leave the empire unnamed', () => {
  expect(blockerText(view([]), { Foreign: 1 })).toBe('Foreign territory (an unknown empire)');
  expect(blockerText(view([1]), { Foreign: 1 })).toBe('Foreign territory (Switzerland)');
  const refusal = (met: number[]) => {
    const v = view(met);
    const engine = { player_site_blockers: () => JSON.stringify(Array(16).fill({ Foreign: 1 })) };
    registerLiveView(v, 0, engine as unknown as Parameters<typeof registerLiveView>[2], () => true);
    return foundCityBlocker(v, hex, true);
  };
  expect(refusal([])).toBe('This tile belongs to an unknown empire');
  expect(refusal([1])).toBe('This tile belongs to Switzerland');
  const mark = { founder: 1, own: false, teammate: false, scored: null } as unknown as CapitalMark;
  expect(capitalLine(view([]), mark)).toBe("An unknown empire's original capital. Hold it to score 1 VP.");
  expect(capitalLine(view([1]), mark)).toBe("Switzerland's original capital. Hold it to score 1 VP.");
  // Someone who only watches knows every empire.
  expect(capitalLine(unseated(view([])), mark)).toContain("Switzerland's original capital");
});

it('the online seat lists show the player but not the people they lead', () => {
  const net = {
    status: { is_local: true }, mySeat: 0, conn: 'open',
    seats: [{ seat: 0, player: 0, name: 'Ada', connected: true }, { seat: 1, player: 1, name: 'Alice', faction: 'Switzerland', connected: false, stand_in: true, orders: 2 }],
  } as unknown as NetState;
  const row = (met: number[]) => seatRows(net, view(met), false, 0)[1]!;
  expect(row([])).toMatchObject({ name: 'Alice', faction: null });
  expect(seatLine(row([]), view([]))).toBe('Unknown empire · not connected · 2 orders');
  expect(row([1]).faction).toBe('Switzerland');
  expect(seatLine(row([1]), view([1]))).toBe('Switzerland · not connected · 2 orders');

  const away = (met: number[]) => awayLine(awayPlayers({ client: { kind: 'remote' }, net, views: [view(met)], seat: 0 } as unknown as State), 'until');
  expect(away([])).toBe("Alice is not connected, so a Hard AI plays Alice's empire until they rejoin.");
  expect(away([1])).toBe('Alice is not connected, so a Hard AI plays Switzerland until they rejoin.');
});

function warFixture(extra: Partial<PlayerView> = {}) {
  const warAction = { order: { type: 'DeclareWar', against: 1 }, effective_turn: 9, cost: 0, blocked_reason: null };
  return view([], {
    cities: [city],
    economy: { gold: 0 } as unknown as PlayerView['economy'],
    players: [
      { id: 0, team: 0, faction: 'India', name: 'You', alive: true, vp_sources: [], era: 1, gold: 40, army: 50, cities: 1, science: 5 },
      { id: 1, team: 1, faction: 'Switzerland', name: 'Alice', alive: true, vp_sources: [], era: 1, gold: 250, army: 120, cities: 2, science: 12 },
    ] as unknown as PlayerView['players'],
    standings: [
      { team: 0, members: [0], vp: 0, target: 10, rank: 1 },
      { team: 1, members: [1], vp: 0, target: 10, rank: 1 },
    ] as unknown as PlayerView['standings'],
    diplomacy: { met: [], relations: [{ a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0 }], actions: [warAction], proposals: [], calls: [], queued: [], superseded: [], replies: [] } as unknown as PlayerView['diplomacy'],
    ...extra,
  });
}

it('once War on a stranger is queued, cards, race page and notice all name them (#2805)', async () => {
  const base = warFixture();
  const declare: Order[] = [{ type: 'DeclareWar', against: 1 }];

  // Refused declaration (order error or whole-plan error) does not reveal the empire.
  expect(withDeclaredWars(base, declare, [{ index: 0 }])).toBe(base);
  expect(withDeclaredWars(base, declare, [{ index: -1 }])).toBe(base);

  // Queued declaration names them across city panel, foreign actions, phone city tray, tile card, and phone race page.
  useGame.setState({ seat: 0, views: [base], orders: [declare], errors: [[]] });
  for (const el of [
    <CityPanel city={city} view={base} />,
    <ForeignCityActions city={city} view={base} />,
    <CityLookTray city={city} view={base} />,
    <TileCard view={base} hex={hex} />,
    <RacePage view={base} tab="race" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />,
  ]) {
    const text = await shown(el);
    expect(text).toContain('Switzerland');
    expect(text).not.toMatch(/unknown empire/i);
  }
  const actionsText = await shown(<ForeignCityActions city={city} view={base} />);
  expect(actionsText).toContain('War declared on Switzerland this turn; it starts this turn.');
  expect(actionsText).toContain('Diplomacy with Switzerland');

  // TileCard shows the queued "War declared" badge (not "Peace") on both the tile owner and a foreign unit on neutral land,
  // while preserving the engine's actual Peace treaty timing (no enemy-held tile penalty yet).
  const tileText = await shown(<TileCard view={base} hex={hex} />);
  expect(tileText).toContain('Switzerland');
  expect(tileText).toContain('Alpine Redoubt');
  expect(tileText).toContain('War declared');
  expect(tileText).not.toContain('Peace');

  const neutralHex = { q: 0, r: 0 };
  const withUnit = warFixture({
    tiles: base.tiles.map((t, i) => (i === 0 ? { ...t, owner: null } : i === 1 ? { ...t, owner: 0 } : t)) as PlayerView['tiles'],
    units: [
      { id: 10, owner: 1, kind: 'Scout', pos: neutralHex, military: true, hp: 100, strength: 5, fortify: 0 },
      { id: 11, owner: 1, kind: 'Scout', pos: { q: 1, r: 0 }, military: true, hp: 100, strength: 5, fortify: 0 },
    ] as unknown as PlayerView['units'],
  });
  useGame.setState({ seat: 0, views: [withUnit], orders: [declare], errors: [[]] });
  const unitTileText = await shown(<TileCard view={withUnit} hex={neutralHex} />);
  expect(unitTileText).toContain('Swiss Scout');
  expect(unitTileText).toContain('War declared');
  expect(unitTileText).not.toContain('Peace');
  const ownTileText = await shown(<TileCard view={withUnit} hex={{ q: 1, r: 0 }} />);
  expect(ownTileText).not.toContain('Enemy unit holds the tile');

  // Confirming Declare War on a stranger names them in the confirmation notice too.
  useGame.setState({ seat: 0, views: [base], orders: [[]], errors: [[]], notice: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');
});

it('refused DeclareWar hides empire identity and War declared across desktop and phone cards', async () => {
  const base = warFixture();
  const declare: Order[] = [{ type: 'DeclareWar', against: 1 }];
  const refused: OrderError[] = [{ index: 0, message: 'Cannot declare war right now' }];

  useGame.setState({ seat: 0, views: [base], orders: [declare], errors: [refused] });
  const panelText = await shown(<CityPanel city={city} view={base} />);
  const actionsText = await shown(<ForeignCityActions city={city} view={base} />);
  const trayText = await shown(<CityLookTray city={city} view={base} />);
  const tileText = await shown(<TileCard view={base} hex={hex} />);
  const raceText = await shown(<RacePage view={base} tab="race" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />);

  for (const text of [panelText, actionsText, trayText, tileText, raceText]) {
    expect(text).not.toMatch(NAMES);
    expect(text).not.toContain('War declared');
    expect(text).not.toContain('Diplomacy');
  }
  expect(panelText).toContain('City of an unknown empire');
  expect(actionsText).toContain("You haven't met this empire yet.");
  expect(actionsText).toContain('Declare War…');
  expect(trayText).toContain('Unknown empire');
  expect(trayText).toContain('Declare War…');
  expect(tileText).toContain('Unknown empire');
  expect(tileText).toContain('Thun · Walls');
});

it('refused DeclareWar suppresses local confirmation notice and clears async host notice, while unrelated failed attacks keep it', async () => {
  const base = warFixture();

  // 1. Immediate local validation rejects DeclareWar at index 0 -> no named confirmation notice and cards stay hidden.
  const localClient = {
    kind: 'wasm' as const,
    validate: vi.fn(() => [{ index: 0, message: 'War is blocked' }]),
  } as unknown as State['client'];
  useGame.setState({ client: localClient, humans: [0], seat: 0, views: [base], orders: [[]], errors: [[]], ready: [false], notice: null, error: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice).toBeNull();
  expect(useGame.getState().error).toBe('War is blocked');
  expect(await shown(<ForeignCityActions city={city} view={base} />)).not.toMatch(NAMES);
  expect(await shown(<CityLookTray city={city} view={base} />)).not.toContain('War declared');

  // 2. Unrelated failed attack (at index 1 alongside valid DeclareWar at index 0, or pre-existing at index 0) keeps the confirmation notice.
  (localClient!.validate as ReturnType<typeof vi.fn>).mockReturnValue([{ index: 1, message: 'Attack cannot reach' }]);
  useGame.setState({ orders: [[]], errors: [[]], notice: null, error: null });
  declareWarAndAttack(42, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; the attack goes in this turn');

  (localClient!.validate as ReturnType<typeof vi.fn>).mockReturnValue([{ index: 0, message: 'Old move failed' }]);
  useGame.setState({ orders: [[{ type: 'MoveUnit', unit: 99, to: { q: 0, r: 0 } }]], errors: [[{ index: 0, message: 'Old move failed' }]], notice: null, error: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');

  // 3. Async host validation through real RemoteClient + FakeSocket:
  //    - matching plan rejection clears the stale named notice and reverts cards
  //    - stale reply for an earlier plan does not clear a newer valid declaration
  //    - unrelated failed attack on the matching plan keeps the valid declaration notice intact
  useGame.setState(useGame.getInitialState(), true);
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket {
    constructor(url: string) { super(url); sockets.push(this); }
  });
  const status = { mode: 'server' as const, has_game: true, turn: 9, seats: [], is_local: false };
  useGame.setState({ net: { status, mySeat: null, seats: [], conn: 'closed' } });
  useGame.getState().joinSeat(0, 'Ada');
  const socket = sockets[0]!;
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g2805', orders: [] });
  socket.push({ type: 'view', view: base });

  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Host refused War' }] });
  expect(useGame.getState().notice).toBeNull();
  expect(useGame.getState().error).toBe('Host refused War');
  expect(await shown(<ForeignCityActions city={city} view={base} />)).not.toMatch(NAMES);
  expect(await shown(<CityLookTray city={city} view={base} />)).not.toContain('War declared');

  // Separate failed attack on matching host validation keeps valid declaration notice intact.
  useGame.getState().editOrders(() => []);
  socket.push({ type: 'validation', errors: [] });
  declareWarAndAttack(42, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; the attack goes in this turn');
  socket.push({ type: 'validation', errors: [{ index: 1, message: 'Unit cannot move there' }] });
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; the attack goes in this turn');

  // Stale rejection for an earlier plan does not clear a newer valid declaration notice.
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit: 1 }]);
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Stale error' }] });
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');
  socket.push({ type: 'validation', errors: [{ index: 1, message: 'Host refused War' }] });
  expect(useGame.getState().notice).toBeNull();
});

it('throwing validator (whole-plan index -1 error) grants zero contact and keeps seat colour grey', async () => {
  const base = warFixture();
  const throwingClient = {
    kind: 'wasm' as const,
    validate: () => { throw new Error('validator crashed'); },
  } as unknown as State['client'];

  useGame.setState({ client: throwingClient, humans: [0], seat: 0, views: [base], orders: [[]], errors: [[]], ready: [false], notice: null, error: null });
  expect(playerColor(1)).toBe('#888');
  expect(playerInk(1)).toBe('#888');

  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().errors[0]).toEqual([{ index: -1, message: 'Error: validator crashed' }]);
  expect(useGame.getState().notice).toBeNull();
  expect(playerColor(1)).toBe('#888');
  expect(playerInk(1)).toBe('#888');

  const tileText = await shown(<TileCard view={base} hex={hex} />);
  const panelText = await shown(<CityPanel city={city} view={base} />);
  const actionsText = await shown(<ForeignCityActions city={city} view={base} />);
  const trayText = await shown(<CityLookTray city={city} view={base} />);
  const raceText = await shown(<RacePage view={base} tab="race" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />);

  for (const text of [tileText, panelText, actionsText, trayText, raceText]) {
    expect(text).not.toMatch(NAMES);
    expect(text).not.toContain('War declared');
  }
  expect(tileText).toContain('Unknown empire');
  expect(tileText).toContain('Thun · Walls');
});

function connectFakeOnline(base: PlayerView): FakeSocket {
  useGame.setState(useGame.getInitialState(), true);
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket {
    constructor(url: string) { super(url); sockets.push(this); }
  });
  const status = { mode: 'server' as const, has_game: true, turn: 9, seats: [], is_local: false };
  useGame.setState({ net: { status, mySeat: null, seats: [], conn: 'closed' } });
  useGame.getState().joinSeat(0, 'Ada');
  const socket = sockets[0]!;
  socket.open();
  socket.push({ type: 'welcome', seat: 0, game_id: 'g2805', orders: [] });
  socket.push({ type: 'view', view: base });
  return socket;
}

it('already-open desktop DiplomacyPanel and phone RaceLayer hide an unmet empire on async host rejection (index 0 and -1), while unrelated errors keep access', async () => {
  const base = warFixture();
  for (const rejection of [
    [{ index: 0, message: 'Host refused War' }],
    [{ index: -1, message: 'Whole plan refused' }],
  ]) {
    // Desktop DiplomacyPanel already open before host validation returns.
    const dSocket = connectFakeOnline(base);
    declareWarAndAttack(null, city.pos, 1);
    useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 });
    const dRoot = createRoot(host);
    await act(async () => dRoot.render(<DiplomacyPanel />));
    expect(host.textContent).toContain('Switzerland');

    await act(async () => dSocket.push({ type: 'validation', errors: rejection }));
    expect(host.textContent).not.toMatch(NAMES);
    expect(host.textContent).toContain('1 empire not met yet');
    expect(host.textContent).toContain('No empires met yet');
    await act(async () => dRoot.unmount());
    useGame.getState().leaveOnline();

    // Phone RaceLayer / EmpirePage already open before host validation returns.
    const pSocket = connectFakeOnline(base);
    declareWarAndAttack(null, city.pos, 1);
    useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 });
    const pRoot = createRoot(host);
    await act(async () => pRoot.render(<RaceLayer view={base} />));
    expect(host.querySelector('[data-testid="empire-page"]')).not.toBeNull();
    expect(host.textContent).toContain('Switzerland');
    expect(host.textContent).toContain('250');
    expect(host.textContent).toContain('120');
    expect(host.textContent).toContain('War on Switzerland');

    await act(async () => pSocket.push({ type: 'validation', errors: rejection }));
    expect(host.querySelector('[data-testid="empire-page"]')).toBeNull();
    expect(host.textContent).not.toMatch(NAMES);
    expect(host.textContent).not.toContain('War on Switzerland');
    expect(host.textContent).not.toContain('250');
    expect(host.textContent).not.toContain('120');
    expect(host.textContent).toContain('Unknown empire');
    await act(async () => pRoot.unmount());
    useGame.getState().leaveOnline();
  }

  // Mixed-error case: unrelated order fails at index 1 while DeclareWar at index 0 is valid -> stays open on both.
  const mSocket = connectFakeOnline(base);
  declareWarAndAttack(42, city.pos, 1);
  useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 });
  const mRoot = createRoot(host);
  await act(async () => mRoot.render(<><DiplomacyPanel /><RaceLayer view={base} /></>));
  await act(async () => mSocket.push({ type: 'validation', errors: [{ index: 1, message: 'Attack cannot reach' }] }));
  expect(host.querySelector('[data-testid="diplomacy-takeover"]')?.textContent).toContain('Switzerland');
  expect(host.querySelector('[data-testid="empire-page"]')?.textContent).toContain('Switzerland');
  expect(host.querySelector('[data-testid="empire-page"]')?.textContent).toContain('War on Switzerland');
  await act(async () => mRoot.unmount());
});

it('Declare -> Undo -> Redeclare identical order preserves the second notice and Undo against a stale rejection reply', () => {
  const base = warFixture();
  const socket = connectFakeOnline(base);

  // 1. Declare War -> 2. Undo -> 3. Immediately redeclare the identical order.
  declareWarAndAttack(null, city.pos, 1);
  const firstNotice = useGame.getState().notice;
  expect(firstNotice?.text).toBe('War declared on Switzerland; it starts this turn');
  undoNotice();
  expect(useGame.getState().orders[0]).toEqual([]);
  declareWarAndAttack(null, city.pos, 1);
  const secondNotice = useGame.getState().notice;
  expect(secondNotice?.text).toBe('War declared on Switzerland; it starts this turn');

  // Host replies in send order: [rejection for #1, success for #2, success for #3].
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Stale refusal for first declare' }] });
  expect(useGame.getState().notice).toBe(secondNotice);
  expect(useGame.getState().error).toBeNull();
  expect(useGame.getState().errors[0]).toEqual([]);

  socket.push({ type: 'validation', errors: [] });
  expect(useGame.getState().notice).toBe(secondNotice);

  socket.push({ type: 'validation', errors: [] });
  expect(useGame.getState().notice).toBe(secondNotice);
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().error).toBeNull();

  // Undo on the surviving second notice still works cleanly.
  undoNotice();
  expect(useGame.getState().orders[0]).toEqual([]);
});
