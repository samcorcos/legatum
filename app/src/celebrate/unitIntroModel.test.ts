import { beforeAll, describe, expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { Event, PlayerView, UnitKind } from '../types';
import { baselineUnitIntros, unitIntroCopy, unitIntroMoments, unitIntroId, unitSceneCaption } from './unitIntroModel';
import { isAircraft, strikeRange } from '../airText';
import { heldMoment, planMoments } from './moments';
import { FACTIONS, NO_CLASS_BONUS, RULES, UNIT_KINDS, UNIT_STATS, unitStatsFor, itemName, itemDescription } from '../data';
let base: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Mongols', 'Rome', 'A', 'B'));
  base = client.view(0);
});
function acquired(kind: UnitKind = 'Knight') {
  const after = structuredClone(base);
  if (isAircraft(kind)) after.aircraft = [...(after.aircraft ?? []), { id: 9000, owner: base.me, kind, city: after.cities[0].id, hp: 100 }];
  else after.units.push({ ...base.units.find(u => u.owner === base.me)!, id: 9000, kind });
  const event: Event = { type: 'ProductionCompleted', owner: base.me, city: 0, item: { kind: 'Unit', unit: kind } };
  return { after, event };
}
it('introduces a resolved own build exactly once, never a queued/failed build or research unlock', () => {
  const { after, event } = acquired();
  const seen: string[] = [];
  expect(unitIntroMoments([event], base, base, seen)).toEqual([]);
  expect(unitIntroMoments([], base, after, seen)).toEqual([]);
  const cards = unitIntroMoments([event, event], base, after, seen);
  expect(cards).toHaveLength(1);
  expect(cards[0].unitIntro).toEqual({ id: 'keshig', kind: 'Knight', faction: 'Mongols' });
  expect(unitIntroMoments([event], base, after, seen)).toEqual([]);
  expect(heldMoment(cards[0])).toBe(true);
});
it('accepts bought Musketmen and real upgrades, not other owners or unchanged units', () => {
  const { after } = acquired('Musketman');
  const bought: Event = { type: 'ItemBought', owner: base.me, city: 0, item: { kind: 'Unit', unit: 'Musketman' }, gold: 10 };
  expect(unitIntroMoments([bought], base, after, []).map((m) => m.unitIntro?.via)).toEqual(['bought']);
  expect(unitIntroMoments([{ ...bought, owner: 1 }], base, after, [])).toEqual([]);
  const before = structuredClone(after); before.units.find(u => u.id === 9000)!.kind = 'Pikeman';
  const upgrade: Event = { type: 'UnitUpgraded', owner: base.me, unit: 9000, to: 'Musketman', gold: 10 };
  expect(unitIntroMoments([upgrade], before, after, []).map((m) => m.unitIntro?.via)).toEqual(['upgraded']);
  expect(unitIntroMoments([upgrade], after, after, [])).toEqual([]);
});
it('introduces a soldier the Celts hire', () => {
  const { after } = acquired('Spearman');
  const before = structuredClone(base); before.units = [];
  const hired: Event = { type: 'SoldierHired', player: base.me, unit: 9000, kind: 'Spearman', camp: { q: 1, r: 1 }, at: { q: 2, r: 1 }, gold: 40 };
  const card = unitIntroMoments([hired], before, after, [])[0].unitIntro!;
  expect(card.via).toBe('hired');
  expect(unitSceneCaption(card, unitIntroCopy(card)).kicker).toBe('You hired your first');
  expect(unitIntroMoments([{ ...hired, player: 1 }], before, after, [])).toEqual([]);
});
it('never calls a non-Mongol Knight a Keshig', () => {
  const { after, event } = acquired();
  after.players.find(p => p.id === base.me)!.faction = 'Rome';
  expect(unitIntroMoments([event], base, after, [])[0].unitIntro?.id).toBe('knight');
});
it('baselines starting/loaded units, preserves exported history of lost units and isolates a new campaign', () => {
  const { after, event } = acquired();
  const saved = baselineUnitIntros([after], ['0:musketman', 'bad', null]);
  const restored = baselineUnitIntros([base], JSON.parse(JSON.stringify(saved)));
  expect(unitIntroMoments([event], base, after, restored)).toEqual([]);
  expect(unitIntroMoments([event], base, after, baselineUnitIntros([base]))).toHaveLength(1);
  expect(unitIntroMoments([event], null, after, [])).toEqual([]);
});
it('keeps both introductions in a crowded queue and derives every stat from faction rules', () => {
  const { after, event } = acquired();
  const first = unitIntroMoments([event], base, after, [])[0];
  const other = { ...first, id: 'second', unitIntro: { id: 'musketman' as const, kind: 'Musketman' as const, faction: 'Mongols' as const } };
  const ordinary = Array.from({ length: 6 }, (_, i) => ({ ...first, id: `ordinary${i}`, unitIntro: undefined }));
  expect(planMoments([...ordinary, first, other]).shown).toEqual(expect.arrayContaining([first, other]));
  for (const card of [first.unitIntro!, other.unitIntro]) {
    expect(unitIntroCopy(card).stats).toEqual(unitStatsFor(card.faction, card.kind));
  }
  expect(unitIntroCopy(first.unitIntro!).description).toMatch(/shoot|shot/i);
});

