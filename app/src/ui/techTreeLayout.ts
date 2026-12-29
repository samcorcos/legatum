import { treeTechs } from '../data';
import type { TechId, TechOption } from '../types';

export const TREE_CARD_WIDTH = 288;
export const TREE_CARD_HEIGHT = 112;
export const TREE_COLUMN_STEP = 356;
const PAD = 24;
/** Era header (44 px) plus a gap: the first row starts below it. */
export const TREE_TOP = 52;
const ROWS_SHOWN = 5, ROW_GAP = 10, MIN_STEP = 72, MAX_STEP = 124;

export interface TreeMetrics { top: number; rowStep: number; cardHeight: number }
/** Rows sized so five fit the tree's visible height: the tree never scrolls vertically, it only gets
 * denser (down to a floor where text would stop being readable). No height known (tests): defaults. */
export function treeMetrics(visibleHeight: number): TreeMetrics {
  if (!visibleHeight) return { top: TREE_TOP, rowStep: TREE_CARD_HEIGHT + 24, cardHeight: TREE_CARD_HEIGHT };
  const rowStep = Math.max(MIN_STEP, Math.min(MAX_STEP, Math.floor((visibleHeight - TREE_TOP - 4) / ROWS_SHOWN)));
  return { top: TREE_TOP, rowStep, cardHeight: rowStep - ROW_GAP };
}

// Presentation order only, for both trees: each game reads the row without the technologies its tree leaves out.
// Requirements come exclusively from the core catalog.
const ROWS: TechId[][] = [
  ['Irrigation', 'Masonry', 'BronzeWorking', 'Currency', 'Writing', 'Sailing'],
  ['Mathematics', 'IronWorking', 'Horsemanship', 'CodeOfLaws', 'Philosophy', 'Engineering'],
  ['Feudalism', 'Machinery', 'Chivalry', 'CropRotation', 'Education', 'Guilds'],
  ['Gunpowder', 'PikeAndShot', 'MilitaryEngineering', 'Metallurgy', 'Banking', 'PrintingPress', 'ScientificMethod'],
  ['Rifling', 'Cannonry', 'MilitaryScience', 'Industrialization', 'Railways', 'SteamPower'],
  ['ReplaceableParts', 'Steel', 'Combustion', 'Flight', 'Electricity', 'AssemblyLine', 'Automobile'],
  ['MassMobilisation', 'Rocketry', 'ArmouredWarfare', 'AirPower', 'Electronics', 'Refrigeration', 'Penicillin'],
  ['MechanisedWarfare', 'Semiconductors', 'GuidedMissiles', 'CompositeArmour', 'JetEngines', 'GreenRevolution', 'NuclearFission'],
  ['Robotics', 'AutonomousSystems', 'FusionPower', 'StealthTechnology', 'RecursiveAi'],
];
export interface TreePosition { x: number; y: number; era: number; column: number }
export interface PrerequisiteLink { from: TechId; to: TechId; points: [number, number][]; path: string }

/** Era bands retain their historical order. A prerequisite within an era creates a real additional
 * column; there are no arbitrary horizontal offsets. Edges use row/column gutters, never card interiors. */
