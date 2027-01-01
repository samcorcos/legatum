// Screen tour, what a building really gives its city (#4777): an ordinary city, an Egyptian one, one that shares Food by
// road, a Mongol one whose Roadworks open the Silk Road, and the next Upgrade Walls.
// Run alone with `npx playwright test e2e/tour/build-row-gains`. Shots land in test-results/screen-tour/<size>/build-row-gains/.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { eightCities } from '../../src/test/revenueOfficeFixture';
import type { BuildingKind, Faction, TechId } from '../../src/types';
import { SIZES, loadFixture, parkMouse, selectThing, shot } from './helpers';

test.describe.configure({ mode: 'parallel' });

const CASES: { name: string; faction: Faction; techs?: TechId[]; buildings?: BuildingKind[]; road?: boolean; fed?: boolean; row: string; text: RegExp; tip: RegExp }[] = [
  { name: 'ordinary', faction: 'Rome', techs: ['CropRotation', 'Guilds'], row: 'b:Workshop', text: /^\+3 Production$/, tip: /^\+3 Production/ },
  { name: 'egypt', faction: 'Egypt', row: 'b:Granary', text: /^\+5 Food \(or build progress\)$/, tip: /\+5 Food/ },
  { name: 'road-linked', faction: 'Rome', road: true, row: 'b:Granary', text: /^\+2 Food \(before Food is shared\)$/, tip: /may keep a different amount/ },
  { name: 'silk-road', faction: 'Mongols', techs: ['Engineering'], row: 'b:Roadworks', text: /^\+2 Gold; links cities/, tip: /This includes the Silk Road/ },
  { name: 'road-food', faction: 'Rome', techs: ['Engineering'], fed: true, row: 'b:Roadworks', text: /^\+1 Gold; links cities/, tip: /sharing would add about \d+ Food a turn across your cities/ },
  { name: 'walls-upgrade', faction: 'Athens', techs: ['Masonry'], buildings: ['Walls'], row: 'b:UpgradeWalls', text: /^\+10 Walls health \(stacks up to 150\)$/, tip: /Adds \+10 Walls health \(up to 150\)/ },
  // Nothing changes the listed yields here, so the row reads as it always has.
  { name: 'unchanged', faction: 'Rome', row: 'b:Workshop', text: /^\+2 Production$/, tip: /^\+2 Production/ },
];

for (const size of SIZES) test.describe(`build row gains ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  for (const c of CASES) test(c.name, async ({ page }) => {
    const { fixture: f, noOffice: id } = structuredClone(eightCities());
    f.players[0].faction = c.faction; f.setup.players[0].faction = c.faction;
    f.players[0].techs = [...new Set([...f.players[0].techs, ...(c.techs ?? [])])];
    const city = f.cities.find((x) => x.id === id)!;
    if (c.buildings) { city.buildings = c.buildings; city.wallsLevel = 1; }
    if (c.fed) for (const x of f.cities.filter((x) => x.owner === 0)) x.buildings = ['Granary', 'Mill'];
    if (c.road) { f.road = f.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); f.roaded = true; }
    await loadFixture(page, coreFixture(f), 2);
    await selectThing(page, 'city', id);
    const row = page.locator(`.city-panel .production-choice[data-item="${c.row}"]`), line = row.locator('.prod-effect');
    await row.scrollIntoViewIfNeeded();
    await parkMouse(page);
    await shot(page, size, `${c.name}-row`);
    await row.locator('button.prod').hover();
    const tip = page.locator('.tip-bubble:visible');
    await expect(tip).toBeVisible();
    await shot(page, size, `${c.name}-details`);
    await expect(line).toHaveText(c.text);
    await expect(tip).toContainText(c.tip);
    // No longer than the listed summary was: three lines for Roadworks at 1000x600, two for the rest.
    const lines = await line.evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)));
    expect(lines).toBeLessThanOrEqual(c.row === 'b:Roadworks' ? 3 : 2);
  });
});
