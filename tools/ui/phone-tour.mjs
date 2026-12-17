// Phone tour: every phone state on the ?mobile=1 shell (what the iPhone app runs), at 390x664 and 320x568, one PNG per
// state in OUT/<size>/<name>.png. Used for docs/design/phone-native/04-audit.md and by legatum-ui-reviewer.
// Needs app/dist (scripts/build-web.sh --skip-wasm). Usage: node tools/ui/phone-tour.mjs [390x664|320x568]
// Env: OUT (default app/test-results/phone-tour), PHASES (new,late,air,mid,pre), CHROMIUM (default /opt/pw-browsers/chromium
// when it exists, else Playwright's own). A failed step is noted in OUT/notes.txt and the tour goes on, so every other
// state is still shot, but the run then exits 1: a step that no longer matches the shell shows at once.
import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const { chromium } = createRequire(`${ROOT}app/package.json`)('playwright');
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
const { startStaticServer } = await import(`${ROOT}app/e2e-hosted/serve.mjs`);

const OUT = process.env.OUT ?? `${ROOT}app/test-results/phone-tour`;
const SAVES = `${ROOT}app/e2e/saves`;
const only = process.argv[2];
const SIZES = [{ name: '390x664', width: 390, height: 664 }, { name: '320x568', width: 320, height: 568 }].filter((s) => !only || s.name === only);
const PHASES = (process.env.PHASES ?? 'new,late,air,mid,pre').split(',');
const server = await startStaticServer(0, `${ROOT}app/dist`);
const exe = process.env.CHROMIUM ?? (existsSync('/opt/pw-browsers/chromium') ? '/opt/pw-browsers/chromium' : undefined);
const browser = await chromium.launch(exe ? { executablePath: exe, args: ['--headless=new'] } : {});
const notes = [];
let failed = 0;

const S = (page, fn, arg) => page.evaluate(fn, arg);
const state = (page) => S(page, () => { const s = window.legatum.getState(); const v = s.views?.[s.seat]; return { turn: v?.turn, sel: s.selection, report: !!s.report }; });

async function ctxFor(size, init) {
  const context = await browser.newContext({ baseURL: server.url, viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  await context.addInitScript(() => {
    try { localStorage.setItem('legatum.intro.v1', 'off'); localStorage.setItem('legatum.mobile-shell', '1'); } catch {}
    // First contact: skip its film and close its plate (the desktop takeover, or the shell's plate).
    setInterval(() => {
      for (const b of document.querySelectorAll('[data-testid="moment-film"] .et-skip')) b.click();
      for (const p of document.querySelectorAll('[data-testid="meeting-takeover"]')) p.querySelector('button')?.click();
      for (const b of document.querySelectorAll('[data-testid="meeting-continue"]')) b.click();
      if (window.__dismissPromo) for (const b of document.querySelectorAll('[data-testid="promo-modal-dismiss"]')) b.click();
    }, 400);
  });
  if (init) await context.addInitScript(init.fn, init.arg);
  const page = await context.newPage();
  page.on('pageerror', (e) => notes.push(`${size.name} pageerror: ${e.message}`));
  return { context, page };
}

async function shot(page, size, name) {
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(500);
  mkdirSync(`${OUT}/${size.name}`, { recursive: true });
  await page.screenshot({ path: `${OUT}/${size.name}/${name}.png`, animations: 'disabled' });
  console.log('shot', size.name, name);
}
async function step(size, name, fn) {
  try { await fn(); } catch (e) { failed++; notes.push(`${size.name} ${name}: ${String(e.message).split('\n')[0]}`); console.log('FAIL', size.name, name, String(e.message).split('\n')[0]); }
}
const tapIf = async (loc) => { if (await loc.count()) { await loc.first().tap(); return true; } return false; };
const closeAll = (page) => S(page, () => window.legatum.getState().set({ selection: null, techOpen: false, vpExpanded: false, diplomacyOpen: false, citiesOpen: false, reportOpen: false, mode: 'normal' }));
async function escape(page) { await page.keyboard.press('Escape').catch(() => {}); await page.waitForTimeout(200); }

async function loadSave(size, file, turn) {
  const save = gunzipSync(readFileSync(`${SAVES}/${file}.current.legatum.gz`)).toString();
  const { context, page } = await ctxFor(size, { fn: (save) => { localStorage.setItem('legatum.autosave.v1', save); localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })); }, arg: save });
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  // Read the turn from the store, not the turn button: a save opens with a unit selected, and its tray stands in the
  // button's place until the selection is put away.
  await page.waitForFunction((t) => { const s = window.legatum?.getState(); return s?.views?.[s.seat]?.turn === t; }, turn, { timeout: 120_000 });
  await page.evaluate(() => { window.__dismissPromo = true; });
  await page.waitForTimeout(2000);
  await closeAll(page);
  return { context, page };
}

