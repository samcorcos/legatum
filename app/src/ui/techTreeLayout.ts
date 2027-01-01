import type { TechId, TechOption } from '../types';

/** The tree is never more than five lanes tall (Sam, 2027-01-01). A lane is a technology, or a line on its way past a column. */
export const TREE_LANES = 5;
/** The era headings above the first lane. */
export const TREE_HEAD = 36;
const PAD = 24;

/** Sizes for one window: everything on the canvas is drawn at `scale`. */
export interface TreeMetrics { scale: number; laneStep: number; cardHeight: number; gap: number }
/** Five lanes fill the tree's visible height. No height known (tests): full size. */
export function treeMetrics(visibleHeight: number): TreeMetrics {
  const laneStep = visibleHeight ? Math.max(70, Math.min(146, Math.floor((visibleHeight - TREE_HEAD - 6) / TREE_LANES))) : 132;
  const scale = laneStep / 132;
  return { scale, laneStep, cardHeight: Math.round(laneStep - 22 * scale), gap: Math.max(52, Math.round(76 * scale)) };
}

/** A full card's width, by how many benefits it pictures. Every technology keeps this much room in every state, so a
 * picture that grows into a card when it is queued never moves anything else. */
export const cardWidth = (benefits: number, { scale }: TreeMetrics) => benefits > 2 ? Math.max(236, Math.round(310 * scale)) : Math.max(212, Math.round(236 * scale));

/** A technology's place: the middle of its slot. */
export interface TreePosition { x: number; y: number; era: number; column: number; lane: number }
/** A line from a technology to one it opens, with the lanes it keeps in the columns between. */
export interface PrerequisiteLink { from: TechId; to: TechId; via: { column: number; lane: number }[] }

type Edges = Map<TechId, TechId[]>;

/** The prerequisites worth a line. One that another prerequisite already needs, and any from two or more eras back
 * (every technology there is needed anyway, and the era's heading says so), would only repeat what the tree shows. */
export function drawnPrerequisites(catalog: readonly TechOption[]): Edges {
  const byId = new Map(catalog.map((t) => [t.tech, t]));
  const memo = new Map<TechId, Set<TechId>>();
  const needs = (id: TechId): Set<TechId> => {
    const seen = memo.get(id);
    if (seen) return seen;
    const t = byId.get(id)!, all = new Set<TechId>();
    memo.set(id, all); // Also ends the walk on malformed metadata; core rejects cycles.
    for (const o of catalog) if (o.era <= t.era - 2) all.add(o.tech);
    for (const p of t.prerequisites ?? []) if (byId.has(p)) { all.add(p); for (const q of needs(p)) all.add(q); }
    return all;
  };
  return new Map(catalog.map((t) => {
    const direct = (t.prerequisites ?? []).filter((p) => byId.has(p));
    return [t.tech, direct.filter((p) => byId.get(p)!.era > t.era - 2 && !direct.some((q) => q !== p && needs(q).has(p)))];
  }));
}

interface Columns { column: Map<TechId, number>; first: Map<number, number>; count: number }

/** Each era owns neighbouring columns, and a technology stands after everything it needs. Where that would take more
 * than five lanes, technologies move to a later column of their era, and an era gains a column only when it must. */
