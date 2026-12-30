import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { retireState, tombState } from './test/goalActionsFixture';
import type { MState } from './test/fixtureState';
import { goalDialogAvailable, goalDialogHeading, goalRow } from './goalActionModel';
import { missionTree } from './missions/catalog';
import { missionNode } from './missions/model';
import type { Faction, PlayerView } from './types';

const viewOf = (state: MState) => { const c = new FixtureClient(); c.load(JSON.stringify(state)); return c.view(0); };

describe('the great deed action on the race panel row', () => {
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

  it('Sparta retires the first ready veteran', () => {
    const view = viewOf(retireState());
    const row = goalRow(view, []);
    expect(row?.type).toBe('retire');
    if (row?.type === 'retire') expect(row.unit).not.toBeNull();
  });
});
