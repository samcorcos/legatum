// The map while a turn plays back, in 2D and in 3D: the board as far as the turn has been played. A town, its walls and its people,
// a field, a road, a camp or a ruin stays as this seat last saw it until its own event has been on screen (the breach,
// the capture, the unit's arrival, the production after the moves). Drawn from the new view alone, a siege would show
// how it ends before the first shot.
//
// Everything here comes from the seat's own two views and events. Sight is always the new view's: what is in the dark
// now is drawn as remembered, whatever stood there.
import { distance, hexEq, hexToPixel, tileIndex } from '../hex';
import type { CityView, Event, Hex, PlayerView, TileView, UnitView } from '../types';
import { burntBy } from './cityOrigin';
import { captureTime, DEATH_MS, type CombatPlan } from './combatFx';
import { HEX_SIZE } from './grid';
import { ECON_MS, fallOf, FLIP_MS, hexOf, ROAD_MS, tileCities, type Fall, type MomentPlan } from './momentFx';

export interface PlayedBoard {
  /** The seat's view before the turn, and the one the playback ends on. */
  before: PlayerView;
  after: PlayerView;
  /** From here on the board is `after` itself. */
  total: number;
  moments: MomentPlan | null;
  /** The board at `t`: the same object until something changes on it. */
  at(t: number): PlayerView;
  /** The same turn on another clock (its fights skipped). */
  again(plan: CombatPlan): PlayedBoard;
}

/** What something is from each time on. Missing: it does not stand there. */
type Track<T> = { t: number; is: T | undefined }[];
const now = <T>(track: Track<T>, t: number) => track.findLast((x) => x.t <= t)!.is;

const WALLS = ['walls', 'walls_level', 'walls_hp', 'walls_max_hp', 'walls_breached', 'walls_building', 'constantinople_walls', 'constantinople_walls_stage'] as const;
const wallsOf = (c: CityView) => Object.fromEntries(WALLS.map((k) => [k, c[k]])) as Pick<CityView, typeof WALLS[number]>;

