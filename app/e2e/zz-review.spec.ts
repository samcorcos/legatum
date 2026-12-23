import { mkdirSync, appendFileSync } from 'node:fs';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { improvementCity } from '../src/test/improvementsFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { spawnUnit, refreshVision } from '../src/test/fixtureEngine';
import { ring, fromOffset } from '../src/hex';
import { loadFixture, selectThing } from './tour/helpers';
const out = process.env.REVIEW_OUT!; mkdirSync(out, { recursive: true });
const L: any = { Spearman: ['Bulwark','HoldTheLine','Stalwart'], Archer: ['Volley','Overwatch','Bombardment'], Horseman: ['Charge','HeavyArmour','Pursuit'], Fighter: ['Dogfighter','PrecisionBombing','Ace'] };
type Sc = { kind: string; n: number; xp?: number; faction?: string; patch?: any; name?: string; rename?: boolean; rival?: boolean; inCity?: string; rowner?: string; enemy?: boolean; hp?: number; free?: boolean; choose?: boolean };
const LONG = 'The Unbroken Wall of Thermopylae';
const scenes: Record<string, Sc> = {
  'spear-t2': { kind: 'Spearman', n: 1, xp: 46 }, 'spear-t3': { kind: 'Spearman', n: 2, xp: 90 },
  'spear-t3-athens': { kind: 'Spearman', n: 2, xp: 90, faction: 'Athens' },
  'archer-t1': { kind: 'Archer', n: 0, xp: 16 }, 'archer-t3': { kind: 'Archer', n: 2, xp: 90 },
  'horse-t3': { kind: 'Horseman', n: 2, xp: 90 },
  'fighter-t3': { kind: 'Fighter', n: 2, xp: 90 },
  'rename-open': { kind: 'Spearman', n: 2, xp: 90, rename: true },
  'named-long': { kind: 'Spearman', n: 2, xp: 90, name: LONG },
  'named-rename-open': { kind: 'Spearman', n: 3, xp: 90, name: LONG, rename: true, faction: 'Athens' },
  'perks3-none-waiting': { kind: 'Spearman', n: 3, xp: 95, faction: 'Athens' },
  'archer-3perks': { kind: 'Archer', n: 3, xp: 95, faction: 'Athens' },
  'damaged-t2': { kind: 'Spearman', n: 1, xp: 46, hp: 41, faction: 'Athens' },
  'damaged-t3-named-city': { kind: 'Spearman', n: 2, xp: 90, hp: 41, name: LONG, inCity: 'Constantinople Magna' },
  'incity-t2': { kind: 'Horseman', n: 1, xp: 46, inCity: 'Constantinople Magna' },
  'rival-long': { kind: 'Archer', n: 3, xp: 95, rival: true, name: LONG, rowner: 'Holy Roman Empire of Aachen' },
  'fighter-3perks-named-longcity': { kind: 'Fighter', n: 3, xp: 95, name: LONG, inCity: 'Constantinople Magna' },
  'fighter-t3-longcity': { kind: 'Fighter', n: 2, xp: 90, inCity: 'Constantinople Magna' },
  'fighter-rename-open': { kind: 'Fighter', n: 2, xp: 90, rename: true },
  'unsupplied': { kind: 'Spearman', n: 1, xp: 50, faction: 'Athens', patch: { unsupplied: 'Iron', unsupplied_loss: 6 } },
  'enemy-near': { kind: 'Spearman', n: 1, xp: 46, enemy: true, faction: 'Athens' },
  'enemy-near-archer': { kind: 'Archer', n: 1, xp: 46, enemy: true, faction: 'Athens' },
  'chosen-free': { kind: 'Spearman', n: 1, xp: 46, faction: 'Athens', free: true, choose: true },
  'settler': { kind: 'Settler', n: 0, xp: 0 },
  'fresh-archer-free': { kind: 'Archer', n: 0, xp: 0, free: true, faction: 'Athens' },
};
async function snap(page: any, tag: string) {
  await page.mouse.move(20, 25); await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}/${tag}.png`, animations: 'disabled' });
  const r = await page.locator('.unit-panel').first().evaluate((el: any) => { const b = el.querySelector('.unit-panel-body') ?? el, h = el.querySelector('.up-head') ?? el; const p = el.getBoundingClientRect();
    return { h: Math.round(p.height), over: b.scrollHeight - b.clientHeight, w: el.scrollWidth - el.clientWidth, head: Math.round(h.getBoundingClientRect().height),
      clip: [...el.querySelectorAll('*')].filter((x: any) => x.clientWidth && x.scrollWidth > x.clientWidth + 1 && getComputedStyle(x).overflow !== 'visible' || (x.getBoundingClientRect().right > p.right + 1 && x.getBoundingClientRect().width > 0)).map((x: any) => `${x.className}:${x.textContent.slice(0, 30)}`).slice(0, 6) }; });
  appendFileSync(`${out}/metrics.txt`, `${tag} ${JSON.stringify(r)}\n`);
}
for (const [w, h] of [[1000, 600], [1440, 900]] as const) test.describe(`${w}`, () => {
  test.use({ viewport: { width: w, height: h } });
  for (const [id, c] of Object.entries(scenes)) test(id, async ({ page }) => {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
    s.players[0].faction = (c.faction ?? 'Sparta') as any;
    if (c.rowner) s.players[1].name = c.rowner;
    if (c.inCity) s.cities[0].name = c.inCity;
    s.units = s.units.filter((u) => u.owner !== 0);
    const at = ring(s.cities[0].pos, 1);
    const p: any = { xp: c.xp, promotions: (L[c.kind] ?? []).slice(0, c.n), ...(c.name ? { name: c.name } : {}), ...(c.hp ? { hp: c.hp } : {}) };
    const u = c.kind === 'Fighter' ? null : Object.assign(spawnUnit(s, c.rival ? 1 : 0, c.kind as any, c.inCity ? s.cities[0].pos : at[1], false), p);
    if (!c.free) for (const x of [at[2], at[4]]) spawnUnit(s, 0, 'Phalangite', x, false);
    if (c.enemy) { spawnUnit(s, 1, 'Spearman', at[0], false); for (const r of (s.diplomacy as any)?.relations ?? []) r; }
    refreshVision(s);
    let save = coreFixture(s);
    if (!u) save = save.replace(/"next_unit_id":\d+/, '"next_unit_id":901').replace(/^\{/, `{"aircraft":[${JSON.stringify({ id: 900, kind: 'Fighter', city: s.cities[0].id, hp: 100, ...p })}],`);
    await loadFixture(page, save, s.turn);
    if (u) await selectThing(page, 'unit', u.id);
    else await page.evaluate(() => { const st = (window as any).legatum.getState(); st.set({ techOpen: false }); st.select({ kind: 'air', id: 900 }, true); });
    if (c.patch || c.enemy) await page.evaluate(({ id, patch, enemy }) => { const store = (window as any).legatum, s = store.getState(); const v = structuredClone(s.views[s.seat]); Object.assign(v.units.find((x: any) => x.id === id), patch ?? {});
      if (enemy && v.diplomacy) for (const k of Object.keys(v.diplomacy)) if (/war/i.test(k) && Array.isArray(v.diplomacy[k])) v.diplomacy[k] = [...v.diplomacy[k], v.players[1].team];
      store.setState({ views: s.views.map((x: any, i: number) => i === s.seat ? v : x) }); }, { id: u!.id, patch: c.patch, enemy: c.enemy });
    if (c.choose) await page.locator('.promote-choice').first().click();
    if (c.rename) await page.getByTestId('unit-rename-btn').click();
    await snap(page, `${w}-${id}`);
  });
  test('campaign', async ({ page }) => {
    const f = wallsFixture();
    const hs = [[5, 6], [6, 6], [5, 7]].map(([c, r]) => Object.assign(spawnUnit(f.fixture, 0, 'Horseman', fromOffset(c!, r!), false), { xp: 90, promotions: ['Charge', 'HeavyArmour'] }).id);
    refreshVision(f.fixture); f.fixture.turn = 100;
    await page.route('https://cinematics.playlegatum.com/**', () => {});
    await loadFixture(page, coreFixture(f.fixture), 100);
    await page.evaluate(({ hs, city }) => { const s = (window as any).legatum.getState(); s.set({ techOpen: false }); s.editOrders(() => hs.map((unit) => ({ type: 'SetCampaign', unit, city }))); s.select({ kind: 'unit', id: hs[0] }, true); }, { hs, city: f.open });
    await expect(page.getByTestId('campaign-card')).toBeVisible();
    await snap(page, `${w}-campaign`);
  });
});
