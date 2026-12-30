// The staged late race (e2e/raceHolds.ts) against the engine: its missions could have been done where and when it says.
import { describe, expect, it } from 'vitest';
import { HISTORY, RACERS, raceSave, TURN } from '../../e2e/raceHolds';
import { Game } from '../wasm-pkg/legatum.js';
import '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { missionText } from './catalog';

interface Raw { cities: Record<string, { owner: number; founder: number; founded_turn: number }>; players: { missions?: Record<string, Record<string, unknown>> }[] }
const viewOf = (game: string, seat: number) => { const g = Game.load(game); try { return JSON.parse(g.view(seat)) as PlayerView; } finally { g.free(); } };
/** Deeds that pass: they held on the day, and the map need not show them now. */
const PASSING = /^(Station|Join the city|Have Open Borders|Raise the Warbands)/;

describe.each(Object.entries(RACERS))('the staged race: %s', (_, seat) => {
  const game = (JSON.parse(raceSave({ [seat]: 3 })) as { game: string }).game, raw = JSON.parse(game) as Raw;
  const history = HISTORY[seat]!.map(([chapter, route, city, , started, end]) => ({ chapter, route, city, started, end: end || TURN - 3 }));

  it('scores 10 VP and holds, by the engine', () => {
    const view = viewOf(game, 0), row = view.standings.find((r) => r.team === seat)!;
    expect([row.vp, row.victory_hold?.turns_held]).toEqual([10, 3]);
    expect(view.missions!.filter((m) => m.player === seat && m.status === 'scored')).toHaveLength(10);
  });

  it('follows the order missions open in, two at a time, in cities that stood', () => {
    for (const m of history) {
      expect(m.started, 'the city stood').toBeGreaterThan(raw.cities[m.city]!.founded_turn);
      expect(m.end).toBeGreaterThan(m.started);
      if (m.chapter > 1) expect(history.some((o) => o.chapter === m.chapter - 1 && o.end <= m.started), `${m.chapter}.${m.route} was open`).toBe(true);
      const together = history.filter((o) => o !== m && o.started <= m.started && o.end > m.started);
      expect(together.length, `${m.chapter}.${m.route}: at most two under way`).toBeLessThan(2);
      expect(together.map((o) => o.city), 'each in its own city').not.toContain(m.city);
    }
  });

  it('has the records and prize buildings the engine leaves when it completes the missions itself', () => {
    // The same position with all ten under way, their deeds counted, and every seat human, so no computer plans the turn.
    const own = raw.players[seat]!.missions!;
    const open = Object.fromEntries(HISTORY[seat]!.map(([chapter, route, , , , , counts, taken]) => {
      const slot = (chapter - 1) * 2 + route, { done: _done, scoring: _scoring, ...record } = own[slot]!;
      return [slot, { ...record, active: true, counts, ...(taken && { taken }) }];
    }));
    const g = Game.load(game.replace(JSON.stringify(own), JSON.stringify(open)).replaceAll('"is_human":false', '"is_human":true'));
    const { events } = JSON.parse(g.end_turn('{}')) as { events: { type: string; player: number; chapter: number; route: number; prize?: { kind: string } }[] };
    const after = (JSON.parse(g.save()) as Raw).players[seat]!.missions!;
    g.free();
    // The rest stay open: they need a passing deed, which the map no longer shows (`PASSING`).
    const completed = events.filter((e) => e.type === 'MissionCompleted' && e.player === seat);
    expect(completed.length).toBeGreaterThanOrEqual(5);
    for (const { chapter, route, prize } of completed) {
      const slot = (chapter - 1) * 2 + route, { base_gold: _gold, ...record } = after[slot]!;
      expect(record, `${chapter}.${route}`).toEqual({ ...own[slot], done: TURN });
      // The engine hands over a building only where it is missing.
      expect(prize?.kind, `${chapter}.${route}: its prize already stands`).not.toBe('Building');
    }
  });

  it('has every deed done, and a site the engine accepts', () => {
    for (const [chapter, route, city, , , , counts, taken] of HISTORY[seat]!) {
      const slot = (chapter - 1) * 2 + route, at = `${chapter}.${route}`;
      const again = (record: Record<string, unknown> | null) => {
        const own = raw.players[seat]!.missions!, before = JSON.stringify(own);
        const { [slot]: _gone, ...rest } = own;
        return viewOf(game.replace(before, JSON.stringify(record ? { ...rest, [slot]: record } : rest)), seat);
      };
      const { done: _done, scoring: _scoring, ...open } = raw.players[seat]!.missions![slot]!;
      const under = again({ ...open, active: true, counts, ...(taken && { taken }) }).missions!.find((m) => m.player === seat && m.chapter === chapter && m.route === route)!;
      const words = missionText(under && viewOf(game, seat).players.find((p) => p.id === seat)!.faction, chapter, route)!.deeds;
      under.deeds!.forEach((d, i) => { if (!PASSING.test(words[i]!)) expect(d.done, `${at}: ${words[i]}`).toBe(true); });
      const fresh = again(null).missions!.find((m) => m.player === seat && m.chapter === chapter && m.route === route)!;
      expect(fresh.cities!.find((c) => c.city === city)?.blocker, `${at}: its city fits`).toBeUndefined();
    }
  });
});
