// Industry (Beta) Slice 4B UI live Playwright playtest (#3333):
// 1. Advanced Setup Beta toggles (Provinces & Outposts)
// 2. Midgame Province Seat + Option B2 abstracted member city + explicit opt-in manual override
// 3. Conquest Disposition (Pending -> Annex / Occupy / Raze) + Occupied outpost on map (no red Build banner)
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { fromOffset } from '../src/hex';
import { TECHS, TECH_ERA } from '../src/data';

type GameWindow = Window & { legatum: typeof useGame };
declare const S: () => ReturnType<typeof useGame['getState']>;

const SHOT_DIR = process.env.SLICE4B_SHOT_DIR;
if (SHOT_DIR) mkdirSync(SHOT_DIR, { recursive: true });

async function capture(page: Page, info: { outputPath: (name: string) => string }, name: string) {
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const path = SHOT_DIR ? join(SHOT_DIR, `${name}.png`) : info.outputPath(`${name}.png`);
  await page.screenshot({ path });
}

/**
 * Patch a coreFixture JSON string with Industry Beta Slice 4B fields without corrupting
 * 64-bit integer `explored.words` bitsets.
 */
function buildIndustryBetaSave() {
  const setup = wallsFixture();
  const f = setup.fixture;
  f.turn = 110;
  f.setup.rule_experiments = { provinces: true };
  // Give player 0 every tech through era 6 (includes Feudalism, MassMobilisation, ArmouredWarfare).
  const p0 = f.players[0]!;
  p0.techs = TECHS.filter((id) => TECH_ERA[id] <= 6);

  // Create a second own city ("Agra") within 5 hexes of capital (own, at (3,5)) -> at (7,5)
  // Actually let's use existing cities: own (3,5) = Seat; convert walled (9,4) to own Annexed member ("Hamburg"),
  // convert bastion (17,4) to own Occupied outpost ("Berea") + a freshly conquered Pending city ("Nicaea")!
  const own = f.cities.find((c) => c.id === setup.own)!;
  own.name = 'Delhi';
  own.buildings = ['Walls', 'Roadworks', 'Granary', 'Workshop', 'Library'];

  // Move member city closer (within 6 tiles of Delhi at (3,5)) so it is governed by Delhi Seat.
  const member = f.cities.find((c) => c.id === setup.walled)!;
  member.owner = 0;
  member.founder = 0;
  member.name = 'Agra';
  member.pos = fromOffset(7, 5);
  member.buildings = ['Granary', 'Roadworks'];
  member.producing = null;
  member.population = 4;

  // Add an Occupied outpost at (10, 7) (no red Build banner!).
  const outpostId = f.nextCityId++;
  f.cities.push({
    ...member,
    id: outpostId,
    owner: 0,
    founder: 1,
    name: 'Nicaea',
    pos: fromOffset(10, 7),
    buildings: [],
    wallsLevel: 0,
    producing: null,
    population: 2,
    isCapital: false,
    originalCapital: false,
    resistance: 0,
  });

  // Add a freshly conquered Pending city at (8, 8).
  const pendingId = f.nextCityId++;
  f.cities.push({
    ...member,
    id: pendingId,
    owner: 0,
    founder: 1,
    name: 'Smyrna',
    pos: fromOffset(8, 8),
    buildings: [],
    wallsLevel: 0,
    producing: null,
    population: 3,
    isCapital: false,
    originalCapital: false,
    resistance: 3,
  });

  // Garrison the Occupied outpost at (10, 7) with one own military unit.
  spawnUnit(f, 0, 'Spearman', fromOffset(10, 7), false);

  // Delhi is busy with a build of its own.
  own.producing = { kind: 'Unit', unit: 'Tank' };

  refreshVision(f);
  const raw = coreFixture(f);

  // Patch exact Rust fields cleanly onto the serialized JSON while preserving u64 words.
  // Replace u64 words with quoted placeholders before JSON.parse, then restore them after JSON.stringify.
  const u64Tokens: string[] = [];
  const safeRaw = raw.replace(/"words":\[([0-9,]+)\]/g, (_m, list: string) => {
    const idx = u64Tokens.push(list) - 1;
    return `"words":"__U64_${idx}__"`;
  });
  const doc = JSON.parse(safeRaw) as {
    setup: { rule_experiments?: { provinces?: boolean } };
    cities: Record<string, Record<string, unknown>>;
  };
  doc.setup.rule_experiments = { provinces: true };

  // Seat city (Delhi)
  doc.cities[String(own.id)]!.province_seat = true;
  doc.cities[String(own.id)]!.province_programme = 'Develop';
  doc.cities[String(own.id)]!.province_pattern = ['Granary', 'Workshop', 'Library'];

  // Member city (Agra)
  doc.cities[String(member.id)]!.disposition = 'Annexed';
  doc.cities[String(member.id)]!.province_manual_override = false;

  // Occupied outpost (Nicaea)
  doc.cities[String(outpostId)]!.disposition = 'Occupied';

  // Pending conquest city (Smyrna)
  doc.cities[String(pendingId)]!.disposition = 'Pending';

  const finalJson = JSON.stringify(doc).replace(/"__U64_(\d+)__"/g, (_m, idx: string) => `[${u64Tokens[Number(idx)]}]`);
  return {
    game: finalJson,
    seatId: own.id,
    memberId: member.id,
    outpostId,
    pendingId,
  };
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  const tag = `${size.width}x${size.height}`;

  test(`Slice 4B UI: Setup Beta toggles, Provinces Option B2, Conquest Disposition, Outpost banner (${tag})`, async ({ page }, info) => {
    await page.addLocatorHandler(
      page.getByTestId('peace-talks'),
      (talks) => talks.getByRole('button', { name: 'Decide later' }).click({ timeout: 2_000 }).catch(() => undefined),
      { noWaitAfter: true },
    );
    await page.route('https://cinematics.playlegatum.com/**', () => {});
    await page.addInitScript(() => {
      if (!location.protocol.startsWith('http')) return;
      (window as unknown as { S: () => unknown }).S = () => (window as unknown as GameWindow).legatum.getState();
    });
    await page.setViewportSize(size);

    // 1. Advanced Setup modal/screen showing Beta toggles.
    await page.goto('/');
    await page.getByRole('button', { name: /Single Player|New game/i }).first().click();
    const adv = page.locator('details.lobby-advanced');
    await expect(adv).toBeVisible();
    await adv.locator('summary').click();
    const provToggle = page.getByTestId('beta-toggle-provinces');
    await expect(provToggle).toBeVisible();
    await expect(page.getByTestId('beta-tag-provinces')).toHaveText('Beta');
    await provToggle.locator('input').check();
    await expect(provToggle.locator('input')).toBeChecked();
    await adv.scrollIntoViewIfNeeded();
    await capture(page, info, `1-setup-beta-${tag}`);

    // 2. Open the real-WASM midgame Industry Beta save.
    const fix = buildIndustryBetaSave();
    await openGame(page, fix.game, { turn: 110 });
    await page.evaluate(() => S().set({ techOpen: false }));

    // 2a. Provincial Seat (Delhi) showing Standing Programme, Pattern, ETA, and members.
    await page.evaluate((id) => S().select({ kind: 'city', id }, true), fix.seatId);
    await expect(page.getByTestId('province-seat-card')).toBeVisible();
    await expect(page.getByTestId('province-pattern')).toContainText('Granary');
    await page.getByTestId('province-programme-industrialize').click();
    await expect(page.getByTestId('province-programme-summary')).toContainText('strategic deposits');
    await capture(page, info, `2a-province-seat-${tag}`);

    // 2b. Province member city (Agra) in Option B2 default abstracted mode (build picker hidden).
    await page.getByTestId(`province-member-${fix.memberId}`).click();
    await expect(page.getByTestId('city-province-card')).toBeVisible();
    await expect(page.getByTestId('province-member-programme')).toHaveText('Industrialize');
    await expect(page.locator('.production-choose-block')).toHaveCount(0);
    // While Agra is selected, the turn CTA points at the unanswered Pending conquered city (Smyrna).
    await expect(page.locator('.turn-action-dock .cta-label')).toHaveText('Decide conquered city');
    await capture(page, info, `2b-province-member-abstracted-${tag}`);

    // 2c. Explicit opt-in manual override reveals full city build picker.
    // Pick Workshop, cancel the pending build, and Return to province: redundant empty queue is dropped so
    // core's provincial scheduler still picks a build on turn 110 -> 111 instead of wasting a turn!
    await page.getByTestId('province-override-toggle').click();
    await expect(page.getByTestId('province-override-toggle')).toHaveText('Return to province');
    await expect(page.locator('.production-choose-block')).toBeVisible();
    await capture(page, info, `2c-province-member-override-${tag}`);
    await page.locator('.production-choice[data-item="b:Workshop"] button.prod').click();
    await page.evaluate((id) => S().select({ kind: 'city', id }, true), fix.memberId);
    await page.getByRole('button', { name: /Stop building|Cancel|Remove/i }).first().click();
    await page.getByTestId('province-override-toggle').click();
    await expect(page.getByTestId('province-override-toggle')).toHaveText('Manage city manually');
    // Pressing `I` on a province-managed member must queue NOTHING.
    await page.keyboard.press('i');
    const agraOrdersAfterReturn = await page.evaluate((id) => (S().orders[0] ?? []).filter((o) => 'city' in o && o.city === id), fix.memberId);
    expect(agraOrdersAfterReturn).toEqual([]);

    // 3a. Freshly conquered Pending city (Smyrna): test Raze loss confirmation (Keep it focus + Escape cancel), then choose Occupy.
    await page.evaluate((id) => S().select({ kind: 'city', id }, true), fix.pendingId);
    await expect(page.getByTestId('conquest-disposition-card')).toBeVisible();
    await expect(page.getByTestId('disposition-annex')).toBeVisible();
    await expect(page.getByTestId('disposition-occupy')).toBeVisible();
    await expect(page.getByTestId('disposition-raze')).toContainText('Gone in 3 turns · +10 Gold a turn');
    await capture(page, info, `3a-conquest-pending-${tag}`);

    await page.getByTestId('disposition-raze').click();
    await expect(page.getByTestId('raze-confirm')).toBeVisible();
    await expect(page.getByTestId('raze-keep')).toBeFocused();
    await expect(page.getByTestId('raze-confirm')).toContainText('Growth stops.');
    await capture(page, info, `3a-conquest-confirm-${tag}`);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('raze-confirm')).toHaveCount(0);
    await page.getByTestId('disposition-occupy').click();
    await expect(page.getByTestId('disposition-queued')).toContainText('Occupy');

    // 3b. Occupied outpost (Nicaea): verify Outpost card, Raze confirm cancel, NO red Build banner, and CitiesOverview excludes outposts from Automate.
    await page.evaluate((id) => S().select({ kind: 'city', id }, true), fix.outpostId);
    await expect(page.getByTestId('occupied-outpost-card')).toBeVisible();
    await expect(page.getByTestId('outpost-badge')).toHaveText('Occupied Outpost');
    await expect(page.getByTestId('outpost-garrison-status')).toContainText('Garrisoned');
    await expect(page.locator('.production-choose-block')).toHaveCount(0);
    await capture(page, info, `3b-occupied-outpost-${tag}`);

    await page.getByTestId('outpost-raze').click();
    await expect(page.getByTestId('raze-confirm')).toBeVisible();
    await page.getByTestId('raze-keep').click();
    await expect(page.getByTestId('raze-confirm')).toHaveCount(0);

    // Pressing the `I` shortcut while an Occupied outpost is selected must queue NOTHING.
    await page.keyboard.press('i');
    const nicaeaAutoOrders = await page.evaluate((id) => (S().orders[0] ?? []).filter((o) => o.type === 'SetCityAutomation' && o.city === id), fix.outpostId);
    expect(nicaeaAutoOrders).toEqual([]);

    // Open CitiesOverview: confirm outposts and province-managed Agra cannot be selected for Automate.
    await page.getByTestId('cities-button').click();
    await expect(page.getByTestId('cities-overview')).toBeVisible();
    await expect(page.getByLabel('Select Agra')).toBeDisabled();
    await expect(page.getByLabel('Select Nicaea')).toBeDisabled();
    await expect(page.getByLabel('Select Smyrna')).toBeDisabled();
    await page.getByLabel('Select all cities').check();
    await page.locator('.co-automation button', { hasText: /^Automate$/ }).click();
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('cities-overview')).toBeHidden();
    const agraAutoOrders = await page.evaluate((id) => (S().orders[0] ?? []).filter((o) => o.type === 'SetCityAutomation' && o.city === id), fix.memberId);
    expect(agraAutoOrders).toEqual([]);

    // 4. The queued disposition, before Ready.
    const queuedOrders = await page.evaluate(() => S().orders[0] ?? []);
    expect(queuedOrders).toContainEqual({ type: 'SetCityDisposition', city: fix.pendingId, disposition: 'Occupy' });

    // 5. Press Ready (actual Ready / automation path) and assert turn advances cleanly 110 -> 111 with NO outpost Ready loop!
    await page.evaluate(() => S().toggleReady());
    await expect.poll(async () => page.evaluate(() => S().views?.[0]?.turn ?? 0), { timeout: 20_000 }).toBe(111);
    const turn111 = await page.evaluate(({ memberId, outpostId, pendingId }) => {
      const v = S().views?.[0];
      const agra = v?.cities.find((c) => c.id === memberId);
      const nicaea = v?.cities.find((c) => c.id === outpostId);
      const smyrna = v?.cities.find((c) => c.id === pendingId);
      return {
        agraProducing: agra?.detail?.producing ?? null,
        nicaeaAutomation: nicaea?.detail?.build_automation ?? null,
        disposition: smyrna?.detail?.disposition,
      };
    }, { memberId: fix.memberId, outpostId: fix.outpostId, pendingId: fix.pendingId });
    expect(turn111.agraProducing).toEqual({ kind: 'Building', building: 'Workshop' });
    expect(turn111.nicaeaAutomation).toBeNull();
    expect(turn111.disposition).toBe('Occupied');
  });
}

