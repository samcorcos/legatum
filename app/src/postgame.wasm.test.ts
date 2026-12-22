// @vitest-environment happy-dom
// Parity of the Rust game report (`crates/client/src/postgame.rs`, the iPhone app's) with the web's model
// (`postgame.ts`) and what its phone page picks from it (`mobile/moments/GameReportPage.tsx`), for every seat.
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { drawnLength, growthMetrics, METRICS, postGame, seriesOf, type Metric } from './postgame';
import { postGameSave, type PostGameFixture } from './test/postGameFixture';
import type { PlayerView } from './types';

const PKG = path.resolve(__dirname, 'wasm-pkg');
const available = existsSync(path.join(PKG, 'legatum.js'));

interface Engine {
  client_call(view: string, request: string): string;
  load(save: string): { view(player: number): string };
}
interface Entry { turn: number; text: string; tone: string }
interface Report {
  standings: { name: string; fate: string; value: string; mine: boolean; alive: boolean }[];
  story: Entry[];
  measures: { label: string; note: string; first_turn: number; last_turn: number; target: number | null; high: number; lines: { name: string; mine: boolean; values: number[]; last: string }[] }[];
  tallies: { name: string; text: string; mine: boolean }[];
  battles: Entry[];
}

const fmt = (n: number) => (Math.abs(n) >= 10_000 ? `${Math.round(n / 1000)}k` : n.toLocaleString('en-US')).replace('-', '−');
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** What the web's phone report shows, in the Rust report's shape. */
function web(view: PlayerView): Omit<Report, 'measures'> & { measures: Omit<Report['measures'][number], 'note' | 'high'>[] } {
  const pg = postGame(view)!;
  const h = view.history!;
  const entry = ({ turn, text, tone }: Entry) => ({ turn, text, tone });
  const stat = new Map(pg.stats.map((s) => [s.empire.id, s]));
  return {
    standings: pg.empires.map((e) => ({
      name: e.label, fate: e.winner ? 'Won the game' : e.fell !== undefined ? `Fell on turn ${e.fell}` : 'Still standing',
      value: pg.scored ? `Score ${fmt(stat.get(e.id)!.score)}` : `${fmt(stat.get(e.id)!.vp)} VP`, mine: e.mine, alive: e.alive,
    })),
    story: pg.timeline.filter((t) => t.yours || t.major).slice(-8).map(entry),
    measures: (['vp', ...growthMetrics(h)] as Metric[]).map((m) => ({
      label: METRICS[m].label, first_turn: pg.firstTurn, last_turn: pg.lastTurn, target: m === 'vp' ? pg.target : null,
      lines: pg.empires.map((e) => ({ e, all: seriesOf(h, m, e.id) }))
        .sort((a, b) => (b.all.at(-1) ?? 0) - (a.all.at(-1) ?? 0))
        .map(({ e, all }) => ({ name: e.label, mine: e.mine, values: all.slice(0, drawnLength(pg, h, e.id)), last: fmt(all.at(-1) ?? 0) })),
    })),
    tallies: pg.stats.filter((s) => s.wars || s.captured || s.lost).map((s) => ({
      name: s.empire.label, mine: s.empire.mine,
      text: [plural(s.wars, 'war', 'wars'), ...(s.captured ? [`${plural(s.captured, 'city', 'cities')} taken`] : []),
        ...(s.lost ? [s.captured ? `${s.lost} lost` : `${plural(s.lost, 'city', 'cities')} lost`] : [])].join(' · '),
    })),
    battles: pg.timeline.filter((t) => ['War', 'Captured', 'Razed'].includes(t.kind)).map(entry),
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

  it('has nothing to report while the game goes on', () => {
    const view = JSON.parse(Game.load(postGameSave('swiss-win').game).view(0)) as PlayerView;
    delete view.history;
    expect(Game.client_call(JSON.stringify(view), '{"m":"game_report"}')).toBe('null');
  });
});
