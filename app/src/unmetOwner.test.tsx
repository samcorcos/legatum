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
  units: [], cities: [], research: { known: [], available: [] }, stockpiles: [],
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

it('the tile card names neither side of an occupied city you have not met, until the game ends (#4663)', async () => {
  const card = (occupied: Partial<CityView>, over: Partial<PlayerView> = {}) => <TileCard view={view([], { cities: [{ ...city, ...occupied }], ...over })} hex={hex} />;
  const holder = await shown(card({ occupied_from: 0 }));
  expect(holder).toContain('Thun: occupied by an unknown empire, belongs to you');
  expect(holder).not.toMatch(NAMES);
  const mine = view([]).tiles.map((t) => ({ ...t, owner: 0 })), legal = { owner: 0, occupied_from: 1 };
  const owner = await shown(card(legal, { tiles: mine }));
  expect(owner).toContain('Thun: occupied by you, belongs to an unknown empire');
  expect(owner).not.toMatch(NAMES);
  // A War you queue on it is no contact.
  useGame.setState({ orders: [[{ type: 'DeclareWar', against: 1 }]] });
  const queued = await shown(card({ occupied_from: 0 }));
  expect(queued).toContain('War queued');
  expect(queued).not.toMatch(NAMES);
  useGame.setState({ orders: [[]] });
  // Its Walls, city fire and original capital are named too, not only its owner.
  const over = await shown(card({ occupied_from: 0, visible: true, original_capital: true, original_capital_of: 1, walls_hp: 100, walls_max_hp: 100, hp: 100, max_hp: 100, strength: 9 } as Partial<CityView>, { finished: true } as Partial<PlayerView>));
  expect(over).toContain('Thun: occupied by Switzerland, belongs to you');
  expect(over).toContain("Switzerland's original capital");
  expect(over).toContain('Alpine Redoubt');
  expect(over).not.toMatch(/unknown empire|Walls: fires/i);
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
    if ('resource' in tile && tile.resource === 'Wheat') expect(unmet).toContain('In an unknown empire’s territory');
    expect(unmet).toContain('Rival Scout');
    expect(unmet).not.toMatch(NAMES);
    const met = await shown(at(tile, [1]));
    expect(met).toContain('Swiss Scout');
    if ('resource' in tile && tile.resource === 'Wheat') expect(met).toContain('In Switzerland’s territory');
    expect(met).not.toMatch(/unknown empire/i);
  }
});

it('watching through one empire\'s eyes, a resource names its owner only once that empire has met it (#4553)', async () => {
  act(() => useGame.setState((st) => ({ observer: { ...st.observer, active: true, perspective: 0 } })));
  const iron = (met: number[]) => { const v = view(met); return { ...v, tiles: v.tiles.map((t) => ({ ...t, resource: 'Iron' })) } as unknown as PlayerView; };
  const unmet = await shown(<TileCard view={iron([])} hex={hex} />);
  expect(unmet).toContain("An unknown empire holds this deposit.");
  expect(unmet).not.toMatch(NAMES);
  expect(await shown(<TileCard view={iron([1])} hex={hex} />)).toContain('Switzerland holds this deposit.');
});

it('the city card names the owner only once you have met it', async () => {
  const card = (v: PlayerView) => <ForeignCityActions city={city} view={v} />;
  const unmet = await shown(card(view([])));
  expect(unmet).toContain("You haven't met this empire yet");
  expect(unmet).not.toMatch(NAMES);
  expect(unmet).not.toMatch(/Peace|Diplomacy/);
  const met = await shown(card(view([1])));
  expect(met).toMatch(NAMES);
  expect(met).toMatch(/Diplomacy/);
});

