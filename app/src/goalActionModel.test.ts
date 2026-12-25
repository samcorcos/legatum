import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { retireState, sakokuState, swarmState, tombState, wildState } from './test/goalActionsFixture';
import type { MState } from './test/fixtureState';
import { goalDialogAvailable, goalDialogButton, goalDialogHeading, goalDialogOrder, goalRow } from './goalActionModel';
import { goalPlateText } from './mobile/sheets/goalPlateText';
import { RULES, factionGoalVp } from './data';
import type { Faction, PlayerView } from './types';

const viewOf = (state: MState) => { const c = new FixtureClient(); c.load(JSON.stringify(state)); return c.view(0); };

describe('the faction goal action, shared by the race panel row and the phone row', () => {
  it('offers the Aztec New Fire with its VP, and orders it with the notice line', () => {
    const view = viewOf(swarmState());
    const row = goalRow(view, []);
    expect(row).toMatchObject({ type: 'action', kind: 'Swarm', dialog: 'Swarm', label: 'Kindle the New Fire', scores: true, ordered: false, why: null, vp: factionGoalVp('Aztecs') });
    expect(goalDialogHeading(view, 'Swarm')).toBe('Kindle the New Fire?');
    expect(goalDialogButton(view, 'Aztecs', 'Swarm')).toBe('Kindle the New Fire');
    const order = goalDialogOrder(view, 'Swarm', null)!;
    expect(order.message).toBe('The New Fire is ordered: it happens when the turn ends');
    const orders = order.edit([]);
    expect(orders).toEqual([{ type: 'Action', action: { action: 'Swarm' } }]);
    expect(goalRow(view, orders)).toMatchObject({ type: 'action', ordered: true, why: null });
  });

  it('a Royal Tomb a rival took says who holds it, and "the" before a people', () => {
    const view = viewOf(tombState(3, true));
    const rival = view.players.find((p) => p.team !== view.team)!;
    const lostTo = (faction: Faction, met: boolean) => goalRow({ ...view,
      players: view.players.map((p) => (p.id === rival.id ? { ...p, faction } : p)),
      diplomacy: { ...view.diplomacy, relations: [], met: met ? [rival.team] : [] },
      actions: { ...view.actions, tomb: { ...view.actions!.tomb!, tomb: 1 } },
      royal_tombs: [{ of: view.me, holder: rival.id, name: 'Thebes', at: [0, 0] }],
    } as unknown as PlayerView, []);
    expect(lostTo('Mongols', true)).toMatchObject({ type: 'standing', held: false, line: 'The Mongols hold it in Thebes. Retake the city.' });
    expect(lostTo('Rome', true)).toMatchObject({ line: 'Rome holds it in Thebes. Retake the city.' });
    expect(lostTo('Mongols', false)).toMatchObject({ line: 'An unknown empire holds it in Thebes. Retake the city.' });
  });

  it('pausing the Royal Tomb and reopening the country score nothing', () => {
    const paused = viewOf(tombState(3, true));
    expect(goalRow(paused, [])).toMatchObject({ dialog: 'TombPause', label: 'Pause the Royal Tomb', scores: false });
    expect(goalDialogHeading(paused, 'TombPause')).toBe('Pause the Royal Tomb?');
    expect(goalDialogAvailable(paused, 'Tomb', null)).toBe(false);
    const resume = viewOf(tombState(3, false));
    expect(goalRow(resume, [])).toMatchObject({ dialog: 'Tomb', label: 'Resume the Royal Tomb', scores: true });
    expect(goalDialogHeading(resume, 'Tomb')).toBe('Resume the Royal Tomb?');
    const closed = viewOf(sakokuState(4));
    expect(goalRow(closed, [])).toMatchObject({ goalName: 'Sakoku', dialog: 'SakokuReopen', label: 'Reopen the country', scores: false });
  });

  it('Sparta retires the first ready veteran; the plate counts toward the goal', () => {
    const view = viewOf(retireState());
    const row = goalRow(view, []);
    expect(row?.type).toBe('retire');
    if (row?.type !== 'retire') return;
    expect(row.unit).not.toBeNull();
    const text = goalPlateText(view, 'RetireVeteran', row.unit, []);
    expect(text.gains[0]).toMatch(/^1 of \d+ retired toward /);
    expect(text.costs[0]).toMatch(/leaves the army for good$/);
    expect(text.when).toBe('It happens when the turn ends. Until then, cancel it on the unit.');
  });
});

describe('the goal plate says gains, costs and a row per city in short lines', () => {
  it('the New Fire names the population offered and each city that shrinks', () => {
    const view = viewOf(swarmState());
    const t = goalPlateText(view, 'Swarm', null, []);
    expect(t.gains).toEqual([`+${factionGoalVp('Aztecs')} VP, kept for good`]);
    expect(t.costs[0]).toBe(`Offer ${view.actions!.swarm!.population} population, biggest cities first; every city keeps 1`);
    expect(t.rows.length).toBeGreaterThan(0);
    for (const r of t.rows) expect(r.what).toMatch(/^−\d+ population · \d+ → \d+$/);
  });

  it('the warbands name the Gold a turn and the cooldown', () => {
    const view = viewOf(wildState());
    const t = goalPlateText(view, 'CallTheWild', null, []);
    expect(t.gains).toContain("Barbarians don't attack the Celts");
    expect(t.costs).toContain(`Then wait ${RULES.wildCooldownTurns} turns to call again`);
    expect(t.costs[0]).toMatch(/^−\d+ Gold a turn to feed the warbands$/);
  });

  it('the Royal Tomb lists what each city stops', () => {
    const view = viewOf(tombState());
    const t = goalPlateText(view, 'Tomb', null, []);
    expect(t.costs[0]).toMatch(/building and growing for \d+ turns?$/);
    expect(t.gains[0]).toMatch(/^Once built: \+\d+ VP while you hold /);
    expect(t.notes).toEqual(['Gold and Science still come in; pause at any time']);
    // Resuming says how far the work is, as a note (not under the cross).
    const resumed = goalPlateText(viewOf(tombState(3, false)), 'Tomb', null, []);
    expect(resumed.notes![0]).toMatch(/^3 of \d+ turns are done; \d+ to go$/);
    expect(goalPlateText(viewOf(tombState(3, true)), 'TombPause', null, [])).toMatchObject({ costs: [], notes: [expect.stringMatching(/^3 of \d+ turns are done; \d+ to go$/)] });
    expect(t.rows.map((r) => r.name)).toEqual(view.cities.filter((c) => c.owner === view.me).sort((a, b) => a.id - b.id).map((c) => c.name));
  });
});
