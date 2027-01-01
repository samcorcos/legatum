// The combined city-attack forecast on the WASM core (user, 2026-10-19, T187 Lugano): one card with the city's HP, the garrison under it,
// whether the city is captured this turn and your unit's HP, pooling the attacks you have queued on the same city.
// ASSAULT_SHOTS=<dir> picks where the screenshots go.
import type { Locator, Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { assaultFixture, lastPopulationFixture } from '../src/test/assaultFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const fx = assaultFixture();
const lastPop = lastPopulationFixture();
const liberation = assaultFixture(true);
const occupied = liberation.fixture.cities.find((c) => c.id === liberation.walled.city)!;
Object.assign(occupied, { buildings: [], wallsLevel: 0, hp: 0, founder: 0 });
const liberationSave = coreFixture(liberation.fixture).replace(`"id":${occupied.id},"owner":${occupied.owner},"founder":0`, '$&,"occupied_from":0');
const exposed = assaultFixture();
exposed.fixture.cities.find((c) => c.id === exposed.open.city)!.hp = 0;
exposed.fixture.units.find((u) => u.id === exposed.open.first)!.hp = 1;
Object.assign(exposed.fixture.units.find((u) => u.id === exposed.garrison)!, {
  kind: 'Archer', pos: { q: exposed.open.pos.q + 1, r: exposed.open.pos.r },
});
const exposedSave = coreFixture(exposed.fixture);
// The largest pooled case (#2114 review): four Spearmen, an Archer and two Bombers on Berea. Aircraft are not map
// units, so the two Bombers go into the save's hangars as text (the save holds u64 bitsets JSON.parse would round).
const big = assaultFixture(true);
const BOMBERS = [900, 901];
const bigSave = coreFixture(big.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":901')
  .replace(/^\{/, `{"aircraft":${JSON.stringify(BOMBERS.map((id) => ({ id, kind: 'Bomber', city: big.own, hp: 100 })))},`);
// The default city can itself be Thessalonica. Make the short case explicit.
const short = assaultFixture();
short.fixture.cities.find((c) => c.id === short.open.city)!.name = 'Rome';
// A long city name (#2167) must stay whole at the head of its column, and so must the garrison's line under it. The same city at 0 health
// is the fight against its garrison alone.
const long = assaultFixture();
long.fixture.cities.find((c) => c.id === long.open.city)!.name = 'Thessalonica';
const longSave = coreFixture(long.fixture);
long.fixture.cities.find((c) => c.id === long.open.city)!.hp = 0;
const fallenSave = coreFixture(long.fixture);
const sack = assaultFixture(true);
Object.assign(sack.fixture.cities.find((c) => c.id === sack.walled.city)!, { buildings: [], wallsLevel: 0, hp: 5 });
const sackSave = coreFixture(sack.fixture);
// Set the faction in the save so the pooled Gold comes from the engine.
sack.fixture.players[0].faction = sack.fixture.setup.players[0].faction = 'Celts';
sack.fixture.cities.find((c) => c.id === sack.walled.city)!.originalCapital = false;
const celticSave = coreFixture(sack.fixture);
const siege = assaultFixture();
siege.fixture.units.find((u) => u.id === siege.walled.first)!.siege = true;
siege.fixture.players[0].techs.push('Mathematics');
const siegeSave = coreFixture(siege.fixture);
const shots = process.env.ASSAULT_SHOTS ? path.resolve(process.env.ASSAULT_SHOTS) : path.resolve('../.progress/art/assault');

test.beforeEach(async ({ page }, info) => {
  const save = info.title.includes('free Berea') ? liberationSave
    : /exposed captor|Constantinople/.test(info.title) ? exposedSave
    : info.title.includes('short city name') ? coreFixture(short.fixture)
    : info.title.startsWith('five attacks') ? (info.title.includes('Celtic sack') ? celticSave : sackSave) : null;
  if (save) {
    test.setTimeout(120_000);
    await mkdir(shots, { recursive: true });
    return openGame(page, save, { turn: 2, names: ['Explorer'], timeout: 60_000 });
  }
  // The WASM engine boots slowly on a loaded machine.
  test.setTimeout(120_000);
  await openGame(page, info.title.includes('last population') ? coreFixture(lastPop.fixture) : info.title.includes('Siege line') ? siegeSave : info.title.includes('every attack') ? bigSave : info.title.includes('Celtic sack') ? sackSave : info.title.includes('0 health') ? fallenSave : info.title.includes('long city name') ? longSave : coreFixture(fx.fixture), { turn: 2, names: ['Explorer'], timeout: 60_000 });
  await mkdir(shots, { recursive: true });
});

/** Selecting a unit, or a unit panel that changes size, pans the map about 420 ms later: hover only after that glide, or
 * it slides the city out from under the pointer. */
const revealDone = (page: Page) => page.waitForTimeout(900);

type Case = typeof fx.open;
async function cityPoint(page: Page, c: Case) {
  const at = () => page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    const p = (window as unknown as GameWindow).legatumMap.toScreen(view.cities.find((c) => c.id === id)!.pos);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
  }, c.city);
  let last = await at();
  await expect.poll(async () => { const now = await at(); const still = now.x === last.x && now.y === last.y; last = now; return still; }).toBe(true);
  return last;
}

/** Where to tap it: a tap can't follow the map as a hover does, so wait until the city has stood still for longer than the
 * map takes to start its glide (420 ms after the panel settles). */
async function steadyCityPoint(page: Page, c: Case) {
  let last = await cityPoint(page, c), since = Date.now();
  await expect.poll(async () => {
    const now = await cityPoint(page, c);
    if (now.x !== last.x || now.y !== last.y) { last = now; since = Date.now(); }
    return Date.now() - since;
  }, { intervals: [50], timeout: 20_000 }).toBeGreaterThan(900);
  return last;
}

async function hoverAssault(page: Page, c: Case, expected = 'forecast-assault') {
  await expect.poll(async () => {
    const at = await cityPoint(page, c);
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    return page.getByTestId(expected).isVisible();
  }, { intervals: [500, 1000, 1000, 2000], timeout: 40_000 }).toBe(true);
}

/** Nothing runs past the card's right edge or below its foot. */
async function expectNothingCut(card: Locator, when = '') {
  const [wide, tall] = await card.evaluate((el) => [el.scrollWidth - el.clientWidth, el.scrollHeight - el.clientHeight]);
  expect(wide, `px cut off at the side${when}`).toBeLessThanOrEqual(1);
  expect(tall, `px cut off below${when}`).toBeLessThanOrEqual(1);
}

/** Your column's "−N city fire, −M attack" sums to the health change above it (UI review of #2114), wherever the split shows. */
async function expectSplitSums(page: Page) {
  const split = page.locator('.fside:not(.right) .fside-split');
  if (!(await split.isVisible())) return;
  const parts = (await split.innerText()).match(/−(\d+) city fire(?:, −(\d+) attack)?/)!;
  const hp = (await page.getByTestId('forecast-attacker-hp').innerText()).match(/(\d+)\s*→\s*(\d+|lost)/)!;
  const after = hp[2] === 'lost' ? 0 : Number(hp[2]);
  expect(Number(parts[1]) + Number(parts[2] ?? 0), 'city fire plus attack').toBe(Number(hp[1]) - after);
}

for (const [kind, c] of [['unwalled', fx.open], ['walled', fx.walled]] as const) {
  for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
    test(`one card shows the city, the garrison, the capture and your unit, pooling queued attacks: ${kind} city at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), c.first);
      await revealDone(page);
      await hoverAssault(page, c);
      const block = page.getByTestId('forecast-assault');
      // The city's health is on the card once, in its own column (#2539).
      // Walls that take the whole hit leave it one figure, never "200 → 200" (#2696).
      if (kind === 'walled') await expect(page.getByTestId('forecast-defender-hp')).toHaveText(`City ${c.hp}, no damage`);
      else await expect(page.getByTestId('forecast-defender-hp')).toContainText(`${c.hp} →`);
      await expect(page.getByTestId('forecast-assault-capture')).toContainText(kind === 'walled' ? /not captured this turn\.$/ : 'garrison survives with');
      // The garrison has its own bar under the city's, hit or not (#5029).
      const garrison = page.getByTestId('forecast-assault-garrison');
      const keeps = async () => (await page.getByTestId('forecast-assault-capture').innerText()).match(/survives with (\d+) health/)?.[1] ?? '0';
      await expect(garrison).toHaveText(kind === 'walled' ? 'Garrison no damage' : /^Garrison 100 → \d+−\d+ health$/);
      await expect(page.getByTestId('forecast-attacker-hp')).toContainText('→');
      const alone = await keeps();
      const wallsAlone = kind === 'walled' ? (await page.getByTestId('forecast-defender-walls').innerText()).match(/→\s*(\d+)/)![1] : null;
      await expect(block).toContainText('The whole fight at');
      await page.screenshot({ path: path.join(shots, `assault-${kind}-alone-${width}.png`) });
      // Queue the second Spearman on the same city: the card pools both. Standing Walls
      // absorb the extra damage before the garrison's health can fall.
      await page.evaluate(({ unit, to }) => {
        (window as unknown as GameWindow).legatum.getState().editOrders((o) => [...o, { type: 'MoveUnit', unit, to }]);
      }, { unit: c.second, to: c.pos });
      await revealDone(page);
      await hoverAssault(page, c);
      await expect(block).toContainText('2 attacks this turn');
      const pooled = await keeps();
      if (kind === 'walled') {
        const wallsPooled = (await page.getByTestId('forecast-defender-walls').innerText()).match(/→\s*(\d+)/)![1];
        expect(Number(wallsPooled)).toBeLessThan(Number(wallsAlone));
        expect(Number(pooled)).toBeLessThanOrEqual(Number(alone));
      } else expect(Number(pooled)).toBeLessThan(Number(alone));
      await expect(page.getByTestId('forecast-assault-capture')).toBeVisible();
      await expectSplitSums(page);
      // The whole card is inside the window, never cut off.
      await page.waitForTimeout(200);
      const card = page.locator('.forecast');
      const box = (await card.boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      await expectNothingCut(card);
      await page.screenshot({ path: path.join(shots, `assault-${kind}-pooled-${width}.png`) });
    });
  }
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`an exposed captor is warned at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const c = exposed.open;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), c.first);
    await revealDone(page);
    await hoverAssault(page, c, 'forecast-occupation-lock');
    await expect(page.getByTestId('forecast-occupation-lock')).toContainText('Visible ranged units can kill your new garrison next turn.');
    await expectNothingCut(page.locator('.forecast'));
    await page.screenshot({ path: path.join(shots, `exposed-${width}.png`) });
  });

  test(`taking Constantinople warns of the camps and the anger at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const c = exposed.open;
    // Everything the card can say of a fall at once: known and unseen cities, a garrison at risk, and neighbours who may unite.
    await page.evaluate(({ id, city }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((v) => {
        const owner = v.cities.find((x) => x.id === city)!.owner;
        const joiners = v.players.filter((p) => p.team !== v.team && p.id !== owner).map((p) => p.team);
        return { ...v,
          players: v.players.map((p) => (p.id === owner ? { ...p, faction: 'Byzantium' as const } : p)),
          cities: v.cities.map((x) => (x.id === city ? { ...x, name: 'Constantinople', is_capital: true, original_capital: true } : x)),
          diplomacy: { ...v.diplomacy, limited: { ...v.diplomacy.limited, target: 1200, conquests: [] } as never },
          byzantine_capitals: [{ player: owner, capital: city, towns: 4, unseen: 2, camps: true, conquests: 1600, charge: { cities: 1600, payments: 0, points: 1600, position: { power: 100, army: 100, cities: 100, average: 100, weight: 100 } }, joiners, others: true }],
        };
      }) });
      s.select({ kind: 'unit', id }, true);
    }, { id: c.first, city: c.city });
    await revealDone(page);
    await hoverAssault(page, c, 'forecast-conquests');
    await expect(page.getByTestId('forecast-last-city')).toContainText('Bigger cities become richer camps that hire more raiders.');
    await expect(page.getByTestId('forecast-conquests')).toContainText('Your conquest points: 0 → 16.');
    await expect(page.getByTestId('forecast-conquests')).toContainText('Others may be in reach too.');
    await expectNothingCut(page.locator('.forecast'));
    await page.screenshot({ path: path.join(shots, `constantinople-${width}.png`) });
  });

  test(`an Archer can free Berea at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const c = liberation.walled;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), c.archer);
    await revealDone(page);
    await hoverAssault(page, c);
    await expect(page.getByTestId('forecast-assault-capture')).toHaveText('Berea returns to you unless a replacement arrives.');
    await expectNothingCut(page.locator('.forecast'));
    await page.screenshot({ path: path.join(shots, `liberation-${width}.png`) });
  });

  test(`shots spare the last population and the Spearman takes the city at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.evaluate(({ id, orders }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, ...orders]);
      s.select({ kind: 'unit', id }, true);
    }, { id: lastPop.open.first, orders: lastPop.shots });
    await revealDone(page);
    await hoverAssault(page, lastPop.open);
    const card = page.locator('.forecast');
    await expect(page.getByTestId('forecast-assault-capture')).toHaveText(`${lastPop.city.name} is captured this turn.`);
    await expect(page.getByTestId('forecast-assault-shares')).toContainText('takes the city');
    await expect(card).not.toContainText(/−1 population|destroys|is not captured/i);
    await expectNothingCut(card);
    await page.screenshot({ path: path.join(shots, `last-population-${width}.png`) });
  });
}

// "Each attack" is always shown (a hover card cannot be clicked), so it must fit with the largest case at both sizes.
for (const [label, extra] of [['two Spearmen and a Bomber', 'small'], ['four Spearmen, an Archer and two Bombers', 'all']] as const) {
  for (const [width, height] of [[1440, 900], [1000, 701], [1000, 600]] as const) {
    test(`every attack on Berea fits the card, ${label}, at ${width}x${height}`, async ({ page }) => {
      const c = big.walled;
      await page.setViewportSize({ width, height });
      await page.evaluate(({ c, extra, bombers }) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const moves = [c.second, ...(extra === 'all' ? c.more : [])].map((unit) => ({ type: 'MoveUnit', unit, to: c.pos }));
        const strikes = (extra === 'all' ? bombers : bombers.slice(0, 1)).map((plane) => ({ type: 'AirStrike', plane, target: c.pos }));
        const shot = extra === 'all' ? [{ type: 'RangedAttack', unit: c.archer, target: c.pos }] : [];
        s.editOrders((o) => [...o, ...moves, ...strikes, ...shot] as typeof o);
        s.select({ kind: 'unit', id: c.first }, true);
      }, { c, extra, bombers: BOMBERS });
      await hoverAssault(page, c);
      const attacks = extra === 'all' ? 7 : 3;
      await expect(page.getByTestId('forecast-assault')).toContainText(`${attacks} attacks this turn`);
      await expect(page.getByTestId('forecast-assault-shares')).toContainText('Each attack');
      await expect(page.getByTestId('forecast-assault-shares')).toContainText('Bomber');
      // Facts about this decision outlast generic rules text on a short window (UI review of #2114).
      await expect(page.locator('.forecast-assault-title')).toBeVisible();
      if (extra === 'all') await expect(page.locator('.forecast-assault-shares li.idle')).toBeVisible();
      await expectSplitSums(page);
      await page.waitForTimeout(200);
      const card = page.locator('.forecast');
      const box = (await card.boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      await expectNothingCut(card);
      await page.screenshot({ path: path.join(shots, `assault-every-${extra}-${width}x${height}.png`) });
      // The longest names: a long city name and the Swiss name for Walls (#2539).
      await page.evaluate((pos) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ views: s.views!.map((v, i) => {
          const city = v.cities.find((x) => x.pos.q === pos.q && x.pos.r === pos.r);
          return i !== s.seat || !city ? v : { ...v, cities: v.cities.map((x) => x === city ? { ...x, name: 'Thessalonica' } : x), players: v.players.map((p) => p.id === city.owner ? { ...p, faction: 'Switzerland' as const } : p) };
        }) });
      }, c.pos);
      await expect(page.getByTestId('forecast-outcome')).toContainText('from the Alpine Redoubt');
      await expectNothingCut(card, ' with long names');
      await page.screenshot({ path: path.join(shots, `assault-every-${extra}-${width}x${height}-long.png`) });
      // Berea is Byzantium's capital, so its fall is on this card too (#4123). The most it can say: armies in two other Byzantine
      // cities, camps seen and unseen, and four neighbours, some of them in a truce.
      for (const [truces, others] of [[0, false], [1, false], [2, false], [4, false], [0, true], [4, true]] as const) {
        await page.evaluate(({ pos, truces, others }) => {
          const s = (window as unknown as GameWindow).legatum.getState();
          s.set({ views: s.views!.map((v, i) => {
            const city = v.cities.find((x) => x.pos.q === pos.q && x.pos.r === pos.r);
            if (i !== s.seat || !city) return v;
            const rival = v.players.find((p) => p.team !== v.team && p.id !== city.owner)!;
            const joiners = (['Mongols', 'Switzerland', 'Athens', 'Rome'] as const).map((faction, n) => ({ ...rival, id: 20 + n, team: 20 + n, faction }));
            const held = (id: number, owner: number) => ({ ...city, id, owner, occupied_from: city.owner, original_capital: false, is_capital: false, pos: { q: -90 - id, r: 0 } });
            return { ...v,
              players: [...v.players.filter((p) => p.id < 20).map((p) => (p.id === city.owner ? { ...p, faction: 'Byzantium' as const } : p.id === rival.id ? { ...p, faction: 'Egypt' as const } : p)), ...joiners],
              cities: [...v.cities.filter((x) => x.id < 900).map((x) => (x === city ? { ...x, name: 'Constantinople' } : x)), held(900, v.me), held(901, 20)],
              diplomacy: { ...v.diplomacy, met: [...(v.diplomacy.met ?? []).filter((t) => t < 20), ...joiners.map((p) => p.team)],
                relations: [...v.diplomacy.relations.filter((r) => r.b < 20), ...joiners.map((p, n) => ({ ...v.diplomacy.relations[0]!, a: v.team, b: p.team, state: 'Peace' as const, guarantee_until: n < truces ? 15 : 0 }))] },
              byzantine_capitals: [{ player: city.owner, capital: city.id, towns: 4, unseen: 2, camps: true, conquests: 1200, charge: { cities: 1200, payments: 0, points: 1200, position: { power: 100, army: 100, cities: 100, average: 100, weight: 100 } }, joiners: joiners.map((p) => p.team), others }],
            };
          }) });
        }, { pos: c.pos, truces, others });
        const fall = page.getByTestId('forecast-last-city'), anger = page.getByTestId('forecast-conquests');
        await expect(fall).toHaveText('Hold Constantinople this turn and Byzantium falls. Each army keeps its cities. 4 others raid you as camps, maybe 2 more.');
        await expect(anger).toHaveText(`Conquest points: 0 → 12. Possible coalition: the Mongols, the Swiss, ${others ? 'the Athenians, the Romans and maybe others' : 'the Athenians and the Romans'}.${truces ? ' Truces may delay it.' : ''}`);
        await expectNothingCut(card, ` with four neighbours, ${truces} in a truce${others ? ', and maybe others' : ''}`);
        await page.screenshot({ path: path.join(shots, `assault-every-${extra}-${width}x${height}-fall-${truces}${others ? '-others' : ''}.png`) });
      }
      // No neighbour it can name, and a rival near victory, whom a coalition would turn on first: that is left to the Diplomacy panel.
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ views: s.views!.map((v, i) => (i !== s.seat ? v : { ...v,
          diplomacy: { ...v.diplomacy, limited: { ...v.diplomacy.limited!, first_target: 21 } },
          byzantine_capitals: v.byzantine_capitals!.map((f) => ({ ...f, towns: 0, joiners: [], others: true })) })) });
      });
      await expect(page.getByTestId('forecast-last-city')).toHaveText('Hold Constantinople this turn and Byzantium falls. Each army keeps its cities. 2 cities you have not seen may become barbarian camps and raid you.');
      await expect(page.getByTestId('forecast-conquests')).toHaveText('Your conquest points: 0 → 12. Neighbours in reach may unite against you, but you can’t see who is.');
      await expectNothingCut(card, ' with no neighbour to name');
      await page.screenshot({ path: path.join(shots, `assault-every-${extra}-${width}x${height}-fall-unnamed.png`) });
    });
  }
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`a long city name is never broken mid-word beside its health line at ${width}x${height}`, async ({ page }) => {
    const c = long.open;
    await page.setViewportSize({ width, height });
    await page.evaluate(({ c }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, { type: 'MoveUnit', unit: c.second, to: c.pos }]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, { c });
    await hoverAssault(page, c);
    const city = page.locator('.fside.right .fside-name'), garrison = page.getByTestId('forecast-assault-garrison').locator('.fside-hp');
    await expect(garrison).toContainText('→');
    await expect(city).toHaveText('Thessalonica');
    // A title on two lines breaks evenly, so "turn" is never alone on the second (#2696).
    const title = await page.locator('.forecast-assault-title').evaluate((el) => {
      const r = document.createRange(); r.selectNodeContents(el);
      return [...r.getClientRects()].map((b) => b.width);
    });
    if (title.length > 1) expect(title.at(-1)! / title[0], 'last line of the title beside its first').toBeGreaterThan(0.5);
    expect(await garrison.evaluate((el) => el.getBoundingClientRect().height), 'the garrison line takes one line').toBeLessThan(22);
    expect(await city.evaluate((el) => { const r = document.createRange(); r.selectNodeContents(el); return new Set([...r.getClientRects()].map((b) => Math.round(b.top))).size; }), 'lines the name takes').toBe(1);
    const card = page.locator('.forecast');
    const box = (await card.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(await card.evaluate((el) => el.scrollHeight - el.clientHeight), 'px of the card cut off').toBeLessThanOrEqual(1);
    await page.screenshot({ path: path.join(shots, `assault-long-name-${width}.png`) });
  });

  test(`at a city on 0 health the headline names the garrison that takes the hit at ${width}x${height}`, async ({ page }) => {
    const c = long.open;
    await page.setViewportSize({ width, height });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), c.first);
    await expect.poll(async () => {
      const at = await cityPoint(page, c);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return page.getByTestId('forecast-outcome').isVisible();
    }, { intervals: [500, 1000, 1000, 2000], timeout: 40_000 }).toBe(true);
    await expect(page.getByTestId('forecast-outcome')).toContainText("Thessalonica's Spearman garrison");
    // One name for the garrison down the card (#2180).
    // The garrison is the right-hand column itself, so the block gives it no second row (#2682).
    await expect(page.getByTestId('forecast-assault-garrison')).toHaveCount(0);
    await expect(page.getByTestId('forecast-assault-capture')).toContainText('its Spearman garrison survives');
    await expect(page.getByTestId('forecast-outcome')).not.toContainText('Thessalonica loses');
    await page.waitForTimeout(200);
    const card = page.locator('.forecast');
    const box = (await card.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(await card.evaluate((el) => el.scrollHeight - el.clientHeight), 'px of the card cut off').toBeLessThanOrEqual(1);
    await page.screenshot({ path: path.join(shots, `assault-fallen-${width}.png`) });
    // A second attack on it: the column takes both (#2682: it kept one attack's figure while the block had the total).
    const after = async () => Number((await page.getByTestId('forecast-defender-hp').innerText()).match(/→\s*(\d+)/)![1]);
    const alone = await after();
    await page.evaluate(({ unit, to }) => (window as unknown as GameWindow).legatum.getState().editOrders((o) => [...o, { type: 'MoveUnit', unit, to }]), { unit: c.second, to: c.pos });
    await expect(page.getByTestId('forecast-assault')).toContainText('2 attacks this turn');
    await expect.poll(after).toBeLessThan(alone);
    await expect(page.getByTestId('forecast-assault-capture')).toContainText(`survives with ${await after()} health`);
    await expect(page.getByTestId('forecast-assault-garrison')).toHaveCount(0);
    await page.screenshot({ path: path.join(shots, `assault-fallen-pooled-${width}.png`) });
  });
}

async function hoverAtX(page: Page, c: Case, x: number) {
  await page.mouse.move(2, 2);
  // Panned again until it holds: the map may still be gliding to the selected unit.
  await expect.poll(async () => {
    const { x: now } = await cityPoint(page, c);
    await page.evaluate(({ dx }) => {
      const m = (window as unknown as { legatumMap: { camera: { x: number; zoom: number }; redraw(): void } }).legatumMap;
      m.camera.x += dx / m.camera.zoom;
      m.redraw();
    }, { dx: now - x });
    return Math.abs(now - x);
  }).toBeLessThan(3);
  await hoverAssault(page, c);
}

async function expectPanelCover(page: Page, x: number, limit: number) {
  await expect.poll(() => page.evaluate(() => {
    const a = document.querySelector('.forecast')!.getBoundingClientRect(), u = document.querySelector('.unit-panel')!.getBoundingClientRect();
    return Math.max(0, Math.min(a.right, u.right) - Math.max(a.left, u.left)) * Math.max(0, Math.min(a.bottom, u.bottom) - Math.max(a.top, u.top)) / (u.width * u.height);
  }), { message: `share of the unit's card covered with the city at x=${x}` }).toBeLessThanOrEqual(limit);
}

