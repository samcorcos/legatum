// Browser-only event fixture. Production models and UI render the events; no media is mocked.
import { BARBARIAN, FixtureClient } from '../src/test/fixtureEngine';
import { useGame } from '../src/store';
import { FACTIONS, UNIT_KINDS } from '../src/data';
import { isAircraft } from '../src/airText';
import { unitIntroId, unitIntroMoments, baselineUnitIntros } from '../src/celebrate/unitIntroModel';
import { missionBegunMoments } from '../src/celebrate/missionFilmModel';
import { momentsForTurn } from '../src/celebrate/moments';
import { useCombatFx } from '../src/feel';
import { useSound } from '../src/feel/soundPreferences';
import { gameOverCoreSave } from '../src/test/gameOverFixture';
import type { Event, Faction, UnitKind, BuildingKind } from '../src/types';

export const identities = [...new Map(FACTIONS.flatMap(faction => UNIT_KINDS.flatMap(kind => {
  const id = unitIntroId(kind, faction); return id ? [[id, { id, kind, faction }] as const] : [];
}))).values()];
let serial = 0;
export async function inject(options: { kind?: UnitKind; faction?: Faction; mode?: 'build'|'buy'|'upgrade'|'failed'|'repeat'|'load'; era?: number; opening?: boolean; outcome?: 'victory'|'rival-victory'; meeting?: Faction; eliminated?: Faction; /** Constantinople falls and its other cities become barbarian camps. */ cascade?: boolean; wonder?: BuildingKind; missionBegun?: { chapter: number; route: number }; queue?: boolean; animations?: boolean; muted?: boolean } = {}) {
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', options.faction ?? 'India', 'Rome', 'Player', 'Rival');
  setup.players[1].is_human = false;
  await client.newGame(setup);
  client.endTurn({});
  if (options.outcome) client.load(gameOverCoreSave(options.outcome));
  const before = structuredClone(client.view(0));
  const after = structuredClone(before);
  after.turn = options.opening ? 1 : 20 + ++serial;
  const city = after.cities.find(c => c.owner === after.me)!;
  const events: Event[] = [];
  const history: string[] = [];
  if (options.kind) {
    const kind = options.kind, id = 9000 + serial;
    const unit = isAircraft(kind) ? { id, owner: after.me, kind, city: city.id, hp: 100 }
      : { ...after.units.find(u => u.owner === after.me)!, id, kind };
    if (options.mode !== 'failed') {
      if (isAircraft(kind)) after.aircraft = [...(after.aircraft ?? []), unit as NonNullable<typeof after.aircraft>[number]];
      else after.units.push(unit as typeof after.units[number]);
    }
    if (options.mode === 'upgrade') {
      if (isAircraft(kind)) before.aircraft = [...(before.aircraft ?? []), { ...unit, kind: kind === 'Biplane' ? 'Fighter' : 'Biplane' } as NonNullable<typeof before.aircraft>[number]];
      else before.units.push({ ...unit, kind: kind === 'Spearman' ? 'Swordsman' : 'Spearman' } as typeof before.units[number]);
      events.push({ type: 'UnitUpgraded', owner: after.me, unit: id, to: kind, gold: 10 });
    } else if (options.mode === 'buy') events.push({ type: 'ItemBought', owner: after.me, city: city.id, item: { kind: 'Unit', unit: kind }, gold: 10 });
    else events.push({ type: 'ProductionCompleted', owner: after.me, city: city.id, item: { kind: 'Unit', unit: kind } });
    if (options.mode === 'repeat' || options.mode === 'load') history.push(...baselineUnitIntros([after]));
  }
  if (options.era) events.push({ type: 'EraEntered', player: after.me, era: options.era, first: false });
  if (options.wonder) events.push({ type: 'ProductionCompleted', owner: after.me, city: city.id, item: { kind: 'Wonder', building: options.wonder, tile: city.pos } });
  if (options.missionBegun) {
    const { chapter, route } = options.missionBegun;
    before.missions = [{ player: after.me, chapter, route, status: 'available' }];
    after.missions = [{ player: after.me, chapter, route, status: 'active', city: city.id, city_name: city.name }];
    events.push({ type: 'MissionBegun', player: after.me, chapter, route, city: city.id, name: city.name });
  }
  if (options.meeting) {
    const rival = after.players.find(p => p.team !== after.team)!;
    rival.faction = options.meeting;
    before.diplomacy!.met = (before.diplomacy!.met ?? []).filter(t => t !== rival.team);
    after.diplomacy!.met = [...(before.diplomacy!.met ?? []), rival.team];
  }
  if (options.eliminated) {
    const rival = after.players.find(p => p.team !== after.team)!;
    // Swapped, so no two empires share a people (their names would then carry the player's too).
    for (const p of after.players) if (p.faction === options.eliminated) p.faction = rival.faction;
    rival.faction = options.eliminated;
    after.winner = null;
    for (const v of [before, after]) if (v.diplomacy) v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), rival.team])];
    if (options.cascade) events.push(
      { type: 'CityCaptured', city: city.id, from: rival.id, to: after.me, decisive: [rival.id] },
      { type: 'CapitalFell', player: rival.id, captor: after.me, capital: city.id, cities: [7001, 7002], camps: true },
      ...[7001, 7002].map((id): Event => ({ type: 'CityRazed', city: id, from: rival.id, by: BARBARIAN, at: city.pos })),
      { type: 'PlayerEliminated', player: rival.id, rebels: 3 },
    );
    else events.push(
      { type: 'CityCaptured', city: city.id, from: rival.id, to: after.me, decisive: [rival.id] },
      { type: 'PlayerEliminated', player: rival.id, rebels: 3 },
    );
  }
  const moments = [...momentsForTurn(events, after.me, before, after), ...unitIntroMoments(events, before, after, history), ...missionBegunMoments(events, before, after)];
  if (options.queue && moments.length) moments.push({ ...moments.at(-1)!, id: 'queued-second', unitIntro: { id: 'archer', kind: 'Archer', faction: 'India' } });
  useCombatFx.getState().update({ enabled: options.animations !== false });
  useSound.getState().update({ muted: options.muted ?? false });
  useGame.setState({ client, humans: [0], views: [after], screen: 'game', booted: true, seat: 0,
    orders: [[]], errors: [[]], ready: [false], selection: null, mode: 'normal', reportOpen: false,
    techOpen: false, vpExpanded: false, busy: null, error: null, anim: null, net: null,
    introSeats: options.opening ? [0] : [], outcomeDismissed: false, outcomeStage: 'reveal',
    focus: { hex: city?.pos ?? { q: 0, r: 0 }, seq: serial },
    report: { turn: after.turn - 1, hash: `cinematic-${serial}`, events: [events], moments: [moments], lines: [[]] },
  });
  return { count: moments.length, history };
}
