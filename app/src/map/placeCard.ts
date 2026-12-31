// Where a map card (tile info, battle forecast) goes: beside the hovered hex, never over it, and inside
// the map. Among the places that fit, it takes the one that covers least, by weight: the selected unit,
// then its card (the orders in use), then missions and turn controls during a battle forecast, then other panels, then city name banners, then soft edges (the Victory race sidebar), then a tile picker's lit tiles, then tiles of the route being previewed. With
// a route shown the sides facing away from the unit are tried first, so the card never hides the line it
// is forecasting; otherwise right, left, below, above, in that order. Only when every side covers the unit
// or a panel (or, with a tile picker open, too many of its lit tiles) does it leave the hex: to the top or bottom strip of the map above or below it, a lane clear
// of a panel, flush beside the unit, or a side edge, whichever covers least by weight. Among equal scores in each group, prefer the shortest gap, then the order above.
export type Box = { left: number; top: number; right: number; bottom: number };

export interface CardObstacles {
  /** The selected unit's tile. */
  unit?: Box;
  /** The route being previewed: where it starts (the unit) and the tiles it walks. */
  route?: { from: { x: number; y: number }; tiles: Box[] };
  /** Places the card may cover only when nothing else fits (the Victory race sidebar). */
  soft?: Box[];
  /** A battle forecast clears these before ordinary panels, but keeps the unit's own controls first. */
  missionsAndDock?: Box[];
  /** City name banners on the map: covered before a panel (the unit panel holds the controls in use). */
  banners?: Box[];
  /** The selected unit's or aircraft's card, also in `avoid`, and an online game's connection banner: the unit's card holds the order being aimed, so several edge panels
   * are covered before it (#2532). The share of it covered counts too: a quarter more weighs as much as a panel (#2539). */
  controls?: Box[];
  /** A tile picker's lit tiles (a tile to buy, a wonder's site, an aircraft's targets): the card keeps off the tiles
   * being chosen between, each weighing less than a banner, so several are covered before a panel. With any, the
   * card's distance from its hex counts too (`NEAR` per px): covering a couple of lit tiles beats crossing the screen. */
  picks?: Box[];
}

const UNIT = 2000, CONTROLS = 400, MISSION_OR_DOCK = 150, PANEL = 100, BANNER = 50, SOFT = 30, PICK = 20, ROUTE = 10, NEAR = 0.4;

const hits = (a: Box, b: Box) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
const covered = (a: Box, b: Box) => hits(a, b) ? (Math.min(a.right, b.right) - Math.max(a.left, b.left)) * (Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)) / ((b.right - b.left) * (b.bottom - b.top)) : 0;
// Edge to edge, 0 where the boxes touch.
const apart = (a: Box, b: Box) => Math.hypot(Math.max(0, a.left - b.right, b.left - a.right), Math.max(0, a.top - b.bottom, b.top - a.bottom));

