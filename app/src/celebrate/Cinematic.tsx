import { useCallback, useEffect, useRef, useState } from 'react';
import { busGain, setFilmPlaying } from '../feel/sound';
import { useSound } from '../feel/soundPreferences';
import { FILM_SETTLE_MS } from './momentActions';
import './eraTakeover.css';

/** If a film fails to begin playing or stalls without recovering within this window, fall through to the card. */
export const FILM_LOAD_TIMEOUT_MS = 8000;

/** Every film fades to black in its last second (measured on all 97): a scene stops this long before the end, on a clear frame. */
export const FILM_HOLD_S = 1.1;

export type CinematicPhase = 'loading' | 'playing' | 'stalled' | 'held' | 'done';

/**
 * A film and its card as one scene: the picture, the rule and the numbers fade in while it plays, and the film stops
 * on its last clear frame with the words up. One press of Continue, at any time, ends it (`onContinue`).
 */
interface FilmScene {
  picture?: { src: string; x2?: string | null } | null;
  line?: string;
  stats?: { value: string | number; label: string }[];
  onContinue(): void;
  /** A quiet How to Play beside Continue, once the film has stopped. */
  onGuide?(): void;
}

/**
 * Shared film playback: effects volume, music ducking, and immediate skip/error/stall fallback. The kicker, title and
 * note say what the film shows. `done` is the way on to the card: for a scene, only when its film can't play.
 */
type FilmProps = { src: string; title: string; kicker?: string; note?: string | null; scene?: FilmScene; done(): void; started?(): void; testId?: string; loadTimeoutMs?: number };
export function Cinematic(props: FilmProps) {
  return <Film key={props.src} {...props} />;
}

