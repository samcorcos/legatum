import { useCallback, useEffect, useRef, useState } from 'react';
import { busGain, setFilmPlaying } from '../feel/sound';
import { useSound } from '../feel/soundPreferences';
import './eraTakeover.css';

/** If a film fails to begin playing or stalls without recovering within this window, fall through to the card. */
export const FILM_LOAD_TIMEOUT_MS = 8000;

export type CinematicPhase = 'loading' | 'playing' | 'stalled' | 'done';

/** Shared film playback: effects volume, music ducking, and immediate skip/error/stall fallback. */
type FilmProps = { src: string; title: string; kicker?: string; done(): void; started?(): void; testId?: string; loadTimeoutMs?: number };
export function Cinematic(props: FilmProps) {
  return <Film key={props.src} {...props} />;
}

function Film({ src, title, kicker, done, started, testId = 'cinematic', loadTimeoutMs = FILM_LOAD_TIMEOUT_MS }: FilmProps) {
  const video = useRef<HTMLVideoElement>(null);
  const skip = useRef<HTMLButtonElement>(null);
  const callbacks = useRef({ done, started });
  callbacks.current = { done, started };
  const finished = useRef(false);
  const ducking = useRef(false);
  // Live once the first frame plays: until then a phone shows the card under the film, so a film that never loads
  // (offline, blocked) never blanks the screen. Watchdog stays armed until actual playback time advances.
  const [phase, setPhase] = useState<CinematicPhase>('loading');
  const [live, setLive] = useState(false);
  const lastTime = useRef(0);
  const autoplayMuted = useRef(false);
  const releaseDucking = useCallback(() => {
    if (!ducking.current) return;
    ducking.current = false;
    setFilmPlaying(false);
  }, []);
  const finish = useCallback(() => {
    if (finished.current) return;
    finished.current = true;
    releaseDucking();
    setPhase('done');
    video.current?.pause();
    callbacks.current.done();
  }, [releaseDucking]);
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
      if (e.key === 'Tab') { e.preventDefault(); e.stopImmediatePropagation(); skip.current?.focus(); return; }
      if (e.isComposing || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      // Holding Enter on focused Skip must not synthesize a native button click.
      if (e.repeat) { e.preventDefault(); e.stopImmediatePropagation(); return; }
      e.preventDefault(); e.stopImmediatePropagation(); finish();
    };
    window.addEventListener('keydown', key, true);
    return () => { active = false; v?.pause(); window.removeEventListener('keydown', key, true); };
  }, [src, finish]);
  const noteProgress = () => {
    if (finished.current) return;
    const t = video.current?.currentTime ?? 0;
    if (!Number.isFinite(t) || t <= lastTime.current) return;
    lastTime.current = t;
    setLive(true);
    setPhase((p) => (p === 'done' ? p : 'playing'));
  };
  const noteStall = () => {
    if (finished.current) return;
    const t = video.current?.currentTime ?? 0;
    if (Number.isFinite(t) && t > lastTime.current) lastTime.current = t;
    setPhase((p) => (p === 'done' || p === 'loading' ? p : 'stalled'));
  };
  return <div className={`et-cine${live ? ' live' : ''}`} data-game-overlay data-testid={testId} data-phase={phase} onClick={finish}>
    {/* Portrait screens (a phone) show the whole landscape film letterboxed, captioned above; landscape hides this. */}
    <div className="et-cine-cap" aria-hidden="true">
      {kicker && <div className="et-cine-kicker">{kicker}</div>}
      <div className="et-cine-title">{title}</div>
      <span className="et-cine-rule" />
    </div>
    <video
      ref={video}
      src={src}
      playsInline
      preload="auto"
      onPlaying={() => { if (finished.current) return; setLive(true); noteProgress(); }}
      onWaiting={noteStall}
      onStalled={noteStall}
      onTimeUpdate={noteProgress}
      onEnded={finish}
      onError={finish}
      aria-label={title}
    />
    <button ref={skip} className="btn quiet et-skip" onClick={(e) => { e.stopPropagation(); finish(); }}>Skip <span className="kbd">Esc</span></button>
  </div>;
}
