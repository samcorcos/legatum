import { describe, expect, it } from 'vitest';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, DiplomaticAction, PlayerView } from './types';
import { atWar, withQueuedWars } from './diplomacy';
import { forecastModel } from './forecastModel';
import { empireTitle, headNameIfMet, nameIfMet } from './empires';
import { armyRows, warPlateTerms, warPromptTerms } from './warPlate';

const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
  attacker_strength: { total: 30, parts: [['Spearman', 30]] }, defender_strength: { total: 10, parts: [['Scout', 10]] }, win_chance: 100, loss_chance: 0,
  expected_damage_to_attacker: 12, expected_damage_to_defender: 100, attacker_hp: 100, defender_hp: 100, ranged: false, ...over,
});

/** War on the foe's team can be declared now (a surprise war). */
function declarable(v: PlayerView, team: number) {
  const declare: DiplomaticAction = { order: { type: 'DeclareWar', against: team }, effective_turn: v.turn, cost: 0, blocked_reason: null };
  v.diplomacy = { ...v.diplomacy!, actions: [...v.diplomacy!.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === team)), declare] };
}

it('warns before declaring war on a former ally, including through an attack', async () => {
  const v = await arenaView('Mongols');
  const teams = v.standings.map((s) => s.team).filter((t) => t !== v.team);
  const team = v.players.find((p) => p.id === 2)!.team;
  v.diplomacy = { ...v.diplomacy, met: teams, pact: undefined };
  for (const s of v.standings) { s.vp = 2; s.target = 10; s.victory_hold = null; }
  declarable(v, team);
  v.diplomacy.actions.at(-1)!.betrayal = true;
  for (const attackText of [undefined, 'Your Spearman attacks this turn.']) {
    const { lines } = warPlateTerms(v, team, { attackText });
    expect(lines.filter((line) => line.startsWith('Betrayal:'))).toHaveLength(1);
    expect(lines).toContain("Other AI empires will ask more for an Alliance and won't lend you Gold for 20 turns.");
    expect(lines.join(' ')).not.toContain('The Alliance ends');
  }
  // When not exposed (e.g. victim within 2 VP of target or 2-empire duel), omit the third-party line.
  const near = structuredClone(v);
  near.standings.find((s) => s.team === team)!.vp = 8;
  expect(warPlateTerms(near, team).lines.join(' ')).not.toContain('Other AI empires');
  const duel = structuredClone(v);
  duel.players = duel.players.filter((p) => p.team === duel.team || p.team === team);
  duel.standings = duel.standings.filter((s) => s.team === duel.team || s.team === team);
  expect(warPlateTerms(duel, team).lines.join(' ')).not.toContain('Other AI empires');
});

it('a War on an ally waits when the orders of this turn leave too little Gold for breaking the Alliance (#4798)', async () => {
  const v = await arenaView('Mongols');
  const team = v.players.find((p) => p.id === 2)!.team;
  declarable(v, team);
  v.diplomacy.actions.at(-1)!.cost = 120;
  v.economy = { ...v.economy, gold: 150 };
  const ok = warPlateTerms(v, team);
  expect(ok.action?.blocked_reason).toBeNull();
  const other = v.players.find((p) => p.team !== v.team && p.team !== team)!.id;
  const held = warPlateTerms(v, team, { orders: [{ type: 'GiveGold', to: other, amount: 120 }] });
  expect(held.action?.blocked_reason).toBe('Breaking the Alliance costs 120 Gold (30 left after your queued orders).');
});

it('the war plate says what the attack that starts the War does', async () => {
  const v = await arenaView('Mongols');
  const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
  const scout = addUnit(v, 2, 'Scout', { q: 7, r: 5 });
  const team = v.players.find((p) => p.id === 2)!.team;
  declarable(v, team);
  expect(warPromptTerms({ seat: 0, view: v, unit: spear.id, target: scout.pos, team }).attackText).toMatch(/^War starts now\. Your Spearman attacks their Scout this turn\./);
});