function placeColumns(catalog: readonly TechOption[], edges: Edges): Columns {
  const eras = [...new Set(catalog.map((t) => t.era))].sort((a, b) => a - b);
  const era = new Map(catalog.map((t) => [t.tech, t.era]));
  const children = new Map<TechId, TechId[]>(catalog.map((t) => [t.tech, []]));
  for (const [id, parents] of edges) for (const p of parents) children.get(p)!.push(id);
  const depths = new Map<TechId, number>();
  const depth = (id: TechId): number => {
    const known = depths.get(id);
    if (known !== undefined) return known;
    depths.set(id, 0);
    const d = Math.max(0, ...edges.get(id)!.filter((p) => era.get(p) === era.get(id)).map((p) => depth(p) + 1));
    depths.set(id, d);
    return d;
  };
  const size = new Map(eras.map((e) => [e, 1 + Math.max(...catalog.filter((t) => t.era === e).map((t) => depth(t.tech)))]));
  const solve = () => {
    const first = new Map<number, number>();
    let count = 0;
    for (const e of eras) { first.set(e, count); count += size.get(e)!; }
    const column = new Map(catalog.map((t) => [t.tech, first.get(t.era)! + depth(t.tech)]));
    const load = () => {
      const lanes = new Array<number>(count).fill(0);
      for (const { tech } of catalog) {
        const at = column.get(tech)!, last = Math.max(at, ...children.get(tech)!.map((c) => column.get(c)! - 1));
        for (let c = at; c <= last; c++) lanes[c]!++;
      }
      return lanes;
    };
    const price = () => load().reduce((sum, n) => sum + Math.max(0, n - TREE_LANES) * 1000 + n, 0) + catalog.reduce((sum, t) => sum + (column.get(t.tech)! - first.get(t.era)! - depth(t.tech)) * .1, 0);
    let best = price();
    // The first era's own starting points stay in its first column: side by side means "any of these first".
    const movable = catalog.filter((t) => t.era !== eras[0] || edges.get(t.tech)!.length);
    const room = (id: TechId) => {
      const start = first.get(era.get(id)!)!;
      return [Math.max(start, ...edges.get(id)!.map((p) => column.get(p)! + 1)), Math.min(start + size.get(era.get(id)!)! - 1, ...children.get(id)!.map((c) => column.get(c)! - 1))] as const;
    };
    const attempt = (moves: [TechId, number][]) => {
      const was = moves.map(([id]) => [id, column.get(id)!] as const);
      for (const [id, c] of moves) column.set(id, c);
      const legal = moves.every(([id]) => { const [lo, hi] = room(id); return column.get(id)! >= lo && column.get(id)! <= hi; });
      const next = legal ? price() : Infinity;
      if (next < best - 1e-9) { best = next; return true; }
      for (const [id, c] of was) column.set(id, c);
      return false;
    };
    for (let better = true; better;) {
      better = false;
      for (const { tech } of movable) { const [lo, hi] = room(tech); for (let c = lo; c <= hi; c++) if (c !== column.get(tech) && attempt([[tech, c]])) better = true; }
      // One step alone can look worse: try pairs in the same or the next era too.
      if (!better) for (const a of movable) for (const b of movable) {
        if (a.tech >= b.tech || Math.abs(a.era - b.era) > 1) continue;
        for (const da of [-1, 1]) for (const db of [-1, 1]) if (attempt([[a.tech, column.get(a.tech)! + da], [b.tech, column.get(b.tech)! + db]])) better = true;
      }
    }
    return { column, first, count, load: load() };
  };
  let found = solve();
  // A wider era always gives its lines somewhere to go, so a handful of tries is plenty; a tree that can't fit still draws.
  for (let tries = 0; tries < 6 && Math.max(...found.load) > TREE_LANES; tries++) {
    const worst = found.load.indexOf(Math.max(...found.load));
    const e = [...eras].reverse().find((x) => found.first.get(x)! <= worst)!;
    size.set(e, size.get(e)! + 1);
    const wider = solve();
    if (Math.max(...wider.load) < Math.max(...found.load) || wider.load.filter((n) => n > TREE_LANES).length < found.load.filter((n) => n > TREE_LANES).length) found = wider;
    else { size.set(e, size.get(e)! - 1); break; }
  }
  return found;
}

/** Everything in one column, top to bottom: technologies, and `~id` for that technology's line going past. */
type Item = TechId | `~${TechId}`;

