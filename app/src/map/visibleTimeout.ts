/** Calls `done` once the page has been visible for `ms`: a hidden tab draws no frames. Returns how to call it off. */
export function visibleTimeout(done: () => void, ms: number): () => void {
  let left = ms;
  let since: number | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const pause = () => {
    clearTimeout(timer);
    if (since !== undefined) left -= performance.now() - since;
    since = undefined;
  };
  const watch = () => {
    pause();
    if (document.hidden) return;
    since = performance.now();
    timer = setTimeout(() => { stop(); done(); }, left);
  };
  const stop = () => { clearTimeout(timer); document.removeEventListener('visibilitychange', watch); };
  document.addEventListener('visibilitychange', watch);
  watch();
  return stop;
}
