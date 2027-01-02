const IDLE_LIMIT_MS = 3 * 60 * 1000;

/** Monotonic, focus-aware play clock. Wall-clock timestamps are added only when a turn ends. */
export class ActivePlayClock {
  private focused: boolean;
  private lastActivity: number | null = null;
  private activeSince: number | null = null;
  private savedMs = 0;

  constructor(focused: boolean) { this.focused = focused; }

  private flush(now: number) {
    if (this.focused && this.activeSince !== null) {
      const idleDeadline = (this.lastActivity ?? now) + IDLE_LIMIT_MS;
      this.savedMs += Math.max(0, Math.min(now, idleDeadline) - this.activeSince);
      this.activeSince = Math.min(now, idleDeadline);
      if (now >= idleDeadline) this.activeSince = null;
    }
  }

  input(now: number) {
    this.flush(now);
    this.lastActivity = now;
    this.activeSince = this.focused ? now : null;
  }

  setFocused(focused: boolean, now: number) {
    this.flush(now);
    this.focused = focused;
    this.activeSince = focused && this.lastActivity !== null && now - this.lastActivity < IDLE_LIMIT_MS ? now : null;
  }

  seconds(now: number) {
    this.flush(now);
    return Math.floor(this.savedMs / 1000);
  }

  reset(now: number) {
    this.savedMs = 0;
    this.activeSince = this.focused && this.lastActivity !== null && now - this.lastActivity < IDLE_LIMIT_MS ? now : null;
  }
}


const playSessionId = () => globalThis.crypto?.randomUUID?.() ?? `session-${Date.now()}-${Math.random().toString(36).slice(2)}`;

let activeSession: { clock: ActivePlayClock; sessionId: string; online?: boolean; turnStart?: number } | null = null;

export function currentActivePlaySeconds() { return activeSession?.clock.seconds(performance.now()) ?? 0; }
export function resetActivePlayTurn() {
  if (activeSession && !activeSession.online) activeSession.clock.reset(performance.now());
}
/** Active seconds since the last turn mark, without advancing it (safe across un-ready and re-ready). */
export function currentOnlineTurnSeconds() {
  if (!activeSession) return 0;
  return Math.max(0, currentActivePlaySeconds() - (activeSession.turnStart ?? 0));
}
/** Active seconds since the last call. The online clock runs on for the whole game, so a turn is a difference. */
export function takeOnlineTurnSeconds() {
  if (!activeSession) return 0;
  const total = currentActivePlaySeconds();
  const seconds = Math.max(0, total - (activeSession.turnStart ?? 0));
  activeSession.turnStart = total;
  return seconds;
}
export function currentPlaySessionId() { return activeSession?.sessionId ?? (activeSession = { clock: new ActivePlayClock(false), sessionId: playSessionId() }).sessionId; }

export function onlinePlayTimeKey(gameId: string, seat: number) {
  return `legatum.online.active-play.${JSON.stringify([gameId, seat])}`;
}

function readPlaySeconds(storage: Storage, key: string) {
  const total = Number(storage.getItem(key));
  return Number.isSafeInteger(total) && total >= 0 ? total : 0;
}

function savedOnlinePlaySeconds(key: string) {
  try { return readPlaySeconds(window.localStorage, key); } catch { return 0; }
}

export function startActivePlayClock(onlineKey?: string) {
  const now = () => performance.now();
  let playing = !onlineKey;
  const visible = () => document.visibilityState === 'visible';
  const clock = new ActivePlayClock(playing && visible() && document.hasFocus());
  const sessionId = playSessionId();
  activeSession = { clock, sessionId, online: onlineKey !== undefined };
  let saved = onlineKey ? savedOnlinePlaySeconds(onlineKey) : 0;
  let checkpoint = 0;
  const persist = () => {
    if (!onlineKey) return;
    const total = clock.seconds(now());
    const elapsed = total - checkpoint;
    if (elapsed <= 0) return;
    try {
      const storage = window.localStorage;
      const updated = readPlaySeconds(storage, onlineKey) + elapsed;
      storage.setItem(onlineKey, String(updated));
      saved = updated;
      checkpoint = total;
    } catch { /* Keep the unpersisted time on the running clock. */ }
  };
  const input = () => { if (playing) clock.input(now()); };
  const focus = () => clock.setFocused(playing && visible(), now());
  const blur = () => { clock.setFocused(false, now()); persist(); };
  const visibility = () => {
    if (visible()) clock.setFocused(playing && document.hasFocus(), now());
    else blur();
  };
  for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart', 'input'] as const) window.addEventListener(type, input, { passive: true });
  window.addEventListener('blur', blur);
  window.addEventListener('focus', focus);
  document.addEventListener('visibilitychange', visibility);
  const saveTimer = onlineKey ? window.setInterval(persist, 30_000) : undefined;
  if (onlineKey) {
    window.addEventListener('pagehide', blur);
    window.addEventListener('pageshow', visibility);
  }
  return {
    sessionId,
    seconds: () => saved + clock.seconds(now()) - checkpoint,
    setPlaying(enabled: boolean) {
      if (playing === enabled) return;
      playing = enabled;
      if (enabled) visibility();
      else blur();
    },
    dispose() {
      persist();
      if (saveTimer !== undefined) window.clearInterval(saveTimer);
      for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart', 'input'] as const) window.removeEventListener(type, input);
      window.removeEventListener('blur', blur);
      window.removeEventListener('focus', focus);
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('pagehide', blur);
      window.removeEventListener('pageshow', visibility);
      if (activeSession?.clock === clock) activeSession = null;
    },
  };
}