describe('declaring War by attacking an escorted Settler (#5115)', () => {
  async function attack(units: ('Settler' | 'Archer' | 'Horseman')[], distance = 1, city = false) {
    const view = await arenaView('Celts');
    const spear = addUnit(view, 0, 'Spearman', { q: 6, r: 5 });
    const target = { q: 6 + distance, r: 5 };
    const team = view.players.find((p) => p.id === 2)!.team;
    declarable(view, team);
    for (const kind of units) addUnit(view, 2, kind, target);
    if (city) addCity(view, 2, 'Ostia', target).hp = 0;
    return { seat: 0, view, unit: spear.id, target, team };
  }

  it.each(['Settler', 'Archer'] as const)('names the Archer when the %s is listed first', async (first) => {
    const prompt = await attack(first === 'Settler' ? ['Settler', 'Archer'] : ['Archer', 'Settler']);
    expect(warPromptTerms(prompt).attackText).toBe('War starts now. Your Spearman attacks their Archer this turn. If the Archer moves, your Spearman pursues it.');
  });

  it.each(['Settler', 'Horseman'] as const)('checks the escort’s escape when the %s is listed first', async (first) => {
    const prompt = await attack(first === 'Settler' ? ['Settler', 'Horseman'] : ['Horseman', 'Settler'], 2);
    expect(warPromptTerms(prompt).attackText).toBe('War starts now. Your Spearman attacks their Horseman this turn. If the Horseman moves, it gets away.');
  });

  it('still pursues a lone Settler', async () => {
    expect(warPromptTerms(await attack(['Settler'])).attackText).toBe('War starts now. Your Spearman attacks their Settler this turn. If the Settler moves, your Spearman pursues it.');
  });

  it('names the escort even when the Spearman cannot arrive this turn', async () => {
    const prompt = await attack(['Settler', 'Archer'], 3);
    expect(warPromptTerms(prompt).attackText).toBe("War starts now. Your Spearman can't reach their Archer this turn. It moves closer, then needs a new order.");
  });

  it('pursues the escort when War starts next turn', async () => {
    const prompt = await attack(['Settler', 'Archer']);
    prompt.view.diplomacy.actions.at(-1)!.effective_turn++;
    expect(warPromptTerms(prompt).attackText).toBe('War starts next turn; your Spearman attacks then. If the Archer moves, your Spearman pursues it.');
  });

  it('attacks the city at zero health without pursuing its Settler', async () => {
    const prompt = await attack(['Settler'], 1, true);
    expect(warPromptTerms(prompt).attackText).toBe('War starts now. Your Spearman attacks Ostia this turn.');
  });

  it('names the defending garrison at zero city health without promising pursuit', async () => {
    const prompt = await attack(['Settler', 'Archer'], 1, true);
    expect(warPromptTerms(prompt).attackText).toBe('War starts now. Your Spearman attacks their Archer this turn.');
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
    v.players = v.players.map((p) => ({ ...p, army: 5 + p.team }));
    const army = (t: number) => v.players.filter((p) => p.team === t).reduce((n, p) => n + p.army!, 0);
    expect(armyRows(v, target!, [ally!])?.map((r) => r.name)).toEqual(['You', 'Unknown empire', 'Unknown empire']);
    // Nor their army points, whichever side they join on (#4553).
    expect(armyRows(v, target!, [ally!])?.map((r) => r.points)).toEqual([army(v.team), null, null]);
    expect(armyRows({ ...v, diplomacy: { ...v.diplomacy!, met: [ally!] } }, target!, [ally!])?.map((r) => r.points)).toEqual([army(v.team), null, army(ally!)]);
    expect(armyRows({ ...v, diplomacy: { ...v.diplomacy!, met: [target!] } }, target!, [ally!])?.map((r) => r.points)).toEqual([army(v.team), army(target!), null]);
    // A view that hides the numbers altogether says the same.
    const blank = { ...v, players: v.players.map((p) => (p.team === v.team ? p : { ...p, army: undefined })) } as PlayerView;
    expect(armyRows(blank, target!)?.map((r) => r.points)).toEqual([army(v.team), null]);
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
    const f = fight({ defender_strength: { total: 10, parts: [['Legionary', 10]] } });
    v.diplomacy = { ...v.diplomacy!, met: [] };
    const card = (view: PlayerView) => { const m = forecastModel(f, false, view, spear, foe.pos, []); return [m.defName, m.ownerName, m.strengths!.them.parts]; };
    expect(card(v)).toEqual(['Phalangite', 'Unknown empire', [['Phalangite', 10]]]);
    // Queuing the War makes them an enemy in the forecast, and still names nobody (#4553). The War itself does.
    const queued = withQueuedWars(v, [team]);
    expect(atWar(queued, 2)).toBe(true);
    expect(card(queued)).toEqual(['Phalangite', 'Unknown empire', [['Phalangite', 10]]]);
    const war = { ...v, diplomacy: { ...v.diplomacy!, relations: queued.diplomacy!.relations.map(({ queued: _, ...r }) => r) } };
    expect(card(war)).toEqual(['Legionary', 'Rome', [['Legionary', 10]]]);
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
      return forecastModel(f, false, v, spear, city.pos, []).strengths!.them.parts.map(([l]) => l);
    };
    expect(labels([v.players.find((p) => p.id === 2)!.team])).toEqual(['City', 'Alpine Redoubt']);
    expect(labels([])).toEqual(['City', 'Walls']);
  });
});
