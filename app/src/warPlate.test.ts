import { describe, expect, it } from 'vitest';
import { addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, DiplomaticAction, PlayerView } from './types';
import { warAttackOutcome, warPromptTerms } from './warPlate';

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
    expect(warPromptTerms(prompt, outcome).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout: Scout destroyed, you lose 12 health\./);
    // Without a forecast the plate says it plainly, as on desktop.
    expect(warPromptTerms(prompt).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout this turn\./);
    // An untouched side reads the same way on both sides: "<unit> unhurt".
    const shot = warAttackOutcome({ forecast: () => fight({ expected_damage_to_attacker: 0, expected_damage_to_defender: 30, win_chance: 0 }) }, prompt, []);
    expect(shot).toBe('Scout loses 30 health, your Spearman is unhurt');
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
