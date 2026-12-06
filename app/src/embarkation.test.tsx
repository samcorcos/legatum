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

    const after = makeGridView(W, H, terrainAt, ['Currency']);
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
    }, ['Currency']);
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
    const view = makeGridView(W, H, (c, r) => (c === 2 && r === 2 ? 'Coast' : 'Grassland'), ['Currency']);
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
});
