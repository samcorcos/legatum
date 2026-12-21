// One moment of a turn's fights as the web map draws it over its units and banners (render.ts `draw`: `drawCombatFx`,
// then the damage cues), onto a transparent canvas. The golden source of the native effects
// (crates/render/src/effects). The case holds the turn's events and just enough of the view for the plan.
import '../../../app/src/brand/fonts';
import type { Event, Faction, PlayerView } from '../../../app/src/types';
import { ATLAS, mapPlayerColor } from '../../../app/src/map/style';
import { CITY_DROP } from '../../../app/src/map/terrain';
import { HEX_SIZE } from '../../../app/src/map/grid';
import { cityDrawDrop } from '../../../app/src/map/cityArt';
import { hexToPixel } from '../../../app/src/hex';
import { setSeatFactions } from '../../../app/src/theme';
import { buildCombatPlan, deathPos } from '../../../app/src/map/combatFx';
import { drawCombatFx } from '../../../app/src/map/combatFxDraw';
import { battleCues, cuesAt } from '../../../app/src/map/cues';
import { FONTS } from '../../../app/src/map/sprites';
import * as render from '../../../app/src/map/render';

type Case = { cam: { x: number; y: number; zoom: number }; w: number; h: number; dpr: number; t: number; factions: Faction[]; view: PlayerView; events: Event[] };

function paint(ctx: CanvasRenderingContext2D, c: Case) {
  const { cam, w, h, dpr, t, events } = c;
  setSeatFactions(c.factions);
  const view = { ...c.view, tiles: Array.from({ length: c.view.width * c.view.height }, () => ({ visible: true })) } as unknown as PlayerView;
  const plan = buildCombatPlan(events, view, view)!;
  const hexPx = HEX_SIZE * cam.zoom, far = hexPx < 22;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  drawCombatFx(ctx, plan, t, {
    toScreen: (p) => render.worldToScreen(cam, w, h, p.x, p.y), hexPx, far, w, h, colorOf: mapPlayerColor,
    cityGround: (id) => {
      const city = view.cities.find((x) => x.id === id);
      if (!city) return null;
      const at = hexToPixel(city.pos, HEX_SIZE);
      const p = render.worldToScreen(cam, w, h, at.x, at.y);
      return { x: p.x, y: p.y + (far ? CITY_DROP : cityDrawDrop()) * cam.zoom };
    },
  }, (d) => deathPos(plan, d));
  const cues = battleCues(events, view).filter((x) => !(x.air && plan.intercepts.length));
  for (const q of cuesAt(cues, t, false, (hex) => plan.cueDelay.get(`${hex.q},${hex.r}`) ?? 0)) {
    const at = hexToPixel(q.hex, HEX_SIZE);
    const p = render.worldToScreen(cam, w, h, at.x, at.y);
    ctx.save();
    ctx.globalAlpha = q.alpha;
    ctx.font = `700 ${Math.round(Math.max(12, Math.min(18, hexPx * 0.5)))}px ${FONTS.atlas.sans}`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.lineJoin = 'round';
    ctx.lineWidth = 4;
    ctx.strokeStyle = ATLAS.tone.vellum;
    const ty = p.y - hexPx * 0.95 - q.rise;
    ctx.strokeText(q.text, p.x, ty);
    ctx.fillStyle = q.tone === 'bad' ? ATLAS.tone.bad : q.tone === 'good' ? ATLAS.tone.good : ATLAS.tone.ink;
    ctx.fillText(q.text, p.x, ty);
    ctx.restore();
  }
}

/** The fonts, and the aircraft and icons each case asks for (they load on first use, then draw). */
async function ready(cases: Case[]) {
  for (const f of ['700 13px "Cormorant"', '600 13px "Cormorant"', '500 13px "Cormorant"', '700 13px "Libre Franklin"']) await document.fonts.load(f);
  await document.fonts.ready;
  const scratch = document.createElement('canvas');
  for (const c of cases) paint(scratch.getContext('2d')!, c);
  await new Promise((done) => setTimeout(done, 1500));
}

(window as unknown as { golden: unknown }).golden = { paint, ready };
