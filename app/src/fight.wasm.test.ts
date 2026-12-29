// The iPhone's forecast card and "Why?" (`crates/client/src/fight.rs`, through `Game.client_call`) against the web
// phone's (`forecastStrip`, `forecastWhy`): the same words and figures for every attack in reach on real saves, alone
// and with your other units' attacks on the same city.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeAll, describe, expect, it } from 'vitest';
import { attacksInMelee, unitClass } from './data';
import { forecastModel, forecastStrip, targetTag, type PartnerForecast } from './forecastModel';
import { forecastWhy } from './forecastWhy';
import { distance } from './hex';
import { atWar } from './diplomacy';
import type { AlongsideAttack, AttackMode, BattleForecast, CityAssaultForecast, Hex, PlayerView, UnitView } from './types';
import { bombardText, cityFireOutcome, occupationLockShort } from './ui/forecastWarnings';
import { assaultFixture, destructionFixture } from './test/assaultFixture';
import { coreFixture } from './test/coreFixture';
import { spawnUnit } from './test/fixtureEngine';
import { assaultAlongside } from './map/battlePreview';
import { WasmClient } from './wasmClient';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
const savesDir = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);
let Game: { client_call(view: string, request: string): string };
let client: WasmClient;

type Bar = { name: string; hp: number; after: number; max: number };
type Side = Omit<Bar, 'name'> & { name: string; lost: boolean; walls: Bar | null };
type Strength = { total: number; terms: { icon: string; label: string; value: number; base: boolean }[] };
type Card = {
  mark: string; title: string; tone: string; line: string | null; warn: string | null; verb: string; you: Side | null; them: Side | null;
  why: {
    detail: { text: string; tone: string }; health: { icon: string; label: string; hp: number; after: number | null; split: object[] }[]; result: object | null;
    you: Strength | null; them: Strength | null; block: { title: string; rows: object[]; result: object } | null;
    notes: { key: string; text: string; tone: string; icon: string }[]; rules: string[];
  };
};

/** Lines the iPhone does not say yet (the head of fight.rs), and its own line on what a lone forecast leaves out. */
const own = (key: string) => key === 'aftermath' || key === 'hold';

function web(f: BattleForecast, ranged: boolean, view: PlayerView, unit: UnitView, to: Hex, assault: CityAssaultForecast | null, partners: PartnerForecast[]) {
  const m = forecastModel(f, ranged, view, unit, to, [], assault, partners);
  const s = forecastStrip(f, m, { ranged, bombard: bombardText(f, m.city?.name ?? null, false) });
  const w = forecastWhy(f, m, view, unit, to, { ranged });
  const lock = m.lockWarning ? occupationLockShort(view, unit, m.city ?? undefined) ?? m.lockWarning : null;
  // A base term's icon is the unit's own glyph, which the iPhone's shell names.
  const strength = (x: { total: number; terms: Strength['terms'] } | undefined) => x && { total: x.total, terms: x.terms.map((t) => ({ ...t, icon: t.base && t.icon !== 'city' ? '' : t.icon })) };
  return {
    title: s.title, tone: s.tone, mark: s.mark, line: s.line, verb: s.verb, you: s.you, them: s.them,
    warn: s.mark === 'bombard' ? null : m.rebelWarning ?? lock ?? m.risk ?? null,
    detail: w.detail, health: w.health.map(({ label, walls, hp, after, split }) => ({ label, icon: walls ? 'ui-siege' : 'mark-heal', hp, after, split })), result: w.result, strengths: [strength(w.strength?.you) ?? null, strength(w.strength?.them) ?? null],
    blocks: w.blocks.map((b) => ({ title: b.title, rows: b.rows.map((r) => ({ label: r.label, value: r.value, note: r.note ?? null })), result: { text: b.result, tone: b.tone } })),
    notes: w.notes.filter((n) => !own(n.key)), rules: w.rules.map((r) => r.text),
  };
}

function phone(c: Card) {
  const side = (s: Side | null) => s && { ...s, walls: s.walls && { hp: s.walls.hp, after: s.walls.after, max: s.walls.max } };
  return {
    title: c.title, tone: c.tone, mark: c.mark, line: c.line, verb: c.verb, you: side(c.you), them: side(c.them), warn: c.warn,
    detail: c.why.detail.text, health: c.why.health, result: c.why.result,
    strengths: [c.why.you, c.why.them], blocks: c.why.block ? [c.why.block] : [], notes: c.why.notes, rules: c.why.rules,
  };
}

