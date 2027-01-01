// Screen tour, what a building really gives its city (#4777): an ordinary city, an Egyptian one, one that shares Food by
// road, a Mongol one whose Roadworks open the Silk Road, new Walls in the first and the last era, the next Upgrade Walls, and the two longest cards.
// Run alone with `npx playwright test e2e/tour/build-row-gains`. Shots land in test-results/screen-tour/<size>/build-row-gains/.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { eightCities } from '../../src/test/revenueOfficeFixture';
import { TECHS } from '../../src/data';
import type { BuildingKind, Faction, TechId } from '../../src/types';
import { SIZES, loadFixture, parkMouse, selectThing, shot } from './helpers';

test.describe.configure({ mode: 'parallel' });

const CASES: { name: string; faction: Faction; techs?: TechId[]; buildings?: BuildingKind[]; road?: boolean; fed?: boolean; row: string; text: RegExp; tip: RegExp; full?: RegExp }[] = [
  { name: 'ordinary', faction: 'Rome', techs: ['CropRotation', 'Guilds'], row: 'b:Workshop', text: /^\+3 Production$/, tip: /^\+3 Production\./ },
  { name: 'forge', faction: 'Rome', techs: ['IronWorking', 'Guilds'], buildings: ['Workshop'], row: 'b:Forge', text: /^\+\d+ Production · Turns 2 Iron and 1 Coal into 3 Steel$/, tip: /^\+\d+ Production\./ },
  { name: 'factory', faction: 'Germany', techs: ['IronWorking', 'Industrialization'], buildings: ['Forge'], road: true, row: 'b:Factory', text: /^\+\d+ Production · Turns 2 Steel and 1 Coal into 3 Machines · −1 Food \(before Food is shared\)$/, tip: /\+\d+ Production, −1 Food \(before Food is shared\)\./ },
  { name: 'germany', faction: 'Germany', row: 'b:Workshop', text: /^\+\d+ Production.* · −1 Food$/, tip: /Production, −1 Food\./ },
  { name: 'egypt', faction: 'Egypt', row: 'b:Granary', text: /^\+5 Food\. Surplus Food builds$/, tip: /\+5 Food\. Surplus Food builds\./ },
  { name: 'road-linked', faction: 'Rome', road: true, row: 'b:Granary', text: /^\+2 Food \(before Food is shared\)$/, tip: /\+2 Food \(before Food is shared\)\./ },
  { name: 'road-linked-library', faction: 'Rome', techs: ['Writing'], road: true, row: 'b:Library', text: /^\+\d+ Science$/, tip: /^\+\d+ Science\./, full: /with nothing being built\.\s*Science/ },
  { name: 'silk-road', faction: 'Mongols', techs: ['Engineering'], row: 'b:Roadworks', text: /^\+2 Gold; links cities/, tip: /Includes 1 Gold from the Silk Road\./ },
  { name: 'road-food', faction: 'Rome', techs: ['Engineering'], fed: true, row: 'b:Roadworks', text: /^\+1 Gold; links cities/, tip: /Your cities would gain about \d+ Food a turn from sharing\./ },
  { name: 'walls', faction: 'Rome', techs: ['Masonry'], row: 'b:Walls', text: /^\+10 city strength and \d+ Walls health\. Fires when complete$/, tip: /^Finished defenses give \+10 city strength and \d+ Walls health\.Hits land on the Walls first/ },
  { name: 'walls-late', faction: 'Switzerland', techs: TECHS, row: 'b:Walls', text: /^\+23 city strength and 500 Walls health\. Fires when complete$/, tip: /^Finished defenses give \+23 city strength and 500 Walls health\.Hits land on the Walls first/ },
  { name: 'walls-upgrade', faction: 'Athens', techs: ['Masonry'], buildings: ['Walls'], row: 'b:UpgradeWalls', text: /^\+10 Walls health \(stacks up to 150\)$/, tip: /^Adds 10 Walls health, up to 150, and repairs the Walls immediately\./ },
  // The two longest cards: every technology, goods to pay, two changed yields, or corruption on all four.
  { name: 'longest-factory', faction: 'Germany', techs: TECHS, buildings: ['Walls', 'Forge', 'Mill', 'Bank', 'University'], road: true, row: 'b:Factory', text: /^\+8 Production · .*Machines/, tip: /^\+8 Production, −1 Food/, full: /Food14 → 13Industry−1/ },
  { name: 'longest-office', faction: 'India', techs: TECHS, road: true, row: 'b:Market', text: /^\+3 Gold, and wins back 5 Food/, tip: /Revenue Office replaces Market\./, full: /Corruption\+5/ },
  // Nothing changes the listed yields here, so the row reads as it always has.
  { name: 'unchanged', faction: 'Rome', row: 'b:Workshop', text: /^\+2 Production$/, tip: /^\+2 Production/ },
];

for (const size of SIZES) test.describe(`build row gains ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  for (const c of CASES) test(c.name, async ({ page }) => {
    const { fixture: f, noOffice: id } = structuredClone(eightCities());
    f.players[0].faction = c.faction; f.setup.players[0].faction = c.faction;
    f.players[0].techs = [...new Set([...f.players[0].techs, ...(c.techs ?? [])])];
    // A new game has Industry on.
    Object.assign(f.setup, { industry: true, rule_experiments: { ...f.setup.rule_experiments, industry: true } });
    const city = f.cities.find((x) => x.id === id)!;
    if (c.buildings) { city.buildings = c.buildings; city.wallsLevel = 1; }
    if (c.name.startsWith('longest')) city.population = 8;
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
    // A short row at this width.
    const lines = await line.evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)));
    expect(lines).toBeLessThanOrEqual(/factory|office/.test(c.name) ? 4 : /Roadworks|:Walls|Forge/.test(c.row) ? 3 : 2);
    if (!c.full) return;
    await parkMouse(page);
    await row.locator('.tip-info').click();
    await expect(page.locator('.tip-bubble:visible')).toContainText(c.full);
    // The whole card is in view, down to its history link (#5015).
    await expect(tip.getByRole('button', { name: /^History of / })).toBeInViewport({ ratio: 0.95 });
    expect(await tip.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await shot(page, size, `${c.name}-full`);
  });
});