/** Gives every item a lane, so that lines run level where they can and seldom cross. */
function placeLanes(catalog: readonly TechOption[], edges: Edges, { column, count }: Columns) {
  const items: Item[][] = Array.from({ length: count }, () => []);
  for (const t of catalog) items[column.get(t.tech)!]!.push(t.tech);
  const children = new Map<TechId, TechId[]>(catalog.map((t) => [t.tech, []]));
  for (const [id, parents] of edges) for (const p of parents) children.get(p)!.push(id);
  const steps: [number, Item, Item][] = []; // From an item in this column to one in the next.
  for (const { tech } of catalog) {
    const at = column.get(tech)!, goals = children.get(tech)!, last = Math.max(at, ...goals.map((c) => column.get(c)!));
    let here: Item = tech;
    for (let c = at + 1; c <= last; c++) {
      for (const g of goals) if (column.get(g) === c) steps.push([c - 1, here, g]);
      if (c < last) { const pass: Item = `~${tech}`; items[c]!.push(pass); steps.push([c - 1, here, pass]); here = pass; }
    }
  }
  const lanes = Math.max(TREE_LANES, ...items.map((i) => i.length));
  const lane = items.map((list) => new Map(list.map((id, i) => [id, i + Math.floor((lanes - list.length) / 2)])));
  const between = Array.from({ length: count }, (_, c) => steps.filter(([from]) => from === c));
  const gutter = (c: number) => {
    const list = between[c] ?? [];
    let sum = 0;
    for (let i = 0; i < list.length; i++) {
      const [, a, b] = list[i]!, ya = lane[c]!.get(a)!, yb = lane[c + 1]!.get(b)!;
      const through = a[0] === '~' || b[0] === '~';
      sum += Math.abs(ya - yb) * (through ? 1.6 : 1);
      for (let j = 0; j < i; j++) {
        const [, a2, b2] = list[j]!;
        if ((ya - lane[c]!.get(a2)!) * (yb - lane[c + 1]!.get(b2)!) < 0) sum += 2.5;
      }
    }
    return sum;
  };
  // Sit near the middle, all else equal.
  const middle = (c: number) => [...lane[c]!.values()].reduce((sum, l) => sum + Math.abs(l - (lanes - 1) / 2) * .05, 0);
  const local = (c: number) => (c ? gutter(c - 1) : 0) + gutter(c) + middle(c);
  const arrange = (c: number) => {
    const list = items[c]!;
    let best = local(c), keep = new Map(lane[c]!);
    const used = new Array<boolean>(lanes).fill(false);
    const put = (i: number) => {
      if (i === list.length) { const cost = local(c); if (cost < best - 1e-9) { best = cost; keep = new Map(lane[c]!); } return; }
      for (let l = 0; l < lanes; l++) if (!used[l]) { used[l] = true; lane[c]!.set(list[i]!, l); put(i + 1); used[l] = false; }
    };
    const was = new Map(lane[c]!);
    put(0);
    lane[c] = keep;
    return [...keep].some(([id, l]) => was.get(id) !== l);
  };
  for (let sweep = 0, moved = true; moved && sweep < 12; sweep++) {
    moved = false;
    for (let i = 0; i < count; i++) if (arrange(sweep % 2 ? count - 1 - i : i)) moved = true;
  }
  return { lane, lanes };
}

interface Placement { columns: Columns; lane: Map<Item, number>[]; lanes: number; edges: Edges }
const placed = new Map<string, Placement>();
/** The same tree is placed once: where things stand depends only on the technologies and what they need, never on what is known or queued. */
function place(catalog: readonly TechOption[]): Placement {
  const key = catalog.map((t) => `${t.tech}:${t.era}:${(t.prerequisites ?? []).join()}`).join(';');
  let found = placed.get(key);
  if (!found) {
    const edges = drawnPrerequisites(catalog), columns = placeColumns(catalog, edges);
    found = { columns, edges, ...placeLanes(catalog, edges, columns) };
    placed.set(key, found);
  }
  return found;
}

