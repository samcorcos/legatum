// @vitest-environment happy-dom
// The build list as a player reads it (#4777): every building row of every people carries the engine's own number for this city,
// with Industry on as in a new game and off as in an old one.
import { existsSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { FACTIONS, RULES, isWorkshopLine, treeTechs } from '../data';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { eightCities } from '../test/revenueOfficeFixture';
import type { BuildingKind, Faction, PlayerView, TechId } from '../types';
import { WasmClient } from '../wasmClient';
import { advisorWhy } from './advisorModel';
import { CityPanel } from './CityPanel';
import { YIELD_KEYS, YIELD_LABEL } from './yieldKeys';

const available = existsSync('src/wasm-pkg/legatum.js');
let core: WasmClient, eight: ReturnType<typeof eightCities> | undefined;

/** What the city has, so that each building of every line is offered once. */
const STANDING: BuildingKind[][] = [[], ['Granary', 'Workshop', 'Market', 'Library'], ['Granary', 'Workshop', 'Market', 'Library', 'Forge', 'Mill', 'Bank', 'University']];

function view(faction: Faction, industry: boolean, buildings: BuildingKind[], road: boolean): { view: PlayerView; id: number } {
  const { fixture: f, noOffice: id } = structuredClone(eight ??= eightCities());
  f.players[0].faction = f.setup.players[0].faction = faction;
  if (faction === 'Byzantium') f.players[1].faction = f.setup.players[1].faction = 'India';
  Object.assign(f.setup, { industry, rule_experiments: { ...f.setup.rule_experiments, industry } });
  const leftOut: readonly string[] = industry ? RULES.industry.techsLeftOut : RULES.techsLeftOut;
  f.players[0].techs = treeTechs(industry).filter((t: TechId) => !leftOut.includes(t));
  const city = f.cities.find((c) => c.id === id)!;
  Object.assign(city, { population: 8, buildings: [...buildings] });
  if (road) { f.road = f.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); f.roaded = true; }
  core.load(coreFixture(f));
  return { view: core.view(0), id };
}

describe.skipIf(!available)('a build row says what the engine says', () => {
  beforeAll(async () => { core = new WasmClient((await import(/* @vite-ignore */ '../wasm-pkg/legatum.js' as string)).Game); });
  beforeEach(() => useGame.setState(useGame.getInitialState(), true));

  describe.each([['Industry on', true], ['Industry off', false]] as const)('%s', (_, industry) => {
    it.each(FACTIONS)('%s', (faction) => {
      const read = new Set<BuildingKind>();
      // Roads share Food: one of the cities is on them.
      for (const [buildings, road] of industry ? [[STANDING[0], false], [STANDING[0], true], [STANDING[1], false], [STANDING[2], true]] as const : [[STANDING[0], false]] as const) {
        const { view: v, id } = view(faction, industry, buildings, road), city = v.cities.find((c) => c.id === id)!;
        useGame.setState({ views: [v], humans: [0], orders: [[]], errors: [[]], seat: 0 });
        const panel = document.createElement('div');
        panel.innerHTML = renderToStaticMarkup(<CityPanel city={city} view={v} />);
        for (const o of city.detail!.options) {
          if (o.item.kind !== 'Building' || !o.gain || o.gain.walls) continue;
          const b = o.item.building, gain = o.gain.total;
          const line = panel.querySelector(`[data-item="b:${b}"] .prod-effect`)!.textContent!;
          const said = Object.fromEntries(YIELD_KEYS.map((k) => [k, [...line.matchAll(new RegExp(`([+−])(\\d+) ${YIELD_LABEL[k]}`, 'g'))]
            .reduce((n, m) => n + (m[1] === '+' ? 1 : -1) * Number(m[2]), 0)]));
          for (const m of line.matchAll(/[Ww]ins back ([^.·;]+)/g)) for (const k of YIELD_KEYS) said[k] += Number(new RegExp(`(\\d+) ${YIELD_LABEL[k]}`).exec(m[1])?.[1] ?? 0);
          expect(said, `${b}, road ${road}: ${line}`).toEqual({ food: gain.food, production: gain.production, gold: gain.gold, science: gain.science });
          if (gain.food && o.gain.shares_food) expect(line).toContain('before Food is shared');
          const why = advisorWhy({ type: 'SetProduction', city: id, item: o.item }, v, city);
          if (!(faction === 'Egypt' && isWorkshopLine(b))) for (const k of YIELD_KEYS) if (gain[k]) expect(why, `${b}: ${why}`).toContain(`${Math.abs(gain[k])} ${YIELD_LABEL[k]}`);
          if (YIELD_KEYS.some((k) => gain[k])) read.add(b);
        }
      }
      // The rows were really there.
      expect(read.size).toBeGreaterThanOrEqual(industry ? 6 : 3);
    });
  });
});
