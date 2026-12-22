// The world map as the web draws it (map/minimapView.ts `drawMinimapBase` then `drawMinimapOverlay`, as
// map/Minimap.tsx `MinimapCanvas` does): the golden source of the native minimap (crates/render/src/minimap.rs).
// The view, the alarmed cities and the main map's viewport come from the case, so this checks the drawing only;
// crates/client's tests check which cities are alarmed.
import type { PlayerView } from '../../../app/src/types';
import { drawMinimapBase, drawMinimapOverlay, minimapLayout } from '../../../app/src/map/minimapView';
import { MAP_STYLES } from '../../../app/src/map/style';
import { playerColor, setSeatFactions } from '../../../app/src/theme';

type Case = { maxW: number; maxH: number; dpr: number; colonias?: number[]; capitals?: number[]; alarms: [number, 'attack' | 'approach'][]; viewport: { x: number; y: number; w: number; h: number; zoom: number } | null };

function paint(saved: PlayerView, c: Case): { w: number; h: number; data: Uint8ClampedArray } {
  // A case may make some of the cities Colonias (a gilt goal ring), which the save has none of.
  const colonias = (c.colonias ?? []).map((id) => { const city = saved.cities.find((x) => x.id === id)!; return { of: saved.me, holder: city.owner, city: id, at: city.pos, name: city.name }; });
  // Or original capitals (a frame, and a wider alarm ring).
  const cities = saved.cities.map((x) => (c.capitals?.includes(x.id) ? { ...x, original_capital: true, original_capital_of: x.owner } : x));
  const view = { ...saved, cities, ...(colonias.length ? { colonias } : {}) } as PlayerView;
  setSeatFactions(view.players.map((p) => p.faction));
  const l = minimapLayout(view, c.maxW, c.maxH);
  const w = Math.round(l.w * c.dpr), h = Math.round(l.h * c.dpr);
  const base = document.createElement('canvas');
  base.width = w; base.height = h;
  drawMinimapBase(base.getContext('2d')!, view, l, MAP_STYLES.atlas, c.dpr, playerColor);
  const out = document.createElement('canvas');
  out.width = w; out.height = h;
  const g = out.getContext('2d')!;
  drawMinimapOverlay(g, base, view, l, c.dpr, playerColor, { dark: '#2b2419', light: '#fffaf0' }, c.viewport, new Map(c.alarms), []);
  return { w, h, data: g.getImageData(0, 0, w, h).data };
}

(window as unknown as { golden: unknown }).golden = { paint };