/** Where every technology and line stands. `benefits` is how many pictures a technology's card shows. */
export function techTreeLayout(catalog: readonly TechOption[], metrics: TreeMetrics = treeMetrics(0), benefits: (tech: TechId) => number = () => 2) {
  const { columns: { column, first, count }, lane, lanes, edges } = place(catalog);
  const widths = new Array<number>(count).fill(0);
  for (const { tech } of catalog) widths[column.get(tech)!] = Math.max(widths[column.get(tech)!]!, cardWidth(benefits(tech), metrics));
  const slots: { left: number; width: number }[] = [];
  let x = PAD;
  for (const width of widths) { slots.push({ left: x, width }); x += width + metrics.gap; }
  const width = x - metrics.gap + PAD;
  const laneY = (l: number) => TREE_HEAD + (l + .5) * metrics.laneStep;
  const positions = new Map<TechId, TreePosition>(catalog.map(({ tech, era }) => {
    const c = column.get(tech)!, slot = slots[c]!, l = lane[c]!.get(tech)!;
    return [tech, { x: slot.left + slot.width / 2, y: laneY(l), era, column: c, lane: l }];
  }));
  const eras = [...first.keys()], start = (era: number) => slots[first.get(era)!]!.left - (era === eras[0] ? PAD : metrics.gap / 2);
  const bands = eras.map((era, i) => {
    const from = start(era), to = i + 1 < eras.length ? start(eras[i + 1]!) : width;
    return { era, x: from, width: to - from, techs: catalog.filter((t) => t.era === era).sort((a, b) => positions.get(a.tech)!.column - positions.get(b.tech)!.column || positions.get(a.tech)!.y - positions.get(b.tech)!.y).map((t) => t.tech) };
  });
  const links: PrerequisiteLink[] = [...edges].flatMap(([to, parents]) => parents.map((from) => ({
    from, to, via: Array.from({ length: column.get(to)! - column.get(from)! - 1 }, (_, i) => { const c = column.get(from)! + 1 + i; return { column: c, lane: lane[c]!.get(`~${from}`)! }; }),
  })));
  return { positions, slots, bands, links, lanes, laneY, width, height: TREE_HEAD + lanes * metrics.laneStep + 6 };
}
export type TreeLayout = ReturnType<typeof techTreeLayout>;

/** A link's curve, and the part of it that breaks any line it passes over: out of the right of one technology, level through the columns it passes, into the left of the next. */
export function linkPath(layout: TreeLayout, link: PrerequisiteLink, half: (tech: TechId) => number): { line: string; gaps: string } {
  const a = layout.positions.get(link.from)!, b = layout.positions.get(link.to)!;
  const stops = [
    { y: a.y, left: 0, right: a.x + half(link.from) },
    ...link.via.map(({ column, lane }) => { const s = layout.slots[column]!; return { y: layout.laneY(lane), left: s.left, right: s.left + s.width }; }),
    { y: b.y, left: b.x - half(link.to), right: 0 },
  ];
  let d = `M${stops[0]!.right},${a.y}`, gaps = '';
  for (let i = 1; i < stops.length; i++) {
    const from = stops[i - 1]!, to = stops[i]!, bend = (x: number) => Math.round(x * 10) / 10;
    // The bend stays in the gutter between the two columns, clear of any card beside it.
    const c = i === 1 ? a.column : link.via[i - 2]!.column, s = layout.slots[c]!, next = layout.slots[c + 1]!;
    const x1 = Math.max(from.right, s.left + s.width), x2 = Math.min(to.left, next.left), mid = (x1 + x2) / 2;
    d += from.y === to.y ? ` H${bend(to.left)}` : ` H${bend(x1)} C${bend(mid)},${from.y} ${bend(mid)},${to.y} ${bend(x2)},${to.y} H${bend(to.left)}`;
    // The middle of the bend: where it crosses other lines, and never where it joins one.
    if (from.y !== to.y) { const q = (k: number) => bend(from.y + (to.y - from.y) * k), h = (k: number) => bend(x1 + (x2 - x1) * k); gaps += `M${h(.342)},${q(.216)} C${h(.458)},${q(.384)} ${h(.542)},${q(.616)} ${h(.658)},${q(.784)}`; }
    if (i < stops.length - 1) d += ` H${bend(to.right)}`;
  }
  return { line: d, gaps };
}
