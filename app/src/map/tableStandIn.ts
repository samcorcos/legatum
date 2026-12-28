// Tests only: the renderer's four view calls (`TableRenderer`) without a renderer, over rolling ground or the `ground` given, no higher than `hills`.
import { pixelToHex, tileIndex } from '../hex';
import { HEX_SIZE } from './grid';
import type { TableRenderer } from './view';

const FOV = 30 * Math.PI / 180;
/** The renderer's own lens, along the screen's longer side (`LENS` in crates/render/src/view.rs). */
const LENS = 39.6 * Math.PI / 180;

/** `real`: with the renderer's own lens and aim, for what must be right to the pixel. */
export function tableStandIn(columns: number, rows: number, hills = 14, ground = (x: number, y: number) => hills * (1 + Math.sin(x / 90) * Math.cos(y / 70)) / 2, real = false): TableRenderer & { views: number; last: number[] } {
  let m: number[] = [], view = [0, 0, 1, 1, 1], depth = 1;
  let eye = [0, 0, 0], right = [0, 0, 0], up = [0, 0, 0], ahead = [0, 0, 0];
  const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  return {
    views: 0,
    get last() { return view; },
    set_view(x, y, zoom, lean, turn, w, h) {
      this.views++;
      view = [x, y, zoom, lean, turn, w, h];
      const l = lean * Math.PI / 180, t = turn * Math.PI / 180;
      depth = real ? Math.max(w, h) / 2 / Math.tan(LENS / 2) : h / 2 / Math.tan(FOV / 2);
      const far = depth / zoom;
      ahead = [Math.sin(t) * Math.cos(l), -Math.cos(t) * Math.cos(l), -Math.sin(l)];
      up = [Math.sin(t) * Math.sin(l), -Math.cos(t) * Math.sin(l), Math.cos(l)];
      right = [Math.cos(t), Math.sin(t), 0];
      eye = [x - ahead[0] * far, y - ahead[1] * far, (real ? 0 : ground(x, y)) - ahead[2] * far];
      const f = 2 * depth / h, sx = 2 * depth / w;
      const row = (v: number[], k: number) => [v[0] * k, v[1] * k, v[2] * k, -dot(v, eye) * k];
      const r = [row(right, sx), row(up, f), row(ahead, 1), row(ahead, 1)];
      m = [0, 1, 2, 3].flatMap((c) => r.map((v) => v[c]));
      return m;
    },
    ground,
    stand: (x, y) => [x, y],
    pick(px, py) {
      const w = view[5], h = view[6], k = h / 2 / depth, nx = (px / w * 2 - 1) * k * w / h, ny = (1 - py / h * 2) * k;
      const ray = [0, 1, 2].map((i) => ahead[i] + right[i] * nx + up[i] * ny);
      // Down the line of sight to the first point under the ground, then halve.
      const at = (d: number) => [eye[0] + ray[0] * d, eye[1] + ray[1] * d, eye[2] + ray[2] * d];
      const over = (d: number) => { const p = at(d); return p[2] - ground(p[0], p[1]); };
      if (ray[2] >= 0) return [];
      const end = eye[2] / -ray[2], start = Math.max(0, (eye[2] - hills) / -ray[2]);
      let a = start, b = end;
      for (let i = 1; i <= 400; i++) { const d = start + (end - start) * i / 400; if (over(d) <= 0) { b = d; break; } a = d; }
      for (let i = 0; i < 40; i++) { const d = (a + b) / 2; if (over(d) > 0) a = d; else b = d; }
      const p = at(b), tile = tileIndex(pixelToHex(p[0], p[1], HEX_SIZE), columns, rows);
      return tile < 0 ? [] : [p[0], p[1], tile];
    },
  };
}
