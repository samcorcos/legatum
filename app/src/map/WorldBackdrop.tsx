// A fully revealed, fixed world painted by the real map renderer, for the title and setup screens.
import { useEffect, useRef } from 'react';
import type { CityView, PlayerView, TileView } from '../types';
import { Game } from '../wasm-pkg/legatum.js';
import { distance, tileIndex, within } from '../hex';
import { MAP_STYLES } from './style';
import { TerrainCache } from './terrain';
import { onReliefLoad } from './reliefJobs';
import { onWaterArtLoad } from './groundTerrain';
import { HEX_W, ROW_H } from './grid';

const W = 44;
const H = 28;
/** Relief pixels per world unit: a little above the overview scale (0.3) the backdrop is painted at. At the game map's 2, the ranges took over 10 s to fill in on a slow machine. */
const BACKDROP_RELIEF = 0.5;

let world: PlayerView | null = null;
/** Not a game: only what the land painter reads. A field it starts to read must be added here (the cast hides it). */
export function backdropView(): PlayerView {
  if (world) return world;
  const setup = JSON.parse(Game.standard_setup('771934', 'India', 'India', 'P0', 'P1'));
  setup.width = W; setup.height = H;
  setup.players = setup.players.slice(0, 6).map((player: object, i: number) => ({ ...player, name: `P${i}`, faction: 'India', team: i, is_human: i === 0 }));
  const game = new Game(JSON.stringify(setup));
  const state = JSON.parse(game.save());
  game.free();
  const starts = Object.values(state.units as Record<string, { kind: string; owner: number; pos: { q: number; r: number } }>)
    .filter((unit) => unit.kind === 'Settler').sort((a, b) => a.owner - b.owner).map((unit) => unit.pos);
  const tiles: TileView[] = state.map.tiles.map((tile: { terrain: TileView['terrain'] }) => ({ explored: true, visible: true, terrain: tile.terrain, ruin: false, owner: null }));
  const cities: CityView[] = [];
  starts.forEach((pos, owner) => {
    const i = tileIndex(pos, W, H);
    if (i < 0) return;
    for (const h of within(pos, 2)) {
      const j = tileIndex(h, W, H);
      if (j < 0 || tiles[j].terrain === 'Ocean') continue;
      if (distance(h, pos) === 2 && (h.q * 7 + h.r * 3) % 4 === 0) continue;
      tiles[j].owner = owner;
    }
    cities.push({ id: owner, owner, name: '', pos, population: 4 + (owner % 3), hp: 200, max_hp: 200, strength: 20, is_capital: true, walls: false, great_works: [], visible: true, detail: null });
  });
  world = { width: W, height: H, tiles, cities, units: [], players: [], me: 0 } as unknown as PlayerView;
  return world;
}

export function WorldBackdrop() {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current!;
    const ctx = c.getContext('2d')!;
    const view = backdropView();
    const mapW = HEX_W * W;
    const mapH = ROW_H * H;
    const initW = c.clientWidth || window.innerWidth || 1440;
    const initH = c.clientHeight || window.innerHeight || 900;
    const initZoom = Math.max(initW / (mapW * 0.85), initH / (mapH * 0.85));
    // Target TerrainCache's OVERVIEW mip (0.3): behind the parchment veil it renders the entire world
    // in 2 chunks (~100ms) at any viewport size, eliminating progressive chunk-boundary seams.
    const dpr = Math.min(1, 0.3 / initZoom);
    const cache = new TerrainCache(view, MAP_STYLES.atlas, dpr, undefined, false, BACKDROP_RELIEF);
    let raf = 0;
    const reveal = () => {
      window.clearTimeout(revealTimer);
      if (c.dataset.ready !== 'true') c.dataset.ready = 'true';
    };
    const revealTimer = window.setTimeout(reveal, 600);
    const paint = () => {
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (w <= 0 || h <= 0) {
        raf = requestAnimationFrame(paint);
        return;
      }
      const pw = Math.max(1, Math.round(w * dpr));
      const ph = Math.max(1, Math.round(h * dpr));
      if (c.width !== pw || c.height !== ph) {
        c.width = pw;
        c.height = ph;
      }
      const zoom = Math.max(w / (mapW * 0.85), h / (mapH * 0.85));
      const more = cache.draw(ctx, { x: (mapW - HEX_W * 0.5) / 2, y: (mapH - ROW_H) / 2, zoom }, w, h, 80);
      if (!more || (cache.lastStats.visible > 0 && cache.lastStats.exposed === 0)) {
        reveal();
      }
      if (more) raf = requestAnimationFrame(paint);
    };
    paint();
    const ro = new ResizeObserver(() => {
      cancelAnimationFrame(raf);
      paint();
    });
    ro.observe(c);
    // Relief patches and lazy water textures arrive asynchronously, possibly after every chunk has painted: repaint then.
    const repaint = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(paint);
    };
    const offRelief = onReliefLoad(repaint);
    const offWater = onWaterArtLoad(repaint);
    return () => {
      window.clearTimeout(revealTimer);
      offRelief();
      offWater();
      cancelAnimationFrame(raf);
      ro.disconnect();
      cache.dispose();
    };
  }, []);
  return <canvas ref={ref} className="world-backdrop" />;
}