it('covers every current base and faction identity, including films not yet delivered', () => {
  const identities = new Set<string>();
  for (const faction of FACTIONS) for (const kind of UNIT_KINDS) {
    const { after, event } = acquired(kind);
    after.players.find(p => p.id === base.me)!.faction = faction;
    const cards = unitIntroMoments([event], base, after, []);
    expect(cards).toHaveLength(1);
    const card = cards[0].unitIntro!;
    identities.add(card.id);
    expect(card.id).toBe(unitIntroId(kind, faction));
    const copy = unitIntroCopy(card);
    expect(copy.name).toBe(itemName({ kind: 'Unit', unit: kind }, faction));
    expect(copy.stats).toEqual(unitStatsFor(faction, kind));
    if (isAircraft(kind)) expect(copy.description).toBe(unitStatsFor(faction, kind).blurb);
    else if (card.id !== 'keshig') expect(itemDescription({ kind: 'Unit', unit: kind }, faction)).toContain(copy.description.replace(/\d+ moves/g, '').slice(0, 20));
    const saved = baselineUnitIntros([], [`0:${card.id}`]);
    expect(unitIntroMoments([event], base, after, saved)).toEqual([]);
  }
  expect(identities.size).toBe(50);
  expect(identities).toContain('panzer');
  expect(identities).toContain('drone-swarm');
  expect(baselineUnitIntros([], ['0:byzantine-heir', '0:invented', 'bad', '0:panzer'])).toEqual(['0:panzer']);
});

it('baselines hangar aircraft, detects aircraft upgrades and uses air ranges and civilian guides', () => {
  const { after, event } = acquired('Bomber');
  expect(unitIntroMoments([event], base, after, baselineUnitIntros([after]))).toEqual([]);
  const before = structuredClone(after); before.aircraft!.find(a => a.id === 9000)!.kind = 'Biplane';
  const upgrade: Event = { type: 'UnitUpgraded', owner: base.me, unit: 9000, to: 'Bomber', gold: 10 };
  const card = unitIntroMoments([upgrade], before, after, [])[0].unitIntro!;
  expect(unitIntroCopy(card)).toMatchObject({ aircraft: true, strikeRange: strikeRange('Bomber'), guide: 'combat' });
  expect(unitIntroCopy({ id: 'stealth-bomber', kind: 'StealthBomber', faction: 'Rome' }).strikeRange).toBe('Map');
  expect(unitIntroCopy({ id: 'settler', kind: 'Settler', faction: 'Rome' }).guide).toBe('cities');
  expect(unitIntroCopy({ id: 'scout', kind: 'Scout', faction: 'Rome' }).guide).toBe('start');
});