it('the cards say nothing of the Walls of Constantinople, the Colonia or the tomb until you meet their empire (#2805)', async () => {
  const breached = { ...city, visible: true, hp: 200, max_hp: 200, strength: 10, walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0, constantinople_walls: true } as unknown as CityView;
  const goal = [{ of: 1, holder: 1, city: 5, at: hex, name: 'Thun' }];
  const cards = async (met: number[]) => {
    const v = view(met, { cities: [breached], colonias: goal, tomb_sites: goal });
    return `${await shown(<TileCard view={v} hex={hex} />)} ${await shown(<CityPanel city={breached} view={v} />)}`;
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
    return `${await shown(<TileCard view={v} hex={hex} />)} ${await shown(<CityPanel city={c} view={v} />)} bounty ${captureBounty(v, c)}`;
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
    return foundCityBlocker(v, hex);
  };
  expect(refusal([])).toMatch(/^This tile belongs to an unknown empire: /);
  expect(refusal([1])).toMatch(/^This tile belongs to Switzerland: /);
  const mark = { founder: 1, own: false, teammate: false, scored: null } as unknown as CapitalMark;
  expect(capitalLine(view([]), mark)).toBe("An unknown empire's original capital. It scores 1 VP once it is yours.");
  expect(capitalLine(view([1]), mark)).toBe("Switzerland's original capital. Keep it at Peace to score 1 VP.");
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
  expect(row([1]).faction).toBe('Switzerland');

  const away = (met: number[]) => awayLine(awayPlayers({ client: { kind: 'remote' }, net, views: [view(met)], seat: 0 } as unknown as State), 'until');
  expect(away([])).toBe("Alice is not connected, so the AI plays Alice's empire until they rejoin.");
  expect(away([1])).toBe('Alice is not connected, so the AI plays Switzerland until they rejoin.');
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

it('War queued on a stranger marks the cards and names nobody, until the War begins (#4553)', async () => {
  const prize = { ...city, greece_captive_tech: true } as CityView;
  const base = warFixture({ cities: [prize] });
  const declare: Order[] = [{ type: 'DeclareWar', against: 1 }];
  const cards = (v: PlayerView) => [<CityPanel key="p" city={prize} view={v} />, <ForeignCityActions key="a" city={prize} view={v} />, <TileCard key="t" view={v} hex={hex} />];

  // Refused declaration (order error or whole-plan error) does not count at all.
  expect(withDeclaredWars(base, declare, [{ index: 0 }])).toBe(base);
  expect(withDeclaredWars(base, declare, [{ index: -1 }])).toBe(base);

  useGame.setState({ seat: 0, views: [base], orders: [declare], errors: [[]] });
  expect(playerColor(1)).toBe('#888');
  for (const el of cards(base)) {
    const text = await shown(el);
    expect(text).not.toMatch(NAMES);
    expect(text).toMatch(/unknown empire/i);
    expect(text).toContain('War queued');
    expect(text).not.toMatch(/Diplomacy|Peace|free technology/);
  }
  const actionsText = await shown(<ForeignCityActions city={prize} view={base} />);
  expect(actionsText).toContain('War declared on an unknown empire this turn; it starts this turn.');
  expect(actionsText).not.toContain('Declare War…');

  // Cancelled, the marks go and nothing was learned.
  useGame.setState({ orders: [[]] });
  for (const el of cards(base)) {
    const text = await shown(el);
    expect(text).not.toMatch(NAMES);
    expect(text).not.toContain('War queued');
  }

  // The War itself, or meeting them, names them and says what the city is worth.
  const war = { ...base, diplomacy: { ...base.diplomacy, relations: base.diplomacy.relations.map((r) => ({ ...r, state: 'War' as const })) } };
  const met = { ...base, diplomacy: { ...base.diplomacy, met: [1] } };
  for (const known of [war, met]) {
    useGame.setState({ views: [known], orders: [[]] });
    for (const el of cards(known)) {
      const text = await shown(el);
      expect(text).toContain('Switzerland');
      expect(text).toContain('Capture it: +1 free technology');
    }
  }

  // A stranger's unit on neutral land stays a "Rival" one.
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
  expect(unitTileText).toContain('Rival Scout · War queued');
  expect(unitTileText).not.toMatch(NAMES);
  // Refused or cancelled, the mark goes.
  for (const plan of [{ orders: [declare], errors: [[{ index: 0, message: 'No' }]] }, { orders: [[]], errors: [[]] }]) {
    useGame.setState(plan);
    const text = await shown(<TileCard view={withUnit} hex={neutralHex} />);
    expect(text).toContain('Rival Scout');
    expect(text).not.toMatch(/War queued|Peace|Swiss|Switzerland/);
  }
  useGame.setState({ orders: [declare], errors: [[]] });
  // The treaty is still Peace this turn: no enemy-held tile penalty yet.
  expect(await shown(<TileCard view={withUnit} hex={{ q: 1, r: 0 }} />)).not.toContain('Enemy unit holds the tile');

  // Confirming the declaration names nobody in its notice either.
  useGame.setState({ seat: 0, views: [base], orders: [[]], errors: [[]], notice: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; it starts this turn');
});

it('War queued on an empire you know still names it on the cards', async () => {
  const known = warFixture();
  known.diplomacy.met = [1];
  useGame.setState({ seat: 0, views: [known], orders: [[{ type: 'DeclareWar', against: 1 }]], errors: [[]] });
  expect(await shown(<ForeignCityActions city={city} view={known} />)).toContain('War declared on Switzerland this turn; it starts this turn.');
  expect(await shown(<TileCard view={known} hex={hex} />)).toContain('War declared');
});

it('the landmarks of a stranger show once War on it is queued, without its name (#2805)', async () => {
  const breached = { ...city, visible: true, hp: 200, max_hp: 200, strength: 10, walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0, constantinople_walls: true } as unknown as CityView;
  const v = warFixture({ cities: [breached], royal_tombs: [{ of: 1, holder: 1, city: 5, at: hex, name: 'Thun' }] });
  const text = async () => `${await shown(<TileCard view={v} hex={hex} />)} ${await shown(<CityPanel city={breached} view={v} />)}`;
  useGame.setState({ seat: 0, views: [v], orders: [[]], errors: [[]] });
  expect(await text()).not.toMatch(/Constantinople|Breached|Royal Tomb/);
  useGame.setState({ orders: [[{ type: 'DeclareWar', against: 1 }]] });
  const queued = await text();
  for (const words of ['Walls of Constantinople', 'Breached', "An unknown empire's Royal Tomb"]) expect(queued).toContain(words);
  expect(queued).not.toMatch(NAMES);
});

it('refused DeclareWar hides empire identity and War declared across the cards', async () => {
  const base = warFixture();
  const declare: Order[] = [{ type: 'DeclareWar', against: 1 }];
  const refused: OrderError[] = [{ index: 0, message: 'Cannot declare war right now' }];

  useGame.setState({ seat: 0, views: [base], orders: [declare], errors: [refused] });
  const panelText = await shown(<CityPanel city={city} view={base} />);
  const actionsText = await shown(<ForeignCityActions city={city} view={base} />);
  const tileText = await shown(<TileCard view={base} hex={hex} />);

  for (const text of [panelText, actionsText, tileText]) {
    expect(text).not.toMatch(NAMES);
    expect(text).not.toContain('War declared');
    expect(text).not.toContain('Diplomacy');
  }
  expect(panelText).toContain('City of an unknown empire');
  expect(actionsText).toContain("You haven't met this empire yet.");
  expect(actionsText).toContain('Declare War…');
  expect(tileText).toContain('Unknown empire');
  expect(tileText).toContain('Thun · Walls');
});

it('refused DeclareWar suppresses local confirmation notice and clears async host notice, while unrelated failed attacks keep it', async () => {
  const base = warFixture({ cities: [{ ...city, walls: false, walls_level: 0, hp: 200 }], units: [{ id: 42, owner: 0, kind: 'Spearman', military: true, pos: { q: 0, r: 1 }, max_moves: 2 }] as PlayerView['units'] });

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

  // 2. Unrelated failed attack (at index 1 alongside valid DeclareWar at index 0, or pre-existing at index 0) keeps the confirmation notice.
  (localClient!.validate as ReturnType<typeof vi.fn>).mockReturnValue([{ index: 1, message: 'Attack cannot reach' }]);
  useGame.setState({ orders: [[]], errors: [[]], notice: null, error: null });
  declareWarAndAttack(42, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; the attack goes in this turn');

  (localClient!.validate as ReturnType<typeof vi.fn>).mockReturnValue([{ index: 0, message: 'Old move failed' }]);
  useGame.setState({ orders: [[{ type: 'MoveUnit', unit: 99, to: { q: 0, r: 0 } }]], errors: [[{ index: 0, message: 'Old move failed' }]], notice: null, error: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; it starts this turn');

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
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; it starts this turn');
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Host refused War' }] });
  expect(useGame.getState().notice).toBeNull();
  expect(useGame.getState().error).toBe('Host refused War');
  expect(await shown(<ForeignCityActions city={city} view={base} />)).not.toMatch(NAMES);

  // Separate failed attack on matching host validation keeps valid declaration notice intact.
  useGame.getState().editOrders(() => []);
  socket.push({ type: 'validation', errors: [] });
  declareWarAndAttack(42, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; the attack goes in this turn');
  socket.push({ type: 'validation', errors: [{ index: 1, message: 'Unit cannot move there' }] });
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; the attack goes in this turn');

  // Stale rejection for an earlier plan does not clear a newer valid declaration notice.
  useGame.getState().editOrders(() => [{ type: 'SleepUnit', unit: 1 }]);
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; it starts this turn');
  socket.push({ type: 'validation', errors: [{ index: 0, message: 'Stale error' }] });
  expect(useGame.getState().notice?.text).toBe('War declared on an unknown empire; it starts this turn');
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

  for (const text of [tileText, panelText, actionsText]) {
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

it('the DiplomacyPanel hides an unmet empire while War on it is queued, and after a host rejection (#4553)', async () => {
  const base = warFixture();
  for (const rejection of [
    [{ index: 0, message: 'Host refused War' }],
    [{ index: -1, message: 'Whole plan refused' }],
  ]) {
    // DiplomacyPanel already open before host validation returns.
    const dSocket = connectFakeOnline(base);
    declareWarAndAttack(null, city.pos, 1);
    useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 });
    const dRoot = createRoot(host);
    await act(async () => dRoot.render(<DiplomacyPanel />));
    expect(host.textContent).not.toMatch(NAMES);
    expect(host.textContent).toContain('1 empire not met yet');

    await act(async () => dSocket.push({ type: 'validation', errors: rejection }));
    expect(host.textContent).not.toMatch(NAMES);
    expect(host.textContent).toContain('1 empire not met yet');
    expect(host.textContent).toContain('No empires met yet');
    await act(async () => dRoot.unmount());
    useGame.getState().leaveOnline();
  }

  // An unrelated order fails at index 1 while DeclareWar at index 0 is valid: still nobody is named.
  const mSocket = connectFakeOnline(base);
  declareWarAndAttack(42, city.pos, 1);
  useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 });
  const mRoot = createRoot(host);
  await act(async () => mRoot.render(<DiplomacyPanel />));
  await act(async () => mSocket.push({ type: 'validation', errors: [{ index: 1, message: 'Attack cannot reach' }] }));
  expect(host.querySelector('[data-testid="diplomacy-takeover"]')).not.toBeNull();
  expect(host.textContent).not.toMatch(NAMES);
  await act(async () => mRoot.unmount());
});

it('Declare -> Undo -> Redeclare identical order preserves the second notice and Undo against a stale rejection reply', () => {
  const base = warFixture();
  const socket = connectFakeOnline(base);

  // 1. Declare War -> 2. Undo -> 3. Immediately redeclare the identical order.
  declareWarAndAttack(null, city.pos, 1);
  const firstNotice = useGame.getState().notice;
  expect(firstNotice?.text).toBe('War declared on an unknown empire; it starts this turn');
  undoNotice();
  expect(useGame.getState().orders[0]).toEqual([]);
  declareWarAndAttack(null, city.pos, 1);
  const secondNotice = useGame.getState().notice;
  expect(secondNotice?.text).toBe('War declared on an unknown empire; it starts this turn');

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
