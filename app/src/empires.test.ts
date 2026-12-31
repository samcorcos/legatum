import { expect, it } from 'vitest';
import { bearing, describeLocation, empireHeadName, empireLocation, empireOfPlayer, empireTitle, placeName, twinHeadName, unitsNearOurs } from './empires';

it('names a tile by the nearest known city, not by coordinates', () => {
  const v = view({ cities: [city(1, 0, 'Brasslock', 5, 5), city(2, 4, 'Cairnhold', 12, 5)] });
  expect(placeName(v, fromOffset(5, 5))).toBe('Brasslock');
  expect(placeName(v, fromOffset(7, 5))).toBe('2 tiles E of Brasslock');
  expect(placeName(v, fromOffset(11, 5))).toBe('1 tile W of Cairnhold');
  expect(placeName(v, fromOffset(30, 30))).toBeNull();
  expect(empireOfPlayer(v, 4)).toBe('Celts');
});
import { unseated } from './capitalMark';
import { fromOffset } from './hex';
import { buildTracks } from './vp';
import type { PlayerView } from './types';

const player = (id: number, team: number, name: string, faction: string) => ({ id, team, name, faction, is_human: id === 0, alive: true, vp: 0, vp_sources: [], cities: 1, faction_goal_done: false });
const city = (id: number, owner: number, name: string, col: number, row: number) => ({ id, owner, name, pos: fromOffset(col, row), population: 1, hp: 100, max_hp: 100, strength: 10, is_capital: true, walls: false, visible: true, detail: null });
const unit = (id: number, owner: number, kind: string, col: number, row: number) => ({ id, owner, kind, pos: fromOffset(col, row), hp: 100, moves_left: 2, max_moves: 2, goto: null });

function view(parts: Record<string, unknown>): PlayerView {
  return {
    me: 0, team: 0,
    players: [player(0, 0, 'Ada', 'Byzantium'), player(4, 4, 'AI 4', 'Celts'), player(5, 5, 'AI 5', 'India')],
    cities: [], units: [],
    ...parts,
  } as unknown as PlayerView;
}

it('names an empire by its faction, adding the seat name when factions are shared', () => {
  const v = view({});
  // A seat default adds nothing: the seat number is on the crest beside the name.
  expect(empireTitle(v, 4)).toBe('Celts');
  // A name that restates the faction adds nothing either.
  v.players[1].name = 'Celts envoy';
  expect(empireTitle(v, 4)).toBe('Celts');
  // A distinct, player-given name does not lengthen ordinary sentences.
  expect(empireTitle(v, 0)).toBe('Byzantium');
  // Two teams on one faction are told apart by name.
  v.players[2] = { ...v.players[2], faction: 'Celts' };
  expect(empireTitle(v, 4)).toBe('Celts · Celts envoy');
  expect(empireTitle(v, 5)).toBe('Celts · AI 5');
  v.players[1].name = 'Celts';
  expect(empireTitle(v, 4)).toBe('Celts');
});

