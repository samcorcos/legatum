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
import { RacePage } from './mobile/pages/race/RacePage';
import { seatLine } from './mobile/sheets/TurnExtras';
import { CityLookTray } from './mobile/trays/CityLookTray';
import { seatRows } from './onlineSeats';
import { foundCityBlocker, registerLiveView } from './settlement';
import { useGame, type NetState, type State } from './store';
import type { CityView, Order, PlayerView } from './types';
import { CityPanel } from './ui/CityPanel';
import { ForeignCityActions } from './ui/ForeignCityActions';
import { TileCard } from './ui/TileCard';

const NAMES = /Swiss|Switzerland|Alpine/;
const hex = { q: 1, r: 1 };
const city = { id: 5, owner: 1, name: 'Thun', pos: hex, visible: false, walls: true, walls_level: 1, population: 3 } as unknown as CityView;

const view = (met: number[], over: Partial<PlayerView> = {}) => ({
  me: 0, team: 0, turn: 9, width: 4, height: 4,
  tiles: Array.from({ length: 16 }, () => ({ explored: true, visible: false, terrain: 'Hills', ruin: false, owner: 1 })),
  units: [], cities: [], research: { known: [] }, supply: [],
  players: [{ id: 0, team: 0, faction: 'India', name: 'You', alive: true }, { id: 1, team: 1, faction: 'Switzerland', name: 'Alice', alive: true }],
  diplomacy: { met, relations: [], actions: [], proposals: [] },
  ...over,
}) as unknown as PlayerView;

let host: HTMLElement;
beforeEach(() => { useGame.setState({ seat: 0, orders: [[]] }); vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true); host = document.createElement('div'); document.body.append(host); });
afterEach(() => { document.body.innerHTML = ''; vi.unstubAllGlobals(); });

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
  expect(away([])).toBe("Alice is not connected, so a Hard AI plays Alice's empire until Alice rejoins.");
  expect(away([1])).toBe('Alice is not connected, so a Hard AI plays Switzerland until Alice rejoins.');
});

it('once War on a stranger is queued, cards, race page and notice all name them (#2805)', async () => {
  const warAction = { order: { type: 'DeclareWar', against: 1 }, effective_turn: 9, cost: 0, blocked_reason: null };
  const base = view([], {
    cities: [city],
    economy: { gold: 0 } as unknown as PlayerView['economy'],
    players: [
      { id: 0, team: 0, faction: 'India', name: 'You', alive: true, vp_sources: [], era: 1 },
      { id: 1, team: 1, faction: 'Switzerland', name: 'Alice', alive: true, vp_sources: [], era: 1 },
    ] as unknown as PlayerView['players'],
    standings: [
      { team: 0, members: [0], vp: 0, target: 10, rank: 1 },
      { team: 1, members: [1], vp: 0, target: 10, rank: 1 },
    ] as unknown as PlayerView['standings'],
    diplomacy: { met: [], relations: [{ a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0 }], actions: [warAction], proposals: [] } as unknown as PlayerView['diplomacy'],
  });
  const declare: Order[] = [{ type: 'DeclareWar', against: 1 }];

  // Refused declaration does not reveal the empire.
  expect(withDeclaredWars(base, declare, [{ index: 0 }])).toBe(base);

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

  // Confirming Declare War on a stranger names them in the confirmation notice too.
  useGame.setState({ seat: 0, views: [base], orders: [[]], errors: [[]], notice: null });
  declareWarAndAttack(null, city.pos, 1);
  expect(useGame.getState().notice?.text).toBe('War declared on Switzerland; it starts this turn');
});
