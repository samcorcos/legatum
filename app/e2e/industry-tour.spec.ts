// End-to-end live playtest & visual tour for Industry (#3333, Slice 4A) at 1000×600 and 1440×900:
// 1. Industry is standard and absent from Advanced settings.
// 2. Real Industry game start & turn progression (Steel/Machines chips hidden in Ancient era).
// 3. Machine-Age Industry HUD: Steel & Machines chips + click breakdown tooltips, CityPanel working
//    Factory / blocked Tank / road-corridor transfer / Egypt 0-Production Workshop card, UnitPanel
//    unsupplied_steel warning, and map rendering with active corridor + enemy-blocked pass cut badge.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Page } from '@playwright/test';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';
import { buildSetup, newLobby } from '../src/lobby';
import { loadWasmModule } from '../src/wasmClient';
import { test, expect } from './fixtures';
import { seedSave } from './autosave';
import type { GameWindow } from './tour/helpers';
import type { PlayerView, ProductionOption, TechId, UnitView } from '../src/types';

// gate-allow: formatSupplyNeeds now generates the same single-material label for both cards.
const munitionsLabel = 'Uses 1 Munitions';
const SHOTS = process.env.LEGATUM_SHOTS;
const shot = async (page: Page, name: string) => {
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` });
};

const VIEWPORTS = [
  { name: '1000x600', width: 1000, height: 600 },
  { name: '1440x900', width: 1440, height: 900 },
] as const;

let germanyIndustrySave = '';
let egyptIndustrySave = '';

function wrapSave(game: string, turn: number): string {
  return JSON.stringify({
    format: 'legatum-save',
    version: 1,
    client: 'wasm',
    turn,
    names: ['Player 1'],
    savedAt: new Date().toISOString(),
    game,
  });
}

async function openSave(page: Page, saveJson: string, url = '/?client=wasm') {
  await page.addInitScript(() => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await seedSave(page, saveJson);
  await page.goto(url);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
}

async function selectBomber(page: Page, base?: number) {
  await page.evaluate((base) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const v = s.views![s.seat]!;
    const city = base ?? v.cities.find((c) => c.owner === v.me)!.id;
    const plane = { id: 951, kind: 'Bomber', city, owner: v.me, hp: 100,
      unsupplied_steel: true, unsupplied_manufactured: 'Machines', also_unsupplied: 'Munitions' } as const;
    const next: PlayerView = { ...v, aircraft: [plane], industry: { ...v.industry!,
      machines_used: 3, machines_idle: 2, munitions_used: 2, munitions_supply: 1, munitions_idle: 1 } };
    s.set({ views: s.views!.map((old, i) => i === s.seat ? next : old) });
    s.select({ kind: 'air', id: plane.id }, true);
  }, base);
}

test.beforeAll(async () => {
  initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
  await loadWasmModule();

  const makeSave = (faction: 'Germany' | 'Egypt', seed: string) => {
    let lobby = newLobby('solo', seed);
    lobby = {
      ...lobby,
      slots: lobby.slots.map((s, i) =>
        i === 0 ? { ...s, faction } : { ...s, difficulty: 'Easy' as const },
      ),
    };
    const setup = buildSetup(lobby);
    expect(setup.industry).toBe(true);
    const g = new Game(JSON.stringify(setup));
    return wrapSave(g.save(), g.turn());
  };

  germanyIndustrySave = makeSave('Germany', '3333');
  egyptIndustrySave = makeSave('Egypt', '3334');
});

for (const vp of VIEWPORTS) {
  test.describe(`Industry tour at ${vp.name}`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height } });

    test('Industry by default, real game start, and turn progression', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => {
        if (!location.protocol.startsWith('http')) return;
        localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      });
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: 'Single Player' }).click();

      // Open Advanced settings.
      const summary = page.locator('.lobby-advanced > summary');
      await expect(summary).toBeVisible();
      await summary.click();

      await expect(page.locator('.lobby-advanced')).not.toContainText('Industry');
      await expect(page.getByTestId('beta-toggle-provinces')).toBeVisible();

      // Ensure zero horizontal overflow in Advanced settings card.
      const overflow = await page.locator('.lobby-advanced').evaluate((el) => el.scrollWidth > el.clientWidth + 2);
      expect(overflow).toBe(false);
      await shot(page, `industry-lobby-${vp.name}`);

      // Start the real Industry game and verify turn 1 hides Steel/Machines in Ancient era.
      await page.getByRole('button', { name: /Start game/i }).click();
      await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
      await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });
      await expect(page.getByTestId('supply-Steel')).toHaveCount(0);
      await expect(page.getByTestId('supply-Machines')).toHaveCount(0);

      // Verify the live engine view has `industry` enabled, then advance a real turn past turn 1.
      const hasIndustry = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        return Boolean(s.views?.[s.seat]?.industry);
      });
      expect(hasIndustry).toBe(true);

      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat]!;
        const cap = v.cities.find((c) => c.owner === v.me)!;
        const firstBuild = cap.detail?.options[0]?.item;
        const firstTech = v.research.available[0]?.tech;
        s.editOrders((ord) => {
          const next = [...ord];
          if (firstBuild) next.push({ type: 'SetProduction', city: cap.id, item: firstBuild });
          if (firstTech) next.push({ type: 'SetResearch', tech: firstTech });
          return next;
        });
      });
      await page.keyboard.press('Shift+Enter');
      const endAnyway = page.getByRole('button', { name: 'End turn anyway', exact: true });
      if (await endAnyway.isVisible({ timeout: 3_000 }).catch(() => false)) await endAnyway.click();
      await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
      await expect(page.getByTestId('supply-Steel')).toHaveCount(0);
      await expect(page.getByTestId('supply-Machines')).toHaveCount(0);
    });

    test('Command search connects units and materials in both directions', async ({ page }) => {
      await openSave(page, germanyIndustrySave);
      await page.keyboard.press('Meta+k');
      const search = page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' });
      const description = page.locator('.command-text');
      for (const [query, expected, name] of [
        ['Tank', /Uses 1 Machines.*1 Steel.*1 Oil/, 'tank'],
        ['what units need munitions?', /Musketmen.*Rocket Artillery.*Bombers/, 'munitions'],
        ['what units need chips?', /Rocket Artillery.*Jet Fighters.*Stealth Bombers/, 'chips'],
        ['Jet Bomber', /Uses 1 Microchip.*1 Munitions/, 'jet'],
      ] as const) {
        await search.fill(query);
        await expect(description).toContainText(expected);
        await expect(description).toBeInViewport();
        expect(await description.evaluate((box) => box.scrollHeight <= box.clientHeight), query).toBe(true);
        await shot(page, `industry-lookup-${name}-${vp.name}`);
      }
    });

    test('Research shows supplies from gunpowder through guided missiles', async ({ page }) => {
      await openSave(page, germanyIndustrySave);
      await page.getByRole('button', { name: /^Research/ }).click();
      await page.locator('.tree-node[data-tech="Machinery"]').click();
      await expect(page.locator('.tree-inspector')).toContainText('Reveals Coal');
      await page.locator('.tree-node[data-tech="Gunpowder"]').click();
      const works = page.locator('.tree-inspector .era-unlock').filter({ hasText: 'Munitions Works' });
      await expect(works).toContainText('up to 2 per Works');
      await expect(works).toContainText('Pike and Shot unlocks Musketmen and Arquebusiers');
      await works.scrollIntoViewIfNeeded();
      await shot(page, `industry-works-tech-${vp.name}`);
      await page.locator('.tree-node[data-tech="PikeAndShot"]').click();
      for (const name of ['Musketman', 'Arquebusier']) {
        await expect(page.locator('.tree-inspector .era-unlock').filter({ hasText: name })).toContainText(munitionsLabel);
      }
      await page.locator('.tree-node[data-tech="Rifling"]').click();
      await expect(page.locator('.tree-inspector')).toContainText(munitionsLabel);
      await shot(page, `industry-rifling-${vp.name}`);
      await page.locator('.tree-node[data-tech="AirPower"]').click();
      const bomber = page.locator('.tree-inspector .era-unlock').filter({ hasText: 'Bomber' });
      await expect(bomber).toContainText('Uses 1 Machines · 1 Munitions');
      await expect(page.locator('.tree-inspector .era-unlock').filter({ hasText: 'Fighter' })).not.toContainText('Munitions');
      await bomber.scrollIntoViewIfNeeded();
      await bomber.hover();
      const card = page.getByTestId('unlock-card');
      await expect(card).toContainText('Uses 1 Machines · 1 Munitions');
      await expect(card).toContainText('1 Steel and 1 Oil');
      await expect(card).toContainText('1 Niter and 1 Coal');
      await shot(page, `industry-bomber-${vp.name}`);
      await page.locator('.tree-node[data-tech="Semiconductors"]').click();
      const inspector = page.locator('.tree-inspector');
      await expect(inspector).toContainText('Reveals Silicon');
      await expect(inspector).toContainText('Chip Fab');
      await shot(page, `industry-fab-tech-${vp.name}`);
      await page.locator('.tree-node[data-tech="NuclearFission"]').click();
      await expect(inspector).toContainText('Machines still need Oil');
      await page.locator('.tree-node[data-tech="JetEngines"]').click();
      await expect(inspector.locator('.era-unlock').filter({ hasText: 'Jet Bomber' })).toContainText('Uses 1 Microchip · 1 Munitions');
      await page.locator('.tree-node[data-tech="GuidedMissiles"]').click();
      const rocket = inspector.locator('.era-unlock').filter({ hasText: 'Rocket Artillery' });
      await expect(rocket).toContainText('Uses 1 Microchip · 1 Munitions');
      await rocket.hover();
      await expect(card).toContainText('Chip Fab');
      await expect(card).toContainText('1 Silicon');
      await expect(card).toContainText('1 Niter and 1 Coal');
      await shot(page, `industry-rocket-${vp.name}`);
    });

    test('Machine-Age HUD, CityPanel Factory/corridor/Egypt, UnitPanel unsupplied_steel, and road-corridor map overlay', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, germanyIndustrySave);
      await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });

      // Stage a rich Machine-Age Industry view on top of the live map so every HUD, CityPanel,
      // UnitPanel, and road-corridor map element renders with real tiles/art/sprites.
      const staged = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v0 = s.views![s.seat]! as PlayerView;
        const cap = v0.cities.find((c) => c.owner === v0.me)!;
        const idx = (q: number, r: number) => {
          const col = q + (r - (r & 1)) / 2;
          return col >= 0 && r >= 0 && col < v0.width && r < v0.height ? r * v0.width + col : -1;
        };
        const roadHexes = [
          { q: cap.pos.q, r: cap.pos.r },
          { q: cap.pos.q + 1, r: cap.pos.r },
          { q: cap.pos.q + 2, r: cap.pos.r },
          { q: cap.pos.q + 3, r: cap.pos.r },
        ];
        const donor2Pos = { q: cap.pos.q - 2, r: cap.pos.r };
        const passHex = { q: cap.pos.q - 2, r: cap.pos.r + 1 };
        const recip2Pos = { q: cap.pos.q - 2, r: cap.pos.r + 2 };

        const tiles = v0.tiles.map((t) => ({ ...t }));
        for (const h of [...roadHexes, donor2Pos, passHex, recip2Pos]) {
          const i = idx(h.q, h.r);
          if (i >= 0 && tiles[i]) {
            tiles[i] = { ...tiles[i]!, explored: true, visible: true, terrain: 'Plains', road: 64 | 1 | 8 };
          }
        }

        const recipCity = {
          ...cap,
          id: 901,
          name: 'Hamburg',
          pos: roadHexes[3]!,
          is_capital: false,
          population: 5,
          detail: cap.detail
            ? {
                ...cap.detail,
                producing: { kind: 'Building' as const, building: 'Factory' as const },
                production_stored: 48,
                production_cost: 160,
                turns_to_complete: 5,
                buildings: ['Workshop' as const, 'Forge' as const],
                unavailable: [
                  {
                    item: { kind: 'Unit' as const, unit: 'EarlyTank' as const },
                    cost: 140,
                    reason: 'Needs a working Factory',
                    production_banked: 0,
                  },
                  {
                    item: { kind: 'Unit' as const, unit: 'Biplane' as const },
                    cost: 120,
                    reason: 'Needs a working Factory',
                    production_banked: 0,
                  },
                  ...cap.detail.unavailable,
                ],
              }
            : null,
        };

        const blockedRecipCity = {
          ...cap,
          id: 902,
          name: 'Dresden',
          pos: recip2Pos,
          is_capital: false,
          population: 4,
          detail: cap.detail
            ? {
                ...cap.detail,
                producing: { kind: 'Building' as const, building: 'Forge' as const },
                production_stored: 20,
                production_cost: 90,
                turns_to_complete: 6,
                buildings: ['Workshop' as const],
              }
            : null,
        };

        const donorCity = {
          ...cap,
          detail: cap.detail
            ? {
                ...cap.detail,
                producing: { kind: 'Project' as const, project: 'Gold' as const },
                buildings: ['Workshop' as const, 'Forge' as const, 'Factory' as const],
                options: [
                  {
                    item: { kind: 'Building' as const, building: 'MunitionsWorks' as const },
                    cost: 200,
                    production_stored: 0,
                    production_banked: 0,
                    buy_cost: 400,
                    yields: cap.detail.yields,
                    turns: 7,
                  } as ProductionOption,
                  {
                    item: { kind: 'Unit' as const, unit: 'EarlyTank' as const },
                    cost: 140,
                    production_stored: 0,
                    production_banked: 0,
                    buy_cost: 280,
                    yields: cap.detail.yields,
                    turns: 9,
                    supply_need: null,
                    supply_needs: ['Machines'],
                  } as ProductionOption,
                  {
                    item: { kind: 'Unit' as const, unit: 'Rifleman' as const },
                    cost: 110,
                    production_stored: 0,
                    production_banked: 0,
                    buy_cost: 220,
                    yields: cap.detail.yields,
                    turns: 5,
                    supply_need: null,
                    supply_needs: ['Munitions'],
                  } as ProductionOption,
                  ...cap.detail.options,
                ],
              }
            : null,
        };

        const donor2City = {
          ...cap,
          id: 903,
          name: 'Cologne',
          pos: donor2Pos,
          is_capital: false,
          population: 5,
          detail: cap.detail
            ? {
                ...cap.detail,
                producing: { kind: 'Project' as const, project: 'Gold' as const },
                buildings: ['Workshop' as const, 'Forge' as const, 'Factory' as const],
              }
            : null,
        };

        const activeTank: UnitView = {
          id: 949,
          owner: v0.me,
          kind: 'EarlyTank',
          pos: { q: cap.pos.q + 1, r: cap.pos.r + 1 },
          hp: 100,
          moves_left: 3,
          max_moves: 3,
          goto: null,
          fortify: 0,
          strength: 52,
          ranged: 0,
          range: 0,
          military: true,
          upgrade_cost: null,
          unsupplied: null,
          unsupplied_steel: false,
          sight: 2,
        };

        // Match the Rifleman using one Niter and one Coal in the supply totals below.
        const rifleman: UnitView = {
          ...activeTank,
          id: 947,
          kind: 'Rifleman',
          pos: roadHexes[1]!,
          moves_left: 2,
          max_moves: 2,
          strength: 41,
        };

        const cavUpgrade: UnitView = {
          id: 948,
          owner: v0.me,
          kind: 'Cavalry',
          pos: { q: cap.pos.q, r: cap.pos.r + 1 },
          hp: 100,
          moves_left: 4,
          max_moves: 4,
          goto: null,
          fortify: 0,
          strength: 45,
          ranged: 0,
          range: 0,
          military: true,
          upgrade_to: 'EarlyTank',
          upgrade_steps: ['EarlyTank'],
          upgrade_cost: 62,
          upgrade_breakdown: { total: 62, parts: [['Base upgrade Gold', 62]] },
          upgrade_need: null,
          upgrade_supply_needs: ['Machines'],
          unsupplied: null,
          unsupplied_steel: false,
          sight: 2,
        };

        const enemyBlocker: UnitView = {
          id: 951,
          owner: 1,
          kind: 'Infantry',
          pos: passHex,
          hp: 100,
          moves_left: 2,
          max_moves: 2,
          goto: null,
          fortify: 0,
          strength: 48,
          ranged: 0,
          range: 0,
          military: true,
          upgrade_cost: null,
          unsupplied: null,
          unsupplied_steel: false,
        };

        const nextView: PlayerView = {
          ...v0,
          tiles,
          cities: [donorCity, donor2City, recipCity, blockedRecipCity, ...v0.cities.filter((c) => c.id !== cap.id)],
          units: [...v0.units, rifleman, cavUpgrade, activeTank, enemyBlocker],
          research: {
            ...v0.research,
            era: 5,
            era_name: 'Machine Age',
            known: [...new Set<TechId>([...v0.research.known, 'IronWorking', 'Machinery', 'Gunpowder', 'PikeAndShot', 'Industrialization', 'Rifling', 'Combustion', 'Flight'])],
          },
          supply: [
            { resource: 'Iron', revealed: true, revealed_by: 'IronWorking', supplied: { total: 6, parts: [['Iron deposit', 6]] }, used: { total: 3, parts: [['Ruhr Foundry in ' + cap.name, 1], ['Ruhr Foundry in Cologne', 1], ['Ruhr Foundry in Hamburg', 1]] }, idle: [], held: [], spare: 3 },
            { resource: 'Niter', revealed: true, revealed_by: 'Gunpowder', supplied: { total: 3, parts: [['Niter deposit', 3]] }, used: { total: 1, parts: [['Rifleman', 1]] }, idle: [], held: [], spare: 2 },
            { resource: 'Coal', revealed: true, revealed_by: 'Machinery', supplied: { total: 4, parts: [['Coal field', 4]] }, used: { total: 1, parts: [['Rifleman', 1]] }, idle: [], held: [], spare: 3 },
            { resource: 'Oil', revealed: true, revealed_by: 'Combustion', supplied: { total: 4, parts: [['Oil field', 4]] }, used: { total: 1, parts: [['Early Tank', 1]] }, idle: [], held: [], spare: 3 },
          ],
          industry: {
            steel_supply: 3,
            steel_used: 2,
            steel_direct_used: 1,
            steel_reserved: 0,
            munitions_supply: 2,
            munitions_used: 1,
            munitions_reserved: 0,
            niter_for_munitions: 2,
            coal_available: 4,
            machines_supply: 2,
            machines_used: 1,
            machines_reserved: 0,
            forge_cities: [donorCity.id, donor2City.id, recipCity.id],
            munitions_cities: [donorCity.id],
            factory_cities: [donorCity.id, donor2City.id],
            active_corridors: [
              { from: donorCity.id, to: recipCity.id, production: 12, path: roadHexes },
              { from: donor2City.id, to: blockedRecipCity.id, production: 0, path: [], blocked_at: passHex },
            ],
          },
          rule_experiments: { ...v0.rule_experiments, industry: true },
        };

        const views = s.views!.map((v, i) => (i === s.seat ? nextView : v));
        s.set({ views });
        s.select({ kind: 'city', id: recipCity.id }, true);
        return { donorId: donorCity.id, donor2Id: donor2City.id, recipId: recipCity.id, tankId: activeTank.id, cavId: cavUpgrade.id, capName: donorCity.name };
      });

      // Verify Steel, Munitions & Machines chips appear cleanly in TopBar with spare/total.
      const steelChip = page.getByTestId('supply-Steel');
      const munitionsChip = page.getByTestId('supply-Munitions');
      const machinesChip = page.getByTestId('supply-Machines');
      await expect(steelChip).toHaveText('1/3');
      await expect(munitionsChip).toHaveText('1/2');
      await expect(machinesChip).toHaveText('1/2');

      // Verify CityPanel on recipient city shows road corridor transfer & unavailable Tank/Biplane.
      await expect(page.getByTestId('city-corridor-in')).toContainText(`+12`);
      await expect(page.getByTestId('city-corridor-in')).toContainText(`by road from ${staged.capName}`);
      await expect(page.locator('.city-panel')).toContainText('Needs a working Factory');
      await shot(page, `industry-city-corridor-${vp.name}`);

      // Select donor city to verify Working Factory badge, Munitions Works recipe, Machines/Munitions unit options, & outgoing corridor.
      await page.evaluate((id) => {
        (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true);
      }, staged.donorId);
      await expect(page.getByTestId('city-working-factory')).toContainText('Working Factory · supplies 1 Steel');
      await expect(page.getByTestId('city-corridor-out')).toContainText('Sending 12');
      await expect(page.locator('.city-panel')).toContainText('Munitions Works');
      await expect(page.locator('.city-panel')).toContainText('1 Niter + 1 Coal → 1 Munitions');
      await expect(page.locator('.city-panel')).toContainText('Uses 1 Machines');
      await expect(page.locator('.city-panel')).toContainText(munitionsLabel);
      await shot(page, `industry-donor-munitions-${vp.name}`);
      await page.locator('.city-panel').getByText('Munitions Works', { exact: true }).scrollIntoViewIfNeeded();
      await expect(page.locator('.city-panel .prod-effect').filter({ hasText: '1 Niter + 1 Coal' })).toContainText('Musketmen through Infantry');
      await shot(page, `industry-munitions-card-${vp.name}`);

      // Select Cavalry to verify Upgrade to Early Tank shows ONLY "Uses 1 Machines" (never raw Oil).
      await page.evaluate((id) => {
        (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true);
      }, staged.cavId);
      await expect(page.locator('.unit-panel')).toContainText('Upgrade to Early Tank');
      await expect(page.locator('.unit-panel .improve-row')).toContainText('Uses 1 Machines');
      await expect(page.locator('.unit-panel .improve-row')).not.toContainText('Uses 1 Oil');
      await shot(page, `industry-cav-upgrade-${vp.name}`);

      // Select second donor city (Cologne) to verify interrupted corridor to Dresden.
      await page.evaluate((id) => {
        (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true);
      }, staged.donor2Id);
      await expect(page.getByTestId('city-corridor-blocked')).toContainText('Supply to Dresden interrupted');
      await shot(page, `industry-donor-corridor-${vp.name}`);

      // Click Steel chip to inspect breakdown tooltip.
      await steelChip.click();
      await expect(page.getByTestId('steel-tip')).toBeVisible();
      await expect(page.getByTestId('steel-tip')).toContainText(`Ruhr Foundry in ${staged.capName}`);
      await expect(page.getByTestId('steel-tip')).toContainText(`${staged.capName} → Hamburg`);
      await shot(page, `industry-hud-steel-${vp.name}`);

      // Click Munitions chip to inspect breakdown tooltip.
      await page.keyboard.press('Escape');
      await munitionsChip.hover();
      await expect(page.getByRole('tooltip').locator('.tip-summary')).toContainText('Musketmen through Infantry');
      await expect(page.getByRole('tooltip').locator('.tip-summary')).toBeInViewport();
      await shot(page, `industry-hover-munitions-${vp.name}`);
      await munitionsChip.click();
      await expect(page.getByTestId('munitions-tip')).toBeVisible();
      await expect(page.getByTestId('munitions-tip')).toContainText(`Munitions Works in ${staged.capName}`);
      const users = page.getByTestId('munitions-tip').locator('.supply-user');
      await expect(users.filter({ hasText: 'Rifleman' }).locator('.supply-count')).toHaveText('1');
      await expect(users.filter({ hasText: 'Infantry' })).toHaveCount(0); // Enemy unit.
      await expect(page.getByTestId('munitions-tip')).toBeInViewport();
      await shot(page, `industry-hud-munitions-${vp.name}`);

      // Click Machines chip to inspect breakdown tooltip & bottleneck diagnosis.
      await machinesChip.click();
      await expect(page.getByTestId('machines-tip')).toBeVisible();
      await expect(page.getByTestId('machines-bottleneck')).toContainText('Limited by Factories and Steel');
      await shot(page, `industry-hud-machines-${vp.name}`);

      // Transition to a consistent Machines-shortage state (1 working Factory, 2 Tanks -> second Tank unsupplied Machines)
      // and inspect UnitPanel warning.
      await page.keyboard.press('Escape');
      const starvedId = await page.evaluate(({ tankId, donorId }) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const cur = s.views![s.seat]! as PlayerView;
        const baseTank = cur.units.find((u) => u.id === tankId)!;
        const starvedTank = {
          ...baseTank,
          id: 950,
          pos: { q: baseTank.pos.q + 1, r: baseTank.pos.r },
          unsupplied: null,
          unsupplied_manufactured: 'Machines' as const,
          unsupplied_steel: true,
          unsupplied_loss: 13,
        };
        const nextView: PlayerView = {
          ...cur,
          units: [...cur.units, starvedTank],
          supply: (cur.supply ?? []).map((s) =>
            s.resource === 'Oil'
              ? { ...s, used: { total: 2, parts: [['Early Tank', 2]] }, spare: 2 }
              : s,
          ),
          industry: {
            ...cur.industry!,
            steel_supply: 1,
            steel_used: 2,
            steel_direct_used: 0,
            machines_supply: 1,
            machines_used: 2,
            machines_idle: 1,
            forge_cities: [donorId],
            factory_cities: [donorId],
            active_corridors: [],
          },
        };
        s.set({ views: s.views!.map((v, i) => (i === s.seat ? nextView : v)) });
        s.select({ kind: 'unit', id: starvedTank.id }, true);
        return starvedTank.id;
      }, { tankId: staged.tankId, donorId: staged.donorId });
      expect(starvedId).toBe(950);
      await expect(page.getByTestId('supply-Machines')).toHaveText('0/1');
      // gate-allow: the shared shortage formatter now inserts the material name.
      const missingMachines = 'no Machines';
      await expect(page.getByTestId('unit-unsupplied-steel')).toContainText(`${missingMachines} supply — Working Factories make Machines from Steel and Oil`);
      await expect(page.getByTestId('unit-strength-was')).toContainText(`was 52: ${missingMachines}`);
      await shot(page, `industry-unit-unsupplied-${vp.name}`);

      await selectBomber(page, staged.donorId);
      const wing = page.getByTestId('air-wing');
      await expect(wing).toContainText('Uses 1 Machines · 1 Munitions');
      await expect(wing.getByTestId('unit-unsupplied-steel')).toContainText(`−25%: ${missingMachines} and Munitions supply`);
      const supply = wing.locator('.up-stat-wide');
      const amounts = supply.locator('[data-amount]');
      await expect(amounts).toHaveCount(2);
      expect(await amounts.evaluateAll((items) => items[0]!.getBoundingClientRect().top === items[1]!.getBoundingClientRect().top)).toBe(true);
      expect(await supply.evaluate((row) => row.scrollWidth <= row.clientWidth)).toBe(true);
      await shot(page, `industry-hangar-${vp.name}`);
      await wing.getByRole('button', { name: 'Disband', exact: true }).hover();
      await expect(page.getByRole('tooltip')).toContainText('Frees a hangar slot, 1 Machines and 1 Munitions');
    });

    test('Microchips show shared capacity and the extra Oil in the supply bar', async ({ page }) => {
      await openSave(page, germanyIndustrySave);
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat]!;
        const city = v.cities.find((c) => c.owner === v.me)!;
        const next: PlayerView = {
          ...v,
          research: { ...v.research, known: [...v.research.known, 'Semiconductors'] },
          industry: {
            ...v.industry!, steel_supply: 1, machines_supply: 1, oil_available: 2, silicon_available: 1,
            factory_cities: [city.id], chip_fab_cities: [city.id], microchips_supply: 2,
          },
        };
        s.set({ views: s.views!.map((old, i) => i === s.seat ? next : old) });
      });
      const chips = page.getByTestId('supply-Microchips');
      await expect(chips).toHaveText('2/2');
      await chips.click();
      const tip = page.getByTestId('microchips-tip');
      await expect(tip).toContainText('1 Machines + 1 Oil + 1 Silicon');
      await expect(tip).toContainText('Nuclear Fission');
      await expect(tip).toBeInViewport();
      await shot(page, `industry-microchips-${vp.name}`);
    });

    test('the narrow desktop frame keeps aircraft stats and supplies inside the card', async ({ page }) => {
      await openSave(page, germanyIndustrySave, '/?client=wasm&desk=1');
      await expect(page.getByTestId('desk-turn-block')).toBeVisible();
      await selectBomber(page);
      const wing = page.getByTestId('air-wing');
      await expect(wing).toContainText('Uses 1 Machines · 1 Munitions');
      expect(await wing.evaluate((card) => {
        const { left, right } = card.getBoundingClientRect();
        return [...card.querySelectorAll('.up-stat')].every((stat) => {
          const box = stat.getBoundingClientRect();
          return box.left >= left && box.right <= right && stat.scrollWidth <= stat.clientWidth;
        });
      })).toBe(true);
      await shot(page, `industry-desk-hangar-${vp.name}`);
    });

    if (vp.name === '1440x900') {
      test('Egypt 0-Production Workshop/Forge/Factory card in Industry', async ({ page }) => {
        test.setTimeout(120_000);
        await openSave(page, egyptIndustrySave);
        await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });

        await page.evaluate(() => {
          const s = (window as unknown as GameWindow).legatum.getState();
          const v0 = s.views![s.seat]! as PlayerView;
          const cap = v0.cities.find((c) => c.owner === v0.me)!;
          const workshopOpt: ProductionOption = {
            item: { kind: 'Building', building: 'Workshop' },
            cost: 60,
            production_stored: 0,
            production_banked: 0,
            buy_cost: 120,
            yields: cap.detail!.yields,
            turns: 6,
          };
          const nextCity = {
            ...cap,
            detail: {
              ...cap.detail!,
              options: [workshopOpt, ...cap.detail!.options],
              unavailable: [
                {
                  item: { kind: 'Building' as const, building: 'Forge' as const },
                  cost: 90,
                  reason: 'Requires Workshop',
                  prerequisite_building: 'Workshop' as const,
                  production_banked: 0,
                },
                ...cap.detail!.unavailable,
              ],
            },
          };
          const nextView: PlayerView = {
            ...v0,
            cities: v0.cities.map((c) => (c.id === cap.id ? nextCity : c)),
            research: { ...v0.research, known: [...new Set<TechId>([...v0.research.known, 'BronzeWorking', 'IronWorking'])] },
          };
          s.set({ views: s.views!.map((v, i) => (i === s.seat ? nextView : v)) });
          s.select({ kind: 'city', id: cap.id }, true);
        });

        await expect(page.locator('.city-panel')).toContainText('0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft');
        await expect(page.locator('.city-panel')).toContainText('Leads to: Forge');
        // Scroll the Egypt Workshop card into view so visual inspection verifies the card layout directly.
        await page.locator('[data-item="b:Workshop"]').scrollIntoViewIfNeeded();
        await shot(page, `industry-egypt-${vp.name}`);
      });
    }
  });
}

test.describe('Industry phone supply rail & aircraft stats at 320x568', () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true });

  test('Steel and Machines coins stay above the city tray, accept real touch taps, and 6 Stealth Fighter stats do not clip', async ({ page }) => {
    test.setTimeout(120_000);
    await openSave(page, germanyIndustrySave);
    await expect(page.locator('.m-top')).toBeVisible({ timeout: 30_000 });

    const planeId = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v0 = s.views![s.seat]! as PlayerView;
      const cap = v0.cities.find((c) => c.owner === v0.me)!;
      const stealthId = 960;
      const nextView: PlayerView = {
        ...v0,
        aircraft: [
          ...(v0.aircraft ?? []),
          { id: stealthId, owner: v0.me, kind: 'StealthFighter', city: cap.id, hp: 100, unsupplied: null, unsupplied_steel: false },
        ],
        research: {
          ...v0.research,
          era: 8,
          era_name: 'Future',
          known: [...new Set<TechId>([...v0.research.known, 'IronWorking', 'Machinery', 'Gunpowder', 'PikeAndShot', 'Industrialization', 'Combustion', 'Flight', 'AutonomousSystems'])],
        },
        supply: [
          { resource: 'Iron', revealed: true, revealed_by: 'IronWorking', supplied: { total: 4, parts: [['Iron', 4]] }, used: { total: 1, parts: [] }, idle: [], held: [], spare: 3 },
          { resource: 'Niter', revealed: true, revealed_by: 'Gunpowder', supplied: { total: 4, parts: [['Niter', 4]] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 4 },
          { resource: 'Coal', revealed: true, revealed_by: 'Machinery', supplied: { total: 4, parts: [['Coal', 4]] }, used: { total: 1, parts: [] }, idle: [], held: [], spare: 3 },
          { resource: 'Oil', revealed: true, revealed_by: 'Combustion', supplied: { total: 4, parts: [['Oil', 4]] }, used: { total: 1, parts: [['Stealth Fighter', 1]] }, idle: [], held: [], spare: 3 },
          { resource: 'Silicon', revealed: true, revealed_by: 'AutonomousSystems', supplied: { total: 2, parts: [['Silicon', 2]] }, used: { total: 1, parts: [['Stealth Fighter', 1]] }, idle: [], held: [], spare: 1 },
        ],
        industry: {
          steel_supply: 1,
          steel_used: 1,
          munitions_supply: 2,
          munitions_used: 0,
          munitions_reserved: 0,
          niter_for_munitions: 4,
          coal_available: 3,
          machines_supply: 1,
          machines_used: 1,
          machines_reserved: 0,
          forge_cities: [cap.id],
          munitions_cities: [cap.id],
          factory_cities: [cap.id],
          active_corridors: [],
        },
        rule_experiments: { ...v0.rule_experiments, industry: true },
      };
      s.set({ views: s.views!.map((v, i) => (i === s.seat ? nextView : v)) });
      s.select({ kind: 'city', id: cap.id }, true);
      return stealthId;
    });

    const tray = page.getByTestId('city-tray');
    const steel = page.getByTestId('supply-Steel');
    const munitions = page.getByTestId('supply-Munitions');
    const machines = page.getByTestId('supply-Machines');
    await expect(tray).toBeVisible();
    await expect(steel).toBeVisible();
    await expect(munitions).toBeVisible();
    await expect(machines).toBeVisible();

    const trayBox = (await tray.boundingBox())!;
    const steelBox = (await steel.boundingBox())!;
    const munitionsBox = (await munitions.boundingBox())!;
    const machinesBox = (await machines.boundingBox())!;
    expect(steelBox.y + steelBox.height).toBeLessThan(trayBox.y);
    expect(munitionsBox.y + munitionsBox.height).toBeLessThan(trayBox.y);
    expect(machinesBox.y + machinesBox.height).toBeLessThan(trayBox.y);
    await shot(page, 'industry-mobile-320x568');

    // Real touch taps (no force) and close button verify neither coin is covered by `.m-city-host` / `.m-tray`.
    await steel.tap();
    await expect(page.getByTestId('steel-tip')).toBeVisible();
    await page.getByRole('button', { name: 'Close' }).first().tap();
    await expect(page.getByTestId('steel-tip')).toHaveCount(0);
    await munitions.tap();
    await expect(munitions).toHaveText('2/2');
    await expect(page.getByTestId('munitions-tip')).toContainText('Musketmen through Infantry');
    await expect(page.getByTestId('munitions-tip')).toBeInViewport();
    await shot(page, 'industry-mobile-munitions-320x568');
    await page.getByRole('button', { name: 'Close' }).first().tap();
    await machines.tap();
    await expect(page.getByTestId('machines-tip')).toBeVisible();
    await expect(page.getByTestId('machines-tip')).toContainText('Stealth Fighter');
    await shot(page, 'industry-mobile-machines-320x568');
    await page.getByRole('button', { name: 'Close' }).first().tap();
    await expect(page.getByTestId('machines-tip')).toHaveCount(0);

    // Open Stealth Fighter's More page and verify all 6 stat tiles (Health, Range, Strength, Hangar, Machines, Silicon) fit without label clipping.
    await page.evaluate((id) => {
      (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id }, true);
    }, planeId);
    await page.getByTestId('air-tray').locator('.m-orb', { hasText: 'More' }).tap();
    const wing = page.getByTestId('air-wing-page');
    await expect(wing).toBeVisible();

    const checkSixAirStats = async (label: string, expectTwoRows: boolean) => {
      await page.evaluate(() => document.fonts.ready);
      const tiles = await wing.getByTestId('air-stat-tiles').locator('.m-tile').evaluateAll((els) =>
        els.map((tile) => {
          const small = tile.querySelector('small')!;
          const range = document.createRange();
          range.selectNodeContents(small);
          const textW = range.getBoundingClientRect().width;
          const boxW = small.getBoundingClientRect().width;
          const tileRect = tile.getBoundingClientRect();
          return { text: small.textContent, textW, boxW, top: Math.round(tileRect.top) };
        }),
      );
      expect(tiles.map((t) => t.text)).toEqual(['Health', 'Range', 'Strength', 'Hangar', 'Machines', 'Silicon']);
      const rows = new Set(tiles.map((t) => t.top));
      expect(rows.size, `row count at ${label}`).toBe(expectTwoRows ? 2 : 1);
      for (const t of tiles) {
        expect(t.textW, `label "${t.text}" clipped at ${label} (text ${t.textW.toFixed(2)}px > box ${t.boxW.toFixed(2)}px)`).toBeLessThanOrEqual(t.boxW + 0.5);
      }
    };

    await checkSixAirStats('320x568', true);
    await shot(page, 'industry-mobile-air-320x568');

    // Also verify 375x667 (iPhone SE/8 width, 347px sheet body): stays in the 3x2 grid with zero fractional clipping on "Machines", and 390x844 returns to one unclipped row.
    await page.setViewportSize({ width: 375, height: 667 });
    await checkSixAirStats('375x667', true);
    await shot(page, 'industry-mobile-air-375x667');

    await page.setViewportSize({ width: 390, height: 844 });
    await checkSixAirStats('390x844', false);
  });
});