async function expectFullAssault(page: Page, name: string) {
  const card = page.locator('.forecast');
  await page.screenshot({ path: path.join(shots, name + '.png') });
  await expectNothingCut(card);
  await expect(card.locator('.fside-str:visible')).toHaveCount(2);
  await expect(card.locator('.forecast-note:visible')).toContainText(['A unit that moves in', 'attacks once']);
}

for (const name of ['short city name', 'long city name']) {
  test(`two Spearmen at an unwalled city with a ${name} keep both notes`, async ({ page }) => {
    const c = fx.open;
    await page.setViewportSize({ width: 1280, height: 761 });
    await page.evaluate((c) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, { type: 'MoveUnit', unit: c.second, to: c.pos }]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, c);
    await revealDone(page);
    for (const height of [761, 800, 840, 880, 760]) {
      await page.setViewportSize({ width: 1280, height });
      await hoverAtX(page, c, 600);
      await expect(page.getByTestId('forecast-assault')).toContainText('2 attacks this turn');
      await expect(page.getByTestId('forecast-headline')).toContainText(name === 'short city name' ? 'Rome' : 'Thessalonica');
      if (height === 760) {
        await expectNothingCut(page.locator('.forecast'));
        await expect(page.locator('.forecast-note:visible')).toHaveCount(0);
      } else {
        await expectFullAssault(page, `pair-${name}-${height}`);
      }
    }
    if (name === 'long city name') {
      await page.setViewportSize({ width: 1000, height: 800 });
      for (const [x, limit] of [[600, 0], [700, 0.17]] as const) {
        await hoverAtX(page, c, x);
        await expectPanelCover(page, x, limit);
        await expectFullAssault(page, `panel-${x}`);
      }
    }
  });
}

