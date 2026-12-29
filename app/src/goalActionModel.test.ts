import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { retireState, tombState, wildState } from './test/goalActionsFixture';
import type { MState } from './test/fixtureState';
import { goalDialogAvailable, goalDialogHeading, goalRow } from './goalActionModel';
import { goalPlateText } from './mobile/sheets/goalPlateText';
import { RULES } from './data';
import { missionTree } from './missions/catalog';
import { missionNode } from './missions/model';
import type { Faction, PlayerView } from './types';

const viewOf = (state: MState) => { const c = new FixtureClient(); c.load(JSON.stringify(state)); return c.view(0); };

describe('the great deed action, shared by the race panel row and the phone row', () => {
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

  it('a city you only occupy is not one that stops for the Tomb or lacks a camp tile', () => {
    for (const [dialog, state] of [['Tomb', tombState(3, true)], ['CallTheWild', wildState()]] as const) {
      const view = viewOf(state), own = view.cities.find((c) => c.owner === view.me)!;
      const more = (occupied_from: number | null) => ({ ...view, cities: [...view.cities, { ...own, id: 990, name: 'Sardis', occupied_from }] }) as PlayerView;
      const text = (occupied_from: number | null) => JSON.stringify(goalPlateText(more(occupied_from), dialog, null, []));
      expect(text(null)).toContain('Sardis');
      expect(text(1)).toBe(JSON.stringify(goalPlateText(view, dialog, null, [])));
    }
  });

  it('a Royal Tomb in a city you only occupy waits for a Peace, on the row and in the mission', () => {
    const view = viewOf(tombState(3, true)), city = view.cities.find((c) => c.owner === view.me)!;
    const mission = missionTree('Egypt')!.missions.find((m) => m.great_deed !== undefined)!;
    const read = (occupied_from: number | null) => {
      const v = { ...view, cities: view.cities.map((c) => (c.id === city.id ? { ...c, occupied_from } : c)),
        actions: { ...view.actions, tomb: { ...view.actions!.tomb!, tomb: city.id } },
        royal_tombs: [{ of: view.me, holder: view.me, city: city.id, name: 'Thebes', at: city.pos }],
        missions: [{ player: view.me, chapter: mission.chapter, route: mission.route, status: 'active', city: city.id,
          deeds: mission.deeds.map(() => ({ have: 0, need: 1, done: false })) }] } as unknown as PlayerView;
      return { row: goalRow(v, []), deed: missionNode(v, view.me, mission).words.mine[mission.great_deed!] };
    };
    expect(read(1)).toMatchObject({ row: { held: false, line: 'Thebes is occupied: keep it in a Peace first.' }, deed: 'Keep Thebes in a Peace for its Royal Tomb' });
    expect(read(null)).toMatchObject({ row: { held: true, line: 'It stands in Thebes' }, deed: mission.deeds[mission.great_deed!] });
  });

  it('pausing the Royal Tomb is another press on the same row', () => {
    const paused = viewOf(tombState(3, true));
    expect(goalRow(paused, [])).toMatchObject({ dialog: 'TombPause', label: 'Pause the Royal Tomb' });
    expect(goalDialogHeading(paused, 'TombPause')).toBe('Pause the Royal Tomb?');
    expect(goalDialogAvailable(paused, 'Tomb', null)).toBe(false);
    const resume = viewOf(tombState(3, false));
    expect(goalRow(resume, [])).toMatchObject({ dialog: 'Tomb', label: 'Resume the Royal Tomb' });
    expect(goalDialogHeading(resume, 'Tomb')).toBe('Resume the Royal Tomb?');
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
    expect(t.gains[0]).toBe('Counts toward your mission: Lift the temples');
    expect(t.notes).toEqual(['Gold and Science still come in; pause at any time']);
    // Resuming says how far the work is, as a note (not under the cross).
    const resumed = goalPlateText(viewOf(tombState(3, false)), 'Tomb', null, []);
    expect(resumed.notes![0]).toMatch(/^3 of \d+ turns are done; \d+ to go$/);
    expect(goalPlateText(viewOf(tombState(3, true)), 'TombPause', null, [])).toMatchObject({ costs: [], notes: [expect.stringMatching(/^3 of \d+ turns are done; \d+ to go$/)] });
    expect(t.rows.map((r) => r.name)).toEqual(view.cities.filter((c) => c.owner === view.me).sort((a, b) => a.id - b.id).map((c) => c.name));
  });
});
