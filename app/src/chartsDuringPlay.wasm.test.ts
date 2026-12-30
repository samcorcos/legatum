// The charts during play and ending a game early, on the real engine: a late eight-empire save.
import { currentGame } from './test/currentSave.mjs';
import { existsSync, readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { outcomeFor } from './gameOutcome';
import { growthMetrics, hasCharts, liveCharts, postGame } from './postgame';
import { buildTracks } from './vp';
import { WasmClient } from './wasmClient';

const available = existsSync(fileURLToPath(new URL('./wasm-pkg/legatum.js', import.meta.url)));
const saveUrl = new URL('../e2e/saves/p895-athens-bomber-1916.current.legatum.gz', import.meta.url);
const save = () => currentGame((JSON.parse(gunzipSync(readFileSync(fileURLToPath(saveUrl))).toString('utf8')) as { game: string }).game);

describe.skipIf(!available)('charts during play (WASM)', () => {
  let client: WasmClient;
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ './wasm-pkg/legatum.js' as string);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    client = new WasmClient(mod.Game);
  });

  it('draws every measure for the empires you know, and only VP for one you have not met', () => {
    client.load(save());
    const view = client.view(0);
    expect(view.finished).toBe(false);
    expect(hasCharts(view)).toBe(true);
    const pg = liveCharts(view)!;
    expect(pg.empires).toHaveLength(8);
    // This player has not met three rivals: last in the list, unnamed, and left out of the statistics.
    expect(pg.empires.map((e) => !!e.unmet)).toEqual([false, false, false, false, false, true, true, true]);
    const strangers = pg.empires.filter((e) => e.unmet);
    for (const e of strangers) expect(e).toMatchObject({ name: 'Not met yet', label: 'Not met yet' });
    expect(pg.stats.map((r) => r.empire.id).sort()).toEqual(pg.empires.filter((e) => !e.unmet).map((e) => e.id).sort());
    expect(growthMetrics(view.history!)).toEqual(['cities', 'population', 'science', 'techs', 'gold', 'army']);
    const turns = view.history!.empires[0]!.vp.length;
    for (const e of pg.empires) {
      const series = view.history!.empires[e.id]!;
      expect(series.vp).toHaveLength(turns);
      // This save predates the territory and production records, so those two measures are not offered.
      for (const m of growthMetrics(view.history!)) {
        expect(series[m] ?? [], `${m} of empire ${e.id}`).toHaveLength(e.unmet ? 0 : turns);
      }
    }
    // A city an unmet rival won or lost names only the side this player knows; the known side's counts stay whole.
    const strange = new Set(strangers.map((e) => e.id));
    const sides = view.history!.chronicle!.flatMap((c) => c.kind === 'Captured' || c.kind === 'Razed' ? [c.by, c.from] : []);
    expect(sides.length).toBeGreaterThan(0);
    expect(sides.filter((id) => strange.has(id))).toEqual([]);
    const live = new Map(pg.stats.map((r) => [r.empire.id, [r.founded, r.captured, r.lost, r.wars]]));
    client.endEarly();
    for (const r of postGame(client.view(0))!.stats) {
      if (live.has(r.empire.id)) expect([r.founded, r.captured, r.lost, r.wars], r.empire.name).toEqual(live.get(r.empire.id));
    }
    // The record during play holds no replay and marks no city.
    expect(pg.markers).toEqual([]);
    expect(view.history!.owner_deltas ?? []).toEqual([]);
  });

  it('End game finishes with no winner, keeps the whole record, and reads "Game ended"', () => {
    client.load(save());
    const turn = client.view(0).turn;
    client.endEarly();
    const view = client.view(0);
    expect(view).toMatchObject({ finished: true, ended_early: true, winner: null });
    expect(postGame(view)!.empires.some((e) => e.unmet)).toBe(false);
    const o = outcomeFor(view, buildTracks(view), { myId: 0, defeated: false, observer: false, holdTurns: 10 });
    expect(o).toMatchObject({ title: 'Game ended', tone: 'draw', reason: 'The game was ended before anyone won.' });
    // It stays ended in its save.
    const again = client.save();
    client.load(again);
    expect(client.view(0)).toMatchObject({ finished: true, ended_early: true, turn: view.turn });
    expect(view.turn).toBeGreaterThanOrEqual(turn);
  });
});