export function placeCard(
  hex: { x: number; y: number; r: number },
  size: { width: number; height: number },
  area: Box,
  avoid: Box[] = [],
  more: CardObstacles = {},
): { left: number; top: number } {
  const gap = 10;
  const clampY = (top: number) => Math.max(area.top + 8, Math.min(area.bottom - size.height - 8, top));
  const clampX = (left: number) => Math.max(area.left + 8, Math.min(area.right - size.width - 8, left));
  const hexBox = { left: hex.x - hex.r, right: hex.x + hex.r, top: hex.y - hex.r, bottom: hex.y + hex.r };
  const right = hex.x + hex.r + gap, left = hex.x - hex.r - gap - size.width;
  const below = hex.y + hex.r + gap, above = hex.y - hex.r - gap - size.height;
  const topmost = area.top + 8, lowest = area.bottom - size.height - 8;
  const leftmost = area.left + 8, rightmost = area.right - size.width - 8;
  // Panels inside a soft edge (the race table and This Turn in the sidebar) cost only as that edge.
  const within = (b: Box, o: Box) => b.left >= o.left - 1 && b.right <= o.right + 1 && b.top >= o.top - 1 && b.bottom <= o.bottom + 1;
  avoid = avoid.filter((b) => !(more.soft ?? []).some((o) => within(b, o)));
  // A panel inside another panel (a button row in its own frame) is one panel: counted twice, the two outweighed most of the
  // unit's card, and the narrow forecast went over that card to miss them (#2539).
  avoid = avoid.filter((b, i) => !avoid.some((o, j) => j !== i && within(b, o) && !(within(o, b) && j > i)));
  // Clear edges beside hard panels (e.g. just right of the unit panel at 1000x600) so a hover card never covers the panel title (#1632 item 13).
  const panelClearXs = avoid.flatMap((p) => [p.right + gap, p.left - size.width - gap]).filter((x) => x >= leftmost && x <= rightmost);
  const panelClearYs = avoid.flatMap((p) => [p.bottom + gap, p.top - size.height - gap]).filter((y) => y >= topmost && y <= lowest);
  // The four sides centred on the hex, then each side slid to the ends of its free axis (a tall card
  // beside the hex can sit diagonally off a route that runs straight into it).
  const sides = [
    { dx: 1, dy: 0, at: [{ left: right, top: clampY(hex.y - size.height / 2) }, { left: right, top: topmost }, { left: right, top: lowest }, ...panelClearYs.map((top) => ({ left: right, top }))] },
    { dx: -1, dy: 0, at: [{ left, top: clampY(hex.y - size.height / 2) }, { left, top: topmost }, { left, top: lowest }, ...panelClearYs.map((top) => ({ left, top }))] },
    { dx: 0, dy: 1, at: [{ left: clampX(hex.x - size.width / 2), top: below }, { left: leftmost, top: below }, { left: rightmost, top: below }, ...panelClearXs.map((x) => ({ left: x, top: below }))] },
    { dx: 0, dy: -1, at: [{ left: clampX(hex.x - size.width / 2), top: above }, { left: leftmost, top: above }, { left: rightmost, top: above }, ...panelClearXs.map((x) => ({ left: x, top: above }))] },
  ];
  const route = more.route;
  const away = route ? { x: hex.x - route.from.x, y: hex.y - route.from.y } : null;
  const ordered = away ? [...sides].sort((a, b) => (b.dx * away.x + b.dy * away.y) - (a.dx * away.x + a.dy * away.y)) : sides;
  // Centred positions first, then the slid ones (stable order breaks ties).
  // Last, the map's top and bottom strips in the hex's own column (a tall card at 1000x600 whose target sits
  // just below the unit: the strip above the unit is free), then clear of hard panels, then flush against the map's left and right edges:
  // away from the hex, but it may keep the unit in view where nothing beside the hex can.
  const strips = [topmost, lowest].map((top) => ({ left: clampX(hex.x - size.width / 2), top }));
  const panelLanes = [clampY(hex.y - size.height / 2), topmost, lowest].flatMap((top) => panelClearXs.map((x) => ({ left: x, top })));
  // Flush beside the unit: with the unit between the target and its own card, this covers less of the card than the map's edge (#2539).
  const unitLanes = more.unit ? [clampY(hex.y - size.height / 2), topmost, lowest].flatMap((top) => [more.unit!.left - gap - size.width, more.unit!.right + gap].map((x) => ({ left: x, top }))) : [];
  const edges = [...strips, ...panelLanes, ...unitLanes, ...[clampY(hex.y - size.height / 2), topmost, lowest].flatMap((top) => [{ left: leftmost, top }, { left: rightmost, top }])];
  const maxAt = Math.max(...ordered.map((s) => s.at.length));
  const beside = Array.from({ length: maxAt }, (_, k) => ordered.flatMap((s) => (s.at[k] ? [s.at[k]] : []))).flat();
  const box = (c: { left: number; top: number }) => ({ left: c.left, top: c.top, right: c.left + size.width, bottom: c.top + size.height });
  const inside = (b: Box) => b.left >= area.left && b.right <= area.right && b.top >= area.top && b.bottom <= area.bottom;
  const cost = (c: { left: number; top: number }) => {
    const b = box(c);
    const n = (list: Box[] | undefined) => (list ?? []).filter((x) => hits(b, x)).length;
    return (more.unit && hits(b, more.unit) ? UNIT : 0) + CONTROLS * (more.controls ?? []).reduce((sum, x) => sum + (hits(b, x) ? 1 + covered(b, x) : 0), 0) + MISSION_OR_DOCK * n(more.missionsAndDock) + PANEL * n(avoid) + BANNER * n(more.banners) + SOFT * n(more.soft) + PICK * n(more.picks) + ROUTE * n(route?.tiles) + (more.picks?.length ? NEAR * apart(b, hexBox) : 0);
  };
  const pick = (list: { left: number; top: number }[]) => {
    let best: { left: number; top: number } | undefined;
    let bestCost = Infinity, bestGap = Infinity;
    for (const c of list.filter((c) => inside(box(c)) && !hits(box(c), hexBox))) {
      const k = cost(c);
      if (k > bestCost) continue;
      // A clear spot slid to the map edge can be hundreds of pixels farther than one just clear of a panel.
      // Fractional camera positions can put equal gaps a rounding error apart. Keep the preferred side within half a pixel.
      const distance = Math.max(gap, apart(box(c), hexBox));
      if (k < bestCost || distance < bestGap - 0.5) { best = c; bestCost = k; bestGap = distance; }
      if (bestCost === 0 && bestGap < gap + 0.5) break;
    }
    return { best, cost: bestCost };
  };
  // The far edges are a last resort: only when every spot beside the target covers the unit or a panel
  // (a spot beside it that only overlaps the sidebar or the route stays beside it).
  const near = pick(beside);
  const far = near.cost >= PANEL ? pick(edges) : { best: undefined, cost: Infinity };
  const best = far.cost < near.cost ? far.best : near.best;
  return best ?? { left: clampX(beside[0].left), top: clampY(beside[0].top) };
}

