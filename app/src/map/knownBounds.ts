import { hideUnmetLandmarks } from '../empires';
import { landmarksOf } from './landmarks';
import { goalCities, tombSites } from '../goalCities';
import { hexToPixel } from '../hex';
import type { Hex, PlayerView } from '../types';
import type { WorldBounds } from './gestures';
import { centerX, centerY, HEX_SIZE } from './grid';
import { worldBounds } from './render';

/** The same room to navigate in every direction, even beside an undiscovered board edge.
 * Padding each centre gives a minimum span even for one tile. Adding land can only grow it. */
export function knownBounds(view: PlayerView, observer: boolean, pings: readonly { hex: Hex }[] = []): WorldBounds {
  if (observer || view.finished) return worldBounds(view);
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  function include(x: number, y: number) {
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
  }
  view.tiles.forEach((tile, i) => {
    if (tile.explored) include(centerX(i, view.width), centerY(i, view.width));
  });
  function mark(hex: Hex) {
    const { x, y } = hexToPixel(hex, HEX_SIZE);
    include(x, y);
  }
  // A hidden mark must not give away its position by shifting the frame.
  const shown = hideUnmetLandmarks(view);
  for (const goal of [...goalCities(shown), ...tombSites(shown)]) mark(goal.at);
  for (const landmark of landmarksOf(shown)) mark(landmark.hex);
  for (const ping of pings) mark(ping.hex);
  if (left === Infinity) include(0, 0);
  const pad = 14 * HEX_SIZE;
  return { minX: left - pad, maxX: right + pad, minY: top - pad, maxY: bottom + pad };
}
