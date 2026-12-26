// End-to-end live playtest & visual tour for Industry (Beta) (#3333, Slice 4A) at 1000×600 and 1440×900:
// 1. Lobby Advanced Settings toggle with Beta badge (checked & unchecked, zero overflow/clipping).
// 2. Real Industry (Beta) game start & turn progression (Steel/Machines chips hidden in Ancient era).
// 3. Machine-Age Industry HUD: Steel & Machines chips + click breakdown tooltips, CityPanel working
//    Factory / blocked Tank / road-corridor transfer / Egypt 0-Production Workshop card, UnitPanel
//    unsupplied_steel warning, and map rendering with active corridor + enemy-blocked pass cut badge.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Page } from '@playwright/test';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';
import { buildSetup, newLobby, setIndustry } from '../src/lobby';
import { loadWasmModule } from '../src/wasmClient';
import { test, expect } from './fixtures';
import { seedSave } from './autosave';
import type { GameWindow } from './tour/helpers';
import type { PlayerView, ProductionOption, TechId } from '../src/types';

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

async function openSave(page: Page, saveJson: string) {
  await page.addInitScript(() => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await seedSave(page, saveJson);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
}

test.beforeAll(async () => {
  initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
  await loadWasmModule();

  const makeSave = (faction: 'Germany' | 'Egypt', seed: string) => {
    let lobby = setIndustry(newLobby('solo', seed), true);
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
  test.describe(`Industry (Beta) tour at ${vp.name}`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height } });

    test('lobby Advanced Setup toggle, real game start, and turn progression', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => {
        if (!location.protocol.startsWith('http')) return;
        localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      });
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: 'Single Player' }).click();

      // Open Advanced settings and toggle Industry (Beta).
      const summary = page.locator('.lobby-advanced > summary');
      await expect(summary).toBeVisible();
      await summary.click();

      const toggle = page.getByTestId('industry-toggle');
      const beta = page.getByTestId('industry-beta');
      await expect(toggle).toBeVisible();
      await expect(toggle).not.toBeChecked();
      await expect(beta).toHaveText('Beta');

      await toggle.check();
      await expect(toggle).toBeChecked();
      await expect(summary).toContainText('Industry on');
      await expect(page.locator('.lobby-go')).toContainText('Industry ·');

      // Ensure zero horizontal overflow in Advanced settings card.
      const overflow = await page.locator('.lobby-advanced').evaluate((el) => el.scrollWidth > el.clientWidth + 2);
      expect(overflow).toBe(false);
      await shot(page, `industry-lobby-${vp.name}`);

      // Start the real Industry (Beta) game and verify turn 1 hides Steel/Machines in Ancient era.
      await page.getByRole('button', { name: /Start game/i }).click();
      await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
      await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });
      await expect(page.getByTestId('supply-Steel')).toHaveCount(0);
      await expect(page.getByTestId('supply-Machines')).toHaveCount(0);

      // Verify the live engine view has `industry` enabled.
      const hasIndustry = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        return Boolean(s.views?.[s.seat]?.industry);
      });
      expect(hasIndustry).toBe(true);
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
        const idx = (q: number, r: number) => r * v0.width + q;
        const roadHexes = [
          { q: cap.pos.q, r: cap.pos.r },
          { q: cap.pos.q + 1, r: cap.pos.r },
          { q: cap.pos.q + 2, r: cap.pos.r },
          { q: cap.pos.q + 3, r: cap.pos.r },
        ];
        const passHex = { q: cap.pos.q - 1, r: cap.pos.r + 1 };
        const recip2Pos = { q: cap.pos.q - 2, r: cap.pos.r + 2 };

        const tiles = v0.tiles.map((t) => ({ ...t }));
        for (const h of [...roadHexes, passHex, recip2Pos]) {
          const i = idx(h.q, h.r);
          if (tiles[i]) {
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
                options: [
                  {
                    item: { kind: 'Unit' as const, unit: 'EarlyTank' as const },
                    cost: 140,
                    production_stored: 0,
                    production_banked: 0,
                    buy_cost: 280,
                    buy_blocker: 'Needs a working Factory',
                    yields: cap.detail.yields,
                    turns: 9,
                    supply_need: 'Oil' as const,
                    resource_blocker: 'Needs a working Factory',
                  } as ProductionOption,
                  {
                    item: { kind: 'Unit' as const, unit: 'Biplane' as const },
                    cost: 120,
                    production_stored: 0,
                    production_banked: 0,
                    buy_cost: 240,
                    buy_blocker: 'Needs a working Factory',
                    yields: cap.detail.yields,
                    turns: 8,
                    supply_need: 'Oil' as const,
                    resource_blocker: 'Needs a working Factory',
                  } as ProductionOption,
                  ...cap.detail.options,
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
              }
            : null,
        };

        const tankUnit = {
          id: 950,
          owner: v0.me,
          kind: 'EarlyTank' as const,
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
          unsupplied_steel: true,
          unsupplied_loss: 13,
          sight: 2,
        };

        const enemyBlocker = {
          id: 951,
          owner: 1,
          kind: 'Infantry' as const,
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
          cities: [donorCity, recipCity, blockedRecipCity, ...v0.cities.filter((c) => c.id !== cap.id)],
          units: [...v0.units, tankUnit, enemyBlocker],
          research: {
            ...v0.research,
            era: 5,
            era_name: 'Machine Age',
            known: [...new Set<TechId>([...v0.research.known, 'IronWorking', 'Industrialization', 'Combustion', 'Flight'])],
          },
          supply: [
            { resource: 'Iron', revealed: true, revealed_by: 'IronWorking', supplied: { total: 6, parts: [['Iron deposit', 6]] }, used: { total: 2, parts: [['Ruhr Foundry in ' + cap.name, 1], ['Ruhr Foundry in Hamburg', 1]] }, idle: [], held: [], spare: 4 },
            { resource: 'Coal', revealed: true, revealed_by: 'Industrialization', supplied: { total: 4, parts: [['Coal field', 4]] }, used: { total: 1, parts: [['Factory in ' + cap.name, 1]] }, idle: [], held: ['Factory in Hamburg'], spare: 2 },
            { resource: 'Oil', revealed: true, revealed_by: 'Combustion', supplied: { total: 4, parts: [['Oil field', 4]] }, used: { total: 1, parts: [['Early Tank', 1]] }, idle: [], held: [], spare: 3 },
          ],
          industry: {
            steel_supply: 2,
            steel_used: 1,
            machines_supply: 2,
            machines_used: 1,
            machines_reserved: 0,
            factory_cities: [donorCity.id],
            active_corridors: [
              { from: donorCity.id, to: recipCity.id, production: 12, path: roadHexes },
              { from: donorCity.id, to: blockedRecipCity.id, production: 0, path: [], blocked_at: passHex },
            ],
          },
          rule_experiments: { ...v0.rule_experiments, industry: true },
        };

        const views = s.views!.map((v, i) => (i === s.seat ? nextView : v));
        s.set({ views });
        s.select({ kind: 'city', id: recipCity.id }, true);
        return { donorId: donorCity.id, recipId: recipCity.id, tankId: tankUnit.id, capName: donorCity.name };
      });

      // Verify Steel & Machines chips appear cleanly in TopBar with used/supply.
      const steelChip = page.getByTestId('supply-Steel');
      const machinesChip = page.getByTestId('supply-Machines');
      await expect(steelChip).toHaveText('1/2');
      await expect(machinesChip).toHaveText('1/2');

      // Verify CityPanel on recipient city shows road corridor transfer & blocked Tank/Biplane.
      await expect(page.getByTestId('city-corridor-in')).toContainText(`+12`);
      await expect(page.getByTestId('city-corridor-in')).toContainText(`by road from ${staged.capName}`);
      await expect(page.locator('.city-panel')).toContainText('Needs a working Factory');
      await expect(page.locator('.city-panel')).toContainText('Uses 1 Machines');
      await shot(page, `industry-city-corridor-${vp.name}`);

      // Select donor city to verify Working Factory badge & outgoing corridor + blocked pass line.
      await page.evaluate((id) => {
        (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true);
      }, staged.donorId);
      await expect(page.getByTestId('city-working-factory')).toContainText('Working Factory · supplies 1 Steel');
      await expect(page.getByTestId('city-corridor-out')).toContainText('Sending 12');
      await expect(page.getByTestId('city-corridor-blocked')).toContainText('Supply to Dresden interrupted');
      await shot(page, `industry-donor-corridor-${vp.name}`);

      // Click Steel chip to inspect breakdown tooltip.
      await steelChip.click();
      await expect(page.getByTestId('steel-tip')).toBeVisible();
      await expect(page.getByTestId('steel-tip')).toContainText(`Factory in ${staged.capName}`);
      await expect(page.getByTestId('steel-tip')).toContainText(`${staged.capName} → Hamburg`);
      await shot(page, `industry-hud-steel-${vp.name}`);

      // Click Machines chip to inspect breakdown tooltip & bottleneck diagnosis.
      await machinesChip.click();
      await expect(page.getByTestId('machines-tip')).toBeVisible();
      await expect(page.getByTestId('machines-bottleneck')).toContainText('Limited by Steel');
      await shot(page, `industry-hud-machines-${vp.name}`);

      // Select unsupplied_steel Early Tank to inspect UnitPanel warning.
      await page.keyboard.press('Escape');
      await page.evaluate((id) => {
        (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true);
      }, staged.tankId);
      await expect(page.getByTestId('unit-unsupplied-steel')).toContainText('no Steel supply — needs a working Factory');
      await expect(page.getByTestId('unit-strength-was')).toContainText('was 52: no Steel');
      await shot(page, `industry-unit-unsupplied-${vp.name}`);
    });

    if (vp.name === '1440x900') {
      test('Egypt 0-Production Workshop/Forge/Factory card in Industry (Beta)', async ({ page }) => {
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
