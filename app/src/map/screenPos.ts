import type { Hex } from '../types';
import type { Point } from './view';

/**
 * Where a map tile is on screen, in viewport pixels, for DOM overlays that point at the map
 * (the advisor's ring). On the 3D table also its six corners, which lie as the table does. The live map registers its projector; null while no map is mounted.
 */
type Projector = (hex: Hex) => { x: number; y: number; radius: number; corners?: Point[] } | null;
let projector: Projector | null = null;

export function setMapProjector(p: Projector | null) { projector = p; }
export function tileOnScreen(hex: Hex) { return projector ? projector(hex) : null; }
