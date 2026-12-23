/** A picture whose request never answers fires neither load nor error. Stop waiting when none has answered for this long. */
export const ART_WAIT_MS = 30_000;

let onAnswer: (() => void) | undefined;

/** Count this picture's load or failure as an answer. */
export function counted<T>(picture: Promise<T>): Promise<T> {
  const answer = () => onAnswer?.();
  picture.then(answer, answer);
  return picture;
}

/** Wait for optional art to finish, or for its pictures to stop answering. */
export async function untilStalled(art: Promise<unknown>): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stalled = new Promise<void>((resolve) => {
    onAnswer = () => { clearTimeout(timer); timer = setTimeout(resolve, ART_WAIT_MS); };
    onAnswer();
  });
  try { await Promise.race([art, stalled]); }
  finally { clearTimeout(timer); onAnswer = undefined; }
}