export function techTreeLayout(catalog: readonly TechOption[], metrics: TreeMetrics = treeMetrics(0), industry = false) {
  const { top: TOP, rowStep: ROW_STEP, cardHeight: H } = metrics;
  const positions = new Map<TechId, TreePosition>();
  const bands: { era: number; x: number; width: number; techs: TechId[] }[] = [];
  const byId = new Map(catalog.map(t => [t.tech, t]));
  const tree = new Set(treeTechs(industry));
  let nextColumn = 0;
  for (const era of [...new Set(catalog.map(t => t.era))].sort((a, b) => a - b)) {
    const order = (ROWS[era] ?? []).filter((id) => tree.has(id));
    const rank = (t: TechOption) => { const at = order.indexOf(t.tech); return at < 0 ? 99 : at; };
    const techs = catalog.filter(t => t.era === era).sort((a, b) => rank(a) - rank(b));
    const start = nextColumn;
    const visiting = new Set<TechId>();
    const columns = new Map<TechId, number>();
    const columnOf = (id: TechId): number => {
      const placed = positions.get(id)?.column ?? columns.get(id);
      if (placed !== undefined) return placed;
      const t = byId.get(id);
      if (!t || visiting.has(id)) return start; // Defensive render for malformed metadata; core rejects cycles.
      visiting.add(id);
      const column = Math.max(start, ...(t.prerequisites ?? []).filter(p => byId.has(p)).map(p => columnOf(p) + 1));
      visiting.delete(id);
      columns.set(id, column);
      return column;
    };
    // The first five technologies of an era's order take rows in order. The sixth sits beside the technology of its
    // own era that it needs (in the next column), or spills into the next column when all five rows are full, so an
    // era never grows a sixth row. It is the sixth by the era's order, not by how many are shown: a people that skips
    // a technology still sees it beside its parent.
    const rows = new Map<TechId, number>();
    const taken = new Set<string>();
    const beside = (t: TechOption) => rank(t) >= ROWS_SHOWN;
    let nextRow = 0;
    [...techs.filter(t => !beside(t)), ...techs.filter(beside)].forEach((t) => {
      let column = columnOf(t.tech);
      let row = nextRow;
      if (beside(t)) {
        const parent = (t.prerequisites ?? []).find(p => rows.has(p));
        const wanted = parent ? rows.get(parent)! : ROWS_SHOWN - 1;
        const pickRow = (col: number) => Array.from({ length: ROWS_SHOWN }, (_, r) => r)
          .filter(r => !taken.has(`${col}:${r}`))
          .sort((a, b) => Math.abs(a - wanted) - Math.abs(b - wanted) || a - b)[0];
        let free = pickRow(column);
        if (free === undefined) {
          column += 1;
          free = pickRow(column);
        }
        row = free ?? nextRow++;
      } else nextRow++;
      rows.set(t.tech, row);
      taken.add(`${column}:${row}`);
      positions.set(t.tech, { x: PAD + column * TREE_COLUMN_STEP, y: TOP + row * ROW_STEP, era, column });
    });
    nextColumn = 1 + Math.max(...techs.map(t => positions.get(t.tech)!.column));
    bands.push({ era, x: start * TREE_COLUMN_STEP, width: (nextColumn - start) * TREE_COLUMN_STEP, techs: techs.map(t => t.tech) });
  }
  const edges = catalog.flatMap(t => (t.prerequisites ?? []).flatMap(parent => {
    const a = positions.get(parent), b = positions.get(t.tech);
    return a && b && b.column > a.column ? [{ from: parent, to: t.tech, a, b }] : [];
  }));
  // Allocate distinct vertical tracks in each gutter so separate dependencies never look like a bus.
  const totalTracks = new Map<number, number>(), usedTracks = new Map<number, number>();
  for (const { a, b } of edges) for (const gutter of new Set([a.column, b.column - 1])) totalTracks.set(gutter, (totalTracks.get(gutter) ?? 0) + 1);
  const track = (gutter: number) => {
    const n = (usedTracks.get(gutter) ?? 0) + 1; usedTracks.set(gutter, n);
    return PAD + gutter * TREE_COLUMN_STEP + TREE_CARD_WIDTH + 6 + n * (TREE_COLUMN_STEP - TREE_CARD_WIDTH - 12) / ((totalTracks.get(gutter) ?? 0) + 1);
  };
  const links: PrerequisiteLink[] = edges.map(({ from, to, a, b }) => {
    const x = a.x + TREE_CARD_WIDTH, y = a.y + H / 2;
    const tx = b.x, ty = b.y + H / 2, first = track(a.column);
    const points: [number, number][] = b.column === a.column + 1
      ? [[x, y], [first, y], [first, ty], [tx, ty]]
      : [[x, y], [first, y], [first, a.y + H + (ROW_STEP - H) / 2], [track(b.column - 1), a.y + H + (ROW_STEP - H) / 2]];
    if (b.column !== a.column + 1) points.push([points.at(-1)![0], ty], [tx, ty]);
    return { from, to, points, path: points.map(([x, y], i) => `${i ? 'L' : 'M'}${x},${y}`).join(' ') };
  });
  return { positions, bands, links, cardHeight: H, width: nextColumn * TREE_COLUMN_STEP, height: TOP + (1 + Math.max(0, ...[...positions.values()].map(p => Math.round((p.y - TOP) / ROW_STEP)))) * ROW_STEP };
}