const viewJsonCache = new WeakMap<PlayerView, string>();
const viewJson = (view: PlayerView): string => {
  let cached = viewJsonCache.get(view);
  if (cached === undefined) {
    cached = JSON.stringify(view);
    viewJsonCache.set(view, cached);
  }
  return cached;
};

const call = (view: PlayerView, unit: UnitView, target: Hex, forecast: BattleForecast, assault: CityAssaultForecast | null): Card =>
  JSON.parse(Game.client_call(viewJson(view), JSON.stringify({ m: 'fight', unit: unit.id, target, forecast, assault }))) as Card;

/** The hostile tiles near `u`: units and cities at War with it. */
function targets(view: PlayerView, u: UnitView): Hex[] {
  const at = [...view.units.filter((v) => v.hp > 0 && atWar(view, v.owner)), ...view.cities.filter((c) => atWar(view, c.owner))].map((x) => x.pos);
  const seen = new Set<string>();
  return at.filter((h) => distance(h, u.pos) <= 3 && !seen.has(`${h.q},${h.r}`) && !!seen.add(`${h.q},${h.r}`));
}

describe.skipIf(!available)('the iPhone forecast card says what the web phone says', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ './wasm-pkg/legatum.js' as string);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game;
    client = new WasmClient(mod.Game);
  });

  it('distinguishes destruction, capture and a surviving garrison on the strip and in Why', () => {
    for (const outcome of ['destroyed', 'shots only', 'captured', 'held']) {
      const { fixture, open, city, shots } = destructionFixture();
      const melee = outcome !== 'shots only';
      if (outcome === 'captured') city.population = 2;
      if (outcome === 'held') {
        city.hp = 0;
        spawnUnit(fixture, 1, 'Tank', city.pos, false);
        shots.length = 0;
      }
      client.load(coreFixture(fixture));
      const view = client.view(0);
      const orders = melee ? [...shots, { type: 'MoveUnit' as const, unit: open.first, to: city.pos }] : shots;
      for (const { unit: id } of orders) {
        const unit = view.units.find((u) => u.id === id)!;
        const ranged = id !== open.first;
        const mode = ranged ? 'Ranged' : 'Melee';
        const f = client.forecast(0, id, city.pos, mode)!;
        const a = client.assault(0, id, city.pos, mode, assaultAlongside(view, id, city.pos, orders))!;
        const card = phone(call(view, unit, city.pos, f, a));
        expect(card).toEqual(web(f, ranged, view, unit, city.pos, a, []));
        if (outcome !== 'held') {
          expect(a.shares!.filter((x) => x.population).map((x) => x.unit)).toEqual([shots[1].unit]);
        }
        if (outcome === 'held') {
          expect(card.result).toMatchObject({ text: expect.stringContaining('is not captured this turn') });
        } else if (outcome === 'captured') {
          expect(card.blocks[0].result).toMatchObject({ text: `${city.name} is captured this turn.` });
        } else {
          expect(a.can_capture).toBe(melee);
          expect(card.title).toBe(`Destroys ${city.name}`);
          expect(card.line).toBe('Kills its last population. Nothing is captured.');
          expect(card.blocks[0].result).toEqual({ text: card.line, tone: 'plain' });
          expect(card.notes.some((n) => ['city-heal', 'homecoming', 'lock', 'upkeep', 'sack'].includes(n.key))).toBe(false);
          expect(targetTag(f, forecastModel(f, ranged, view, unit, city.pos, orders, a))).toEqual({ text: '✕', tone: 'kill' });
        }
      }
    }
  });

  it.each([
    // Starting HP, population, health after the turn. At one population the city is destroyed.
    [35, 1, 6], [5, 1, 0],
    [29, 2, 0], [33, 2, 2], [57, 2, 28], [61, 2, 33],
  ])('counts only city fire against a %i HP Spearman after shots empty a population %i city', async (hp, population, remaining) => {
    const { fixture, open, city, shots } = destructionFixture();
    city.population = population;
    city.buildings = ['Walls'];
    city.wallsLevel = 1;
    fixture.units.find((u) => u.id === open.first)!.hp = hp;
    // Leave one health on the Walls so the city fires and the first Archer breaks through.
    client.load(coreFixture(fixture).replace('"walls_level":1,"hp":5', '"walls_level":1,"walls_damage":99,"hp":5'));
    const view = client.view(0);
    const unit = view.units.find((u) => u.id === open.first)!;
    const f = client.forecast(0, unit.id, city.pos, 'Melee')!;
    const fire = cityFireOutcome(f, 'India', unit.kind)!;
    if (hp < 61) expect(fire.canDie).toBe(true);
    const lost = remaining === 0;
    expect(fire.fire >= hp).toBe(lost);
    const a = client.assault(0, unit.id, city.pos, 'Melee', assaultAlongside(view, unit.id, city.pos, shots))!;
    expect(!!a.city_destroyed).toBe(population === 1);
    expect(a.reply).toBe(0);
    const capture = population === 2 && !lost;
    expect(a.capture_chance).toBe(capture ? 100 : 0);
    client.endTurn({ 0: [...shots, { type: 'MoveUnit', unit: unit.id, to: city.pos }], 1: [], 2: [] });
    const next = client.view(0);
    expect(next.units.find((u) => u.id === unit.id)?.hp ?? 0).toBe(remaining);
    expect(next.cities.find((c) => c.id === city.id)?.owner === 0).toBe(capture);
    const card = phone(call(view, unit, city.pos, f, a));
    const browser = web(f, false, view, unit, city.pos, a, []);
    expect(card).toEqual(browser);
    const after = lost ? null : remaining;
    for (const result of [card, browser]) {
      expect(result.health[0]).toMatchObject({ hp, after });
      expect([result.title, result.warn].join(' ').includes('will be destroyed')).toBe(lost);
      expect(result.you).toMatchObject({ lost, after: after ?? 0 });
    }
    const { ForecastCard, ForecastSummary } = await import('./ui/ForecastCard');
    const props = { forecast: f, ranged: false, view, unit, target: city.pos, assault: a };
    for (const component of [ForecastCard, ForecastSummary]) {
      const text = renderToStaticMarkup(createElement(component, props)).replace(/<[^>]*>/g, '');
      expect(text).toContain(`${hp} → ${after ?? 'lost'}`);
      if (population === 2) expect(text.includes('will be destroyed')).toBe(lost);
    }
    if (population === 1) expect(card.warn).toEqual(lost ? expect.stringContaining('will be destroyed (city fire included)') : null);
  });

  it('uses the wounded city’s reply even with a single melee attacker', () => {
    const { fixture, open, city, shots } = destructionFixture();
    Object.assign(city, { hp: 45, population: 3 });
    fixture.units.find((u) => u.id === open.first)!.hp = 25;
    client.load(coreFixture(fixture));
    const view = client.view(0);
    const unit = view.units.find((u) => u.id === open.first)!;
    const f = client.forecast(0, unit.id, city.pos, 'Melee')!;
    const orders = [shots[0], { type: 'MoveUnit' as const, unit: unit.id, to: city.pos }];
    const a = client.assault(0, unit.id, city.pos, 'Melee', assaultAlongside(view, unit.id, city.pos, orders))!;
    expect(a).toMatchObject({ reply: 24, capture_chance: 100 });
    client.endTurn({ 0: orders, 1: [], 2: [] });
    expect(client.view(0).units.find((u) => u.id === unit.id)?.hp).toBe(1);
    for (const card of [phone(call(view, unit, city.pos, f, a)), web(f, false, view, unit, city.pos, a, [])]) {
      expect(card.you).toMatchObject({ after: 1, lost: false });
      expect(card.title).not.toContain('destroyed');
      expect(card.warn ?? '').not.toContain('destroyed');
    }
  });

  it('uses the post-volley Celtic reward for either land selection, including held shots', () => {
    for (const [hp, off, gold] of [[5, [], 120], [200, [], 180], [0, [], 180],
      [5, ['celts_no_keep'], undefined], [5, ['celts_sack'], 0]] as const) {
      const { fixture, open, garrison } = assaultFixture();
      fixture.players[0].faction = fixture.setup.players[0].faction = 'Celts';
      fixture.setup.rule_experiments = { faction_rules_off: [...off] };
      fixture.units = fixture.units.filter((u) => u.id !== garrison);
      const city = fixture.cities.find((c) => c.id === open.city)!;
      Object.assign(city, { hp, originalCapital: false });
      const target = city.pos;
      const archers = [1, 2].map((q) => spawnUnit(fixture, 0, 'Archer', { q: target.q + q, r: target.r }, false).id);
      client.load(coreFixture(fixture));
      const view = client.view(0);
      const orders = [...archers.map((unit) => ({ type: 'RangedAttack' as const, unit, target })),
        { type: 'MoveUnit' as const, unit: open.first, to: target }];
      for (const id of [open.first, ...archers]) {
        const unit = view.units.find((u) => u.id === id)!;
        const ranged = id !== open.first;
        const mode = ranged ? 'Ranged' : 'Melee';
        const f = client.forecast(0, id, target, mode)!;
        const a = client.assault(0, id, target, mode, assaultAlongside(view, id, target, orders))!;
        expect(a.sack_gold).toBe(gold);
        const card = phone(call(view, unit, target, f, a));
        expect(card).toEqual(web(f, ranged, view, unit, target, a, []));
        const note = card.notes.find((n) => n.key === 'sack');
        if (gold) {
          expect(note?.tone).toBe(hp === 200 ? 'plain' : 'good');
          expect(note?.text).toContain(`+${gold} Gold`);
          expect(card.line).toBe(hp === 200 ? null : `The city burns: +${gold} Gold.`);
        } else {
          expect(note).toBeUndefined();
          expect(card.line).toBe(gold === 0 ? 'The city burns.' : null);
        }
        if (ranged) {
          const lone = client.assault(0, id, target, mode, [])!;
          const shot = phone(call(view, unit, target, f, lone));
          expect(shot).toEqual(web(f, true, view, unit, target, lone, []));
          expect(shot.notes.some((n) => n.key === 'sack')).toBe(false);
        }
      }
    }
  });

  it('for every attack in reach, alone and pooled at a city', () => {
    let [field, cities, pooled] = [0, 0, 0];
    for (const name of readdirSync(fileURLToPath(savesDir)).filter((f) => f.endsWith('.current.legatum'))) {
      const envelope = JSON.parse(readFileSync(fileURLToPath(new URL(name, savesDir)), 'utf8')) as { game: string };
      client.load(envelope.game);
      for (const p of client.view(0).players.filter((x) => x.alive && x.id < 64)) {
        const view = client.view(p.id);
        const mine = view.units.filter((u) => u.owner === p.id && u.military && unitClass(u.kind) !== 'Air');
        for (const u of mine) for (const to of targets(view, u)) for (const mode of ['Melee', 'Ranged'] as AttackMode[]) {
          const f = client.forecast(p.id, u.id, to, mode);
          if (!f) continue;
          const ranged = mode === 'Ranged';
          const where = `${name} seat ${p.id} unit ${u.id} ${mode} at ${to.q},${to.r}`;
          const city = view.cities.some((c) => c.pos.q === to.q && c.pos.r === to.r);
          const alone = city ? client.assault(p.id, u.id, to, mode, []) : null;
          expect(phone(call(view, u, to, f, alone)), where).toEqual(web(f, ranged, view, u, to, alone, []));
          if (city) cities++; else field++;
          if (!city) continue;
          // Without a pooled forecast the entry rule and garrison note must still agree.
          if (f.garrison && alone) {
            expect(phone(call(view, u, to, f, null)), `${where} without assault`).toEqual(web(f, ranged, view, u, to, null, []));
          }
          // The other units near the city attack it too: each as it fights, by a charge or a shot.
          const others: AlongsideAttack[] = [];
          const partners: PartnerForecast[] = [];
          for (const v of mine) {
            if (v.id === u.id || distance(v.pos, to) > 2) continue;
            const how: AttackMode = attacksInMelee(v.kind) ? 'Melee' : 'Ranged';
            const g = client.forecast(p.id, v.id, to, how);
            if (!g) continue;
            others.push({ unit: v.id, mode: how });
            if (how === 'Melee' && !ranged) partners.push({ unit: v.id, forecast: g });
          }
          const whole = others.length ? client.assault(p.id, u.id, to, mode, others) : null;
          if (!whole) continue;
          expect(phone(call(view, u, to, f, whole)), `${where} with ${others.length} more`).toEqual(web(f, ranged, view, u, to, whole, partners));
          pooled++;
        }
      }
    }
    // The saves hold all three kinds, or this compares nothing.
    expect(Math.min(field, cities, pooled), `${field} field, ${cities} city, ${pooled} pooled`).toBeGreaterThan(0);
  }, 120_000);
});
