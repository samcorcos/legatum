// Screen tour, research, eras and tech unlocks. One of the domain slices of the old e2e/screen-tour.spec.ts; run it alone with
// `npx playwright test e2e/tour/research-unlocks`. Shots land in test-results/screen-tour/<size>/research-unlocks/.
import type { Page } from '@playwright/test';
import type { TechId } from '../../src/types';
import { test, expect, soloContext } from '../fixtures';
import { endPlanning, skipEraFilm } from '../turnActions';
import { coreFixture } from '../../src/test/coreFixture';
import { joinByRoad, researchFixture } from '../../src/test/researchFixture';
import { eraTechs, TECHS } from '../../src/data';
import { momentsForTurn } from '../../src/celebrate/moments';
import { contextFromViews, formatEvents } from '../../src/format';
import { withRace } from '../../src/test/raceFixture';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

// Each test starts from its own save, so tests can run on separate workers.
test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });


  test('research panel by faction: Byzantium, Mongol stepping stone, Switzerland, Athens', async ({ page, browser, baseURL }) => {
    test.setTimeout(120_000);
    const research = page.locator('dialog.tech-modal');
    const openResearch = async (p: Page) => {
      // The Research chip is the one top-bar opener.
      const opener = p.locator('.topbar .research-chip');
      await expect(opener).toBeVisible({ timeout: 5000 });
      await opener.click();
      await expect(p.locator('dialog.tech-modal')).toBeVisible();
    };
    /** Selecting a node opens its persistent benefit inspector without placing an order. */
    const inspectTech = async (p: Page, tech: string) => {
      const card = p.locator(`dialog.tech-modal[open] .tree-node[data-tech="${tech}"]`);
      await card.scrollIntoViewIfNeeded();
      await card.click();
      // The inspector remains visible beside the selected node.
      await expect(p.locator(`dialog.tech-modal .tree-inspector[data-tech="${tech}"]`)).toBeVisible();
      await p.mouse.move(2, 2); // off the card, so its art's hover card stays shut
    };
    const byzantiumResearch = researchFixture('Byzantium');
    await loadFixture(page, coreFixture(byzantiumResearch), 2);
    await openResearch(page);
    await expect(research.locator('.tree-inspector .benefit-ledger')).toHaveCount(1);
    await inspectTech(page, 'Writing');
    await expect(research.locator('.tree-inspector[data-tech="Writing"] .benefit-ledger')).toContainText('Library');
    await expect(research.locator('.tree-inspector[data-tech="Writing"] .benefit-ledger')).not.toContainText(/salvage/i);
    // Others know it, but no road joins them: no discount, and only how many know it.
    await expect(research.getByTestId('tree-discount')).toHaveText('2 other empires know it. Meet one of them and open a trade road to make this cheaper.');
    await shot(page, size, '60-research-byzantium');

    // The Mongols never raise Walls (rules 57): Masonry's card lists only its Quarry bonus for them.
    {
      const context0 = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context0.newPage();
        await loadFixture(p, coreFixture(researchFixture('Mongols')), 2);
        await openResearch(p);
        await inspectTech(p, 'Masonry');
        const masonry = p.locator('dialog.tech-modal .tree-inspector[data-tech="Masonry"] .benefit-ledger');
        await expect(masonry).not.toContainText('Walls');
        await expect(masonry).not.toContainText('city strength');
        await expect(masonry).not.toContainText('No benefit');
        await expect(masonry).toContainText('Quarries +1 Production');
        await shot(p, size, '61-research-mongols-stepping-stone');
      } finally { await context0.close(); }
    }

    for (const [faction, tech, name, file] of [
      ['Switzerland', 'Masonry', 'Alpine Redoubt', '62-research-switzerland'],
      ['Athens', 'Writing', 'Lyceum', '63-research-athens'],
    ] as const) {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        await loadFixture(p, coreFixture(researchFixture(faction)), 2);
        await openResearch(p);
        await inspectTech(p, tech);
        await expect(p.locator(`dialog.tech-modal .tree-inspector[data-tech="${tech}"] .benefit-ledger`)).toContainText(name);
        await expect(p.locator('dialog.tech-modal .tree-inspector .benefit-ledger')).not.toContainText('No benefit');
        await shot(p, size, file);
        if (faction === 'Athens') {
          // The era's progress pips name the exact count on hover.
          await p.locator('dialog.tech-modal .tree-era.current .tree-era-pips').hover();
          await expect(p.getByRole('tooltip')).toContainText(/\d+ of \d+ Ancient technologies known/);
          await shot(p, size, '63b-research-era-pips-tip');
        }
      } finally { await context.close(); }
    }
  });

  test('Science hover: the capital, cities and buildings, for Byzantium and a faction with a renamed Library', async ({ page, browser, baseURL }) => {
    // A University and Writing so the buildings line has something to add (legatum-ui: "Yield
    // hovers show where the number comes from").
    const byzantium = researchFixture('Byzantium');
    const byzantiumCapital = byzantium.cities.find((c) => c.owner === 0 && c.isCapital)!;
    byzantiumCapital.buildings = ['University'];
    byzantium.players[0].techs = [...byzantium.players[0].techs, 'Writing'];
    await loadFixture(page, coreFixture(byzantium), 2);
    const science = page.locator('.science-stat');
    await science.hover();
    const hover = page.locator('.science-hover');
    await expect(hover).toBeVisible();
    await expect(hover).toContainText('Capital');
    await expect(hover).toContainText('Buildings');
    await expect(hover).not.toContainText(/salvage|camp|knowledge from/i);
    await shot(page, size, '64-science-hover-byzantium');

    const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await context.newPage();
      const normal = researchFixture('Athens');
      const normalCapital = normal.cities.find((c) => c.owner === 0 && c.isCapital)!;
      normalCapital.buildings = ['Library']; // Athens' Lyceum, by its own rename.
      await loadFixture(p, coreFixture(normal), 2);
      await p.locator('.science-stat').hover();
      const normalHover = p.locator('.science-hover');
      await expect(normalHover).toBeVisible();
      await expect(normalHover).toContainText('Capital');
      await expect(normalHover).toContainText(/\d+ cit(y|ies)/);
      await expect(normalHover).toContainText('Buildings');
      await shot(p, size, '65-science-hover-faction');
    } finally { await context.close(); }
  });

  test('research stays focused on technologies before and after World Ages open', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, coreFixture(researchFixture('India')), 2);
    await page.locator('.topbar .research-chip').click();
    const research = page.locator('dialog.tech-modal');
    await expect(research.getByTestId('tech-tree')).toBeVisible();
    await shot(page, size, '90a-research-world-age-none');
    await page.evaluate((view) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      store.setState({ views: s.views!.map((x, i) => (i === s.seat ? view : x)) });
    }, await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); }).then((v) => withRace(v, { era: 3 })));
    await expect(research.getByTestId('tech-tree')).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '90b-research-world-age-open');
  });

  test('eras: the research screen with a forecast, the era-up card and a rival\'s era notice', async ({ page, browser, baseURL }) => {
    test.setTimeout(120_000);
    // Ancient: two techs known, Masonry researching with Writing queued behind it. A road joins the Mongols, so Writing is cheaper;
    // the third empire knows it too, but no road goes there.
    const ancient = researchFixture('India');
    joinByRoad(ancient, ancient.cities.findIndex((c) => c.owner === 0), ancient.cities.findIndex((c) => c.owner === 1));
    ancient.players[0].research = 'Masonry';
    ancient.players[0].research_queue = ['Masonry', 'Writing'];
    await loadFixture(page, coreFixture(ancient), 2);
    await page.locator('.topbar .research-chip').click();
    const research = page.locator('dialog.tech-modal');
    await expect(research.locator('.tree-node')).toHaveCount(TECHS.length);
    await expect(research.getByTestId('tree-order-badge')).toHaveText(['1', '2']);
    await research.locator('.tree-node[data-tech="Writing"]').click();
    await expect(research.getByTestId('tree-discount')).toHaveText('The Mongols make this 20% cheaper. 1 more empire knows it: meet that empire and open a trade road to save more.');
    await shot(page, size, '89-research-trade-road-discount');
    await research.locator('.tree-inspector summary').filter({ hasText: /^Research cost$/ }).click();
    // gate-allow: data.ts still says it
    await expect(research.locator('.tree-inspector')).toContainText(/Tech diffusion/);
    await research.locator('.tree-plan summary').click();
    await expect(research.locator('.tree-plan li')).toHaveCount(2);
    await expect(research.locator('.tree-plan li small').first()).toHaveText(/^Done turn \d+$/);
    await shot(page, size, '90-research-forecast');
    await research.getByRole('button', { name: 'Close research', exact: true }).click();

    // Entering the Classical era: the unlock card first, then the era card with the Classical technologies and the choice to make.
    const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await context.newPage();
      const finishing = researchFixture('India');
      finishing.players[0].techs = eraTechs(0).filter((tech) => tech !== 'Writing');
      finishing.players[0].research = 'Writing';
      finishing.players[0].research_queue = ['Writing'];
      finishing.players[0].science = 5000;
      await loadFixture(p, coreFixture(finishing), 2);
      await endPlanning(p);
      await expect(p.locator('.moment-card.unlock:not(.era-up)')).toBeVisible();
      await p.keyboard.press('Escape');
      // The era-up is the full-screen takeover (e2e/era-takeover.spec.ts has its own checks and shots).
      const era = p.getByTestId('era-takeover');
      await skipEraFilm(p);
      await expect(era).toContainText('The Classical Era');
      await expect(era).toContainText(`${eraTechs(1).length} to go`);
      await p.waitForTimeout(3200);
      await shot(p, size, '91-era-up-card');
      // A rival's era-up is a banner over the map. The first empire into an era is told by the World Age banner
      // instead (EraNotice skips first-in events since rules 50), so the notice shot is a rival following in.
      await p.keyboard.press('Escape');
      await expect(era).toHaveCount(0);
      await p.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ report: { turn: s.views![s.seat].turn, hash: 'era', lines: [[], []], events: [[{ type: 'EraEntered', player: 1, era: 3, first: false }], []] }, reportOpen: false });
      });
      const notice = p.getByTestId('era-notice');
      await expect(notice).toContainText(/entered the \w+ era$/);
      await expect(notice).not.toHaveClass(/\bfirst\b/);
      await shot(p, size, '92-era-notice');
    } finally { await context.close(); }
  });

  test('tech unlock card: every own tech, with a building to show or a stepping stone to continue from', async ({ page, browser, baseURL }) => {
    test.setTimeout(180_000);
    // Stages the report AND sets the same research in the store, so the card and the top bar agree.
    const unlockReport = async (p: Page, tech: TechId, researching = true) => {
      const current = researching ? 'Currency' as TechId : null;
      await p.evaluate((current) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ views: s.views!.map((v, i) => i === s.seat ? { ...v, research: { ...v.research, current, turns_left: current ? 12 : null } } : v) });
      }, current);
      const v = await p.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; });
      const events = [{ type: 'TechResearched' as const, player: v.me, tech }];
      const report = { turn: v.turn - 1, hash: '', events: [events], moments: [momentsForTurn(events, v.me, null, v)], alarms: [[]], lines: [formatEvents(events, contextFromViews(v, v))] };
      await p.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [] }), report);
    };
    await loadFixture(page, coreFixture(researchFixture('India')), 2);
    await unlockReport(page, 'BronzeWorking');
    const card = page.locator('.moment-card.unlock');
    // Playwright's "visible" is not enough: the primary button must sit fully inside the window (8.9.14 review: it was clipped at 1000x600).
    const expectPrimaryInView = async (p: Page) => {
      const edges = await p.locator('.moment-card.unlock .btn.primary').evaluate((el) => {
        const r = el.getBoundingClientRect();
        return { top: r.top, bottom: r.bottom, left: r.left, right: r.right, h: window.innerHeight, w: window.innerWidth };
      });
      expect(edges.top).toBeGreaterThanOrEqual(0);
      expect(edges.bottom).toBeLessThanOrEqual(edges.h);
      expect(edges.left).toBeGreaterThanOrEqual(0);
      expect(edges.right).toBeLessThanOrEqual(edges.w);
    };
    await expect(card).toContainText('Bronze Working');
    await expect(card).toContainText('Build a Workshop in any city: +2 Production');
    await expect(card.locator('.unlock-tile .unlock-kind').first()).toHaveText('Building');
    await expect(card.getByRole('button', { name: /^Show Workshop in / })).toBeVisible();
    await shot(page, size, '80-unlock-card');
    // Two unlocks: a unit and an effect share the card, each with its own line.
    await unlockReport(page, 'Feudalism');
    await expect(card).toContainText('Pikeman');
    await expect(card).toContainText('Mill');
    await expect(card.locator('.unlock-tile.unit')).toHaveCount(1);
    await expect(card.locator('.unlock-cost').filter({ hasText: 'From Phalangite' })).toHaveCount(1);
    await shot(page, size, '80b-unlock-card-two-unlocks');
    // Education has the University, with no world wonder and no resource reveal (Niter moved to Gunpowder, 2026-11-07).
    await unlockReport(page, 'Education');
    await expect(card).not.toContainText('Grand Canal');
    await expect(card.locator('.unlock-tile.building').filter({ hasText: 'University' }).locator('.unlock-art')).toBeVisible();
    for (const row of await card.locator('.unlock-tile').all()) {
      const r = (await row.boundingBox())!;
      expect(r.y).toBeGreaterThanOrEqual(0);
      expect(r.y + r.height).toBeLessThanOrEqual(size.height);
    }
    await expect(card).not.toContainText('Reveals');
    await expectPrimaryInView(page);
    await shot(page, size, '80h-unlock-card-education');
    // Each era's resource is revealed in the era it is used: Niter at Gunpowder (Renaissance). A short window (1000x600) uses the compact ledger so the Niter row is on screen (by rectangle, not DOM visibility).
    await unlockReport(page, 'Gunpowder');
    await expect(card).toContainText('Reveals Niter');
    for (const row of await card.locator('.unlock-tile').all()) {
      const r = (await row.boundingBox())!;
      expect(r.y).toBeGreaterThanOrEqual(0);
      expect(r.y + r.height).toBeLessThanOrEqual(size.height);
    }
    await expectPrimaryInView(page);
    await shot(page, size, '80h2-unlock-card-gunpowder');
    // Industrialization reveals Coal. Assembly Line unlocks the Highland Park Ford Plant.
    await unlockReport(page, 'Industrialization');
    await expect(card).toContainText('Reveals Coal');
    await expect(card).not.toContainText('Highland Park Ford Plant');
    await expectPrimaryInView(page);
    await shot(page, size, '80e-unlock-card-longest');
    await unlockReport(page, 'Combustion');
    await expect(card.locator('img[src*="improvement-oil-well"]')).toBeVisible();
    await expect(card).toContainText('Reveals Oil');
    const oilRows = await card.locator('.unlock-tile').allTextContents();
    expect(oilRows.findIndex((text) => text.includes('Reveals Oil'))).toBeLessThan(oilRows.findIndex((text) => text.includes('Oil Wells')));
    await shot(page, size, '80j-unlock-card-combustion-oil-well');
    // The Research Lab moved to Electronics; Electricity now unlocks the Stock Exchange.
    await unlockReport(page, 'Electricity');
    await expect(card).toContainText('Stock Exchange');
    await shot(page, size, '80k-unlock-card-electricity');
    await unlockReport(page, 'AutonomousSystems');
    await expect(card).toContainText('Reveals Silicon');
    await shot(page, size, '80k2-unlock-card-autonomous-systems');
    await unlockReport(page, 'ReplaceableParts');
    await expect(card).toContainText('Trench Infantry');
    await expect(card).toContainText('Units heal 5 more outside your territory');
    await unlockReport(page, 'AssemblyLine');
    await expect(card).toContainText('Highland Park Ford Plant');
    await unlockReport(page, 'Machinery');
    await expect(card).toContainText('Crossbowman');
    await unlockReport(page, 'Guilds');
    await expect(card).toContainText('Grand Canal');
    await expect(card).toContainText('+1 Production for each Workshop, Forge and Factory');
    await unlockReport(page, 'PrintingPress');
    await expect(card).toContainText('+1 Science for each Library, University and Research Lab');
    await expect(card).toContainText('+1 Gold for each Market and Bank');
    await unlockReport(page, 'StealthTechnology');
    await expect(card).toContainText('Stealth Fighter');
    await expect(card).toContainText('Stealth Bomber');
    // The units carry their own reach, guard, intercept and supply; the upgrade path is on each unit's row, with no separate upgrade or stats rule.
    await expect(card).toContainText('Strikes 7 tiles, guards 7');
    await expect(card).toContainText('Strikes and scouts anywhere on the map; only Stealth Fighters stop it');
    await expect(card).toContainText('10 Silicon');
    // Stealth aircraft upgrade from the Jet line since jets joined the air tree.
    await expect(card).toContainText('From Jet Fighter');
    await expect(card).toContainText('From Jet Bomber');
    await expect(card).not.toContainText('can upgrade');
    await expect(card).not.toContainText('Stealth aircraft use');
    await expect(card).toContainText('Hangars hold 3 aircraft');
    // No row of the card ends in an ellipsis: every rule wraps whole (8.9.23 review: "Fighters can upgrade to Stealth Fighters: range 7, guard …").
    const clipped = await card.locator('.unlock-name, .unlock-cost, .unlock-sentence').evaluateAll((els) => els.filter((el) => el.scrollWidth > el.clientWidth + 1 || getComputedStyle(el).textOverflow === 'ellipsis').map((el) => el.textContent));
    expect(clipped, 'no unlock row is clipped or ends in an ellipsis').toEqual([]);
    await expectPrimaryInView(page);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '80i-unlock-card-stealth');
    await unlockReport(page, 'FusionPower');
    await expect(card).toContainText('+5 Production in every city');
    await expect(card).toContainText('Factories, Stock Exchanges and Research Labs no longer need Coal or Oil');
    await unlockReport(page, 'RecursiveAi');
    await expect(card).toContainText('Reveal the whole map to your team; units still need sight');
    await expect(card).toContainText('+20% Production in every city');
    for (const [faction, tech, text, file] of [
      ['Byzantium', 'Writing', 'Build a Library in any city', '80f-unlock-card-library'],
      ['Switzerland', 'BronzeWorking', 'Build a Workshop in any city: +2 Production', '80c-unlock-card-switzerland'],
      ['Mongols', 'Masonry', 'Quarries upgrade: Deep Quarry (+1 Production)', '80d-unlock-card-stepping-stone'],
    ] as const) {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        await loadFixture(p, coreFixture(researchFixture(faction)), 2);
        // The Mongols' Masonry card is staged with no research set: Choose research is its primary (it unlocks nothing they can build).
        await unlockReport(p, tech, faction !== 'Mongols' || tech !== 'Masonry');
        await expect(p.locator('.moment-card.unlock')).toContainText(text);
        if (tech === 'Masonry') {
          await expect(p.locator('.moment-card.unlock .btn.primary')).toContainText('Choose research');
        }
        await shot(p, size, file);
      } finally { await context.close(); }
    }
    // The common real case: the engine finishes the last queued tech, so nothing is set to research next.
    const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await context.newPage();
      const state = researchFixture('India');
      state.players[0].research = 'Currency';
      state.players[0].science = 5000;
      await loadFixture(p, coreFixture(state), 2);
      await endPlanning(p);
      const real = p.locator('.moment-card.unlock');
      await expect(real).toContainText('No research is set.');
      await expect(real.getByRole('button', { name: /^Choose research/ })).toBeVisible();
      await shot(p, size, '80g-unlock-card-choose-research-real');
    } finally { await context.close(); }
  });

  test('paired era unlocks show two legible paintings', async ({ page }) => {
    const state = researchFixture('India');
    state.players[0].techs = [0, 1].flatMap(eraTechs);
    await loadFixture(page, coreFixture(state), 2);
    await page.locator('.topbar .research-chip').click();
    const crop = page.locator('dialog.tech-modal[open] .tree-node[data-tech="CropRotation"]');
    await crop.scrollIntoViewIfNeeded();
    await crop.click();
    const pair = page.locator('.tree-inspector .era-unlock-art.pair');
    await expect(pair.locator('img')).toHaveCount(2);
    const widths = await pair.locator('img').evaluateAll((images) => images.map((image) => image.getBoundingClientRect().width));
    expect(widths.every((width) => width >= 24)).toBe(true);
    await shot(page, size, '80l-crop-rotation-paired-unlock');
  });


  test('Egypt starts with Bronze Working known: five Ancient choices, its unlock and era-up cards', async ({ page, browser, baseURL }) => {
    test.setTimeout(150_000);
    const research = page.locator('dialog.tech-modal');
    // Egypt starts with Bronze Working known, leaving five available Ancient technologies. It can also research
    // Iron Working, which needs only Bronze Working (Horsemanship also needs Iron Working).
    const egypt = researchFixture('Egypt');
    egypt.players[0].techs = ['BronzeWorking'];
    await loadFixture(page, coreFixture(egypt), 2);
    // gate-allow: a screenshot name (egy-pt-top-bar), not the old pt-top class
    await shot(page, size, '93-egypt-topbar');
    await page.locator('.topbar .research-chip').click();
    await expect(research).toBeVisible();
    await expect(research.locator('.tree-node.available')).toHaveCount(eraTechs(0).length - 1 + 1);
    await expect(research.locator('.tree-node.available[data-tech="Sailing"]')).toHaveCount(1);
    await expect(research.locator('.tree-node.available[data-tech="IronWorking"]')).toHaveCount(1);
    await expect(research.locator('.tree-node.available[data-tech="Horsemanship"]')).toHaveCount(0);
    await expect(research.locator('.tree-node[data-tech="BronzeWorking"]')).toHaveCount(0);
    await expect(research).not.toContainText('No benefit');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '93-research-egypt-turn1');
    await research.getByRole('button', { name: 'Later eras' }).click();
    await shot(page, size, '93b-research-egypt-later-eras');
    // Compare: India on turn 1 with nothing known.
    {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        const india = researchFixture('India');
        india.players[0].techs = [];
        await loadFixture(p, coreFixture(india), 2);
        await shot(p, size, '94-india-topbar');
        await p.locator('.topbar .research-chip').click();
        await expect(p.locator('dialog.tech-modal[open] .tree-node.available')).toHaveCount(eraTechs(0).length);
        await p.mouse.move(5, size.height / 2);
        await shot(p, size, '94-research-india-turn1');
      } finally { await context.close(); }
    }
    // Egypt's Guilds card: the Workshop/Forge/Factory Production line is gone, and the Market and Bank line is there.
    {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        const mid = researchFixture('Egypt');
        mid.players[0].techs = [0, 1].flatMap(eraTechs);
        await loadFixture(p, coreFixture(mid), 2);
        await p.locator('.topbar .research-chip').click();
        const guilds = p.locator('dialog.tech-modal[open] .tree-node[data-tech="Guilds"]');
        await guilds.scrollIntoViewIfNeeded();
        await guilds.click();
        const benefits = p.locator('.tree-inspector .benefit-ledger');
        await expect(benefits).not.toContainText('Workshop, Forge and Factory');
        await expect(benefits).toContainText('+1 Gold for each Market and Bank');
        await p.mouse.move(5, size.height / 2);
        await shot(p, size, '95-research-egypt-medieval');
      } finally { await context.close(); }
    }
    // Writing is Egypt’s last Ancient technology: the unlock card comes before the era-up.
    {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        const finishing = researchFixture('Egypt');
        finishing.players[0].techs = eraTechs(0).filter((tech) => tech !== 'Writing');
        finishing.players[0].research = 'Writing';
        finishing.players[0].research_queue = ['Writing'];
        finishing.players[0].science = 5000;
        await loadFixture(p, coreFixture(finishing), 2);
        await endPlanning(p);
        await expect(p.locator('.moment-card.unlock:not(.era-up)')).toBeVisible();
        await p.mouse.move(5, size.height / 2);
        await shot(p, size, '96-egypt-unlock-writing');
        await p.keyboard.press('Escape');
        const era = p.getByTestId('era-takeover');
        await skipEraFilm(p);
        await expect(era).toContainText('The Classical Era');
        await p.waitForTimeout(3200);
        await shot(p, size, '97-egypt-era-up');
      } finally { await context.close(); }
    }
  });

  test('How to Play: Eras section', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^How to Play/ }).click();
    const guide = page.getByRole('dialog', { name: 'How to Play', exact: true });
    await guide.getByRole('button', { name: /Cities & research/ }).click();
    const h = guide.locator('.guide-page').getByRole('heading', { name: /^Eras and prerequisites/ });
    // Scroll only the page of the Guide: scrollIntoView also moves the whole dialog, its title out of the window.
    await h.evaluate((el) => { const page = el.closest('.guide-page')!; page.scrollTop += el.getBoundingClientRect().top - page.getBoundingClientRect().top; });
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '98-guide-eras');
  });

});
