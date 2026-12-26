import { describe, expect, it } from 'vitest';
import { addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, DiplomaticAction, PlayerView } from './types';
import { withQueuedWars } from './diplomacy';
import { forecastModel } from './forecastModel';
import { empireTitle, headNameIfMet, nameIfMet } from './empires';
import { armyRows, warAttackOutcome, warPlateTerms, warPromptTerms } from './warPlate';

const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
  attacker_strength: { total: 30, parts: [['Spearman', 30]] }, defender_strength: { total: 10, parts: [['Scout', 10]] }, win_chance: 100, loss_chance: 0,
  expected_damage_to_attacker: 12, expected_damage_to_defender: 100, attacker_hp: 100, defender_hp: 100, ranged: false, ...over,
});

/** War on the foe's team can be declared now (a surprise war). */
function declarable(v: PlayerView, team: number) {
  const declare: DiplomaticAction = { order: { type: 'DeclareWar', against: team }, effective_turn: v.turn, cost: 0, blocked_reason: null };
  v.diplomacy = { ...v.diplomacy!, actions: [...v.diplomacy!.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === team)), declare] };
}

describe('the war plate forecasts the attack it starts (issue 2142)', () => {
  it('says what the attack does, with this War and the queued ones in the forecast', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const scout = addUnit(v, 2, 'Scout', { q: 7, r: 5 });
    const team = v.players.find((p) => p.id === 2)!.team;
    declarable(v, team);
    const calls: unknown[][] = [];
    const client = { forecast: (...args: unknown[]) => { calls.push(args); return fight(); } };
    const prompt = { seat: 0, view: v, unit: spear.id, target: scout.pos, team };
    const outcome = warAttackOutcome(client, prompt, []);
    expect(calls[0]?.[5]).toEqual([team]);
    expect(outcome).toBe('Scout destroyed, you lose 12 health');
    expect(warPromptTerms(prompt, outcome).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout: it is destroyed, you lose 12 health\./);
    // Without a forecast the plate says it plainly, as on desktop.
    expect(warPromptTerms(prompt).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout this turn\./);
    // An untouched side reads the same way on both sides: "<unit> unhurt", without repeating the target name after the colon.
    const shot = warAttackOutcome({ forecast: () => fight({ expected_damage_to_attacker: 0, expected_damage_to_defender: 30, win_chance: 0 }) }, prompt, []);
    expect(shot).toBe('Scout loses 30 health, your Spearman is unhurt');
    expect(warPromptTerms(prompt, shot).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout: it loses 30 health, your Spearman is unhurt\./);
  });

  it('says nothing when the War starts later, or there is no forecast', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const scout = addUnit(v, 2, 'Scout', { q: 7, r: 5 });
    const team = v.players.find((p) => p.id === 2)!.team;
    declarable(v, team);
    expect(warAttackOutcome({ forecast: () => null }, { seat: 0, view: v, unit: spear.id, target: scout.pos, team }, [])).toBeNull();
    v.diplomacy!.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === team)!.effective_turn = v.turn + 1;
    expect(warAttackOutcome({ forecast: () => fight() }, { seat: 0, view: v, unit: spear.id, target: scout.pos, team }, [])).toBeNull();
  });
});