// Only the desktop battle hover opts in, after its width has been chosen (#3867).
// Keep the original obstacles by identity: an equal score could hide a different city.
export function closerForecast(
  at: { left: number; top: number },
  hex: { x: number; y: number; r: number },
  size: { width: number; height: number },
  area: Box,
  avoid: Box[],
  more: CardObstacles,
) {
  const { width, height } = size;
  const target = { left: hex.x - hex.r, right: hex.x + hex.r, top: hex.y - hex.r, bottom: hex.y + hex.r };
  const original = { ...at, right: at.left + width, bottom: at.top + height };
  const limit = apart(original, target) - hex.r;
  if (limit < 0 || !more.banners?.length) return at;
  // A clipped edge can still leave the name readable (Bern at x=600). Protect
  // the centre of each banner separately, using only the supplied rectangles.
  const names = more.banners.map((b) => ({ ...b, left: (b.left + b.right) / 2, right: (b.left + b.right) / 2 }));
  const clear = [...avoid, ...(more.missionsAndDock ?? []), ...more.banners, ...names, ...(more.soft ?? []), ...(more.route?.tiles ?? []), ...(more.picks ?? [])]
    .filter((b) => !hits(original, b));
  if (more.unit && !hits(original, more.unit)) clear.push(more.unit);
  const lowest = area.bottom - height - 8;
  if (lowest < area.top + 8) return at;
  const centre = Math.max(area.top + 8, Math.min(lowest, hex.y - height / 2));
  const lanes = more.banners.flatMap((b) => [b.right + 10, b.left - width - 10])
    .filter((x) => x >= area.left + 8 && x + width <= area.right - 8);
  let best = at, bestGap = Infinity;
  for (const top of [centre, area.top + 8, lowest]) {
    for (const left of lanes) {
      const b = { left, top, right: left + width, bottom: top + height };
      const distance = apart(b, target);
      if (distance > limit || distance >= bestGap - 0.5 || hits(b, target)) continue;
      if (clear.some((o) => hits(b, o)) || more.controls?.some((o) => covered(b, o) > covered(original, o))) continue;
      best = { left, top };
      bestGap = distance;
    }
  }
  return best;
}
