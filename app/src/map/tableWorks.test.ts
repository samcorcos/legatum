import { expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
import { MAP_STYLES } from './style';
import { NORMAL } from './stance';
import { tableStandIn } from './tableStandIn';
import { TerrainCache } from './terrain';
import { Board } from './view';

const piece = vi.hoisted(() => ({ img: 'quarry', w: 10, h: 8 }));
vi.mock('./quarryPieces', () => ({ quarryPiecesReady: () => true, quarryLayout: () => [{ piece, dx: 0, dy: 0 }] }));

// Without a model the works on loose pieces have no disc either, so nothing at all marked a Quarry.
it('stands a work as its painting on the table, until its model is in', () => {
  const tile = (kind?: string) => ({ explored: true, visible: true, terrain: 'Hills', owner: null, improvement: kind && { kind } });
  const view = (...kinds: (string | undefined)[]) => ({ me: 0, width: 3, height: 1, tiles: kinds.map(tile), cities: [], players: [], units: [] }) as unknown as PlayerView;
  const drawn: unknown[] = [], g = { save() {}, restore() {}, setTransform() {}, drawImage: (img: unknown) => drawn.push(img) } as unknown as CanvasRenderingContext2D;
  const cam = { x: 0, y: 0, zoom: 1, table: { ...NORMAL, board: new Board(tableStandIn(3, 1)) } };
  const count = (marks: TerrainCache, solid?: ReadonlySet<number>) => { drawn.length = 0; marks.standWorks(g, cam, 1440, 900, 1, solid); return drawn.length; };
  const marks = new TerrainCache(view('Quarry', undefined, undefined), MAP_STYLES.atlas, 1, undefined, true);
  expect(count(marks)).toBe(1);
  marks.update(view('Quarry', 'Quarry', undefined));
  expect(count(marks)).toBe(2);
  expect(count(marks, new Set([0, 1]))).toBe(0);
});