it('tells two empires of one people apart only once you know both (#4553)', () => {
  const twins = (met: number[], extra: Record<string, unknown> = {}) => view({
    players: [player(0, 0, 'Ada', 'Byzantium'), player(4, 4, 'AI 4', 'Celts'), player(5, 5, 'AI 5', 'Celts')],
    diplomacy: { met, relations: [], actions: [], proposals: [] }, standings: [], ...extra,
  });
  const names = (v: PlayerView) => [empireTitle(v, 4), empireOfPlayer(v, 4), empireHeadName(v, 4), twinHeadName(v, 4)];
  const plain = ['Celts', 'Celts', 'the Celts', null];
  const apart = ['Celts · AI 4', 'Celts · AI 4', 'the Celts · AI 4', 'the Celts · AI 4'];
  // One Celtic empire met: a suffix would say that a second one plays.
  expect(names(twins([4]))).toEqual(plain);
  expect(names(twins([4, 5]))).toEqual(apart);
  // A War you have only queued on the other one teaches nothing; the War itself does.
  const war = (queued?: true) => ({ diplomacy: { met: [4], relations: [{ a: 0, b: 5, state: 'War', guarantee_until: 0, queued }], actions: [], proposals: [] } });
  expect(names(twins([4], war(true)))).toEqual(plain);
  expect(names(twins([4], war()))).toEqual(apart);
  // A rival of your own people, not met: your own name stays plain.
  const mine = twins([4]);
  mine.players[2] = { ...mine.players[2], faction: 'Byzantium' };
  expect(empireTitle(mine, 0)).toBe('Byzantium');
  // The finished game, a save from before first contact and someone who only watches know everyone.
  expect(names(twins([], { finished: true }))).toEqual(apart);
  expect(names(twins([], { diplomacy: { relations: [], actions: [], proposals: [] } }))).toEqual(apart);
  expect(names(unseated(twins([])))).toEqual(apart);
  // Every other screen's name for a team comes from the same rule.
  const standings = [{ team: 4, members: [4], vp: 1, target: 10, rank: 1 }];
  expect(buildTracks(twins([4], { standings }))[0].label).toBe('Celts');
  expect(buildTracks(twins([4, 5], { standings }))[0].label).toBe('Celts · AI 4');
});

it('gives an 8-point compass bearing with north up', () => {
  const at = fromOffset(10, 10);
  expect(bearing(at, fromOffset(16, 10))).toBe('E');
  expect(bearing(at, fromOffset(4, 10))).toBe('W');
  expect(bearing(at, fromOffset(10, 2))).toBe('N');
  expect(bearing(at, fromOffset(10, 18))).toBe('S');
  expect(bearing(at, fromOffset(15, 5))).toBe('NE');
  expect(bearing(at, fromOffset(5, 15))).toBe('SW');
});

it('locates the nearest known city from our nearest city, else a unit in sight, else unknown', () => {
  const ours = [city(1, 0, 'Living Cairn', 5, 10), city(2, 0, 'Astra', 20, 10)];
  const v = view({ cities: [...ours, city(3, 4, 'Harmonia', 24, 10), city(4, 4, 'Far', 40, 10)], units: [unit(9, 4, 'Spearman', 6, 10)] });
  const loc = empireLocation(v, 4)!;
  // A known city beats a closer unit; it is measured from the closest of our cities.
  expect(loc).toMatchObject({ kind: 'city', name: 'Harmonia', tiles: 4, direction: 'E', from: 'Astra', at: fromOffset(24, 10) });
  expect(describeLocation(loc)).toBe('Nearest city Harmonia about 4 tiles E of Astra');

  const unitOnly = empireLocation(view({ cities: ours, units: [unit(9, 4, 'Spearman', 5, 7)] }), 4)!;
  expect(describeLocation(unitOnly)).toBe('City not seen yet; their Spearman about 3 tiles N of Living Cairn');

  expect(empireLocation(view({ cities: ours }), 5)).toBeNull();
  expect(describeLocation(null)).toBe('Location unknown: not met yet');
  expect(describeLocation(null, true)).toBe('Location unknown: no city or unit in sight');
});

it('lists their units in sight near ours, nearest first', () => {
  const v = view({
    cities: [city(1, 0, 'Astra', 5, 10)],
    units: [unit(1, 0, 'Scout', 12, 10), unit(7, 4, 'Spearman', 13, 10), unit(8, 4, 'Scout', 8, 10), unit(9, 4, 'Settler', 30, 10)],
  });
  expect(unitsNearOurs(v, 4)).toEqual([
    { unit: 'Spearman', at: fromOffset(13, 10), tiles: 1, near: 'your Scout' },
    { unit: 'Scout', at: fromOffset(8, 10), tiles: 3, near: 'Astra' },
  ]);
});
