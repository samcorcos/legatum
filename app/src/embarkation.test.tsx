// @vitest-environment happy-dom
import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { canEmbarkCoast, unitTileMoveCost } from './data';
import { previewRoute } from './path';
import { reachTiles } from './map/reach';
import { UnitPanel } from './ui/UnitPanel';
import { useGame } from './store';
import { INACTIVE_OBSERVER } from './observer';
import { FixtureClient } from './test/fixtureEngine';
import { coopVsAiSetup } from './gameSetup';
import { hexAt, tileIndex } from './hex';
import type { Hex, PlayerView, Terrain } from './types';

function makeGridView(
  width: number,
  height: number,
  terrainAt: (c: number, r: number) => Terrain,
  knownTechs: PlayerView['research']['known'],
): PlayerView {
  const client = new FixtureClient();
  void client.newGame(coopVsAiSetup('42', [{ name: 'Host', faction: 'Germany' }], 2));
  const base = client.view(0);
  const tiles = Array.from({ length: width * height }, (_, i) => {
    const h = hexAt(i, width);
    const c = i % width;
    const r = Math.floor(i / width);
    return {
      ...base.tiles[0],
      pos: h,
      terrain: terrainAt(c, r),
      explored: true,
      visible: true,
      owner: null,
      road: 0,
      ruin: false,
      resource: null,
      improvement: null,
    };
  });
  return {
    ...base,
    width,
    height,
    tiles,
    cities: [],
    units: [],
    research: { ...base.research, known: knownTechs },
  };
}

const at = (c: number, r: number, w: number): Hex => hexAt(r * w + c, w);

afterEach(() => {
  cleanup();
});