async function endTurn(page) {
  const before = (await state(page)).turn;
  await closeAll(page);
  for (let i = 0; i < 4 && (await state(page)).turn === before; i++) {
    await S(page, () => { const s = window.legatum.getState(); s.set({ endTurnConfirmation: { seat: s.seat, view: s.views[s.seat], orders: s.orders[s.seat] ?? [] } }); });
    await page.waitForTimeout(400);
    await tapIf(page.locator('dialog[open]').getByRole('button', { name: /End turn anyway|Ready anyway/ }));
    await page.waitForFunction((t) => { const s = window.legatum.getState(); return s.views?.[s.seat]?.turn !== t; }, before, { timeout: 120_000 }).catch(() => {});
  }
  await page.waitForTimeout(3000);
}

for (const size of SIZES) {
  if (PHASES.includes('new')) await step(size, 'new game', async () => {
    const { context, page } = await ctxFor(size, { fn: () => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: [] })) });
    await page.goto('/?client=wasm&mobile=1');
    await shot(page, size, '00-title');
    // The phone-native setup (mobile/pregame/SoloSetup.tsx): New game on the title, the seed under More options.
    await page.getByRole('button', { name: /^New game/ }).tap();
    await page.waitForTimeout(800);
    await shot(page, size, '01-setup');
    await step(size, 'picker', async () => { await page.getByTestId('setup-change').tap({ timeout: 3000 }); await page.waitForTimeout(800); await shot(page, size, '02-picker'); await page.getByRole('button', { name: 'Back' }).tap(); });
    await page.getByTestId('setup-more').tap();
    await page.getByLabel('Map seed', { exact: true }).fill('424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await page.locator('.m-shell').waitFor({ timeout: 90_000 });
    await page.waitForTimeout(2500);
    await shot(page, size, '10-t1-hud-advisor');
    // The game opens on the capital's build tray, which stands where the turn button does: put it away first.
    await closeAll(page);
    await step(size, 'thisturn t1', async () => { await page.locator('.m-turn').tap(); await page.waitForTimeout(600); await shot(page, size, '11-t1-thisturn'); await escape(page); await closeAll(page); });
    await step(size, 'research', async () => { await page.locator('.m-research').tap(); await page.waitForTimeout(900); await shot(page, size, '12-research'); await escape(page); await closeAll(page); });
    await step(size, 'race', async () => { await page.locator('.m-race').tap(); await page.waitForTimeout(900); await shot(page, size, '13-race'); await escape(page); await closeAll(page); });
    await step(size, 'treasury', async () => { await page.locator('.m-treasury').tap(); await page.waitForTimeout(500); await shot(page, size, '14-treasury-slip'); await page.mouse.click(size.width / 2, size.height / 2); await page.waitForTimeout(200); });
    await step(size, 'menu', async () => { await page.getByTestId('menu-medallion').tap(); await page.waitForTimeout(600); await shot(page, size, '15-menu');
      await step(size, 'settings', async () => { await page.getByTestId('menu-settings').tap({ timeout: 3000 }); await page.waitForTimeout(700); await shot(page, size, '16-settings'); await escape(page); });
      await step(size, 'guide', async () => { await page.getByTestId('menu-medallion').tap(); await page.waitForTimeout(400); await page.getByTestId('menu-guide').tap({ timeout: 3000 }); await page.waitForTimeout(900); await shot(page, size, '17-guide'); await escape(page); });
      await escape(page); });
    await step(size, 'scout', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return v.units.find((u) => u.owner === v.me && u.kind === 'Scout')?.id; });
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'unit', id }, true); s.jumpTo(s.views[s.seat].units.find((u) => u.id === id).pos); }, id);
      await page.waitForTimeout(900); await shot(page, size, '20-unit-tray-scout');
      await step(size, 'more', async () => { await page.getByRole('button', { name: /^More/ }).tap({ timeout: 3000 }); await page.waitForTimeout(700); await shot(page, size, '21-unit-card'); await escape(page); });
      await closeAll(page);
    });
    // Turn 1 has no Settler (the capital is already founded), so the second tray is the Spearman's.
    await step(size, 'spearman', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return v.units.find((u) => u.owner === v.me && u.kind === 'Spearman')?.id; });
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'unit', id }, true); s.jumpTo(s.views[s.seat].units.find((u) => u.id === id).pos); }, id);
      await page.waitForTimeout(900); await shot(page, size, '22-unit-tray-spearman');
      // The tray has no Move orb (the tiles in reach are the control): Move on the unit page is what brings up the aiming line.
      await step(size, 'move aim', async () => { await page.getByRole('button', { name: /^More/ }).tap({ timeout: 3000 }); await page.getByTestId('unit-page').getByRole('button', { name: /^Move/ }).tap({ timeout: 3000 }); await page.waitForTimeout(600); await shot(page, size, '23-move-aim'); await escape(page); });
      await closeAll(page);
    });
    await endTurn(page);
    await shot(page, size, '30-t2-start');
    await step(size, 'city', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return v.cities.find((c) => c.owner === v.me)?.id; });
      if (id == null) throw new Error('no city');
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'city', id }, true); s.jumpTo(s.views[s.seat].cities.find((c) => c.id === id).pos); }, id);
      await page.waitForTimeout(1000); await shot(page, size, '31-city-peek');
      await step(size, 'city full', async () => { await page.locator('.phone-sheet').getByRole('button', { name: /^All builds/ }).first().tap({ timeout: 2000 }); await page.waitForTimeout(800); await shot(page, size, '32-city-full'); });
      await closeAll(page);
    });
    await step(size, 'thisturn t2', async () => { await page.locator('.m-turn').tap(); await page.waitForTimeout(600); await shot(page, size, '33-t2-thisturn');
      await step(size, 'report', async () => { await page.getByRole('tab', { name: /^Last turn/ }).first().tap({ timeout: 3000 }); await page.waitForTimeout(700); await shot(page, size, '34-t2-report'); });
      await escape(page); await closeAll(page); });
    await step(size, 'end-turn review', async () => {
      await S(page, () => { const s = window.legatum.getState(); s.set({ endTurnConfirmation: { seat: s.seat, view: s.views[s.seat], orders: s.orders[s.seat] ?? [] } }); });
      await page.waitForTimeout(600); await shot(page, size, '35-end-turn-review'); await escape(page);
    });
    await context.close();
  });

  if (PHASES.includes('late')) await step(size, 'late', async () => {
    const { context, page } = await loadSave(size, 'p892-race-panel-t203', 203);
    await shot(page, size, '40-late-hud');
    await step(size, 'late thisturn', async () => { await page.locator('.m-turn').tap(); await page.waitForTimeout(700); await shot(page, size, '41-late-thisturn'); await escape(page); await closeAll(page); });
    await step(size, 'late alarm', async () => { await tapIf(page.locator('.m-alarm')); await page.waitForTimeout(900); await shot(page, size, '42-late-alarm-tap'); await closeAll(page); });
    await step(size, 'late race', async () => { await page.locator('.m-race').tap(); await page.waitForTimeout(900); await shot(page, size, '43-late-race'); await escape(page); await closeAll(page); });
    await step(size, 'ledger', async () => { await S(page, () => window.legatum.getState().set({ vpExpanded: true })); await page.waitForTimeout(900); await shot(page, size, '44-late-ledger'); await escape(page); await closeAll(page); });
    await step(size, 'diplomacy', async () => { await S(page, () => window.legatum.getState().set({ diplomacyOpen: true })); await page.waitForTimeout(900); await shot(page, size, '45-late-diplomacy');
      await step(size, 'empire', async () => { await page.locator('.empire-row:not(.open) .empire-pick').first().tap({ timeout: 2000 }); await page.waitForTimeout(700); await shot(page, size, '46-late-empire'); });
      await escape(page); await closeAll(page); });
    await step(size, 'late research', async () => { await page.locator('.m-research').tap(); await page.waitForTimeout(1200); await shot(page, size, '47-late-research'); await escape(page); await closeAll(page); });
    await step(size, 'cities list', async () => { await S(page, () => window.legatum.getState().set({ citiesOpen: true })); await page.waitForTimeout(800); await shot(page, size, '48-late-cities'); await escape(page); await closeAll(page); });
    await step(size, 'late city', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return (v.cities.find((c) => c.owner === v.me && c.name === 'Lucerne') ?? v.cities.find((c) => c.owner === v.me)).id; });
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'city', id }, true); s.jumpTo(s.views[s.seat].cities.find((c) => c.id === id).pos); }, id);
      await page.waitForTimeout(1000); await shot(page, size, '49-late-city-peek');
      await step(size, 'late city full', async () => { await page.locator('.phone-sheet').getByRole('button', { name: /^All builds/ }).first().tap({ timeout: 2000 }); await page.waitForTimeout(800); await shot(page, size, '50-late-city-full'); });
      await closeAll(page);
    });
    await step(size, 'ranged', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return v.units.find((u) => u.owner === v.me && u.ranged > 0 && u.moves > 0)?.id ?? v.units.find((u) => u.owner === v.me && u.military)?.id; });
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'unit', id }, true); s.jumpTo(s.views[s.seat].units.find((u) => u.id === id).pos); }, id);
      await page.waitForTimeout(900); await shot(page, size, '51-late-unit-tray');
      // A unit with a perk waiting opens on the promotion tray, which has no More: put the choice off first.
      await step(size, 'late more', async () => { const promo = page.getByTestId('promo-tray-close'); if (await promo.count()) { await promo.tap(); await page.waitForTimeout(300); }
        await page.getByRole('button', { name: /^More/ }).tap({ timeout: 3000 }); await page.waitForTimeout(700); await shot(page, size, '52-late-unit-card'); await escape(page); });
      await closeAll(page);
    });
    await step(size, 'promotion', async () => {
      const has = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; const u = v.units.find((u) => u.owner === v.me && u.promotion_choices?.length); if (u) { s.select({ kind: 'unit', id: u.id }, true); s.jumpTo(u.pos); } return !!u; });
      if (!has) throw new Error('no promotable unit');
      await page.waitForTimeout(900); await shot(page, size, '53-late-promotable');
      await closeAll(page);
    });
    await endTurn(page);
    await shot(page, size, '55-late-t204-start');
    // The turn's story cards hold This turn back: read them through before opening the report.
    await step(size, 'late report', async () => { for (let i = 0; i < 6 && await tapIf(page.getByRole('button', { name: /^Continue$/ })); i++) await page.waitForTimeout(1200);
      await S(page, () => window.legatum.getState().set({ reportOpen: true })); await page.waitForTimeout(800); await shot(page, size, '56-late-report'); await closeAll(page); });
    await context.close();
  });

  if (PHASES.includes('air')) await step(size, 'air', async () => {
    const { context, page } = await loadSave(size, 'p892-fighter-t204-1432', 207); // named for turn 204, saved on turn 207
    await step(size, 'aircraft', async () => {
      const ok = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; const a = v.aircraft?.find((a) => a.owner === v.me); if (a) { s.select({ kind: 'air', id: a.id }, true); s.jumpTo(v.cities.find((c) => c.id === a.city).pos); } return !!a; });
      if (!ok) throw new Error('no aircraft');
      await page.waitForTimeout(1000); await shot(page, size, '60-air-peek');
      await step(size, 'air full', async () => { await page.locator('.phone-sheet .phone-sheet-grip').first().tap({ timeout: 2000 }); await page.waitForTimeout(800); await shot(page, size, '61-air-full'); });
    });
    await context.close();
  });

  if (PHASES.includes('mid')) await step(size, 'mid', async () => {
    const { context, page } = await loadSave(size, 'sidebar-mid-t117', 117);
    await shot(page, size, '70-mid-hud');
    await step(size, 'mid thisturn', async () => { await page.locator('.m-turn').tap(); await page.waitForTimeout(700); await shot(page, size, '71-mid-thisturn'); await escape(page); await closeAll(page); });
    await step(size, 'mid production', async () => {
      const id = await S(page, () => { const s = window.legatum.getState(), v = s.views[s.seat]; return v.cities.find((c) => c.owner === v.me)?.id; });
      await S(page, (id) => { const s = window.legatum.getState(); s.select({ kind: 'city', id }, true); s.jumpTo(s.views[s.seat].cities.find((c) => c.id === id).pos); }, id);
      await page.waitForTimeout(1000); await shot(page, size, '72-mid-city-peek');
      await step(size, 'picker', async () => { await page.locator('.phone-sheet button:has-text("All builds"), .phone-sheet button:has-text("Change"), .phone-sheet .phone-build-card').first().tap({ timeout: 2000 }); await page.locator('.phone-sheet .cp-choose-title').scrollIntoViewIfNeeded(); await page.waitForTimeout(800); await shot(page, size, '73-mid-build-picker'); });
      await closeAll(page);
    });
    await endTurn(page);
    await shot(page, size, '74-mid-t118-start');
    // The new turn opens on a first-unit card; after it This turn opens by itself when the report has bad news.
    await step(size, 'mid report', async () => { for (let i = 0; i < 6 && await tapIf(page.getByRole('button', { name: /^Continue$/ })); i++) await page.waitForTimeout(1200);
      await tapIf(page.locator('.m-turn')); await page.waitForTimeout(500); await page.getByRole('tab', { name: /^Last turn/ }).first().tap({ timeout: 3000 }); await page.waitForTimeout(800); await shot(page, size, '75-mid-report'); });
    await context.close();
  });

  if (PHASES.includes('pre')) await step(size, 'pregame', async () => {
    const { context, page } = await ctxFor(size);
    await page.goto('/?client=wasm&mobile=1');
    await step(size, 'mp', async () => { await page.getByRole('button', { name: /^Multiplayer/ }).tap({ timeout: 5000 }); await page.waitForTimeout(900); await shot(page, size, '80-multiplayer'); await page.getByTestId('page-back').tap(); });
    await step(size, 'title settings', async () => { await page.getByRole('button', { name: 'Settings' }).tap({ timeout: 5000 }); await page.waitForTimeout(600); await shot(page, size, '81-settings'); await page.getByTestId('page-back').tap(); });
    await step(size, 'title guide', async () => { await page.getByRole('button', { name: 'How to Play' }).tap({ timeout: 5000 }); await page.waitForTimeout(900); await shot(page, size, '82-guide'); await page.getByTestId('page-back').tap(); });
    await context.close();
  });
}
mkdirSync(OUT, { recursive: true });
writeFileSync(`${OUT}/notes.txt`, notes.join('\n'));
console.log('NOTES\n' + notes.join('\n'));
await browser.close();
await server.close();
if (failed) process.exitCode = 1;
