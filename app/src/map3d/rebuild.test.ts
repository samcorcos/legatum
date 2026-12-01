import { describe, expect, it } from 'vitest';
import type { PlayerView } from '../types';
import { buildField, gridFor, refreshFog, ROW, tileAt, tileX, tileZ, worldFrom, worldFromArrays } from './world';
import { refreshFogTiles } from './incrementalFog';
import { TerrainLookup } from './terrainLookup';
import { refreshTerrainTiles } from './incrementalTerrain';
import { terrainNormals, refreshTerrainNormals } from './terrainNormals';
import { sculptRelief } from './flora';
import { refreshReliefTiles } from './incrementalRelief';

describe('3D rebuild maths', () => {
  it('rebuilds the same field from transferred fogged tile arrays', () => {
    const w = 9, h = 7;
    const terrains = ['Mountains', 'Hills', 'Forest', 'Ocean', 'Grassland'];
    const tiles = Array.from({ length: w * h }, (_, i) => ({ explored: i % 6 !== 0, visible: i % 4 === 0, terrain: terrains[i % terrains.length], owner: null }));
    const world = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    const transferred = worldFromArrays(w, h, world.cls.slice(), world.fog.slice());
    expect(buildField(transferred)).toEqual(buildField(world));
  });

  it('keeps the same nearest tile as the previous nine-candidate search', () => {
    const w = 48, h = 32;
    const lookup = new TerrainLookup(w, h);
    const oldTileAt = (x: number, z: number) => {
      const r0 = Math.round(z / ROW);
      let best = 0, bd = Infinity;
      for (let dr = -1; dr <= 1; dr++) {
        const r = Math.min(h - 1, Math.max(0, r0 + dr));
        const c0 = Math.round(x - 0.5 * (r & 1));
        for (let dc = -1; dc <= 1; dc++) {
          const c = Math.min(w - 1, Math.max(0, c0 + dc));
          const i = r * w + c, dx = tileX(i, w) - x, dz = tileZ(i, w) - z, d = dx * dx + dz * dz;
          if (d < bd) { bd = d; best = i; }
        }
      }
      return best;
    };
    for (let zi = 0; zi < 400; zi++) for (let xi = 0; xi < 700; xi++) {
      const x = -0.6 + xi * 0.07, z = -0.6 + zi * 0.07;
      expect(tileAt(x, z, w, h)).toBe(oldTileAt(x, z));
      expect(lookup.nearest(x, z)).toBe(oldTileAt(x, z));
    }
  });

  it('matches a full fog refresh when one tile changes visibility', () => {
    const w = 8, h = 6;
    const tiles = Array.from({ length: w * h }, (_, i) => ({ explored: true, visible: i % 3 === 0, terrain: i % 9 === 0 ? 'Hills' : 'Grassland', owner: null }));
    const view = { width: w, height: h, tiles } as unknown as PlayerView;
    const wd = worldFrom(view);
    const original = buildField(wd, gridFor(wd));
    const expected = buildField(wd, gridFor(wd));
    wd.fog[20] = wd.fog[20] === 1 ? 2 : 1;
    refreshFog(wd, expected);
    const dirty = refreshFogTiles(wd, original, [20]);
    expect(dirty.length).toBeGreaterThan(0);
    expect(original.fog).toEqual(expected.fog);
  });

  it('matches a full field and normal rebuild when a mountain is revealed', () => {
    const w = 8, h = 6;
    const tiles = Array.from({ length: w * h }, (_, i) => ({ explored: i !== 20, visible: i % 3 === 0, terrain: i === 20 ? null : 'Grassland', owner: null }));
    const before = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    const field = buildField(before);
    const normals = terrainNormals(field.pos, field.grid.nx, field.grid.nz);
    tiles[20] = { explored: true, visible: true, terrain: 'Mountains', owner: null };
    const after = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    const expected = buildField(after);
    const dirty = refreshTerrainTiles(after, field, [20]);
    refreshFogTiles(after, field, [20]);
    refreshTerrainNormals(field.pos, normals, field.grid.nx, field.grid.nz, dirty);
    expect(field.pos).toEqual(expected.pos);
    expect(field.col).toEqual(expected.col);
    expect(field.fog).toEqual(expected.fog);
    expect(field.height).toEqual(expected.height);
    expect(normals).toEqual(terrainNormals(expected.pos, expected.grid.nx, expected.grid.nz));
  });

  it('keeps connected ridges identical after a one-tile reveal', () => {
    const w = 8, h = 6;
    const tiles = Array.from({ length: w * h }, (_, i) => ({ explored: i !== 20, visible: i !== 20, terrain: i === 20 || i === 21 ? 'Mountains' : 'Grassland', owner: null }));
    const before = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    const base = buildField(before), field = { ...base, pos: base.pos.slice(), col: base.col.slice(), height: base.height.slice() };
    sculptRelief(before, field);
    tiles[20] = { explored: true, visible: true, terrain: 'Mountains', owner: null };
    const after = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    refreshTerrainTiles(after, base, [20]);
    refreshReliefTiles(after, base, field, [20]);
    const expected = buildField(after);
    sculptRelief(after, expected);
    expect(field.pos).toEqual(expected.pos);
    expect(field.col).toEqual(expected.col);
    expect(field.height).toEqual(expected.height);
  });

  it('invalidates static 3D layers on pillage and repair transitions', async () => {
    const { viewDelta } = await import('./rebuildDelta');
    const w = 6, h = 6;
    const mkView = (pillaged: boolean) => ({
      width: w,
      height: h,
      cities: [],
      players: [],
      tiles: Array.from({ length: w * h }, (_, i) => ({
        explored: true,
        visible: true,
        terrain: 'Plains',
        owner: i === 10 ? 0 : null,
        road: 0,
        improvement: i === 10 ? { kind: 'Farm', pillaged } : null,
      })),
    }) as unknown as PlayerView;
    const intact = mkView(false);
    const pillaged = mkView(true);
    const wdIntact = worldFrom(intact);
    const wdPillaged = worldFrom(pillaged);
    expect(viewDelta(intact, intact, wdIntact, wdIntact).staticChanged).toBe(false);
    expect(viewDelta(intact, pillaged, wdIntact, wdPillaged).staticChanged).toBe(true);
    expect(viewDelta(pillaged, intact, wdPillaged, wdIntact).staticChanged).toBe(true);
  });

  it('darkens pillaged improvements and adds a charred mark in 3D cityKit', async () => {
    const THREE = await import('three');
    const { buildCityKit } = await import('./cityKit');
    const w = 6, h = 6;
    const mkView = (pillaged: boolean) => ({
      width: w,
      height: h,
      cities: [],
      players: [],
      tiles: Array.from({ length: w * h }, (_, i) => ({
        explored: true,
        visible: true,
        terrain: 'Plains',
        owner: i === 10 ? 0 : null,
        road: 0,
        improvement: i === 10 ? { kind: 'Farm', pillaged } : null,
      })),
    }) as unknown as PlayerView;
    const intact = mkView(false);
    const pillaged = mkView(true);
    const intactMeshes = buildCityKit(intact, worldFrom(intact), () => 0);
    const pillagedMeshes = buildCityKit(pillaged, worldFrom(pillaged), () => 0);
    expect(intactMeshes.some((m) => m.name === 'pillaged-mark')).toBe(false);
    expect(pillagedMeshes.some((m) => m.name === 'pillaged-mark')).toBe(true);
    const intactFarm = intactMeshes[0] as InstanceType<typeof THREE.InstancedMesh>;
    const pillagedFarm = pillagedMeshes.find((m) => m.name !== 'pillaged-mark') as InstanceType<typeof THREE.InstancedMesh>;
    expect(intactFarm.instanceColor!.getX(0)).toBeGreaterThan(0.9);
    expect(pillagedFarm.instanceColor!.getX(0)).toBeLessThan(0.5);
  });

  it('produces identical geometry from split makeGrid/makeBorders and makeEdges', async () => {
    const { makeBorders, makeEdges, makeGrid } = await import('./staticEdges');
    const w = 10, h = 8;
    const terrains = ['Grassland', 'Plains', 'Hills', 'Forest', 'Ocean'];
    const tiles = Array.from({ length: w * h }, (_, i) => ({
      explored: i % 5 !== 0,
      visible: i % 3 === 0,
      terrain: i % 5 !== 0 ? terrains[i % terrains.length] : null,
      owner: i % 5 !== 0 && i >= 12 && i <= 45 ? (i % 2) : null,
    }));
    const wd = worldFrom({ width: w, height: h, tiles } as unknown as PlayerView);
    const height = (x: number, z: number) => Math.sin(x) * 0.1 + Math.cos(z) * 0.1;
    const combined = makeEdges(wd, height);
    const gridOnly = makeGrid(wd, height);
    const bordersOnly = makeBorders(wd, height);

    expect(Array.from(gridOnly.geometry.getAttribute('position').array)).toEqual(
      Array.from(combined.grid.geometry.getAttribute('position').array),
    );
    expect(Array.from(bordersOnly.geometry.getAttribute('position').array)).toEqual(
      Array.from(combined.borders.geometry.getAttribute('position').array),
    );
    expect(Array.from(bordersOnly.geometry.getAttribute('color').array)).toEqual(
      Array.from(combined.borders.geometry.getAttribute('color').array),
    );
  });

  it('produces identical meshes from split buildSettlementKit/buildImprovementKit and buildCityKit', async () => {
    const THREE = await import('three');
    const { buildCityKit, buildImprovementKit, buildSettlementKit } = await import('./cityKit');
    const { fromOffset } = await import('../hex');
    const w = 10, h = 8;
    const tiles = Array.from({ length: w * h }, (_, i) => ({
      explored: true,
      visible: i % 2 === 0,
      terrain: 'Grassland',
      owner: i >= 10 && i <= 50 ? 0 : null,
      road: 0,
      improvement: i === 15 ? { kind: 'Farm', pillaged: false }
        : i === 25 ? { kind: 'Pasture', pillaged: true }
        : i === 35 ? { kind: 'Mine', pillaged: false }
        : null,
    }));
    const view = {
      width: w,
      height: h,
      tiles,
      players: [{ id: 0, faction: 'Rome' }],
      cities: [{
        id: 1,
        pos: fromOffset(4, 3),
        population: 6,
        owner: 0,
        walls: true,
        is_capital: true,
        detail: { territory: [fromOffset(4, 3), fromOffset(5, 3), fromOffset(3, 3)], yields: { worked: [fromOffset(5, 3)] } },
      }],
    } as unknown as PlayerView;
    const wd = worldFrom(view);
    const height = (x: number, z: number) => (x + z) * 0.02;
    const combined = buildCityKit(view, wd, height);
    const split = [...buildSettlementKit(view, wd, height), ...buildImprovementKit(view, wd, height)];

    expect(split.length).toBe(combined.length);
    for (let i = 0; i < combined.length; i++) {
      const a = combined[i] as InstanceType<typeof THREE.InstancedMesh>;
      const b = split[i] as InstanceType<typeof THREE.InstancedMesh>;
      expect(b.count).toBe(a.count);
      expect(b.name).toBe(a.name);
      expect(Array.from(b.instanceMatrix.array)).toEqual(Array.from(a.instanceMatrix.array));
      expect(Array.from(b.instanceColor!.array)).toEqual(Array.from(a.instanceColor!.array));
      expect(Array.from(b.geometry.getAttribute('instanceMemory').array)).toEqual(
        Array.from(a.geometry.getAttribute('instanceMemory').array),
      );
    }
  });

  it('isolates static 3D layer rebuilds for road, pillage, improvement, city, border, and fog deltas', async () => {
    const { anyStaticRebuild, staticRebuildPlan, viewDelta } = await import('./rebuildDelta');
    const { fromOffset } = await import('../hex');
    const w = 12, h = 10;
    const baseView = (): PlayerView => ({
      width: w,
      height: h,
      players: [{ id: 0, faction: 'Rome' }],
      units: [],
      cities: [{
        id: 1,
        pos: fromOffset(3, 3),
        population: 5,
        owner: 0,
        walls: false,
        is_capital: true,
        detail: { territory: [fromOffset(3, 3), fromOffset(4, 3)], yields: { worked: [fromOffset(4, 3)] } },
      }],
      tiles: Array.from({ length: w * h }, (_, i) => ({
        explored: i !== 115,
        visible: i !== 115 && i !== 114,
        terrain: i === 115 ? null : 'Grassland',
        owner: i === 3 * w + 3 || i === 3 * w + 4 ? 0 : null,
        road: 0,
        improvement: i === 8 * w + 8 ? { kind: 'Farm', pillaged: false } : null,
      })),
    }) as unknown as PlayerView;

    const planFor = (mutate: (v: PlayerView) => void, changedTerrainCount = 0) => {
      const before = baseView();
      const after = baseView();
      mutate(after);
      const a = worldFrom(before), b = worldFrom(after);
      const delta = viewDelta(before, after, a, b);
      return staticRebuildPlan(after, a, b, delta, changedTerrainCount);
    };

    // 1. Single-tile road build -> roads only
    expect(planFor((v) => { v.tiles[6 * w + 6].road = 1; })).toEqual({
      grid: false, borders: false, flora: false, roads: true, cities: false, improvements: false,
    });

    // 2. Single-tile improvement pillage -> improvements only
    expect(planFor((v) => { v.tiles[8 * w + 8].improvement = { kind: 'Farm', pillaged: true }; })).toEqual({
      grid: false, borders: false, flora: false, roads: false, cities: false, improvements: true,
    });

    // 3. New improvement >2 hexes from any city -> improvements only
    expect(planFor((v) => { v.tiles[8 * w + 9].improvement = { kind: 'Mine', pillaged: false }; })).toEqual({
      grid: false, borders: false, flora: false, roads: false, cities: false, improvements: true,
    });

    // 4. New improvement within 2 hexes of city -> improvements + cities (outskirts/districts), not edges/roads/flora
    expect(planFor((v) => { v.tiles[3 * w + 4].improvement = { kind: 'Farm', pillaged: false }; })).toEqual({
      grid: false, borders: false, flora: false, roads: false, cities: true, improvements: true,
    });

    // 5. City walls / population growth -> cities only
    expect(planFor((v) => { v.cities[0].walls = true; v.cities[0].population = 6; })).toEqual({
      grid: false, borders: false, flora: false, roads: false, cities: true, improvements: false,
    });

    // 6. Owner change away from cities -> borders only
    expect(planFor((v) => { v.tiles[8 * w + 8].owner = 0; })).toEqual({
      grid: false, borders: true, flora: false, roads: false, cities: false, improvements: false,
    });

    // 7. Owner change within 2 hexes of city -> borders + cities only
    expect(planFor((v) => { v.tiles[3 * w + 5].owner = 0; })).toEqual({
      grid: false, borders: true, flora: false, roads: false, cities: true, improvements: false,
    });

    // 8. Newly revealed unowned tile away from cities/roads/improvements -> grid + flora only
    expect(planFor((v) => {
      v.tiles[115].explored = true;
      v.tiles[115].visible = true;
      v.tiles[115].terrain = 'Grassland';
    })).toEqual({
      grid: true, borders: false, flora: true, roads: false, cities: false, improvements: false,
    });

    // 9. Explored visibility toggle (remembered <-> visible) -> no static rebuild (refreshMemory handles it)
    expect(anyStaticRebuild(planFor((v) => { v.tiles[114].visible = true; }))).toBe(false);

    // 10. Terrain class change -> full static rebuild
    expect(planFor(() => {}, 1)).toEqual({
      grid: true, borders: true, flora: true, roads: true, cities: true, improvements: true,
    });
  });

  it('refreshes retained flora unit clearings when a unit moves between Forest tiles alongside a road delta', async () => {
    const THREE = await import('three');
    const { MapScene } = await import('./scene');
    const { createFloraCache } = await import('./flora');
    const { staticRebuildPlan, viewDelta } = await import('./rebuildDelta');
    const { fromOffset } = await import('../hex');

    const w = 8, h = 8;
    const makeView = (unitCol: number, unitRow: number, roadTile: number | null): PlayerView => ({
      width: w,
      height: h,
      players: [{ id: 0, faction: 'Rome' }],
      cities: [],
      units: [{ id: 1, owner: 0, kind: 'Spearman', pos: fromOffset(unitCol, unitRow), hp: 100 }],
      tiles: Array.from({ length: w * h }, (_, i) => ({
        explored: true,
        visible: true,
        terrain: 'Forest',
        owner: null,
        road: i === roadTile ? 1 : 0,
        improvement: null,
      })),
    }) as unknown as PlayerView;

    const makeHarness = (view: PlayerView) => {
      const fake = Object.create(MapScene.prototype);
      fake.world = worldFrom(view);
      fake.view = view;
      fake.static_ = new THREE.Group();
      fake.gridMesh = null;
      fake.borderMesh = null;
      fake.roadMesh = null;
      fake.cityMeshes = [];
      fake.improvementMeshes = [];
      fake.flora = null;
      fake.floraKey = '';
      fake.floraCache = createFloraCache();
      fake.uniforms = { uTime: { value: 0 } };
      fake.still = true;
      fake.dist = 18;
      fake.floraBuildMs = 0;
      fake.staticBuildMs = 0;
      fake.staticProfile = { totalMs: 0, edgesMs: 0, floraMs: 0, roadsMs: 0, citiesMs: 0, improvementsMs: 0, rebuilt: [] };
      fake.heightAt = () => 0.2;
      return fake;
    };

    const beforeView = makeView(3, 3, null);
    const afterView = makeView(5, 5, 2 * w + 2);
    const inc = makeHarness(beforeView);
    inc.buildStatic(true);
    const initialFlora = inc.flora;

    const prevWd = inc.world;
    const nextWd = worldFrom(afterView);
    const delta = viewDelta(beforeView, afterView, prevWd, nextWd);
    const plan = staticRebuildPlan(afterView, prevWd, nextWd, delta, 0);
    expect(plan.flora).toBe(false);
    expect(plan.roads).toBe(true);

    inc.world = nextWd;
    inc.view = afterView;
    inc.buildStatic(false, plan);

    // Flora geometry was retained (not rebuilt), yet its instance matrices match a cold rebuild exactly.
    expect(inc.flora).toBe(initialFlora);
    expect(inc.floraBuildMs).toBe(0);

    const cold = makeHarness(afterView);
    cold.buildStatic(true);

    const collectMatrices = (group: InstanceType<typeof THREE.Group>) => {
      const out: number[][] = [];
      group.traverse((obj) => {
        if ((obj as InstanceType<typeof THREE.InstancedMesh>).isInstancedMesh) {
          out.push(Array.from((obj as InstanceType<typeof THREE.InstancedMesh>).instanceMatrix.array));
        }
      });
      return out;
    };
    expect(collectMatrices(inc.flora.group)).toEqual(collectMatrices(cold.flora.group));
  });
});
