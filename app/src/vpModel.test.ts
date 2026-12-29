import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { buildVpModel } from './vpModel';
import { withRace } from './test/raceFixture';
import { decadencePercent } from './data';
import type { PlayerView } from './types';
import { meetEveryone } from './test/meetEveryone';

async function eightEmpireView(): Promise<PlayerView> {
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo');
  await client.newGame(setup);
  return meetEveryone(structuredClone(client.view(0)));
}

describe('the victory race model', () => {
  it('keeps every named original capital point in the race breakdown', async () => {
    const view = withRace(await eightEmpireView());
    const me = view.players.find((p) => p.id === view.me)!;
    me.capitals_taken = [[12, 'Rome'], [19, 'Athens']];
    me.vp_sources.push([{ kind: 'CapitalTaken', capital: 12 }, 1], [{ kind: 'CapitalTaken', capital: 19 }, 1]);
    const model = buildVpModel(view);
    expect(model.capitals.find((c) => c.owner === me.id)?.names).toEqual(['Rome', 'Athens']);
    expect(model.empires.find((e) => e.id === me.id)?.held.filter((s) => s.kind === 'capital').map((s) => s.name)).toEqual(['Rome', 'Athens']);
  });
  it('names capital holders and sackers by faction', async () => {
    const view = await eightEmpireView();
    const rival = view.players.find((p) => p.team !== view.team)!;
    rival.name = 'AI 2';
    rival.faction = 'Celts';
    view.players.filter((p) => p.id !== rival.id).forEach((p) => { p.faction = 'India'; });
    rival.capitals_taken = [[12, 'Rome']];
    const model = buildVpModel(view);
    expect(model.capitalSources.find((s) => s.id === `capital-${rival.id}-12`)?.rule).toBe('The Celts hold the original capital Rome: 1 VP while holding it');
  });
  it('feeds ledger columns in rank order, keeping teammates adjacent with one shared 20 VP target', async () => {
    const view = withRace(await eightEmpireView());
    view.standings.find((r) => r.team === view.team)!.target = 20;
    const m = buildVpModel(view);
    expect(m.rows.map((r) => r.rank)).toEqual([...m.rows.map((r) => r.rank)].sort((a, b) => a - b));
    expect(m.rows.flatMap((r) => r.members).map((e) => e.id)).toHaveLength(m.empires.length);
    const team = m.rows.find((r) => r.isMine)!;
    expect(team.members).toHaveLength(2);
    expect(team.target).toBe(20);
    expect(team.members.every((e) => e.isMine)).toBe(true);
  });

  it('carries every empire’s public Gold', async () => {
    const view = await eightEmpireView();
    view.players.forEach((p, i) => { p.gold = 100 + i; });
    const m = buildVpModel(view);
    expect(m.empires.map((e) => e.gold)).toEqual(m.empires.map((e) => 100 + view.players.findIndex((p) => p.id === e.id)));
  });

  it('carries whether each empire’s capital stands, a team standing while any member’s does', async () => {
    const view = await eightEmpireView();
    expect(buildVpModel(view).rows.every((r) => r.capitalStands && r.members.every((e) => e.capitalStands))).toBe(true);
    const mine = view.players.filter((p) => p.team === view.team);
    mine[0].capital_stands = false;
    let row = buildVpModel(view).rows.find((r) => r.isMine)!;
    expect(row.members.find((e) => e.id === mine[0].id)!.capitalStands).toBe(false);
    expect(row.capitalStands).toBe(mine.length > 1);
    mine.forEach((p) => { p.capital_stands = false; });
    row = buildVpModel(view).rows.find((r) => r.isMine)!;
    expect(row.capitalStands).toBe(false);
  });

  it('carries each empire’s lead and decadence rate, derived by the same function the core mirrors', async () => {
    const view = withRace(await eightEmpireView(), { era: 2, lead: 60, rivalLead: 100 });
    const m = buildVpModel(view);
    const me = m.empires.find((e) => e.isMe)!;
    const rival = m.empires.find((e) => !e.isMine && e.lead > 0)!;
    expect([me.lead, me.decadence]).toEqual([60, decadencePercent(60, { decadenceSlope: 45 })]);
    expect([rival.lead, rival.decadence]).toEqual([100, decadencePercent(100, { decadenceSlope: 45 })]);
    expect(m.empires.filter((e) => e.lead === 0).every((e) => e.decadence === 0)).toBe(true);
    expect(m.raceRules).toMatchObject({ decadence: decadencePercent(60, { decadenceSlope: 45 }) });
    // The game can tune the decadence curve through its rule switches.
    const tuned = buildVpModel(withRace(await eightEmpireView(), { era: 2, lead: 60, rules: { decadence_slope: 25 } }));
    expect(tuned.raceRules.decadence).toBe(decadencePercent(60, { decadenceSlope: 25 }));
    expect(tuned.raceRules.rules).toMatchObject({ decadenceSlope: 25 });
  });

  it('reads each team’s hold-to-win countdown from the standings, soonest win first', async () => {
    const view = await eightEmpireView();
    expect(buildVpModel(view).holds).toEqual([]);
    const other = view.standings.find((s) => s.team !== view.team)!;
    const mine = view.standings.find((s) => s.team === view.team)!;
    other.victory_hold = { turns_held: 4, turns_needed: 10 };
    mine.victory_hold = { turns_held: 9, turns_needed: 10 };
    const m = buildVpModel(view);
    expect(m.holds.map((r) => [r.isMine, r.hold!.left])).toEqual([[true, 1], [false, 6]]);
    // Not holding (zero turns) is no countdown.
    other.victory_hold = { turns_held: 0, turns_needed: 10 };
    expect(buildVpModel(view).holds.map((r) => r.isMine)).toEqual([true]);
  });
});

describe('who the rows are', () => {
  it('populates row.members via fallenEmpire when the viewer’s own team is eliminated (#1063)', async () => {
    const view = await eightEmpireView();
    const myTeam = view.team;
    const fallenView = {
      ...view,
      players: view.players.map((p) => (p.team === myTeam ? { ...p, alive: false } : p)),
    };
    const model = buildVpModel(fallenView);
    const mine = model.rows.find((r) => r.isMine);
    expect(mine).toBeDefined();
    expect(mine!.members.length).toBeGreaterThan(0);
    expect(mine!.members[0].faction).toBe(view.players.find((p) => p.id === view.me)!.faction);
    expect(model.rows.every((r) => r.members.length > 0)).toBe(true);
  });

  it('in neutral observer mode, never labels seat 0 as You or marks it as mine', async () => {
    const view = await eightEmpireView();
    const model = buildVpModel(view, { neutral: true });
    expect(model.empires.every((e) => !e.isMe && !e.isMine && e.name !== 'You')).toBe(true);
    expect(model.rows.every((r) => !r.isMine && r.label !== 'You' && r.label !== 'Your team')).toBe(true);
  });
});
