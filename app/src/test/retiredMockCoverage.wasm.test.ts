import { expect, it } from 'vitest';
import { createState, makeStandardSetup, viewFromFixture } from './fixtureEngine';
import { researchFixture } from './researchFixture';

it('WASM map generation pins resource and wonder placement for a seed', () => {
  const setup = makeStandardSetup('531204', 'India', 'Byzantium', 'Aiko', 'Rival');
  setup.width = 24;
  setup.height = 16;
  setup.players = setup.players.slice(0, 2);
  const placements = () => {
    const state = createState(setup);
    return {
      resources: state.resource?.flatMap((resource, index) => resource ? [[index, resource]] : []) ?? [],
      wonders: state.wonder?.flatMap((wonder, index) => wonder ? [[index, wonder]] : []) ?? [],
    };
  };
  const first = placements();
  expect(placements()).toEqual(first);
  expect(first).toMatchInlineSnapshot(`
    {
      "resources": [
        [
          78,
          "Wheat",
        ],
        [
          85,
          "Coal",
        ],
        [
          86,
          "Coal",
        ],
        [
          90,
          "Fish",
        ],
        [
          101,
          "Wheat",
        ],
        [
          105,
          "Iron",
        ],
        [
          111,
          "Coal",
        ],
        [
          114,
          "Cattle",
        ],
        [
          126,
          "Wheat",
        ],
        [
          128,
          "Stone",
        ],
        [
          130,
          "Copper",
        ],
        [
          136,
          "Wheat",
        ],
        [
          149,
          "Stone",
        ],
        [
          157,
          "Stone",
        ],
        [
          164,
          "Niter",
        ],
        [
          188,
          "Niter",
        ],
        [
          189,
          "Niter",
        ],
        [
          203,
          "Wheat",
        ],
        [
          207,
          "Wheat",
        ],
        [
          214,
          "Fish",
        ],
        [
          219,
          "Silicon",
        ],
        [
          222,
          "Wheat",
        ],
        [
          230,
          "Wheat",
        ],
        [
          234,
          "Copper",
        ],
        [
          237,
          "Cattle",
        ],
        [
          243,
          "Silicon",
        ],
        [
          244,
          "Silicon",
        ],
        [
          252,
          "Oil",
        ],
        [
          267,
          "Fish",
        ],
        [
          275,
          "Oil",
        ],
        [
          276,
          "Oil",
        ],
        [
          277,
          "Iron",
        ],
        [
          297,
          "Wheat",
        ],
        [
          302,
          "Copper",
        ],
        [
          306,
          "Iron",
        ],
      ],
      "wonders": [
        [
          81,
          "GiantsCauseway",
        ],
        [
          271,
          "GrandCanyon",
        ],
      ],
    }
  `);
});

it('WASM derives Growth focus only while a city needs population two for a Settler', () => {
  const state = researchFixture('India');
  const city = state.cities.find((c) => c.owner === 0)!;
  city.producing = { kind: 'Unit', unit: 'Settler' };
  city.population = 1;
  const focus = () => viewFromFixture(state, 0).cities.find((c) => c.id === city.id)!.detail!.yields.focus;
  expect(focus()).toBe('Growth');
  city.population = 2;
  expect(focus()).toBe('Balanced');
});