export function playedBoard(events: readonly Event[], before: PlayerView | null, after: PlayerView, start: number, plan: CombatPlan | null, moments: MomentPlan | null): PlayedBoard | null {
  if (!before || before.me !== after.me || before.width !== after.width || before.height !== after.height) return null;
  const W = after.width, H = after.height, econ = start + ECON_MS;
  const index = (h: Hex) => tileIndex(h, W, H);
  const find = <K extends Event['type']>(type: K, is: (e: Extract<Event, { type: K }>) => boolean) =>
    events.find((e): e is Extract<Event, { type: K }> => e.type === type && is(e as Extract<Event, { type: K }>));
  const near = (p: { x: number; y: number }, h: Hex) => { const c = hexToPixel(h, HEX_SIZE); return Math.hypot(p.x - c.x, p.y - c.y) < 1; };
  /** When a unit gets to `hex`, or the last one to fall there is down. */
  const reached = (unit: number | null, hex: Hex) => {
    const step = unit === null ? undefined : plan?.moves.get(unit)?.find((s) => near(s.to, hex));
    return step?.t1 ?? Math.max(start, ...(plan?.deaths ?? []).filter((d) => hexEq(d.unit.pos, hex)).map((d) => d.t + DEATH_MS));
  };
  const foundAt = (e: { city: number }) => moments?.founds.find((f) => f.city === e.city)?.t ?? start;

  /** What the fight does to a town, until its `end`: it burns further as the blows land, and its walls are breached. */
  const fought = (c: CityView, is: CityView, end = Infinity): Track<CityView> => {
    let burnt = burntBy(c.hp, c.max_hp);
    const breach = plan?.breaches.find((b) => b.city === c.id)?.t;
    const changes: { t: number; set: Partial<CityView> }[] = breach === undefined ? [] : [{ t: breach, set: { walls: false, walls_hp: 0, walls_breached: true } }];
    const blows = plan?.hp.get(`c${c.id}`) ?? [];
    for (const { t, hp } of blows) {
      // The last blow counts whatever it does: once the fight is off the screen, the bar shows what it left.
      if (t === -Infinity || burntBy(hp, c.max_hp) === burnt && hp !== blows.at(-1)!.hp) continue;
      burnt = burntBy(hp, c.max_hp);
      changes.push({ t, set: { hp } });
    }
    return [{ t: -Infinity, is }, ...changes.filter((x) => x.t < end).sort((a, b) => a.t - b.t).map(({ t, set }) => ({ t, is: is = { ...is, ...set } }))];
  };

  const towns = new Map<number, Track<CityView>>();
  const falls: Fall[] = [];
  const old = new Map(before.cities.map((c) => [c.id, c]));
  for (const c of after.cities) {
    const was = old.get(c.id);
    if (!was) {
      const e = find('CityFounded', (x) => x.city === c.id);
      if (e) towns.set(c.id, [{ t: -Infinity, is: undefined }, { t: foundAt(e), is: c }]);
      continue;
    }
    const breach = plan?.breaches.find((b) => b.city === c.id)?.t;
    const bought = find('CityBought', (x) => x.city === c.id);
    const taken = was.owner === c.owner ? undefined
      : bought ? econ : (moments?.flips.find((f) => f.city === c.id)?.t ?? (plan ? captureTime(plan, c.pos) : null) ?? start) + FLIP_MS / 2;
    // What this seat only sees again now has no moment to wait for.
    if (breach === undefined && taken === undefined && !(was.visible && c.visible)) {
      // Everyone is told how far its wonder is, so the works wait for their own moment all the same.
      const t = moments?.builds.find((b) => b.city === c.id && b.wonder)?.t;
      if (t !== undefined) towns.set(c.id, [{ t: -Infinity, is: { ...c, construction: was.construction } }, { t, is: c }]);
      continue;
    }
    const hp = plan?.hp.get(`c${c.id}`), wallHp = plan?.hp.get(`w${c.id}`);
    const track = fought(was, { ...was, visible: c.visible, walls_hp: wallHp?.at(-1)?.hp ?? was.walls_hp }, taken === undefined ? undefined : Math.max(taken, breach ?? taken));
    let is = track.at(-1)!.is!;
    if (taken !== undefined) {
      const t = Math.max(taken, breach ?? taken);
      track.push({ t, is: c });
      falls.push({ city: c.id, at: c.pos, from: was.owner, to: c.owner, t });
    } else {
      // The turn's production comes after the last blow on the town.
      const quiet = Math.max(econ, breach ?? econ, hp?.at(-1)?.t ?? econ, wallHp?.at(-1)?.t ?? econ);
      const work = Math.max(quiet, moments?.builds.find((b) => b.city === c.id && !b.walls)?.t ?? quiet);
      const later = [
        { t: Math.max(quiet, moments?.grows.find((g) => g.city === c.id && g.fromEra === undefined)?.t ?? quiet), set: { population: c.population } as Partial<CityView> },
        { t: Math.max(quiet, moments?.walls.find((x) => x.city === c.id)?.t ?? quiet), set: wallsOf(c) },
      ].sort((a, b) => a.t - b.t);
      const { population: _, ...rest } = c;
      for (const k of WALLS) delete rest[k];
      for (const { t, set } of [...later, { t: work, set: rest }].sort((a, b) => a.t - b.t)) track.push({ t, is: is = { ...is, ...set } });
      track.at(-1)!.is = c;
    }
    towns.set(c.id, track);
  }
  const gone: { c: CityView; t: number }[] = [];
  for (const c of before.cities) {
    if (after.cities.some((x) => x.id === c.id) || !find('CityRazed', (e) => e.city === c.id)) continue;
    const t = Math.max(plan ? captureTime(plan, c.pos) ?? start : start, plan?.hp.get(`c${c.id}`)?.at(-1)?.t ?? start);
    towns.set(c.id, [...fought(c, { ...c, visible: !!after.tiles[index(c.pos)]?.visible }, t), { t, is: undefined }]);
    gone.push({ c, t });
    falls.push({ city: c.id, at: c.pos, from: c.owner, to: null, t });
  }

  const land = new Map<number, Track<TileView>>(), given = tileCities(events);
  const roads = new Map<number, number>();
  // A road runs out from its town a hex at a time.
  for (const r of moments?.roads ?? []) for (const i of r.tiles.keys()) roads.set(i, r.t + ROAD_MS * distance(r.origin, hexOf(i, W)) / (r.reach + 0.6));
  const improved = new Map(moments?.improves.map((m) => [m.tile, m.t]));
  const built = new Map(moments?.builds.filter((b) => b.wonder).map((b) => [b.tile, b.t]));
  const founded = new Map(events.flatMap((e) => e.type === 'CityFounded' ? [[index(e.at), foundAt(e)] as const] : []));
  const raided = new Set(events.flatMap((e) => e.type === 'TilePillaged' ? [index(e.at)] : []));
  const searched = new Map(events.flatMap((e) => e.type === 'RuinExplored' ? [[index(e.at), reached(e.unit, e.at)] as const] : []));
  after.tiles.forEach((a, i) => {
    const b = before.tiles[i];
    if (!a.explored || !b?.explored) return;
    const seen = a.visible && b.visible;
    const changes: { t: number; set: Partial<TileView> }[] = [];
    let is = a;
    const hold = (t: number, key: 'owner' | 'improvement' | 'ruin' | 'road' | 'landmark', was: Partial<TileView>) => { is = { ...is, ...was }; changes.push({ t, set: { [key]: a[key] } }); };
    // The land goes with its town, in sight or not. The moments, where there are any, then colour it hex by hex.
    const fall = a.owner !== b.owner && fallOf(falls, given, hexOf(i, W), b.owner, a.owner);
    if (fall) hold(fall.t, 'owner', { owner: b.owner });
    if ((seen || raided.has(i)) && JSON.stringify(a.improvement ?? null) !== JSON.stringify(b.improvement ?? null)) {
      // Whose land it was decides what may be told about its works.
      const work = b.improvement && a.owner !== b.owner ? { ...b.improvement, upgraded: undefined } : b.improvement;
      hold(raided.has(i) ? start : founded.get(i) ?? improved.get(i) ?? econ, 'improvement', { improvement: work });
    }
    if (b.ruin && !a.ruin && (seen || searched.has(i))) hold(searched.get(i) ?? start, 'ruin', { ruin: true });
    if ((a.road ?? 0) !== (b.road ?? 0)) hold(roads.get(i) ?? econ, 'road', { road: b.road });
    if (seen && JSON.stringify(a.landmark ?? null) !== JSON.stringify(b.landmark ?? null)) hold(built.get(i) ?? econ, 'landmark', { landmark: b.landmark });
    if (!changes.length) return;
    const track: Track<TileView> = [{ t: -Infinity, is }];
    for (const { t, set } of changes.sort((x, y) => x.t - y.t)) track.push({ t, is: is = { ...is, ...set } });
    track.at(-1)!.is = a;
    land.set(i, track);
  });

  type Camp = NonNullable<PlayerView['barbarian_camps']>[number];
  const camps: { t: number; camp: Camp; gone: boolean }[] = [];
  const has = (list: Camp[] | undefined, c: Camp) => !!list?.some((x) => hexEq(x.pos, c.pos));
  for (const camp of before.barbarian_camps ?? []) {
    const e = find('BarbarianCampCleared', (x) => hexEq(x.at, camp.pos));
    if (e && !has(after.barbarian_camps, camp)) camps.push({ t: reached(e.unit, camp.pos), camp: { ...camp, visible: !!after.tiles[index(camp.pos)]?.visible }, gone: true });
  }
  for (const camp of after.barbarian_camps ?? []) {
    if (has(before.barbarian_camps, camp) || !before.tiles[index(camp.pos)]?.visible) continue;
    camps.push({ t: Math.max(econ, ...gone.filter((x) => hexEq(x.c.pos, camp.pos)).map((x) => x.t)), camp, gone: false });
  }

  // Whoever founds a town stands on its ground until it is there.
  const settlers: { t: number; unit: UnitView }[] = [];
  for (const e of events) {
    if (e.type !== 'CityFounded') continue;
    const here = before.units.filter((u) => u.owner === e.owner && hexEq(u.pos, e.at) && !after.units.some((x) => x.id === u.id) && !plan?.deaths.some((d) => d.unit.id === u.id));
    const unit = here.find((u) => u.kind === 'Settler') ?? here[0];
    if (unit) settlers.push({ t: foundAt(e), unit });
  }

  // An empire's towns take on its new age together, as the wave from its capital sets out.
  const ages = after.players.some((p) => before.players.some((x) => x.id === p.id && x.era !== p.era));
  const agesAt = Math.min(...(moments?.grows ?? []).filter((g) => g.fromEra !== undefined).map((g) => g.t), econ + 400);
  const players = ages ? after.players.map((p) => ({ ...p, era: before.players.find((x) => x.id === p.id)?.era ?? p.era })) : after.players;

  const tracks = [...towns.values(), ...land.values()].flatMap((track) => track.slice(1).map((x) => x.t));
  const times = [...new Set([...tracks, ...camps.map((x) => x.t), ...settlers.map((x) => x.t), ...(ages ? [agesAt] : [])])].sort((a, b) => a - b);
  if (!times.length) return null;
  const stages = new Map<number, PlayerView>([[times.length, after]]);
  /** The land changes less often than the towns do, and much is worked out from it, so it keeps its identity too. */
  const lands = new Map<number, TileView[]>();
  const landTimes = [...new Set([...land.values()].flatMap((track) => track.slice(1).map((x) => x.t)))].sort((a, b) => a - b);
  const passed = (list: number[], t: number) => { let n = 0; while (n < list.length && list[n]! <= t) n++; return n; };
  const tilesAt = (t: number) => {
    const n = passed(landTimes, t);
    if (n === landTimes.length) return after.tiles;
    let tiles = lands.get(n);
    if (!tiles) {
      tiles = [...after.tiles];
      for (const [i, track] of land) tiles[i] = now(track, t)!;
      lands.set(n, tiles);
    }
    return tiles;
  };
  const board: PlayedBoard = {
    before, after, moments, total: times.at(-1)!,
    at(t) {
      const n = passed(times, t);
      let view = stages.get(n);
      if (!view) {
        const cities = [...after.cities, ...gone.map((x) => x.c)].flatMap((c) => { const track = towns.get(c.id); return (track ? now(track, t) : c) ?? []; });
        view = {
          ...after, cities, tiles: tilesAt(t),
          units: settlers.some((x) => t < x.t) ? [...after.units, ...settlers.filter((x) => t < x.t).map((x) => x.unit)] : after.units,
          barbarian_camps: camps.length ? [...(after.barbarian_camps ?? []).filter((c) => !camps.some((x) => !x.gone && x.camp === c && t < x.t)), ...camps.filter((x) => x.gone && t < x.t).map((x) => x.camp)] : after.barbarian_camps,
          players: ages && t < agesAt ? players : after.players,
        };
        stages.set(n, view);
      }
      return view;
    },
    again: (next) => playedBoard(events, before, after, start, next, moments && retimed(moments, next)) ?? { ...board, total: 0, at: () => after },
  };
  return board;
}

/** The captures, and the land that goes with them, moved to when the plan now takes each town. */
function retimed(moments: MomentPlan, plan: CombatPlan): MomentPlan {
  const flips = moments.flips.map((f) => ({ ...f, t: captureTime(plan, f.at) ?? f.t }));
  const tiles = moments.tiles.map((x) => x.after === undefined ? x : { ...x, t: (captureTime(plan, x.origin) ?? x.t - x.after) + x.after });
  return { ...moments, flips, tiles };
}
