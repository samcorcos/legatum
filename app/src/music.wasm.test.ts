// @vitest-environment happy-dom
// Parity of the Rust music choice (`crates/client/src/music.rs`, through `Game.music_call`) with the web's player
// (`feel/sound.ts`): the same views and steps, the same random numbers, the same track playing after each step.
import { currentGame } from './test/currentSave.mjs';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FACTIONS } from './data';
import type { Faction, PlayerView } from './types';

const PKG = path.resolve(__dirname, 'wasm-pkg');
const SAVES = path.resolve(__dirname, '../../crates/wasm/tests/fixtures/saves');
const available = existsSync(path.join(PKG, 'legatum.js'));

interface Choice { mood: 'title' | 'peace' | 'war'; people?: string | null; era: number }
interface Playing { choice: Choice; track: string | null }
interface Engine {
  music_call(request: string): string; client_call(view: string, request: string): string;
  load(save: string): { view(player: number): string };
}

class FakeNode {
  gain = { value: 1, setTargetAtTime() {}, setValueAtTime() {}, linearRampToValueAtTime() {}, cancelScheduledValues() {} };
  connect(n: unknown) { return n; }
}
class FakeContext {
  state = 'running'; currentTime = 0; destination = new FakeNode();
  createGain() { return new FakeNode(); }
  createMediaElementSource() { return new FakeNode(); }
  resume = async () => {};
}
let made: FakeAudio[] = [];
class FakeAudio {
  paused = true; ended = false; currentTime = 0;
  private onEnded = () => {};
  constructor(public src: string) { made.push(this); }
  addEventListener(_: string, fn: () => void) { this.onEnded = fn; }
  async play() { this.paused = false; this.ended = false; }
  pause() { this.paused = true; }
  finish() { this.paused = true; this.ended = true; this.onEnded(); }
}

/** A small seeded generator, so a failure names the step that found it. */
function rng(seed: number) {
  let s = seed;
  return () => { s = (s * 1103515245 + 12345) % 2147483648; return s / 2147483648; };
}

describe.skipIf(!available)('the Rust music choice agrees with the web player', () => {
  let Game: Engine;
  let sound: typeof import('./feel/sound');

  beforeEach(async () => {
    vi.resetModules();
    localStorage.clear();
    made = [];
    vi.stubGlobal('AudioContext', FakeContext);
    vi.stubGlobal('Audio', FakeAudio);
    vi.stubGlobal('fetch', async () => ({ ok: false }));
    const mod = await import(/* @vite-ignore */ path.join(PKG, 'legatum.js'));
    await mod.default({ module_or_path: readFileSync(path.join(PKG, 'legatum_bg.wasm')) });
    Game = mod.Game as Engine;
    sound = await import('./feel/sound');
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  const step = (playing: Playing | null, choose: Choice | null, random: number): Playing =>
    JSON.parse(Game.music_call(JSON.stringify({ tracks: sound.SOUND_MANIFEST.filter((e) => e.mood), playing, choose, random })));
  const choiceOf = (view: PlayerView): Choice => JSON.parse(Game.client_call(JSON.stringify(view), '{"m":"music"}'));

  it('picks from the same pool for every people, mood and era', () => {
    const random = rng(7);
    for (const people of FACTIONS) for (const mood of ['peace', 'war'] as const) for (let era = 1; era <= 9; era++) {
      const pool = sound.musicPool({ mood, people, era });
      // A new people opens on the pool's first track; each end then draws from the rest of it.
      let now = step({ choice: { mood: 'title', era: 1 }, track: sound.TITLE_MUSIC }, { mood, people, era }, 0);
      expect(now.track, `${people} ${mood} ${era}`).toBe(pool[0]);
      for (let i = 0; i < 12; i++) {
        const r = random();
        const want = sound.nextTrack(pool, now.track, () => r);
        now = step(now, null, r);
        expect(now.track, `${people} ${mood} ${era}`).toBe(want);
      }
    }
  });

  it('reads the same mood from real saves, and from their wars, deaths and old all-war games', () => {
    const moods = new Set<string>();
    for (const file of readdirSync(SAVES).filter((f) => f.endsWith('.current.legatum'))) {
      const game = Game.load(currentGame((JSON.parse(readFileSync(path.join(SAVES, file), 'utf8')) as { game: string }).game));
      const first = JSON.parse(game.view(0)) as PlayerView;
      for (const p of first.players.filter((q) => q.id < 64 && q.alive)) {
        const view = JSON.parse(game.view(p.id)) as PlayerView;
        const d = view.diplomacy!;
        const variants: PlayerView[] = [view,
          { ...view, diplomacy: { ...d, relations: d.relations.map((r) => ({ ...r, state: 'Peace' as const })) } },
          { ...view, players: view.players.map((q) => (q.team === view.team ? q : { ...q, alive: false })) },
          { ...view, diplomacy: { ...d, legacy: true } },
          ...d.relations.map((_, i) => ({ ...view, diplomacy: { ...d, relations: d.relations.map((r, j) => ({ ...r, state: i === j ? 'War' as const : 'Peace' as const })) } }))];
        for (const v of variants) {
          const mood = sound.musicForView(v);
          moods.add(mood);
          expect(choiceOf(v), `${file} player ${p.id}`).toEqual({ mood, people: p.faction, era: p.era });
        }
      }
    }
    expect([...moods].sort()).toEqual(['peace', 'war']);
  }, 60_000);

  it('plays the same track after every step of a long session', async () => {
    vi.useFakeTimers();
    const random = rng(11);
    let drawn = 0;
    vi.spyOn(Math, 'random').mockImplementation(() => drawn);
    void sound.unlockSound();
    let now = step(null, { mood: 'title', era: 1 }, 0);
    const view = (war: boolean) => ({
      team: 0, players: [{ id: 0, team: 0, alive: true }, { id: 1, team: 1, alive: true }],
      diplomacy: { legacy: false, relations: [{ a: 0, b: 1, state: war ? 'War' : 'Peace' }] },
    }) as unknown as PlayerView;
    let people: Faction = 'Rome';
    let era = 1;
    let war = false;
    const heard = new Set<string>();
    for (let i = 0; i < 1500; i++) {
      drawn = random();
      const kind = random();
      if (kind < 0.35) {
        made.find((a) => !a.paused)!.finish();
        now = step(now, null, drawn);
      } else if (kind < 0.4) {
        sound.setMusicForView(null);
        now = step(now, { mood: 'title', era: 1 }, drawn);
      } else {
        if (kind < 0.6) war = !war;
        else if (kind < 0.7) era = era % 9 + 1;
        else if (kind < 0.75) people = FACTIONS[Math.floor(random() * FACTIONS.length)];
        sound.setMusicForView(view(war), people, era);
        now = step(now, { mood: war ? 'war' : 'peace', people, era }, drawn);
      }
      vi.advanceTimersByTime(sound.MUSIC_GAP_MS + 200); // Past the silence and the crossfade.
      const playing = made.filter((a) => !a.paused).map((a) => a.src.slice(a.src.indexOf('audio/') + 6));
      expect(playing, `step ${i}`).toEqual([now.track]);
      heard.add(now.track!);
    }
    expect(heard.size).toBeGreaterThan(30);
  });
});
