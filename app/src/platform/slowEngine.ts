// Lockdown Mode on iPhone, iPad and Mac turns the browser's fast JavaScript and WebAssembly compilers off. Letting
// the app skip Lockdown Mode's web restrictions brings WebAssembly back, but the game still runs in a slow
// interpreter there: a game takes many seconds to start and a turn can take 30. No API reports Lockdown Mode, so
// a short integer loop is timed instead: compiled code runs it in a few milliseconds, an interpreter in a hundred or more.
import { useEffect, useState } from 'react';

const ITERATIONS = 4_000_000;
/** Compiled code needs about 2-8 ms on a phone; an interpreter needs ten times that or more. */
const SLOW_MS = 40;

function spin(n: number): number {
  let x = 0;
  for (let i = 0; i < n; i++) {
    x = (x + Math.imul(i, 7)) | 0;
    x ^= x >>> 3;
  }
  return x;
}

let verdict: boolean | null = null;
let sink = 0;

/** Whether this browser runs scripts without its compilers (best of three timings), measured once. */
export function engineRunsSlow(now: () => number = () => performance.now()): boolean {
  if (verdict !== null) return verdict;
  let best = Infinity;
  for (let run = 0; run < 3 && best >= SLOW_MS; run++) {
    const t = now();
    sink ^= spin(ITERATIONS);
    best = Math.min(best, now() - t);
  }
  verdict = best >= SLOW_MS;
  if (verdict) performance.mark?.('legatum:slow-engine');
  return verdict;
}

/** For tests. */
export function resetEngineSpeedCheck() {
  verdict = null;
}

/** The slow-engine verdict, measured a moment after the screen first paints so it never delays it. */
export function useEngineRunsSlow(): boolean {
  const [slow, setSlow] = useState(() => verdict === true);
  useEffect(() => {
    if (verdict !== null) return;
    const t = window.setTimeout(() => setSlow(engineRunsSlow()), 600);
    return () => window.clearTimeout(t);
  }, []);
  return slow;
}

/** The title screen's line when the engine runs slowly. */
export const SLOW_ENGINE_NOTICE =
  'Lockdown Mode is slowing the game: turns can take 30 seconds. For full speed, turn it off in Settings > Privacy & Security > Lockdown Mode.';
