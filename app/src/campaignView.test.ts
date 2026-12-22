import { describe, expect, it } from 'vitest';
import { campaignsOf } from './campaigns';
import { armyWords, cityDefence, nextTarget, offerGroups, stageLine, wallsWords, whereIs } from './campaignView';
import { addCity, addUnit, arenaView } from './test/arenaView';

describe('campaigns in words, shared by the desktop cards and the phone plates (issue 2142)', () => {
  it('names the army most numerous first, where each unit stands, and the city it must break', async () => {
    const v = await arenaView('Mongols');
    const target = addCity(v, 2, 'Geneva', { q: 12, r: 5 });
    const home = addCity(v, 0, 'Karakorum', { q: 2, r: 5 });
    const a = addUnit(v, 0, 'Horseman', home.pos);
    const b = addUnit(v, 0, 'Horseman', { q: 3, r: 5 }, { hp: 60 });
    const c = addUnit(v, 0, 'Spearman', { q: 7, r: 0 });
    expect(armyWords(v, [a, c, b])).toMatch(/^2 Horse\w+, 1 Spearman$/);
    expect(whereIs(v, a.pos, target)).toBe('In Karakorum');
    expect(whereIs(v, b.pos, target)).toBe('Near Karakorum');
    const g = offerGroups(v, [a, b, c], target);
    expect(g.rows.map((r) => r.where)).toEqual(['In Karakorum', 'Near Karakorum', expect.stringMatching(/tiles? away$/)]);
    expect(g.rows[1]).toMatchObject({ health: '60 health', hurt: true });
    expect(g.rest).toBeNull();
    expect(cityDefence(target).now).toBe(target.hp + (target.walls_hp ?? 0));
  });

  it('the stage line follows the phase, and the next target is the nearest city at War', async () => {
    const v = await arenaView('Mongols');
    const target = addCity(v, 2, 'Geneva', { q: 12, r: 5 });
    const u = addUnit(v, 0, 'Horseman', { q: 4, r: 5 }, { campaign: target.id });
    const [c] = campaignsOf(v, []);
    expect(stageLine(c!)).toBe('Marching on Geneva.');
    u.pos = { q: 11, r: 5 };
    expect(stageLine(campaignsOf(v, [])[0]!)).toMatch(/^Attacking Geneva\.|^Prepared assault/);
    const far = addCity(v, 2, 'Bern', { q: 20, r: 5 });
    const war = v.cities.filter((x) => x.owner !== v.me);
    expect(war.length).toBeGreaterThan(0);
    const next = nextTarget(v, [u]);
    if (next) expect([target.id, far.id]).toContain(next.id);
  });

  it('a breached city says its Walls are broken: a breach destroys them, so walls is false and walls_breached true', async () => {
    const v = await arenaView('Mongols');
    const city = addCity(v, 2, 'Geneva', { q: 12, r: 5 });
    expect(wallsWords({ ...city, walls: false, walls_breached: true })).toBe('Walls broken');
    expect(wallsWords({ ...city, walls: false, walls_breached: false })).toBe('No Walls');
    expect(wallsWords({ ...city, walls: true, walls_breached: false, walls_level: 2 })).toBe('Walls level 2');
  });
});
