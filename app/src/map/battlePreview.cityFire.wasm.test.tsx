import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { forecastModel, healthSplit } from '../forecastModel';
import { coreFixture } from '../test/coreFixture';
import { refreshVision, spawnUnit } from '../test/fixtureEngine';
import { wallsFixture } from '../test/wallsFixture';
import type { Order } from '../types';
import { ForecastCard, ForecastSummary } from '../ui/ForecastCard';
import { Game } from '../wasm-pkg/legatum.js';
import { WasmClient } from '../wasmClient';
import { useBattlePreview, type BattlePreview } from './battlePreview';

// A Spartan Hoplite beside a walled city. Compare with the Battle events before end-of-turn healing.
function field({ hp = 100, start = 'adjacent', redirect = false, health = 71, fortify = 0 } = {}) {
  const { fixture, walled } = wallsFixture();
  const city = fixture.cities.find((c) => c.id === walled)!;
  city.population = 4;
  city.wallsLevel = 1;
  fixture.players[0].faction = 'Mongols';
  fixture.players[1].faction = 'Sparta';
  fixture.units = [];
  const at = (q: number, r: number) => ({ q: city.pos.q - 1 + q, r: city.pos.r + r });
  const target = at(0, 0);
  const from = start === 'inside' ? at(0, 2) : start === 'outside' ? at(-2, 0) : at(0, 1);
  const cat = spawnUnit(fixture, 0, 'Cataphract', from, false);
  Object.assign(cat, { hp: health, xp: 62, promotions: ['Charge', 'Breakthrough'] });
  const horse = spawnUnit(fixture, 0, 'Horseman', at(-1, 1), false);
  Object.assign(horse, { xp: 24, promotions: ['Charge'] });
  const hoplite = spawnUnit(fixture, 1, 'Spearman', target, false);
  Object.assign(hoplite, { hp, fortify, xp: 41, promotions: ['Shock'] });
  spawnUnit(fixture, 1, 'Spearman', at(1, -1), false); // Phalanx
  if (redirect) spawnUnit(fixture, 0, 'Spearman', at(1, 1), false).hp = 70;
  refreshVision(fixture);
  const client = new WasmClient(Game);
  client.load(coreFixture(fixture));
  const view = client.view(0);
  const move = (unit: number): Order => ({ type: 'MoveUnit', unit, to: target });
  const support = move(horse.id);
  const charge = move(cat.id);
  function preview(orders: Order[], selected: number | null = cat.id) {
    const unit = view.units.find((u) => u.id === selected) ?? null;
    let result!: BattlePreview;
    function Probe() {
      result = useBattlePreview(client, view, unit, target, 'normal', orders, 0);
      return null;
    }
    renderToStaticMarkup(<Probe />);
    return result;
  }
  function card(orders: Order[], selected = cat.id) {
    const { forecast, combined } = preview(orders, selected);
    const unit = view.units.find((u) => u.id === selected)!;
    const model = forecastModel(forecast!, false, view, unit, target, orders, null, null, combined);
    return { forecast: forecast!, combined, unit, view, target, ranged: false, model };
  }
  function play(orders: Order[]) {
    const { events } = client.endTurn({ 0: orders, 1: [], 2: [] });
    expect(events.some((e) => e.type === 'OrderFailed')).toBe(false);
    return events.filter((e) => e.type === 'Battle');
  }
  return { preview, card, play, charge, support, cat, horse };
}

it('uses the same contact after adding and cancelling support, with each unit’s own full reply', () => {
  const { card, play, preview, charge, support, horse, cat } = field();
  expect(preview([charge], null).combined).toBeNull();
  for (const orders of [[], [support], []]) {
    const props = card(orders);
    const { model, forecast, combined } = props;
    const pair = orders.length > 0;
    expect(model).toMatchObject({
      strengths: { you: { total: 36 }, them: { total: 35 } },
      hpAfter: pair ? 33 : 19, defAfter: pair ? 43 : 69, dealt: 31, loss: 0, win: 0,
    });
    expect(model.strengths!.you.parts).toContainEqual(['Wounded', -5]);
    expect(healthSplit(forecast, model)).toEqual({ fire: 23, attack: pair ? 15 : 29 });
    const markup = renderToStaticMarkup(<ForecastCard {...props} />);
    const summary = renderToStaticMarkup(<ForecastSummary {...props} />);
    expect(markup.includes('forecast-combined')).toBe(pair);
    expect(summary.includes('forecast-combined-summary')).toBe(pair);
    expect(markup.includes(' combined')).toBe(pair);
    expect(model.counterText).toEqual(pair ? expect.stringContaining('15 health, not 29') : null);
    const legacy = { ...combined!, attacks: combined!.attacks.map((a) => ({ ...a, contact: undefined })) };
    const old = renderToStaticMarkup(<ForecastCard {...props} combined={legacy} />);
    expect(old).not.toMatch(/fside-str|forecast-bd|health, not/);
    expect(old).toContain(`data-after="${model.hpAfter}"`);
  }
  const other = card([charge], horse.id);
  expect(other.model.counterText).toContain('14 health, not 35');
  const battles = play([support, charge]);
  for (const row of other.combined!.attacks) {
    expect(battles.find((b) => b.attacker === row.unit)).toMatchObject({
      attacker_strength: row.contact!.attacker_strength, defender_strength: row.contact!.defender_strength,
      damage_to_attacker: row.damage_to_attacker, damage_to_defender: row.damage_to_defender,
      attacker_hp_after: row.unit === cat.id ? 33 : 86, defender_hp_after: 43,
    });
  }
});

it.each([31, 32, 33, 35, 36, 100])('forecasts the kill boundary against a %i-health Hoplite', (hp) => {
  const { card, play, charge, cat } = field({ hp });
  const { model } = card([]);
  expect(model.win).toBe(hp === 31 ? 100 : 0);
  if (hp > 31) {
    expect(model.aftermath).toBeNull();
    expect(model.headline.title).toBe('Both units survive');
  }
  expect(play([charge]).find((b) => b.attacker === cat.id)).toMatchObject({
    attacker_hp_after: model.hpAfter, defender_hp_after: model.defAfter, damage_to_defender: model.dealt,
    attacker_strength: model.strengths!.you, defender_strength: model.strengths!.them,
  });
});

it('uses the wounded strength even if the defender loses Fortify', () => {
  const { card } = field({ hp: 33, fortify: 3 });
  const { model } = card([]);
  expect(model.fortify).toMatchObject({ bonus: 3, win: 0 });
  expect(model.aftermath).toBeNull();
});

it.each([{ start: 'inside' }, { start: 'outside' }, { redirect: true }])('uses the target of the shot before movement %o', (options) => {
  const { card, play, charge, cat } = field(options);
  const { model, combined } = card([]);
  expect(!!combined).toBe(options.start === 'inside');
  expect(play([charge]).find((b) => b.attacker === cat.id)).toMatchObject({
    attacker_hp_after: model.hpAfter, defender_hp_after: model.defAfter,
    attacker_strength: model.strengths!.you, defender_strength: model.strengths!.them,
  });
});

it('does not forecast a duel for a unit killed by the shot', () => {
  const { card, play, charge, cat } = field({ health: 5 });
  expect(card([]).model).toMatchObject({ hpAfter: 0, dealt: 0, loss: 100, strengths: null, aftermath: null });
  expect(play([charge]).some((b) => b.attacker === cat.id)).toBe(false);
});