describe('unit intro copy agrees with its stat row', () => {
  it('describes the Warak’aq as a slinger and the Composite Archer as a bow unit', () => {
    const warakaq = unitIntroCopy({ id: 'warakaq', kind: 'Archer', faction: 'Inca' });
    const archer = unitIntroCopy({ id: 'composite-archer', kind: 'CompositeArcher', faction: 'India' });
    expect(warakaq.description).toContain('Inca slinger');
    expect(archer.description).toContain('Classical composite bow');
  });
  it("a faction's extra move replaces the standard count, and the stats are not repeated in the text", () => {
    const copy = unitIntroCopy({ id: 'panzer', kind: 'Tank', faction: 'Germany' });
    const shown = `${copy.summary} ${copy.description}`;
    expect(shown).not.toMatch(new RegExp(`\\b${UNIT_STATS.Tank.moves} moves`));
    if (copy.stats.moves !== UNIT_STATS.Tank.moves) expect(shown).toContain(`${copy.stats.moves} moves`);
    expect(copy.description).not.toContain(`${copy.stats.strength} strength`);
  });
  it('no card repeats its lead line below the stats', () => {
    for (const faction of FACTIONS) for (const kind of UNIT_KINDS) {
      const id = unitIntroId(kind, faction);
      if (!id) continue;
      const copy = unitIntroCopy({ id, kind, faction });
      const lead = copy.summary.replace(/\.$/, '');
      expect(copy.description.split(/(?<=\.)\s+/).map(s => s.replace(/\.$/, ''))).not.toContain(lead);
    }
    expect(unitIntroCopy({ id: 'archer', kind: 'Archer', faction: 'Rome' }).description).toBe('');
    expect(unitIntroCopy({ id: 'composite-archer', kind: 'CompositeArcher', faction: 'Rome' }).description).toBe('Classical composite bow.');
  });
  it('describes the Gaesatae charge bonus and defensive penalty while keeping generic Phalangite copy', () => {
    const gaesatae = unitIntroCopy({ id: 'gaesatae', kind: 'Phalangite', faction: 'Celts' });
    const phalangite = unitIntroCopy({ id: 'phalangite', kind: 'Phalangite', faction: 'India' });
    expect(gaesatae.name).toBe('Gaesatae');
    expect(gaesatae.summary).toContain(`+${RULES.specialUnitNumbers.gaesataeAttack} strength attacking`);
    expect(gaesatae.summary).toContain(`−${-RULES.specialUnitNumbers.gaesataeDefense} defending`);
    expect(gaesatae.summary).not.toMatch(/holds ground/i);
    expect(gaesatae.description).toContain('Celtic charge infantry');
    expect(gaesatae.description).toContain('not hold ground');
    expect(gaesatae.description).not.toMatch(/pike phalanx/i);
    expect(phalangite.name).toBe('Phalangite');
    expect(phalangite.summary).toBe(UNIT_STATS.Phalangite.summary);
    expect(phalangite.description).toBe(UNIT_STATS.Phalangite.blurb);
  });
  it('the Keshig card states the shot limit once', () => {
    const copy = unitIntroCopy({ id: 'keshig', kind: 'Knight', faction: 'Mongols' });
    expect(`${copy.summary} ${copy.description}`.match(/take a city/g)?.length ?? 0).toBeLessThanOrEqual(1);
  });
});

it("an Electronic Age melee unit's card says it lost its class bonus, once; armour, earlier, ranged or air units do not", () => {
  const says = (kind: UnitKind) => unitIntroCopy({ id: kind, kind, faction: 'Switzerland' }).description.split(NO_CLASS_BONUS).length - 1;
  for (const kind of ['Infantry', 'HunterKiller'] as const) expect(says(kind), kind).toBe(1);
  for (const kind of ['Tank', 'Cavalry', 'EarlyTank', 'Artillery', 'Fighter', 'Settler'] as const) expect(says(kind), kind).toBe(0);
});
