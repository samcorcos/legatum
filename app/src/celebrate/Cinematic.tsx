import { useCallback, useEffect, useRef } from 'react';
import { busGain, setFilmPlaying } from '../feel/sound';
import { useSound } from '../feel/soundPreferences';
import './eraTakeover.css';

/** Shared film playback: effects volume, music ducking, and immediate skip/error fallback. */
type FilmProps = { src: string; title: string; done(): void; started?(): void; testId?: string };
export function Cinematic(props: FilmProps) {
  return <Film key={props.src} {...props} />;
}

function Film({ src, title, done, started, testId = 'cinematic' }: FilmProps) {
  const video = useRef<HTMLVideoElement>(null);
  const skip = useRef<HTMLButtonElement>(null);
  const callbacks = useRef({ done, started });
  callbacks.current = { done, started };
  const finished = useRef(false);
  const autoplayMuted = useRef(false);
  const finish = useCallback(() => {
    if (finished.current) return;
    finished.current = true;
    video.current?.pause();
    callbacks.current.done();
  }, []);
  useEffect(() => { skip.current?.focus({ preventScroll: true }); }, []);
  const gain = useSound((s) => busGain(s, 'sfx'));
  useEffect(() => {
    if (video.current) { video.current.volume = gain; video.current.muted = autoplayMuted.current || gain === 0; }
  }, [gain]);
  useEffect(() => { setFilmPlaying(true); return () => setFilmPlaying(false); }, []);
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
  return <div className="et-cine" data-game-overlay data-testid={testId} onClick={finish}>
    <video ref={video} src={src} playsInline preload="auto" onEnded={finish} onError={finish} aria-label={title} />
    <button ref={skip} className="btn quiet et-skip" onClick={(e) => { e.stopPropagation(); finish(); }}>Skip <span className="kbd">Esc</span></button>
  </div>;
}
