import { beforeEach, describe, expect, it } from 'vitest';
import { knownFighterWarning } from './knownFighters';
import { addCity, arenaView } from './test/arenaView';
import type { AirContactView, CityView, PlayerView } from './types';

// Player 2 is an enemy Celt with a hidden city; a Fighter guards 5 tiles around its city, a Stealth Fighter 7.
let v: PlayerView, base: CityView;
const at = (away: number) => ({ q: base.pos.q + away, r: base.pos.r });
const saw = (...contacts: Partial<AirContactView>[]) => { v.air_contacts = contacts.map((c) => ({ owner: 2, kind: 'Fighter', turn: 172, city: base.id, ...c })); };
const LINE = 'Celtic Fighter seen at Lugdunum on turn 172 could intercept if still on guard';

beforeEach(async () => {
  v = await arenaView('Sparta');
  v.turn = 180;
  v.players.find((p) => p.id === 2)!.faction = 'Celts';
  base = addCity(v, 2, 'Lugdunum', { q: 8, r: 5 });
  base.visible = false;
  saw({});
});

describe('the known Fighter that could intercept a strike', () => {
  it('names one whose guard reaches the target, for a Bomber and a Fighter alike', () => {
    expect(knownFighterWarning(v, 'Bomber', at(5))).toBe(LINE);
    expect(knownFighterWarning(v, 'Fighter', at(5))).toBe(LINE);
  });

  it('says nothing when none reaches the target, or none was seen', () => {
    expect(knownFighterWarning(v, 'Bomber', at(6))).toBeNull();
    v.air_contacts = undefined;
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBeNull();
  });

  it('says nothing of an unknown base, an unknown kind or a Bomber', () => {
    saw({ city: null }, { city: 9999 }, { kind: null }, { kind: 'Bomber' });
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBeNull();
  });

  it('says nothing of an empire at Peace', () => {
    const team = v.players.find((p) => p.id === 2)!.team;
    v.diplomacy = { ...v.diplomacy, legacy: false, relations: [{ a: v.team, b: team, state: 'Peace', guarantee_until: 0 }] } as never;
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBeNull();
    v.diplomacy.relations[0]!.state = 'War';
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBe(LINE);
  });

  it('lets only a Stealth Fighter intercept a Stealth Bomber', () => {
    saw({}, { kind: 'JetFighter' });
    expect(knownFighterWarning(v, 'StealthBomber', at(0))).toBeNull();
    saw({}, { kind: 'StealthFighter', turn: 160 });
    expect(knownFighterWarning(v, 'StealthBomber', at(7))).toBe('Celtic Stealth Fighter seen at Lugdunum on turn 160 could intercept if still on guard');
  });

  it('of several names the one seen last, then the nearest', () => {
    const near = addCity(v, 2, 'Bibracte', at(3));
    near.visible = false;
    saw({ turn: 150, city: near.id }, { kind: 'JetFighter', turn: 171 });
    expect(knownFighterWarning(v, 'Bomber', at(3))).toBe('Celtic Jet Fighter seen at Lugdunum on turn 171 could intercept if still on guard');
    saw({ kind: 'JetFighter' }, { city: near.id });
    expect(knownFighterWarning(v, 'Bomber', at(3))).toBe('Celtic Fighter seen at Bibracte on turn 172 could intercept if still on guard');
  });

  it('drops a Fighter the player can see has gone, and dates one in view to this turn', () => {
    base.visible = true;
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBeNull();
    v.air_sightings = [{ owner: 2, kind: 'Fighter', city: base.id }];
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBe('Celtic Fighter seen at Lugdunum on turn 180 could intercept if still on guard');
    base.owner = 0;
    expect(knownFighterWarning(v, 'Bomber', at(0))).toBeNull();
  });
});