describe('the Alliances offered with a War', () => {
  const offered = async (waivers: [number, number][]) => {
    const v = await arenaView('Mongols');
    const [target, ...allies] = v.players.map((p) => p.team).filter((t, i, all) => t !== v.team && all.indexOf(t) === i);
    declarable(v, target!);
    const offers = allies.slice(0, 2).map((to): DiplomaticAction => ({ order: { type: 'ProposeTreaty', to, kind: 'Alliance' }, effective_turn: v.turn + 1, cost: 0, upkeep: 3, blocked_reason: null }));
    v.diplomacy = { ...v.diplomacy!, actions: [...v.diplomacy!.actions.filter((a) => a.order.type !== 'ProposeTreaty'), ...offers],
      upkeep_waivers: waivers.map(([ally, enemy]) => [allies[ally]!, enemy < 0 ? target! : allies[enemy]!]) };
    return { v, target: target!, allies: allies.slice(0, 2) };
  };

  it('says once why none of them costs upkeep, when one War covers them all', async () => {
    const { v, target, allies } = await offered([[0, -1], [1, -1]]);
    expect(allies).toHaveLength(2);
    const t = warPlateTerms(v, target, { allies });
    expect(t.offers.map((o) => o.cost)).toEqual(['', '']);
    expect(t.offersWaiver).toBe(`No upkeep for now: you or those empires are at War with ${headNameIfMet(v, target)}. Later, each Alliance costs 3 Gold a turn.`);
    // One waived offer says it the same way: no price that the next words deny.
    const one = warPlateTerms(v, target, { allies: allies.slice(0, 1) });
    expect(one.offers[0]!.cost).toBe('');
    expect(one.offersWaiver).toBe(`No upkeep for now: one of you is at War with ${headNameIfMet(v, target)}. Later, the Alliance costs 3 Gold a turn.`);
  });

  it('keeps each reason on its own line when only some are waived', async () => {
    const { v, target, allies } = await offered([[1, -1]]);
    const t = warPlateTerms(v, target, { allies });
    expect(t.offers[0]!.cost).toBe('3 Gold a turn');
    expect(t.offers[1]!.cost).toMatch(/^3 Gold a turn \(none for now: /);
    expect(t.offersWaiver).toBeNull();
  });
});

describe('War on an empire not met yet (#2805)', () => {
  it('names nobody you have not met, in the ally lines and the army rows', async () => {
    const v = await arenaView('Mongols');
    const [target, ally, other] = v.players.map((p) => p.team).filter((t, i, all) => t !== v.team && all.indexOf(t) === i);
    declarable(v, target!);
    const action = v.diplomacy!.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === target)!;
    action.new_wars = [{ team: ally!, enemy: v.team }];
    v.diplomacy = { ...v.diplomacy!, met: [ally!] };
    const allyName = empireTitle(v, ally!);
    expect(warPlateTerms(v, target!).lines).toContain(`${allyName}, an ally of theirs, would defend them and be at War with you at once`);
    v.diplomacy = { ...v.diplomacy!, met: [] };
    expect(warPlateTerms(v, target!).lines).toContain('An unknown empire, an ally of theirs, would defend them and be at War with you at once');
    action.new_wars = [{ team: ally!, enemy: v.team }, { team: other!, enemy: v.team }];
    expect(warPlateTerms(v, target!).lines).toContain('2 unknown empires, allies of theirs, would defend them and be at War with you at once');
    v.players = v.players.map((p) => ({ ...p, army: 5 }));
    expect(armyRows(v, target!, [ally!])?.map((r) => r.name)).toEqual(['You', 'Unknown empire', 'Unknown empire']);
    // The map's Peace hint comes before the plate, and names no more than it does.
    expect(nameIfMet(v, target!)).toBe('an unknown empire');
    v.diplomacy = { ...v.diplomacy!, met: [target!] };
    expect(nameIfMet(v, target!)).toBe(empireTitle(v, target!));
  });

  it("calls a stranger's unit by its plain kind, though the forecast counts the War", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Phalangite', { q: 7, r: 5 });
    v.players = v.players.map((p) => (p.id === 2 ? { ...p, faction: 'Rome' as const } : p));
    const team = v.players.find((p) => p.id === 2)!.team;
    declarable(v, team);
    const client = { forecast: () => fight({ defender_strength: { total: 10, parts: [['Legionary', 10]] } }) };
    const said = () => warAttackOutcome(client, { seat: 0, view: v, unit: spear.id, target: foe.pos, team }, []);
    v.diplomacy = { ...v.diplomacy!, met: [team] };
    expect(said()).toBe('Legionary destroyed, you lose 12 health');
    v.diplomacy = { ...v.diplomacy!, met: [] };
    expect(said()).toBe('Phalangite destroyed, you lose 12 health');
    // So does the forecast card, down to the table behind "Why?".
    const card = (view: PlayerView) => { const m = forecastModel(client.forecast(), false, view, spear, foe.pos, []); return [m.defName, m.ownerName, m.strengths.them.parts]; };
    expect(card(v)).toEqual(['Phalangite', 'Unknown empire', [['Phalangite', 10]]]);
    // Once you have declared that War, every screen names them.
    expect(card(withQueuedWars(v, [team]))).toEqual(['Legionary', 'Rome', [['Legionary', 10]]]);
  });

  it("calls a stranger city's Walls plain Walls", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const city = v.cities.find((c) => c.owner === 2) ?? { ...v.cities[0]!, id: 990, owner: 2, pos: { q: 7, r: 5 } };
    v.cities = [...v.cities.filter((c) => c.id !== city.id), { ...city, hp: 200, walls: true }];
    v.players = v.players.map((p) => (p.id === 2 ? { ...p, faction: 'Switzerland' as const } : p));
    const f = fight({ win_chance: 0, defender_strength: { total: 22, parts: [['City', 12], ['Alpine Redoubt', 10]] } });
    const labels = (met: number[]) => {
      v.diplomacy = { ...v.diplomacy!, met };
      return forecastModel(f, false, v, spear, city.pos, []).strengths.them.parts.map(([l]) => l);
    };
    expect(labels([v.players.find((p) => p.id === 2)!.team])).toEqual(['City', 'Alpine Redoubt']);
    expect(labels([])).toEqual(['City', 'Walls']);
  });
});
