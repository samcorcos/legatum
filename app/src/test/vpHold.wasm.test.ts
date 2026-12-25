// Winning by VP means holding the target: how the engine resolves a hold and shows it to the UI.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Event } from '../types';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { holdFixture, type HoldSpec } from './vpHoldFixture';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
const THREES = [0, 0, 0, 1, 1, 1];
const HOLD_EVENTS = ['VictoryHoldStarted', 'VictoryHoldBroken', 'GameWon', 'GameDrawn', 'PlayerEliminated'];
const relevant = (events: Event[]) => events.filter((e) => HOLD_EVENTS.includes(e.type));

function play(spec: HoldSpec) {
  const s = holdFixture(spec);
  const core = makeCore();
  core.load(coreFixture(s));
  /** End one turn with no orders. A hold is public: every seat is told the same. */
  const step = () => {
    const out = core.endTurn({});
    for (const p of s.players) expect(relevant(out.events_by_player?.[p.id] ?? []), `seat ${p.id}`).toEqual(relevant(out.events));
    return out;
  };
  return { core, step, standing: (team: number) => core.view(0).standings.find((x) => x.team === team)! };
}

describe.skipIf(!available)('WASM VP hold behavior', () => {
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('starts a hold on the turn the target is reached: event and public view field', () => {
    const { step, standing, core } = play({ teams: THREES, cities: { 0: 4 }, bonusEra: [0] });
    expect(standing(0).victory_hold ?? null).toBeNull();
    const out = step();
    expect(relevant(out.events)).toEqual([expect.objectContaining({ type: 'VictoryHoldStarted', team: 0, target: standing(0).target, turns_needed: 10 })]);
    expect(standing(0).victory_hold).toEqual({ turns_held: 1, turns_needed: 10 });
    expect(standing(1).victory_hold ?? null).toBeNull();
    // Every other seat sees the same.
    expect(core.view(4).standings.find((x) => x.team === 0)!.victory_hold).toEqual({ turns_held: 1, turns_needed: 10 });
  });

  it('wins after holding for 10 turn ends', () => {
    const needed = 10;
    const { step, standing } = play({ teams: THREES, cities: { 0: 4 }, bonusEra: [0] });
    for (let turn = 1; turn < needed; turn++) {
      const out = step();
      expect(out.finished).toBe(false);
      expect(standing(0).victory_hold).toEqual({ turns_held: turn, turns_needed: needed });
    }
    const last = step();
    expect(last.finished).toBe(true);
    expect(last.winner).toBe(0);
    expect(relevant(last.events)).toEqual([expect.objectContaining({ type: 'GameWon', team: 0, reason: expect.stringContaining(`for ${needed} turns`) })]);
  });

  it('dropping below the target ends the hold, with an event', () => {
    const { step, standing } = play({ teams: THREES, holds: { 0: 4 } });
    expect(standing(0).victory_hold).toEqual({ turns_held: 4, turns_needed: 10 });
    const target = standing(0).target;
    const out = step();
    expect(relevant(out.events)).toEqual([{ type: 'VictoryHoldBroken', team: 0, turns_held: 4, vp: standing(0).vp, target }]);
    expect(standing(0).victory_hold ?? null).toBeNull();
    // Stays quiet afterwards.
    expect(relevant(step().events)).toEqual([]);
  });

  it('elimination is instant, ahead of an unfinished hold', () => {
    const { step } = play({ teams: THREES, holds: { 0: 3 }, noSettler: [3, 4, 5] });
    const out = step();
    expect(out.finished).toBe(true);
    expect(relevant(out.events).map((e) => e.type)).toEqual(['PlayerEliminated', 'PlayerEliminated', 'PlayerEliminated', 'GameWon']);
    expect(out.winner).toBe(0);
  });

  it('an eliminated holder loses its hold with an event and the game goes on', () => {
    const { step, standing } = play({ teams: [0, 0, 0, 1, 1, 1, 2], holds: { 0: 3 }, noSettler: [0, 1, 2], oneShort: [6] });
    const out = step();
    expect(out.finished).toBe(false);
    expect(relevant(out.events).filter((e) => e.type === 'VictoryHoldBroken')).toEqual([expect.objectContaining({ team: 0, turns_held: 3 })]);
    expect(standing(0).victory_hold ?? null).toBeNull();
  });

  it('teams completing the same turn: the higher VP wins', () => {
    const { step, standing } = play({ teams: THREES, holds: { 0: 9, 1: 9 }, cities: { 0: 4 }, bonusEra: [0, 1, 3] });
    const out = step();
    expect(standing(0).vp).toBeGreaterThan(standing(1).vp);
    expect(out.winner).toBe(0);
    expect(relevant(out.events)).toEqual([expect.objectContaining({ type: 'GameWon', team: 0 })]);
  });

  it('teams completing the same turn on equal VP: the larger population wins', () => {
    // Both teams hold an extra scored Age card: equal VP, 4 against 3 population.
    const { step, standing, core } = play({ teams: THREES, holds: { 0: 9, 1: 9 }, cities: { 0: 4, 3: 3 }, bonusEra: [0, 3] });
    const out = step();
    expect(standing(0).vp).toBe(standing(1).vp);
    expect(out.winner).toBe(0);
    expect(relevant(out.events)).toEqual([expect.objectContaining({ type: 'GameWon', team: 0 })]);
  });

  it('teams completing the same turn on equal VP and population draw', () => {
    const { step, standing } = play({ teams: THREES, holds: { 0: 9, 1: 9 }, cities: { 0: 3, 3: 3 }, bonusEra: [0, 3] });
    expect(standing(0).vp).toBe(standing(1).vp);
    const out = step();
    expect(out.finished).toBe(true);
    expect(out.winner).toBeNull();
    expect(relevant(out.events)).toEqual([expect.objectContaining({ type: 'GameDrawn' })]);
  });

  it('a hold carried through a save and load keeps counting', () => {
    const { step, standing, core } = play({ teams: THREES, cities: { 0: 4 }, bonusEra: [0] });
    step(); step(); step();
    core.load(core.save());
    expect(standing(0).victory_hold).toEqual({ turns_held: 3, turns_needed: 10 });
    step();
    expect(standing(0).victory_hold).toEqual({ turns_held: 4, turns_needed: 10 });
  });
});
