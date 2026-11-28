import { useEffect, useRef } from 'react';
import { busGain, setFilmPlaying } from '../feel/sound';
import { useSound } from '../feel/soundPreferences';
import './eraTakeover.css';

/** Shared film playback: effects volume, music ducking, and immediate skip/error fallback. */
export function Cinematic({ src, title, done, started, testId = 'cinematic' }: { src: string; title: string; done(): void; started?(): void; testId?: string }) {
  const video = useRef<HTMLVideoElement>(null);
  const skip = useRef<HTMLButtonElement>(null);
  useEffect(() => { skip.current?.focus({ preventScroll: true }); }, []);
  const gain = useSound((s) => busGain(s, 'sfx'));
  useEffect(() => { if (video.current) { video.current.volume = gain; video.current.muted = gain === 0; } }, [gain]);
  useEffect(() => { setFilmPlaying(true); return () => setFilmPlaying(false); }, []);
  useEffect(() => {
    started?.();
    const v = video.current;
    // Autoplay with sound can be refused; then try it silent, and give up quietly if even that fails.
    v?.play()?.catch(() => { v.muted = true; return v.play(); }).catch(done);
    const key = (e: KeyboardEvent) => {
      const modal = document.querySelector('dialog[open]');
      if (modal && !modal.contains(v)) return;
      if (e.repeat || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      e.preventDefault(); e.stopImmediatePropagation(); done();
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [done, started]);
  return <div className="et-cine" data-testid={testId} onClick={done}>
    <video ref={video} src={src} playsInline preload="auto" onEnded={done} onError={done} aria-label={title} />
    <button ref={skip} className="btn quiet et-skip" onClick={(e) => { e.stopPropagation(); done(); }}>Skip <span className="kbd">Esc</span></button>
  </div>;
}