for (const outcome of ['capture', 'Celtic sack']) {
  test(`five attacks at an unwalled city fit at 761px: ${outcome}`, async ({ page }) => {
    const c = sack.walled;
    await page.setViewportSize({ width: 1280, height: 761 });
    await page.evaluate((c) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, ...[c.second, ...c.more].map((unit) => ({ type: 'MoveUnit' as const, unit, to: c.pos })),
        { type: 'RangedAttack', unit: c.archer, target: c.pos }]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, c);
    await revealDone(page);
    await hoverAtX(page, c, 600);
    await expectFullAssault(page, `five-${outcome}`);
    await expect(page.getByTestId('forecast-assault')).toContainText('5 attacks this turn');
    if (outcome === 'Celtic sack') await expect(page.getByTestId('forecast-sack')).toContainText('+180 Gold');
    else await expect(page.getByTestId('forecast-headline')).toHaveText('You will capture Berea');
  });
}

// The whole fight at a city near the unit's card (#2539): when the forecast can't clear that card at its own width, it goes
// narrow and covers less of it. The camera puts the city at several places; before, the worst covered over half. The limit is a
// quarter even when Alpine Redoubt wraps above its figures (previously 27% with the city at x=640).
for (const [label, kind, faction, limit] of [['unwalled', 'open', null, 0.25], ['Swiss walled', 'walled', 'Switzerland', 0.25]] as const) {
  test(`the whole fight at a ${label} city covers at most ${limit * 100}% of the unit's card at 1000x600`, async ({ page }) => {
    const c = fx[kind];
    await page.setViewportSize({ width: 1000, height: 600 });
    await page.evaluate(({ c, faction }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      if (faction) s.set({ views: s.views!.map((v) => ({ ...v, players: v.players.map((p) => (p.id === v.cities.find((x) => x.id === c.city)?.owner ? { ...p, faction } : p)) })) });
      s.editOrders((o) => [...o, { type: 'MoveUnit', unit: c.second, to: c.pos }]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, { c, faction });
    for (const x of [600, 640, 660, 720]) {
      await hoverAtX(page, c, x);
      await expect(page.getByTestId('forecast-assault')).toContainText('2 attacks this turn');
      await expectPanelCover(page, x, limit);
      const card = page.locator('.forecast');
      await expectNothingCut(card);
      await expect(card.locator('.fside-str:visible')).toHaveCount(2);
      await page.screenshot({ path: path.join(shots, `assault-beside-unit-${kind}-${x}.png`) });
    }
  });
}

test('the Siege line aligns with the attack list in a narrow walled forecast', async ({ page }) => {
  const c = siege.walled;
  await page.setViewportSize({ width: 1000, height: 701 });
  await page.evaluate((c) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.editOrders((o) => [...o, { type: 'MoveUnit', unit: c.second, to: c.pos }]);
    s.select({ kind: 'unit', id: c.first }, true);
  }, c);
  await hoverAtX(page, c, 640);
  const card = page.locator('.forecast[data-narrow]');
  const line = card.getByTestId('forecast-walls');
  await expect(line).toContainText('Siege does full damage');
  const list = card.getByTestId('forecast-assault');
  expect((await line.boundingBox())!.x).toBeCloseTo((await list.boundingBox())!.x);
  await expectNothingCut(card);
  await page.screenshot({ path: path.join(shots, 'assault-siege-narrow.png') });
});

// A ranged aim with melee queued behind it on a city the Celts will burn: the garrison's bar empties.
for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`a Celtic sack behind a shot says so and fits the card at ${width}x${height}`, async ({ page }) => {
    const c = sack.walled;
    await page.setViewportSize({ width, height });
    await page.evaluate((c) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((v) => ({ ...v, cities: v.cities.map((x) => ({ ...x, original_capital: false })), players: v.players.map((p) => (p.id === v.me ? { ...p, faction: 'Celts' as const } : p)) })) });
      s.editOrders((o) => [...o, ...[c.first, c.second, ...c.more].map((unit) => ({ type: 'MoveUnit' as const, unit, to: c.pos }))]);
      s.select({ kind: 'unit', id: c.archer }, true);
    }, c);
    await hoverAssault(page, c);
    await expect(page.getByTestId('forecast-headline')).toHaveText('You will sack Berea');
    await expect(page.getByTestId('forecast-assault-capture')).toHaveText('Berea is sacked this turn.');
    await expect(page.getByTestId('forecast-assault-garrison')).toContainText('→ 0');
    await page.waitForTimeout(200);
    await expectNothingCut(page.locator('.forecast'));
    await page.screenshot({ path: path.join(shots, `assault-sack-${width}.png`) });
  });
}

