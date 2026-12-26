// @vitest-environment happy-dom
// Parity of the Rust game report (`crates/client/src/postgame.rs`, the iPhone app's) with the web's model
// (`postgame.ts`) and what its phone page picks from it (`mobile/moments/GameReportPage.tsx`), for every seat.
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { ageName, ERA_NAMES } from './data';
import { upperFirst } from './plural';
import { drawnLength, growthMetrics, METRICS, postGame, seriesOf, storyOf, type Metric } from './postgame';
import { withThe } from './resources';
import { postGameSave, type PostGameFixture } from './test/postGameFixture';
import type { PlayerView } from './types';

const PKG = path.resolve(__dirname, 'wasm-pkg');
const available = existsSync(path.join(PKG, 'legatum.js'));

interface Engine {
  client_call(view: string, request: string): string;
  load(save: string): { view(player: number): string };
}
interface Entry { turn: number; icon: string; text: string; tone: string }
type Marked = Entry & { mark: string };
interface Report {
  team_total: { name: string; value: string } | null;
  standings: { faction: string; name: string; fate: string | null; value: string; mine: boolean; alive: boolean }[];
  story: Entry[];
  measures: { label: string; icon: string; note: string; first_turn: number; last_turn: number; target: number | null; high: number; spoken: string; lines: { name: string; mine: boolean; values: number[]; last: string }[] }[];
  tallies: { faction: string; name: string; text: string; mine: boolean }[];
  battles: Entry[];
}

const fmt = (n: number) => Math.abs(n) >= 10_000 ? `${Math.round(n / 1000)}k` : n.toLocaleString('en-US');
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** What the web's phone report shows, in the Rust report's shape. */
function web(view: PlayerView): Omit<Report, 'measures' | 'team_total'> & { measures: Omit<Report['measures'][number], 'note' | 'high' | 'spoken'>[] } {
  const pg = postGame(view)!;
  const h = view.history!;
  const entry = ({ turn, icon, text, tone }: Entry) => ({ turn, icon, text, tone });
  const stat = new Map(pg.stats.map((s) => [s.empire.id, s]));
  return {
    standings: pg.empires.map((e) => ({
      // The web's page also says "Still standing".
      faction: e.faction, name: e.label, fate: e.winner ? 'Won the game' : e.fell !== undefined ? `Fell on turn ${e.fell}` : null,
      value: pg.scored ? `Score ${fmt(stat.get(e.id)!.score)}` : `${fmt(stat.get(e.id)!.vp)} VP`, mine: e.mine, alive: e.alive,
    })),
    story: storyOf(pg.timeline).map(entry),
    measures: (['vp', ...growthMetrics(h)] as Metric[]).map((m) => ({
      label: METRICS[m].label, icon: METRICS[m].icon, first_turn: pg.firstTurn, last_turn: pg.lastTurn, target: m === 'vp' ? pg.target : null,
      lines: pg.empires.map((e) => ({ e, all: seriesOf(h, m, e.id) }))
        .sort((a, b) => (b.all.at(-1) ?? 0) - (a.all.at(-1) ?? 0))
        .map(({ e, all }) => ({ name: e.label, mine: e.mine, values: all.slice(0, drawnLength(pg, h, e.id)), last: fmt(all.at(-1) ?? 0) })),
    })),
    tallies: pg.stats.filter((s) => s.wars || s.captured || s.lost).map((s) => ({
      faction: s.empire.faction, name: s.empire.label, mine: s.empire.mine,
      text: [plural(s.wars, 'war', 'wars'), ...(s.captured ? [`${plural(s.captured, 'city', 'cities')} taken`] : []),
        ...(s.lost ? [s.captured ? `${s.lost} lost` : `${plural(s.lost, 'city', 'cities')} lost`] : [])].join(' · '),
    })),
    battles: pg.timeline.filter((t) => ['War', 'Captured', 'Razed'].includes(t.kind)).map((t) => ({ ...entry(t), icon: t.kind === 'War' ? 'ui-tally-battle' : 'ui-tally-city' })),
  };
}

