// A Lumber Mill drawn into the map's own forest: its sawmill and log stacks, cut from the mill painting
// (already at the towns' world scale, worldScale.json), stand among the forest's trees in place of a disc.
const files = import.meta.glob<string>('../assets/improvements/lumber-mill.png', { eager: true, query: '?url', import: 'default' });
const url = Object.values(files)[0];

/**
 * World units across the 256 px mill painting when its pieces stand in the forest. The disc painting was
 * shrunk to sit inside its hex; among full-size map trees (about 13 world units) the sawmill is drawn so its
 * roof matches the towns' houses as they appear on the map, not the shrunken disc.
 */
export const MILL_PAINTING_WORLD = 36 * 1.7 * 0.9 * 2;

/** Pieces of the painting: [x, y, w, h] in its 256 px master; the yard's earth fades out round each one. */
export const MILL_PIECES = {
  sawmill: [128, 101, 50, 33],
  shed: [77, 128, 21, 18],
  logs: [
    [92, 96, 37, 25],
    [80, 113, 23, 16],
    [124, 132, 25, 17],
    [138, 132, 41, 27],
  ],
} as const;

export type MillPiece = { canvas: HTMLCanvasElement | OffscreenCanvas; w: number; h: number };
let sawmill: MillPiece | null = null;
let shed: MillPiece | null = null;
const logs: MillPiece[] = [];

function cut(img: HTMLImageElement, [x, y, w, h]: readonly number[]): MillPiece {
  const s = img.naturalWidth / 256;
  const cw = Math.round(w * s), ch = Math.round(h * s);
  const c = typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(cw, ch) : Object.assign(document.createElement('canvas'), { width: cw, height: ch });
  const g = c.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  g.drawImage(img, x * s, y * s, w * s, h * s, 0, 0, cw, ch);
  // Feather to an ellipse so the bare earth round the piece fades into the forest floor.
  g.globalCompositeOperation = 'destination-in';
  g.translate(cw / 2, ch / 2);
  g.scale(cw / 2, ch / 2);
  const grad = g.createRadialGradient(0, 0, 0.55, 0, 0, 1);
  grad.addColorStop(0, 'rgba(0,0,0,1)');
  grad.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = grad;
  g.fillRect(-1, -1, 2, 2);
  return { canvas: c, w: w * (MILL_PAINTING_WORLD / 256), h: h * (MILL_PAINTING_WORLD / 256) };
}

/** Called beside the tree library, before the first map draw. */
export async function loadMillPieces(): Promise<void> {
  if (!url || typeof Image === 'undefined') return;
  const img = await new Promise<HTMLImageElement | null>((resolve) => {
    const i = new Image();
    i.onload = () => resolve(i);
    i.onerror = () => resolve(null);
    i.src = url;
  });
  if (!img) return;
  sawmill = cut(img, MILL_PIECES.sawmill);
  shed = cut(img, MILL_PIECES.shed);
  logs.length = 0;
  for (const r of MILL_PIECES.logs) logs.push(cut(img, r));
}

export const millPiecesReady = () => !!sawmill && logs.length > 0;
export const millSawmill = () => sawmill;
export const millShed = () => shed;
export const millLogs = () => logs;

/**
 * Where a mill hex puts its pieces, in world offsets from the hex centre: the sawmill a little above centre,
 * a shed, and which of the hex's own trees become log stacks (about a third of those near the sawmill).
 */
export function millTreeRole(dx: number, dy: number, pick: number): 'tree' | 'clear' | 'logs' {
  const r = Math.hypot(dx / 1.25, dy);
  if (r < 36 * 0.4) return 'clear';
  if (r < 36 * 0.62 && pick < 0.38) return 'logs';
  return 'tree';
}
