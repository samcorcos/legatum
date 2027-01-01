// The flat marks of the 3D table (borders, tints, ranges, the selection): one picture of the land in view and a
// little round it, laid on the ground by the renderer. Painted again only when a mark changes or the view leaves it.
import { tileIndex } from '../hex';
import { HEX_SIZE, isFar } from './grid';
import { iconEpoch } from '../icons';
import { drawTablePage, worldBounds, type RenderInput } from './render';
import { groundInView } from './view';
import { wonderArtEpoch } from './wonderArt';

export interface PageHost { install_page(canvas: HTMLCanvasElement, left: number, top: number, width: number, height: number): void }

interface Box { left: number; top: number; right: number; bottom: number }

/** Land painted past the edge of the view, as a share of what is in view, so a short pan needs no new page. */
const MARGIN = 0.25;
/** The page stretches this far in a zoom before it is painted again at the new size. */
const STRETCH = 1.25;
/** Device px on a page: past this it is painted coarser. */
const MOST_PX = 4096 * 4096, MOST_SIDE = 8192;

/** The land the page must cover for this view, and no more than the map has. */
export function landInView(input: Pick<RenderInput, 'view' | 'cam' | 'width' | 'height'>, margin = 0): Box {
  const corners = groundInView(input.cam, { w: input.width, h: input.height }), b = worldBounds(input.view);
  const xs = corners.map((p) => p.x), ys = corners.map((p) => p.y);
  const left = Math.min(...xs), right = Math.max(...xs), top = Math.min(...ys), bottom = Math.max(...ys);
  const mx = (right - left) * margin, my = (bottom - top) * margin;
  return {
    left: Math.max(b.minX - HEX_SIZE, left - mx), top: Math.max(b.minY - HEX_SIZE, top - my),
    right: Math.min(b.maxX + HEX_SIZE, right + mx), bottom: Math.min(b.maxY + HEX_SIZE, bottom + my),
  };
}

/** Everything the page shows, but for where the view is. */
function marksOf(input: RenderInput): unknown[] {
  const { view } = input, unit = input.selectedUnit === null ? undefined : view.units.find((u) => u.id === input.selectedUnit);
  // Where a Settler would found its city: the only mark on the page that follows the route.
  const end = unit?.kind !== 'Settler' ? null : input.pendingMarks.get(unit.id) === 'found' ? unit.pos : input.path?.at(-1)?.hex;
  return [
    view, input.selectedUnit, input.selectedAir, input.selectedCity, input.unitPos.size > 0, !!unit && input.unitPos.has(unit.id),
    end ? tileIndex(end, view.width, view.height) : -1, input.rangedTiles, input.reachFrom, input.territory, input.improve, input.place,
    input.goalPreview, input.lens, input.lensTiles, input.overlays, input.tileBuys, input.air, input.moments?.hold.sig ?? '', input.dpr, iconEpoch(), wonderArtEpoch(), [...input.modeledWonders ?? []].join(),
  ];
}

export class TablePage {
  private readonly canvas = document.createElement('canvas');
  private readonly frequentReads: boolean;

  constructor(map: HTMLCanvasElement) {
    // Chromium on Linux copies through main memory. On Linux Intel the hint cut first-zoom gaps
    // from 342–370 to 200 ms. On macOS it replaced a direct copy and raised gaps from 23–27 to 95–113 ms (#4904).
    this.frequentReads = /X11; Linux/.test(navigator.userAgent) &&
      map.getContext('webgpu')?.getConfiguration?.()?.device.adapterInfo?.vendor === 'intel';
  }

  private marks: unknown[] = [];
  private box: Box | null = null;
  private zoom = 0;
  /** Pages painted, for tests and timing. */
  painted = 0;

  /** Paints and hands over the page if the last one no longer serves. Returns whether it did. */
  update(input: RenderInput, host: PageHost): boolean {
    const { zoom } = input.cam, marks = marksOf(input), need = landInView(input), box = this.box;
    if (box && zoom <= this.zoom * STRETCH && zoom >= this.zoom / STRETCH && isFar(HEX_SIZE * zoom) === isFar(HEX_SIZE * this.zoom) &&
        need.left >= box.left && need.top >= box.top && need.right <= box.right && need.bottom <= box.bottom &&
        marks.every((v, i) => v === this.marks[i])) return false;
    const land = landInView(input, MARGIN), width = land.right - land.left, height = land.bottom - land.top;
    if (!(width > 0 && height > 0)) return false;
    const w = width * zoom, h = height * zoom;
    const dpr = Math.min(input.dpr, Math.sqrt(MOST_PX / (w * h)), MOST_SIDE / w, MOST_SIDE / h);
    this.canvas.width = Math.max(1, Math.round(w * dpr));
    this.canvas.height = Math.max(1, Math.round(h * dpr));
    const ctx = this.frequentReads ? this.canvas.getContext('2d', { willReadFrequently: true }) : this.canvas.getContext('2d');
    if (!ctx) throw new Error('No canvas for the marks on the land');
    const cam = { x: (land.left + land.right) / 2, y: (land.top + land.bottom) / 2, zoom };
    drawTablePage(ctx, { ...input, cam, width: w, height: h, dpr });
    host.install_page(this.canvas, land.left, land.top, width, height);
    this.marks = marks;
    this.box = land;
    this.zoom = zoom;
    this.painted++;
    return true;
  }

  /** The canvas can hold 64 MB, so it goes back at once, and does not wait for the browser to tidy up. */
  dispose() { this.canvas.width = this.canvas.height = 0; }
}
