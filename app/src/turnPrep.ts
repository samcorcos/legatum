// Work the first frame of a finished turn needs, done in the frames before the turn is published (client.ts, `prepare`).
// The finished turn still stands on screen: nothing a step makes may show until its view is published, and a turn
// dropped on the way, or published without its steps, must differ in time only.
import type { PlayerView } from './types';

type Step = (next: PlayerView, shown: PlayerView) => void;
const steps = new Set<Step>();

export function onTurnPrepare(step: Step): () => void {
  steps.add(step);
  return () => { steps.delete(step); };
}

export function prepareTurnView(next: PlayerView, shown: PlayerView): void {
  for (const step of steps) step(next, shown);
}
