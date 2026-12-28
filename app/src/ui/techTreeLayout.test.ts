import { expect, it } from 'vitest';
import { inTree, RULES, TECHS } from '../data';
import type { TechId, TechOption } from '../types';
import { techTreeLayout, treeMetrics, TREE_CARD_HEIGHT as H, TREE_CARD_WIDTH as W } from './techTreeLayout';
const option = (tech: TechId, era: number, prerequisites: TechId[] = []): TechOption => ({ tech, era, prerequisites, researchable: false, cost: { total: 1, parts: [] }, turns: 1, known_by: 0 });
const catalog = [option('Writing', 0), option('Masonry', 0), option('BronzeWorking', 0), option('Mathematics', 1, ['Writing']), option('Engineering', 1, ['Mathematics', 'Masonry']), option('IronWorking', 1, ['BronzeWorking']), option('Chivalry', 2, ['IronWorking']), option('Machinery', 2, ['Engineering', 'IronWorking'])];
it('places real prerequisites before their targets, including same-era dependencies', () => {
  const { positions, bands } = techTreeLayout(catalog);
  expect(positions.get('Engineering')!.column).toBeGreaterThan(positions.get('Mathematics')!.column);
  expect(bands[1].width).toBeGreaterThan(bands[0].width);
  expect(positions.size).toBe(catalog.length);
});
it('routes every segment outside every unrelated card, including long multi-column connections', () => {
  const { positions, links } = techTreeLayout(catalog);
  for (const edge of links) for (let i = 1; i < edge.points.length; i++) {
    const [a, b] = [edge.points[i - 1], edge.points[i]];
    for (const [id, p] of positions) {
      if (id === edge.from || id === edge.to) continue;
      const intersects = a[0] === b[0]
        ? a[0] > p.x && a[0] < p.x + W && Math.max(a[1], b[1]) > p.y && Math.min(a[1], b[1]) < p.y + H
        : a[1] > p.y && a[1] < p.y + H && Math.max(a[0], b[0]) > p.x && Math.min(a[0], b[0]) < p.x + W;
      expect(intersects, `${edge.from} → ${edge.to} crosses ${id}`).toBe(false);
    }
  }
});
it('does not invent links when a skipped technology is absent from the visible catalog', () => {
  const layout = techTreeLayout(catalog.filter(t => t.tech !== 'BronzeWorking'));
  expect(layout.links.some(l => l.from === 'BronzeWorking')).toBe(false);
  expect(layout.positions.has('IronWorking')).toBe(true);
});
it('fits five rows into any visible height down to a readable floor, without scrolling', () => {
  for (const visible of [420, 480, 760]) {
    const m = treeMetrics(visible);
    const { height } = techTreeLayout(catalog, m);
    expect(height, `at ${visible}`).toBeLessThanOrEqual(visible);
    expect(m.cardHeight).toBeGreaterThanOrEqual(60);
  }
  expect(treeMetrics(0).cardHeight).toBe(H);
});

it.each([false, true])('lays out the whole tree in five rows with no line behind a card (Industry: %s)', (industry) => {
  const standard = RULES.techs as unknown as Record<TechId, { era: number; prerequisites: TechId[] }>;
  const changed = RULES.industry.techs as unknown as Partial<Record<TechId, { prerequisites: TechId[] }>>;
  const tree = TECHS.filter((t) => inTree(t, industry))
    .map((t) => option(t, standard[t].era, (industry && changed[t]?.prerequisites) || standard[t].prerequisites));
  const m = treeMetrics(480);
  const { positions, links, height } = techTreeLayout(tree, m, industry);
  expect(height).toBeLessThanOrEqual(480);
  expect(new Set([...positions.values()].map((p) => `${p.x},${p.y}`)).size).toBe(tree.length);
  for (const { from, to, points } of links) for (let i = 1; i < points.length; i++) {
    const [a, b] = [points[i - 1]!, points[i]!];
    for (const [id, p] of positions) if (id !== from && id !== to) {
      const crosses = Math.max(a[0], b[0]) > p.x && Math.min(a[0], b[0]) < p.x + W && Math.max(a[1], b[1]) > p.y && Math.min(a[1], b[1]) < p.y + m.cardHeight;
      expect(crosses, `${from} → ${to} crosses ${id}`).toBe(false);
    }
  }
});