describe.skipIf(!available)('the Rust game report agrees with the web', () => {
  let Game: Engine;
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ path.join(PKG, 'legatum.js'));
    await mod.default({ module_or_path: readFileSync(path.join(PKG, 'legatum_bg.wasm')) });
    Game = mod.Game as Engine;
  });

  it.each<PostGameFixture>(['swiss-win', 'rival-win'])('%s, from every seat', (fixture) => {
    const game = Game.load(postGameSave(fixture).game);
    for (let seat = 0; seat < 8; seat++) {
      const text = game.view(seat);
      const view = JSON.parse(text) as PlayerView;
      const rust = JSON.parse(Game.client_call(text, '{"m":"game_report"}')) as Report;
      const expected = web(view);
      expect(rust).toMatchObject(expected);
      expect(rust.measures[0].high).toBe(Math.max(1, expected.measures[0].target ?? 0, ...expected.measures[0].lines.flatMap((l) => l.values)));
    }
  });

  it('says what a later Age card was worth, and whose city a teammate lost', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const [mate, foe] = view.players.filter((p) => p.id !== view.me);
    mate.team = view.team;
    const turn = 203;
    view.history!.chronicle = [
      { kind: 'Objective', turn, player: view.me, era: 5, objective: 'Tribute: pay 900 Gold' },
      { kind: 'Objective', turn, player: view.me, era: 8, objective: 'Tribute: pay 1,900 Gold' },
      { kind: 'Razed', turn, by: foe.id, from: mate.id, city: 'Alpha' },
      { kind: 'Razed', turn, by: foe.id, from: mate.id, city: 'Beta', bombed: true },
      { kind: 'Razed', turn, by: foe.id, from: view.me, city: 'Gamma' },
      { kind: 'Razed', turn, by: foe.id, from: view.me, city: 'Delta', bombed: true },
    ];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    const expected = web(view);
    const name = (id: number) => withThe(postGame(view)!.empires.find((e) => e.id === id)!.label);
    const Foe = upperFirst(name(foe.id));
    const lost = [
      `${Foe} sacked Alpha, a city of ${name(mate.id)}`,
      `${Foe} bombarded Beta to ruins (a city of ${name(mate.id)})`,
      `${Foe} sacked Gamma, one of your cities`,
      `${Foe} bombarded Delta to ruins (one of your cities)`,
    ];
    for (const [side, report] of Object.entries({ web: expected, rust })) {
      expect.soft(report.story.map((t) => t.text), side).toEqual([
        `You scored the ${ageName(ERA_NAMES[4])} with Tribute (+1 VP)`, `You scored the ${ageName(ERA_NAMES[7])} with Tribute (+2 VP)`, ...lost]);
      expect.soft(report.battles.map((t) => t.text), side).toEqual(lost);
    }
    expect(rust).toMatchObject(expected);
  });

  it.each([
    ['held 21 of 20 VP for 8 turns', ' by holding the 20 VP target for 8 turns'],
    ['has the most VP (8) at the turn limit', ' with the most VP (8) at the turn limit'],
    ['has the highest score (12400) at the turn limit', ' with the highest score (12,400) at the turn limit'],
    ["holds the last capital: every rival's capital has fallen", ' by holding the last capital'],
    ['is the last team standing', ' as the last team standing'],
    ['won another way', ''],
  ])('tells a win for you, your team and a rival: %s', (reason, how) => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const line = (winner: number) => {
      view.history!.chronicle = [{ kind: 'Won', turn: 203, team: winner, reason: `Player ${reason}` }];
      const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
      expect(rust.story).toMatchObject(web(view).story);
      return rust.story[0]!.text;
    };
    expect(line(0)).toBe(`You won${how}`);
    expect(line(2)).toBe(`Sparta won${how}`);
    view.players.find((p) => p.id === 1)!.team = 0;
    expect(line(0)).toBe(`Your team won${how}`);
  });

  it('keeps the two sides of a peace or an undeclared war apart', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const [ally, foe] = view.players.filter((p) => p.team !== view.team);
    ally.faction = 'Inca';
    const sides = [[ally.team, foe.team], [ally.team, view.team], [view.team, ally.team]];
    view.history!.chronicle = sides.flatMap(([a, b]) => [{ kind: 'Peace' as const, turn: 203, a, b }, { kind: 'War' as const, turn: 203, a, b }]);
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust).toMatchObject(web(view));
    expect(rust.battles.map((t) => t.text).slice(1)).toEqual(['The Inca went to war with you', 'You went to war with the Inca']);
  });

  it('gives a plural people a plural verb', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    view.players.find((p) => p.id === 5)!.faction = 'Inca';
    view.history!.chronicle = [{ kind: 'Eliminated', turn: 203, player: 5 }, { kind: 'Eliminated', turn: 203, player: 3 }, { kind: 'Goal', turn: 203, player: 5 }, { kind: 'Goal', turn: 203, player: 3 }, { kind: 'Goal', turn: 203, player: view.me }];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust).toMatchObject(web(view));
    expect(rust.story.map((t) => t.text)).toEqual(['The Inca were eliminated', 'Athens was eliminated',
      expect.stringMatching(/^The Inca completed their goal: /), expect.stringMatching(/^Athens completed its goal: /), expect.stringMatching(/^You completed your goal: /)]);
  });

  it('tells the biggest moments of a long game, not only its last eight', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const foe = view.players.find((p) => p.id !== view.me)!;
    view.history!.chronicle = [
      { kind: 'Founded', turn: 1, player: view.me, city: 'Bern' },
      { kind: 'War', turn: 20, a: view.team, b: foe.team, by: foe.team },
      { kind: 'Captured', turn: 25, by: foe.id, from: view.me, city: 'Bern' },
      ...[30, 31, 32, 33, 34, 35, 36, 37, 38].map((turn) => ({ kind: 'Captured' as const, turn, by: view.me, from: foe.id, city: `City ${turn}` })),
      { kind: 'Razed', turn: 40, by: view.me, from: foe.id, city: 'City 38', ordered: true },
      ...[41, 42, 43, 44, 45, 46, 47, 48].map((turn) => ({ kind: 'Founded' as const, turn, player: view.me, city: `Town ${turn}` })),
      { kind: 'Won', turn: 202, team: view.team, reason: 'Player 1 is the last team standing' },
    ];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust).toMatchObject(web(view));
    expect(rust.story.map((t) => t.turn)).toEqual([25, 30, 31, 32, 33, 34, 35, 202]);
  });

  it('says when a rival started the hold that beat you, however much you won and lost', () => {
    const view = JSON.parse(Game.load(postGameSave('rival-win').game).view(0)) as PlayerView;
    const foe = view.winner!, from = view.players.find((p) => p.team === foe)!.id;
    view.history!.chronicle = [
      { kind: 'HoldStarted', turn: 100, team: foe }, { kind: 'HoldBroken', turn: 104, team: foe },
      ...[110, 111, 112, 113, 114, 115, 116, 117, 118].map((turn) => ({ kind: 'Captured' as const, turn, by: view.me, from, city: `City ${turn}` })),
      { kind: 'HoldStarted', turn: 239, team: foe },
      { kind: 'Won', turn: 248, team: foe, reason: 'AI 2 held 10 of 10 VP for 10 turns' },
    ];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust).toMatchObject(web(view));
    expect(rust.story.map((t) => t.turn)).toEqual([110, 111, 112, 113, 114, 115, 239, 248]);
  });

  it('says a hold ended because its holder was eliminated, not that its VP fell', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const [mate, foe] = view.players.filter((p) => p.id !== view.me);
    const ended = (team: number, ...fallen: number[]) => {
      view.history!.chronicle = [...fallen.map((player) => ({ kind: 'Eliminated' as const, turn: 90, player })), { kind: 'HoldBroken', turn: 90, team }];
      const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
      expect(rust).toMatchObject(web(view));
      return rust.story.at(-1)!.text;
    };
    const name = postGame(view)!.empires.find((e) => e.id === foe.id)!.label;
    expect(ended(foe.team)).toBe(`${name} fell below the VP target, so the hold ended`);
    expect(ended(foe.team, foe.id)).toMatch(new RegExp(`^${name} (was|were) eliminated, so the hold ended$`));
    expect(ended(view.team, view.me)).toBe('Your empire fell, so the hold ended');
    // With a teammate still standing, the team lost the hold on VP.
    mate.team = view.team;
    expect(ended(view.team, mate.id)).toBe('Your team fell below the VP target, so the hold ended');
    expect(ended(view.team, mate.id, view.me)).toBe('Your team was eliminated, so the hold ended');
    // Two empires on a rival team are plural.
    mate.team = foe.team;
    expect(ended(foe.team, mate.id, foe.id)).toMatch(/ and .+ were eliminated, so the hold ended$/);
  });

  it('counts a city you took and then razed as taken, not lost', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const foe = view.players.find((p) => p.id !== view.me)!;
    view.history!.chronicle = [
      { kind: 'Captured', turn: 30, by: view.me, from: foe.id, city: 'Alpha' },
      { kind: 'Razed', turn: 31, by: view.me, from: foe.id, city: 'Alpha', ordered: true },
    ];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    for (const report of [rust, web(view)]) {
      expect(Object.fromEntries(report.tallies.map((t) => [t.mine, t.text]))).toEqual({ true: '0 wars · 1 city taken', false: '0 wars · 1 city lost' });
      expect(report.battles).toHaveLength(2);
    }
  });

  it('sums the winning team over its members, and draws no target, with two empires a team', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    view.players.forEach((p) => { p.team = Math.floor(p.id / 2); });
    view.standings = [0, 1, 2, 3].map((team) => ({ ...view.standings[0]!, team, members: [2 * team, 2 * team + 1], target: 20 }));
    const report = (over: Partial<PlayerView>) => {
      const v = { ...view, ...over };
      const rust = JSON.parse(Game.client_call(JSON.stringify(v), '{"m":"game_report"}')) as Report;
      expect(rust).toMatchObject(web(v));
      return rust;
    };
    const vp = view.history!.empires.map((e) => e.vp.at(-1)!);
    const won = report({ winner: 0 });
    expect(won.team_total).toEqual({ name: 'Your team', value: `${vp[0]! + vp[1]!} VP` });
    expect(won.measures[0]!.target).toBeNull();
    expect(won.measures[0]!.spoken).not.toContain('target');
    expect(report({ winner: 1 }).team_total).toEqual({ name: expect.stringMatching(/^.+ & .+$/), value: `${vp[2]! + vp[3]!} VP` });
    expect(report({ winner: null }).team_total).toEqual(won.team_total);
    view.players.forEach((p) => { p.score = [['Cities', 1, 600 + p.id]]; });
    expect(report({ winner: 0 }).team_total).toEqual({ name: 'Your team', value: 'Score 1,201' });
  });

  it('marks gains and losses, but not a war you declared', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust.team_total).toBeNull();
    for (const line of [...rust.story, ...rust.battles] as Marked[]) {
      const declared = /^You declared war/.test(line.text);
      expect(line.mark, line.text).toBe(line.tone === 'against' ? 'bad' : line.tone === 'mine' && !declared ? 'good' : '');
    }
    expect((rust.battles as Marked[]).some((b) => /^You declared war/.test(b.text))).toBe(true);
    expect((rust.battles as Marked[]).some((b) => b.mark === 'bad')).toBe(true);
  });

  it('says aloud that the score decided a Blitz game', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    view.players.forEach((p, i) => { p.score = [['Cities', 1, 23_400 - i]]; });
    view.history!.chronicle = [{ kind: 'Won', turn: 203, team: view.team, reason: 'Player 1 has the highest score (23400) at the turn limit' }];
    const rust = JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')) as Report;
    expect(rust).toMatchObject(web(view));
    expect(rust.measures[0].spoken).toMatch(/ The score decided the game\.$/);
    expect(rust.measures[1].spoken).not.toContain('The score');
  });

  it('has nothing to report while the game goes on', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    delete view.history;
    expect(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')).toBe('null');
  });
});
