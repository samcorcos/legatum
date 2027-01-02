import { describe, expect, it } from 'vitest';
import { RULES, treeTechs } from '../data';
import type { TechId, TechOption } from '../types';
import { cardWidth, drawnPrerequisites, linkPath, techTreeLayout, treeMetrics, TREE_LANES } from './techTreeLayout';

const option = (tech: TechId, era: number, prerequisites: TechId[] = []): TechOption => ({ tech, era, prerequisites, researchable: false, cost: { total: 1, parts: [] }, turns: 1, known_by: 0 });
const standard = RULES.techs as unknown as Record<TechId, { era: number; prerequisites: TechId[] }>;
const changed = RULES.industry.techs as unknown as Partial<Record<TechId, { prerequisites: TechId[] }>>;
const tree = (industry: boolean, skip?: TechId) => treeTechs(industry).filter((t) => t !== skip)
  .map((t) => option(t, standard[t].era, ((industry && changed[t]?.prerequisites) || standard[t].prerequisites).filter((p) => p !== skip)));

/** Every corner of a link's path, curves included: a curve stays inside the box of its four points. */
const corners = (d: string) => {
  const points: [number, number][] = [];
  let x = 0, y = 0;
  for (const [, op, args] of d.matchAll(/([MHC])([^MHC]*)/g)) {
    const n = args!.trim().split(/[ ,]+/).map(Number);
    if (op === 'H') x = n[0]!;
    else { x = n.at(-2)!; y = n.at(-1)!; }
    points.push([x, y]);
  }
  return points;
};

describe.each([['the game', true, undefined], ['a people without Horsemanship', true, 'Horsemanship'], ['a people without Sailing', true, 'Sailing'], ['the older rules', false, undefined]] as const)('the tree of %s', (_, industry, skip) => {
  const catalog = tree(industry, skip), m = treeMetrics(480), benefits = (t: TechId) => 1 + t.length % 4;
  const layout = techTreeLayout(catalog, m, benefits);

  it('fits five lanes, with every technology after all it needs', () => {
    expect(layout.lanes).toBe(TREE_LANES);
    expect(layout.height).toBeLessThanOrEqual(480);
    expect(new Set([...layout.positions.values()].map((p) => `${p.column},${p.lane}`)).size).toBe(catalog.length);
    for (const t of catalog) for (const p of t.prerequisites ?? []) expect(layout.positions.get(p)!.column, `${p} before ${t.tech}`).toBeLessThan(layout.positions.get(t.tech)!.column);
    for (const band of layout.bands) for (const t of band.techs) {
      expect(layout.positions.get(t)!.x).toBeGreaterThan(band.x);
      expect(layout.positions.get(t)!.x).toBeLessThan(band.x + band.width);
    }
  });

  it('never draws a line behind a card it does not belong to', () => {
    for (const link of layout.links) {
      const points = corners(linkPath(layout, link, (t) => cardWidth(benefits(t), m) / 2).line);
      for (let i = 1; i < points.length; i++) {
        const [a, b] = [points[i - 1]!, points[i]!];
        for (const [id, p] of layout.positions) if (id !== link.from && id !== link.to) {
          const w = cardWidth(benefits(id), m) / 2, h = m.cardHeight / 2;
          const crosses = Math.max(a[0], b[0]) > p.x - w && Math.min(a[0], b[0]) < p.x + w && Math.max(a[1], b[1]) > p.y - h && Math.min(a[1], b[1]) < p.y + h;
          expect(crosses, `${link.from} → ${link.to} crosses ${id}`).toBe(false);
        }
      }
    }
  });
});

it('draws a line only for a prerequisite that nothing else on the tree already says', () => {
  const catalog = [option('Writing', 0), option('Masonry', 0), option('Mathematics', 1, ['Writing']), option('Engineering', 1, ['Mathematics', 'Writing']), option('Machinery', 2, ['Engineering', 'Masonry'])];
  const drawn = drawnPrerequisites(catalog);
  expect(drawn.get('Engineering')).toEqual(['Mathematics']);
  // Two eras back: the era's heading says it needs all of them.
  expect(drawn.get('Machinery')).toEqual(['Engineering']);
});

it('draws nothing to a technology the people skip', () => {
  const layout = techTreeLayout([option('Masonry', 0), option('IronWorking', 1, ['BronzeWorking'])]);
  expect(layout.links).toEqual([]);
  expect(layout.positions.has('IronWorking')).toBe(true);
});

it('fits any visible height down to a readable floor, without scrolling', () => {
  // 400 is the finished tree at 1000x600, with the choice for your Science above it.
  for (const visible of [400, 480, 760]) {
    const m = treeMetrics(visible);
    expect(techTreeLayout(tree(true), m).height, `at ${visible}`).toBeLessThanOrEqual(visible);
    expect(m.cardHeight).toBeGreaterThanOrEqual(58);
  }
});