describe('Coast-only unit embarkation v1 (UI, path, reach, UnitPanel)', () => {
  it('blocks Coast before Currency and unlocks 1-move Coast bypass + reachTiles after Currency', () => {
    const W = 7;
    const H = 5;
    // Column 3 is a Coast channel separating land columns 0..2 from island columns 4..6; row 4 is Ocean.
    const terrainAt = (c: number, r: number): Terrain => {
      if (r === 4) return 'Ocean';
      if (c === 3) return 'Coast';
      return 'Grassland';
    };
    const start = at(2, 2, W);
    const coast = at(3, 2, W);
    const island = at(4, 2, W);
    const ocean = at(2, 4, W);

    const before = makeGridView(W, H, terrainAt, []);
    before.units = [{
      id: 1, owner: before.me, kind: 'Spearman', pos: start, hp: 100,
      moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];

    expect(canEmbarkCoast(before)).toBe(false);
    expect(unitTileMoveCost(before, 'Coast', 0)).toBeNull();
    expect(previewRoute(before, start, island, [], 1).path).toBeNull();
    expect(reachTiles(before, before.units[0]).has(tileIndex(coast, W, H))).toBe(false);

    const after = makeGridView(W, H, terrainAt, ['Sailing']);
    after.units = [{ ...before.units[0] }];

    expect(canEmbarkCoast(after)).toBe(true);
    expect(unitTileMoveCost(after, 'Coast', 0)).toBe(1);
    expect(unitTileMoveCost(after, 'Ocean', 0)).toBeNull();
    expect(previewRoute(after, start, island, [], 1).path).toEqual([coast, island]);
    expect(previewRoute(after, start, ocean, [], 1).path).toBeNull();
    const reach = reachTiles(after, after.units[0]);
    expect(reach.has(tileIndex(coast, W, H))).toBe(true);
    expect(reach.has(tileIndex(island, W, H))).toBe(true);
    expect(reach.has(tileIndex(ocean, W, H))).toBe(false);
  });

  it('prefers land over Coast on equal-cost routes (mirrors core path::STEP_SCALE)', () => {
    const W = 6;
    const H = 6;
    const start = at(2, 2, W);
    const dest = at(3, 3, W);
    // Two common neighbors between (2,2) and (3,3): put Coast on the lower-sorted hex so hex order alone would pick Coast.
    const candidates = [at(2, 3, W), at(3, 2, W)].sort((a, b) => a.q - b.q || a.r - b.r);
    const coastHex = candidates[0];
    const landHex = candidates[1];

    const view = makeGridView(W, H, (c, r) => {
      const h = at(c, r, W);
      if (h.q === start.q && h.r === start.r) return 'Grassland';
      if (h.q === dest.q && h.r === dest.r) return 'Grassland';
      if (h.q === coastHex.q && h.r === coastHex.r) return 'Coast';
      if (h.q === landHex.q && h.r === landHex.r) return 'Grassland';
      return 'Mountains';
    }, ['Sailing']);
    view.units = [{
      id: 1, owner: view.me, kind: 'Spearman', pos: start, hp: 100,
      moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];

    const route = previewRoute(view, start, dest, [], 1).path;
    expect(route).toEqual([landHex, dest]);
  });

  it('suppresses Fortify affordance and shows Sleep + embarked note for a military unit on Coast', () => {
    const W = 5;
    const H = 5;
    const coastPos = at(2, 2, W);
    const view = makeGridView(W, H, (c, r) => (c === 2 && r === 2 ? 'Coast' : 'Grassland'), ['Sailing']);
    view.units = [{
      id: 7, owner: view.me, kind: 'Spearman', pos: coastPos, hp: 100,
      moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];
    useGame.setState({
      screen: 'game',
      observer: INACTIVE_OBSERVER,
      views: [view],
      seat: 0,
      orders: [[]],
      errors: [[]],
      ready: [false],
      selection: { kind: 'unit', id: 7 },
    });

    const { container, getByTestId } = render(<UnitPanel unit={view.units[0]} view={view} />);
    const buttons = [...container.querySelectorAll('button')].map((b) => b.textContent?.trim() ?? '');
    expect(buttons.some((t) => t.startsWith('Fortify'))).toBe(false);
    expect(buttons.some((t) => t.startsWith('Sleep'))).toBe(true);
    expect(getByTestId('embarked-note').textContent).toContain('Embarked on Coast');
  });

  it('charges 1 move to disembark onto rough land and for Egyptian Chariot Archers', async () => {
    const W = 6;
    const H = 6;
    const coast = at(2, 2, W);
    const hills = at(3, 2, W);
    const beyond = at(4, 2, W);
    const view = makeGridView(W, H, (c, r) => {
      if (c === 2 && r === 2) return 'Coast';
      if (c === 3 && r === 2) return 'Hills';
      return 'Grassland';
    }, ['Sailing']);
    view.players[0].faction = 'Egypt';
    view.units = [{
      id: 1, owner: view.me, kind: 'Archer', pos: coast, hp: 100,
      moves_left: 3, max_moves: 3, strength: 15, ranged: 18, range: 2,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];

    const reach = reachTiles(view, view.units[0]);
    expect(reach.has(tileIndex(hills, W, H))).toBe(true);
    expect(reach.has(tileIndex(beyond, W, H))).toBe(true);
    const { planTurns } = await import('./path');
    const preview = previewRoute(view, coast, beyond, [], 1);
    expect(preview.path).toEqual([hills, beyond]);
    expect(planTurns(view, preview.path!, coast, 3, undefined, view.units[0]).at(-1)?.turn).toBe(1);
  });

  it('prefers land whenever both routes arrive in the same number of turns', () => {
    const W = 6;
    const H = 6;
    const start = at(2, 2, W);
    const dest = at(3, 3, W);
    const candidates = [at(2, 3, W), at(3, 2, W)].sort((a, b) => a.q - b.q || a.r - b.r);
    const coastHex = candidates[0];
    const hillsHex = candidates[1];

    const view = makeGridView(W, H, (c, r) => {
      const h = at(c, r, W);
      if (h.q === start.q && h.r === start.r) return 'Grassland';
      if (h.q === dest.q && h.r === dest.r) return 'Grassland';
      if (h.q === coastHex.q && h.r === coastHex.r) return 'Coast';
      if (h.q === hillsHex.q && h.r === hillsHex.r) return 'Hills';
      return 'Mountains';
    }, ['Sailing']);

    // 3-move Scout: 3 MP via Hills = 1 turn, 2 MP via Coast = 1 turn -> prefers Hills land route.
    view.units = [{
      id: 1, owner: view.me, kind: 'Scout', pos: start, hp: 100,
      moves_left: 3, max_moves: 3, strength: 10, ranged: 0, range: 0,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];
    expect(previewRoute(view, start, dest, [], 1).path).toEqual([hillsHex, dest]);

    // 2-move Spearman: 3 MP via Hills = 2 turns, 2 MP via Coast = 1 turn -> embarks onto Coast.
    view.units[0] = { ...view.units[0], kind: 'Spearman', moves_left: 2, max_moves: 2 };
    expect(previewRoute(view, start, dest, [], 1).path).toEqual([coastHex, dest]);
  });

  it('projects Coast approach threats in route-risk overlay for visibly embarked enemies only', async () => {
    const { enemyReach } = await import('./enemyReach');
    const W = 6;
    const H = 6;
    const enemyCoast = at(1, 2, W);
    const myShore = at(3, 2, W);
    const view = makeGridView(W, H, (c, r) => {
      if (r === 2 && (c === 1 || c === 2)) return 'Coast';
      return 'Grassland';
    }, []);
    view.players.push({
      id: 1, name: 'Foe', faction: 'India', team: 1, alive: true, ai: true,
      vp: 0, cities: 1, units: 1, techs: 0, gold_tier: 'Modest', era: 'Ancient',
      score: 10, eliminated_turn: null,
    } as unknown as PlayerView['players'][number]);
    view.diplomacy = { relations: [{ a: 0, b: 1, state: 'War', since: 1 }], offers: [], deals: [], pact: null } as unknown as PlayerView['diplomacy'];

    // Visibly embarked enemy (2 moves) on (1,2) Coast can step to (2,2) Coast and strike (3,2) shore.
    view.units = [{
      id: 9, owner: 1, kind: 'Spearman', pos: enemyCoast, hp: 100,
      moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
      military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
    }];
    expect(enemyReach(view).threatened(myShore, 1, true)).toBe(true);

    // Non-embarked enemy on land (0,2) must NOT project through Coast (no hidden research leak).
    view.units[0] = { ...view.units[0], pos: at(0, 2, W), max_moves: 3, moves_left: 3 };
    expect(enemyReach(view).threatened(myShore, 1, true)).toBe(false);
  });

  it('treats an earlier friend disembarking onto rough land as transit (not persistent stop) in previewRoute', () => {
    const W = 6;
    const H = 6;
    const friendCoast = at(1, 2, W);
    const roughLanding = at(2, 2, W);
    const beyond = at(3, 2, W);
    const followerStart = at(1, 1, W);
    const followerDest = at(2, 3, W);
    const view = makeGridView(W, H, (c, r) => {
      if (c === 1 && r === 2) return 'Coast';
      if (c === 2 && r === 2) return 'Hills';
      if (c === 3 && r === 2) return 'Grassland';
      if ((c === 1 && r === 1) || (c === 2 && r === 3)) return 'Grassland';
      return 'Mountains';
    }, ['Sailing']);
    // Earlier friend (id 1, 2 moves) disembarks from Coast (1,2) -> Hills (2,2) (1 move!) -> Grassland (3,2) (1 move),
    // so it passes through Hills (2,2) in transit rather than stopping there.
    view.units = [
      {
        id: 1, owner: view.me, kind: 'Spearman', pos: friendCoast, hp: 100,
        moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
        military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
      },
      {
        id: 2, owner: view.me, kind: 'Spearman', pos: followerStart, hp: 100,
        moves_left: 2, max_moves: 2, strength: 20, ranged: 0, range: 0,
        military: true, fortify: 0, level: 0, goto: null, upgrade_cost: null,
      },
    ];
    const orders = [{ type: 'MoveUnit' as const, unit: 1, to: beyond }];
    const preview = previewRoute(view, followerStart, followerDest, orders, 2);
    expect(preview.path).toEqual([roughLanding, followerDest]);
    expect(preview.risk?.reserved).toBe(true);
    expect(preview.risk?.persistent).toBeUndefined();
  });

  it('borderSteps uses Sailing (not Currency) for Coast egress out of closed foreign territory', async () => {
    const { borderSteps } = await import('./diplomacy');
    const W = 5, H = 5;
    const trapped = at(0, 2, W);
    const stepTowardCoast = at(1, 2, W);
    const coastExit = at(2, 2, W);
    const build = (known: ('Currency' | 'Sailing')[]) => {
      const view = makeGridView(W, H, (c, r) => (c === 2 && r === 2 ? 'Coast' : 'Grassland'), known);
      // Mark all land tiles owned by rival (player 1, closed Peace borders); Coast at (2,2) is the only open exit.
      view.tiles.forEach((t, i) => {
        if (i !== tileIndex(coastExit, W, H)) t.owner = 1;
      });
      view.diplomacy = { relations: [{ a: 0, b: 1, state: 'Peace', since: 1, open_borders: false }] } as never;
      return view;
    };
    const withCurrencyOnly = build(['Currency']);
    const stepCurrency = borderSteps(withCurrencyOnly, 'Spearman', trapped);
    expect(stepCurrency(trapped, stepTowardCoast)).toBe(false);

    const withSailingOnly = build(['Sailing']);
    const stepSailing = borderSteps(withSailingOnly, 'Spearman', trapped);
    expect(stepSailing(trapped, stepTowardCoast)).toBe(true);
  });
});