// A touch tablet's preview card scrolls under its Confirm button: no line of text shows around the button (#2696).
test.describe('touch', () => {
  test.use({ hasTouch: true });
  for (const height of [768, 600]) test(`text scrolls behind the foot of the card, never around Confirm, at 1024x${height}`, async ({ page }) => {
    const c = fx.walled;
    await page.setViewportSize({ width: 1024, height });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), c.first);
    await page.waitForTimeout(800); // The map moves once more, about 0.4 s after the panel settles.
    const at = await cityPoint(page, c);
    await page.touchscreen.tap(at.x, at.y);
    const card = page.locator('.map-touch-card'), foot = card.locator('.touch-card-foot');
    await expect(foot.getByRole('button', { name: 'Confirm attack' })).toBeVisible();
    await expect(card.getByTestId('forecast-summary')).toContainText(`health ${c.hp}`);
    await expect(card.getByTestId('forecast-summary')).not.toContainText(`${c.hp} →`);
    await page.screenshot({ path: path.join(shots, `assault-touch-1024x${height}.png`) });
    if (height > 600) return;
    // The short card holds Confirm at its foot from the start: opaque, and flush with the card's bottom edge.
    const stuck = await card.evaluate((el) => {
      const f = el.querySelector('.touch-card-foot')!, a = el.getBoundingClientRect(), b = f.getBoundingClientRect();
      return { gap: a.bottom - b.bottom, background: getComputedStyle(f).backgroundColor, onTop: f.contains(document.elementFromPoint(b.left + b.width / 2, b.bottom - 3)) };
    });
    expect(Math.abs(stuck.gap)).toBeLessThanOrEqual(2);
    expect(stuck.background).toMatch(/^rgb\(/);
    expect(stuck.onTop, 'the foot covers what scrolls under it').toBe(true);
    // Read to the end of the card: Confirm waits at its top, in view and ready to tap.
    await card.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await page.waitForTimeout(100);
    const read = await card.evaluate((el) => {
      const a = el.getBoundingClientRect(), b = el.querySelector('.touch-card-foot')!.getBoundingClientRect(), c = el.querySelector('.confirm-order')!.getBoundingClientRect();
      return { scrolled: el.scrollTop, gap: b.top - a.top, hit: !!document.elementFromPoint(c.left + c.width / 2, c.top + c.height / 2)?.closest('.confirm-order') };
    });
    expect(read.scrolled).toBeGreaterThan(50);
    expect(Math.abs(read.gap)).toBeLessThanOrEqual(2);
    expect(read.hit, 'Confirm can still be tapped').toBe(true);
    await page.screenshot({ path: path.join(shots, `assault-touch-1024x${height}-read.png`) });
  });

  // The full card under Confirm holds the whole fight, the garrison's bar and all.
  test('the whole fight fits the card at 1024x768', async ({ page }) => {
    const c = fx.open;
    await page.setViewportSize({ width: 1024, height: 768 });
    await page.evaluate((c) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, { type: 'MoveUnit', unit: c.second, to: c.pos }]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, c);
    const at = await steadyCityPoint(page, c);
    await page.touchscreen.tap(at.x, at.y);
    const card = page.locator('.map-touch-card'), note = card.getByTestId('forecast-assault-garrison');
    await expect(note).toContainText('→');
    await note.scrollIntoViewIfNeeded();
    await page.screenshot({ path: path.join(shots, 'assault-touch-whole.png') });
    expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth), 'px cut off at the side').toBeLessThanOrEqual(1);
  });

  // The longest Walls name on the 320 px card: it stands above its figures rather than pushing the city off the edge (#2696).
  test('a Swiss walled city fits the card at 1024x768', async ({ page }) => {
    const c = fx.walled;
    await page.setViewportSize({ width: 1024, height: 768 });
    await page.evaluate(({ id, city }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((v) => ({ ...v, players: v.players.map((p) => (p.id === v.cities.find((x) => x.id === city)?.owner ? { ...p, faction: 'Switzerland' as const } : p)) })) });
      s.select({ kind: 'unit', id }, true);
    }, { id: c.first, city: c.city });
    const at = await steadyCityPoint(page, c);
    await page.touchscreen.tap(at.x, at.y);
    const card = page.locator('.map-touch-card'), walls = card.getByTestId('forecast-defender-walls');
    await expect(walls).toContainText('Alpine Redoubt');
    await walls.scrollIntoViewIfNeeded();
    await page.screenshot({ path: path.join(shots, 'assault-touch-swiss.png') });
    const [text, room] = await card.evaluate((el) => [el.scrollWidth, el.clientWidth]);
    expect(text, 'nothing runs past the right edge').toBeLessThanOrEqual(room);
    // The "+1 VP" seal goes under Confirm as it scrolls by, never over it.
    const over = await card.evaluate((el) => {
      const seal = el.querySelector('.forecast-vp > :first-child')!, foot = el.querySelector('.touch-card-foot')!;
      el.scrollTop += seal.getBoundingClientRect().top - foot.getBoundingClientRect().top - 20;
      const r = seal.getBoundingClientRect();
      return !!document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.closest('.touch-card-foot');
    });
    expect(over, 'the foot covers the seal').toBe(true);
  });
});
