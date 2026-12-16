// Target tags (issue 2112): what a tap would attack is what gets a tag, and each tag reads the shared forecast model.
import { describe, expect, it, vi } from 'vitest';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast } from '../types';
import { landTargets, MAX_TAGS, placeTags, unitTags } from './targetTags';

const at = (q: number, r: number) => ({ q, r });
const hit = (dealt: number, win = 0): BattleForecast => ({
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: win, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: dealt, attacker_hp: 100, defender_hp: 100, ranged: true,
});

describe('target tags', () => {
  it('a unit that fights at range tags what it can shoot in range, cities included, never a friend or what is out of range', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const near = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(12, 5));
    addUnit(v, 1, 'Spearman', at(7, 5));
    const city = addCity(v, 2, 'Nicaea', at(6, 7));
    const targets = landTargets(v, archer);
    expect(targets.map((t) => t.at)).toEqual(expect.arrayContaining([near.pos, city.pos]));
    expect(targets).toHaveLength(2);
    expect(targets.every((t) => t.mode === 'Ranged')).toBe(true);
  });

  it('a melee unit tags what it can reach this turn; a unit of someone else, or a locked garrison, tags nothing', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', at(6, 5));
    const near = addUnit(v, 2, 'Archer', at(7, 5));
    addUnit(v, 2, 'Archer', at(14, 5));
    expect(landTargets(v, spear)).toEqual([{ at: near.pos, mode: 'Melee' }]);
    expect(landTargets(v, { ...spear, owner: 2 })).toEqual([]);
    expect(landTargets(v, { ...spear, occupation_lock: 3 } as typeof spear)).toEqual([]);
  });

  it('each tag is the forecast in a few characters, nearest first, capped, and a target core cannot forecast has none', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const a = addUnit(v, 2, 'Spearman', at(7, 5));
    const b = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(6, 6));
    const forecast = vi.fn((_u: number, h: { q: number; r: number }) => (h.q === 7 ? hit(100, 100) : h.q === 8 ? hit(30) : null));
    const tags = unitTags(v, archer, [], forecast);
    expect(tags).toEqual([{ hex: a.pos, text: '−100 ✕', tone: 'kill' }, { hex: b.pos, text: '−30', tone: 'hit' }]);
    expect(forecast).toHaveBeenCalledTimes(3);
    expect(MAX_TAGS).toBeLessThanOrEqual(12);
  });

  it('a tag sits above its hex, above a city banner so the name reads, and out from under the chrome', () => {
    const screen = (h: { q: number; r: number }) => ({ x: h.q * 100, y: 300 });
    // Plain hex: above it.
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [] })[0]).toEqual({ x: 200, y: 300 - 30 * 0.92 });
    // A city: above its banner's top edge.
    const banner = { hex: at(2, 0), box: { left: 160, right: 240, top: 240, bottom: 270 } };
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [banner], keepOut: [] })[0]).toEqual({ x: 200, y: 228 });
    // Under a medallion: below the hex instead.
    const medallion = { left: 150, right: 250, top: 200, bottom: 290 };
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [medallion] })[0]).toEqual({ x: 200, y: 300 + 30 * 0.62 });
    // Nowhere clear of the chrome: not drawn.
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [{ left: 0, right: 1000, top: 0, bottom: 1000 }] })[0]).toBeNull();
  });

  it('a target beside a city never covers its banner: the tag goes just above or below the banner instead', () => {
    const screen = (h: { q: number; r: number }) => ({ x: h.q * 100, y: 300 });
    const overlaps = (s: { x: number; y: number } | null, k: { left: number; right: number; top: number; bottom: number }, w = 40) =>
      !!s && s.x - w / 2 < k.right && k.left < s.x + w / 2 && s.y - 10 < k.bottom && k.top < s.y + 10;
    // A neighbouring city's wide banner lies across both targets' hexes, so above, below and beside each hex all hit it.
    const banner = { hex: at(2, 1), box: { left: 50, right: 350, top: 280, bottom: 320 } };
    const two = placeTags([{ hex: at(2, 0), w: 40 }, { hex: at(3, 0), w: 40 }], screen, 30, { banners: [banner], keepOut: [] });
    expect(two).toEqual([{ x: 200, y: 268 }, { x: 300, y: 268 }]);
    expect(two.some((s) => overlaps(s, banner.box))).toBe(false);
    // Crowded: with below the banner under the chrome and wide tags, a second tag on the same hex overlaps the first tag, never the banner.
    const chrome = { left: 0, right: 1000, top: 322, bottom: 1000 };
    const crowd = placeTags([{ hex: at(2, 0), w: 120 }, { hex: at(2, 0), w: 120 }], screen, 30, { banners: [banner], keepOut: [chrome] });
    expect(crowd).toEqual([{ x: 200, y: 268 }, { x: 200, y: 268 }]);
    expect(crowd.some((s) => overlaps(s, banner.box, 120))).toBe(false);
  });
});
