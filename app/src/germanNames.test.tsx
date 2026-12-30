// Germany's Ruhr Foundry in the Forge slot: every prose table that names the Forge reads the viewer's own building
// (2026-11-06 UI review).
import { expect, it } from 'vitest';
import { itemDescription, itemSummary, techCardEffectsFor } from './data';
import { resourceUsers, resourceUsersThisEra } from './resources';
import { techCardUnlocks } from './ui/techCardUnlocks';

it('the Factory card says it upgrades the Ruhr Foundry, and what stays standing', () => {
  const factory = { kind: 'Building', building: 'Factory' } as const;
  expect(itemSummary(factory, 'Germany')).toBe('+5 Production; upgrades your Ruhr Foundry');
  expect(itemSummary(factory, 'India')).toBe('+5 Production; upgrades your Forge');
  expect(itemDescription(factory, 'Germany')).toContain('Upgrades your Ruhr Foundry.');
  expect(itemDescription(factory, 'Germany')).toContain('The city keeps its Ruhr Foundry, and it still counts for Ruhr Foundries.');
  expect(itemDescription(factory, 'India')).not.toContain('keeps its');
});

it('what a resource is for names the viewer\'s Forge-slot building', () => {
  expect(resourceUsers('Iron', 'Germany')).toBe('your Classical and Medieval units, Ruhr Foundries and Universities');
  expect(resourceUsers('Iron', 'India')).toBe('your Classical and Medieval units, Forges and Universities');
  expect(resourceUsersThisEra('Iron', 2, 'Germany')).toBe('Pikemen, Crossbowmen, Knights, Universities, Ruhr Foundries and Siege');
  expect(resourceUsersThisEra('Iron', 3, 'Germany')).toBe('Ruhr Foundries, Universities, Siege and Iron units from earlier eras');
  expect(resourceUsersThisEra('Iron', 3)).toBe('Forges, Universities, Siege and Iron units from earlier eras');
});

it('the Guilds rule uses the viewer\'s own name', () => {
  expect(techCardEffectsFor('Germany', 'Guilds')).toContain('+1 Production for each Workshop, Ruhr Foundry and Factory');
  expect(techCardEffectsFor('India', 'Guilds')).toContain('+1 Production for each Workshop, Forge and Factory');
});

it('Iron Working tells Germany its deposits give twice as much', () => {
  const research = { catalog: [], unlocks: [], techs: [], known: [] } as never;
  const germany = techCardUnlocks(research, 'IronWorking', 'Germany').map((u) => u.label);
  expect(germany).toContain('Reveals Iron on the map · your deposits supply twice as much');
  expect(techCardUnlocks(research, 'IronWorking', 'India').map((u) => u.label)).toContain('Reveals Iron on the map');
});