test('Slice 4B UI: Phone saved-game Cities & Pending conquest path (390x844)', async ({ page }, info) => {
  await page.addLocatorHandler(
    page.getByTestId('peace-talks'),
    (talks) => talks.getByRole('button', { name: 'Decide later' }).click({ timeout: 2_000 }).catch(() => undefined),
    { noWaitAfter: true },
  );
  await page.route('https://cinematics.playlegatum.com/**', () => {});
  await page.addInitScript(() => {
    if (!location.protocol.startsWith('http')) return;
    (window as unknown as { S: () => unknown }).S = () => (window as unknown as GameWindow).legatum.getState();
  });
  await page.setViewportSize({ width: 390, height: 844 });

  const fix = buildIndustryBetaSave();
  await openGame(page, fix.game, { turn: 110, phone: true, tap: false });

  // Open Phone Cities before disposition: only Smyrna needs attention (1 needs you); Agra = Province, Nicaea = Outpost.
  await page.evaluate(() => S().set({ citiesOpen: true }));
  await expect(page.getByTestId('empire-list')).toBeVisible();
  await expect(page.getByTestId('list-count')).toHaveText('1 needs you');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.pendingId}"]`)).toContainText('Choose disposition');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.memberId}"]`)).toContainText('Province');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.outpostId}"]`)).toContainText('Outpost');
  await capture(page, info, '5a-phone-cities-before-390x844');

  // Tap Smyrna from Cities -> open CityPage -> verify Raze confirmation -> choose Occupy as outpost.
  await page.locator(`[data-testid="list-city"][data-city="${fix.pendingId}"]`).click();
  await expect(page.getByTestId('city-tray')).toBeVisible();
  await expect(page.getByTestId('city-disposition-prompt')).toBeVisible();
  await page.getByTestId('city-disposition-prompt').locator('button').click();
  await expect(page.getByTestId('city-page')).toBeVisible();
  await expect(page.getByTestId('conquest-disposition-card')).toBeVisible();
  await expect(page.getByTestId('disposition-annex')).toBeVisible();
  await expect(page.getByTestId('disposition-occupy')).toBeVisible();
  await capture(page, info, '5b-phone-conquest-390x844');

  await page.getByTestId('disposition-raze').locator('button').click();
  await expect(page.getByTestId('raze-confirm')).toBeVisible();
  await page.getByTestId('raze-keep').click();
  await expect(page.getByTestId('raze-confirm')).toHaveCount(0);
  await page.getByTestId('disposition-occupy').locator('button').click();
  await expect(page.getByTestId('disposition-queued')).toContainText('Occupy');

  // Re-open Phone Cities after Occupy: 0 need you, no false Idle rows!
  await page.getByTestId('city-page-compare').click();
  await expect(page.getByTestId('empire-list')).toBeVisible();
  await expect(page.getByTestId('list-count')).toHaveText('');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.pendingId}"]`)).toContainText('Occupy');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.memberId}"]`)).toContainText('Province');
  await expect(page.locator(`[data-testid="list-city"][data-city="${fix.outpostId}"]`)).toContainText('Outpost');
  await capture(page, info, '5c-phone-cities-after-390x844');

  // Tap province-managed Agra from Phone Cities: tray and CityPage say "Delhi picks at turn end", never "Choose what Agra builds",
  // and Agra's CityPage exposes the persistent Manage city manually switch!
  await page.locator(`[data-testid="list-city"][data-city="${fix.memberId}"]`).click();
  await expect(page.getByTestId('city-tray-title')).toHaveText('Agra · province');
  await expect(page.getByTestId('city-province-status')).toHaveText('Delhi picks at turn end');
  await page.getByTestId('city-tray-page').click();
  await expect(page.getByTestId('city-page-production')).toContainText('Delhi picks at turn end');
  await expect(page.getByTestId('city-page-production')).not.toContainText('Choose what Agra builds');
  await expect(page.getByTestId('city-automate')).toHaveCount(0);
  await expect(page.getByTestId('province-override-toggle')).toBeVisible();
  // Eligible member (Agra has Roadworks + Feudalism) can become a Seat on phone and Undo Seat cleanly.
  await expect(page.getByTestId('province-make-seat')).toBeVisible();
  await page.getByTestId('province-make-seat').locator('button').click();
  expect(await page.evaluate(() => S().orders[0] ?? [])).toContainEqual({
    type: 'SetProvinceSeat',
    city: fix.memberId,
    active: true,
  });
  await expect(page.getByTestId('province-retire-seat')).toContainText('Undo Seat');
  await page.getByTestId('province-retire-seat').locator('button').click();
  expect(
    await page.evaluate((id) => (S().orders[0] ?? []).some((o) => o.type === 'SetProvinceSeat' && o.city === id), fix.memberId),
  ).toBe(false);
  await page.getByTestId('province-override-toggle').click();
  expect(await page.evaluate(() => S().orders[0] ?? [])).toContainEqual({
    type: 'SetCityProvinceOverride',
    city: fix.memberId,
    manual: true,
  });
  await capture(page, info, '5d-phone-agra-province-390x844');

  // Jump to Delhi Seat from Agra's Province section -> verify Seat programme switcher + Retire/Restore Seat cleanly on phone.
  await page.getByTestId('province-jump-seat').locator('button').click();
  await expect(page.getByTestId('city-tray')).toBeVisible();
  await page.getByTestId('city-tray-page').click();
  await expect(page.getByTestId('province-seat-card')).toBeVisible();
  await expect(page.getByTestId('province-retire-seat')).toContainText('At turn end, another nearby Seat can take over.');
  await page.getByTestId('province-retire-seat').locator('button').click();
  expect(await page.evaluate(() => S().orders[0] ?? [])).toContainEqual({
    type: 'SetProvinceSeat',
    city: fix.seatId,
    active: false,
  });
  await page.getByTestId('province-make-seat').locator('button').click();
  expect(
    await page.evaluate((id) => (S().orders[0] ?? []).some((o) => o.type === 'SetProvinceSeat' && o.city === id), fix.seatId),
  ).toBe(false);
  await page.getByTestId('province-programme-industrialize').click();
  expect(await page.evaluate(() => S().orders[0] ?? [])).toContainEqual({
    type: 'SetProvinceProgramme',
    seat: fix.seatId,
    programme: 'Industrialize',
  });
  await capture(page, info, '5e-phone-delhi-seat-390x844');
  await page.getByTestId('city-page-close').click();
});