function Film({ src, title, kicker, note, scene, done, started, testId = 'cinematic', loadTimeoutMs = FILM_LOAD_TIMEOUT_MS }: FilmProps) {
  const video = useRef<HTMLVideoElement>(null);
  const skip = useRef<HTMLButtonElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const callbacks = useRef({ done, started, scene });
  callbacks.current = { done, started, scene };
  const mounted = useRef(performance.now());
  const held = useRef(false);
  const finished = useRef(false);
  const ducking = useRef(false);
  // Live once the first frame plays: until then a narrow window shows the card under the film, so a film that never loads
  // (offline, blocked) never blanks the screen. Watchdog stays armed until actual playback time advances.
  const [phase, setPhase] = useState<CinematicPhase>('loading');
  const [live, setLive] = useState(false);
  const liveRef = useRef(false);
  const lastTime = useRef(0);
  const autoplayMuted = useRef(false);
  const markLive = useCallback(() => {
    if (liveRef.current) return;
    liveRef.current = true;
    setLive(true);
  }, []);
  const releaseDucking = useCallback(() => {
    if (!ducking.current) return;
    ducking.current = false;
    setFilmPlaying(false);
  }, []);
  const end = useCallback((then: () => void) => {
    if (finished.current) return;
    finished.current = true;
    releaseDucking();
    setPhase('done');
    video.current?.pause();
    then();
  }, [releaseDucking]);
  /** A scene's film has shown what it has to: stop on the last clear frame and leave the words up. */
  const hold = useCallback(() => {
    if (finished.current || held.current) return;
    held.current = true;
    const v = video.current;
    v?.pause();
    // Ended in a background tab, where no frame callback ran: go back before the fade to black.
    if (v && v.currentTime > v.duration - FILM_HOLD_S + 0.2) v.currentTime = v.duration - FILM_HOLD_S;
    releaseDucking();
    setPhase('held');
  }, [releaseDucking]);
  const finish = useCallback(() => {
    // A scene already under way keeps its words; one whose film never showed falls back to the card.
    if (callbacks.current.scene && liveRef.current && lastTime.current > 0) hold();
    else end(() => callbacks.current.done());
  }, [end, hold]);
  /** Skip, or a scene's Continue. Uses the same scene-ready condition (`live || held`) as the button label so the
   * displayed action and click/key dispatch never disagree: while loading, an early Enter inside the settle window is
   * ignored (so the Return that ended the turn never skips a scene) while Escape or clicking Skip falls back to the
   * card; once live or held, any stray key press inside the settle window is ignored while an explicit click always acts. */
  const press = useCallback((fromKey: string | false = false) => {
    const s = callbacks.current.scene;
    const settling = !!fromKey && performance.now() - mounted.current < FILM_SETTLE_MS;
    if (!s || (!liveRef.current && !held.current)) {
      if (s && settling && fromKey === 'Enter') return;
      end(() => callbacks.current.done());
    } else if (!settling) {
      end(s.onContinue);
    }
  }, [end]);
  useEffect(() => { skip.current?.focus({ preventScroll: true }); }, []);
  const gain = useSound((s) => busGain(s, 'sfx'));
  useEffect(() => {
    if (video.current) { video.current.volume = gain; video.current.muted = autoplayMuted.current || gain === 0; }
  }, [gain]);
  useEffect(() => {
    if (!finished.current && !ducking.current) {
      ducking.current = true;
      setFilmPlaying(true);
    }
    return () => releaseDucking();
  }, [releaseDucking]);
  // Hung media guard: a film that never starts or stalls indefinitely cannot permanently trap keys or music ducking.
  // Keyed on `armed` (not `phase`) so loading -> stalled or repeated waiting/stalled events never reset the deadline.
  const armed = phase === 'loading' || phase === 'stalled';
  useEffect(() => {
    if (!armed) return;
    const timer = setTimeout(finish, loadTimeoutMs);
    return () => clearTimeout(timer);
  }, [armed, loadTimeoutMs, finish]);
  useEffect(() => {
    let active = true;
    callbacks.current.started?.();
    const v = video.current;
    // A late rejection after Skip/unmount must never restart a hidden film or finish the next card.
    const play = async () => {
      try { await v?.play(); }
      catch {
        if (!active || finished.current || !v) return;
        autoplayMuted.current = true;
        v.muted = true;
        try { await v.play(); }
        catch { if (active) finish(); }
      }
    };
    void play();
    const key = (e: KeyboardEvent) => {
      if (finished.current) return;
      const modal = document.querySelector('dialog[open]');
      if (modal && !modal.contains(v)) return;
      if (e.key === 'Tab') {
        e.preventDefault(); e.stopImmediatePropagation();
        const buttons = [...(root.current?.querySelectorAll('button') ?? [])];
        const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
        (at < 0 ? skip.current : buttons[(at + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length])?.focus();
        return;
      }
      if (e.isComposing || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      // How to Play takes its own Return and Space.
      if ((e.key === 'Enter' || e.key === ' ') && e.target instanceof Element && e.target.closest('[data-unit-intro-guide]')) return;
      // Holding Enter on focused Skip must not synthesize a native button click.
      if (e.repeat) { e.preventDefault(); e.stopImmediatePropagation(); return; }
      e.preventDefault(); e.stopImmediatePropagation();
      // Any key skips a film. A scene is the card too, so only the card's keys close it.
      if (!callbacks.current.scene || ['Enter', 'Escape', ' '].includes(e.key)) press(e.key);
    };
    window.addEventListener('keydown', key, true);
    return () => { active = false; v?.pause(); window.removeEventListener('keydown', key, true); };
  }, [src, finish, press]);
  const blended = !!scene;
  useEffect(() => {
    if (!blended || !live) return;
    let frame = requestAnimationFrame(function watch() {
      const v = video.current;
      if (held.current || finished.current) return;
      if (v && v.currentTime >= v.duration - FILM_HOLD_S) hold();
      else frame = requestAnimationFrame(watch);
    });
    return () => cancelAnimationFrame(frame);
  }, [blended, live, hold]);
  const noteProgress = () => {
    if (finished.current || held.current) return;
    const t = video.current?.currentTime ?? 0;
    if (!Number.isFinite(t) || t <= lastTime.current) return;
    lastTime.current = t;
    markLive();
    setPhase((p) => (p === 'done' ? p : 'playing'));
  };
  const noteStall = () => {
    if (finished.current || held.current) return;
    const t = video.current?.currentTime ?? 0;
    if (Number.isFinite(t) && t > lastTime.current) lastTime.current = t;
    setPhase((p) => (p === 'done' || p === 'loading' ? p : 'stalled'));
  };
  const sceneReady = !!scene && (live || phase === 'held');
  return <div ref={root} className={`et-cine${live ? ' live' : ''}${scene ? ' scene' : ''}${phase === 'held' ? ' held' : ''}`} data-game-overlay data-testid={testId} data-phase={phase} onClick={scene ? undefined : () => press(false)}>
    <video
      ref={video}
      src={src}
      playsInline
      preload="auto"
      onPlaying={() => { if (finished.current) return; markLive(); noteProgress(); }}
      onWaiting={noteStall}
      onStalled={noteStall}
      onTimeUpdate={noteProgress}
      onEnded={scene ? hold : finish}
      onError={finish}
      aria-hidden="true"
    />
    <div className="et-cine-shade" aria-hidden="true" />
    {/* Over the film's lower third; on an upright screen, under the film and never over it. */}
    <div className="et-cine-foot">
      <div className="et-cine-cap">
        {scene?.picture && <img className="et-cine-pic" src={scene.picture.src} srcSet={scene.picture.x2 ? `${scene.picture.src} 1x, ${scene.picture.x2} 2x` : undefined} alt="" draggable={false} />}
        <div className="et-cine-words">
          {kicker && <p className="et-cine-kicker">{kicker}</p>}
          {scene ? <h2 className="et-cine-title">{title}</h2> : <p className="et-cine-title">{title}</p>}
          {note && <p className="et-cine-line">{note}</p>}
          {scene?.line && <p className="et-cine-line">{scene.line}</p>}
          {!!scene?.stats?.length && <p className="et-cine-stats">{scene.stats.map((s) => <span key={s.label}><b>{s.value}</b> {s.label}</span>)}</p>}
        </div>
      </div>
      <div className="et-cine-acts">
        {scene?.onGuide && phase === 'held' && <button className="btn et-cine-guide" data-unit-intro-guide onClick={scene.onGuide}>How to Play</button>}
        <button ref={skip} className="btn et-skip" onClick={(e) => { e.stopPropagation(); press(false); }}>{sceneReady ? <>Continue <span className="kbd">Return</span></> : <>Skip <span className="kbd">Esc</span></>}</button>
      </div>
    </div>
  </div>;
}
