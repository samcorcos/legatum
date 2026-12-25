/**
 * A picture whose request never answers fires neither load nor error. Once the game engine has loaded, stop waiting when
 * none has answered for this long. Before that the engine may be using the whole line.
 */
export const ART_WAIT_MS = 30_000;

let engineSettled = false;
let onAnswer: (() => void) | undefined;
let gaveUp = false;

/**
 * Count this picture's load or failure as an answer. Once the wait has given up, late answers to it are dropped: the map
 * is already drawn without them, and a Mine whose pieces turned up later would lose its disc before its hill is redrawn.
 */
export function counted<T>(picture: Promise<T>): Promise<T> {
  if (gaveUp) return picture;
  return new Promise((resolve, reject) => {
    const answer = (settle: () => void) => { if (!gaveUp) { onAnswer?.(); settle(); } };
    picture.then((art) => answer(() => resolve(art)), (error) => answer(() => reject(error)));
  });
}

/** The engine has loaded or failed (main.tsx), so the clock can start. */
export function startArtClock(): void {
  engineSettled = true;
  onAnswer?.();
}

/** Wait for optional art to finish, or for its pictures to stop answering. */
export async function untilStalled(art: Promise<unknown>): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stalled = new Promise<void>((resolve) => {
    onAnswer = () => {
      clearTimeout(timer);
      if (engineSettled) timer = setTimeout(() => { gaveUp = true; resolve(); }, ART_WAIT_MS);
    };
    onAnswer();
  });
  try { await Promise.race([art, stalled]); }
  finally { clearTimeout(timer); onAnswer = undefined; }
}
