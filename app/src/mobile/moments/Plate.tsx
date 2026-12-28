// The phone's moment plate (docs/design/phone-native/02-spec.md, sections 12 and 15): full-screen paper with the
// painting on its upper part, then a kicker, the title, at most three lines and one filled button in thumb reach.
// No boxed card, no tracked capitals, no key names. A film plays before it, letterboxed, through the shared player.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import { eraArt } from '../../celebrate/eraArt';
import { FILM_SETTLE_MS } from '../../celebrate/momentActions';
import { Cinematic, type FilmScene } from '../shared';

/**
 * A picture: the 1x file and a sharper one for dense screens, by pixel density; or, for a painting across the screen
 * (`wide`), the 1280 px and 1920 px files by width. Its box can be taller than wide and the painting covers it, so it
 * can be drawn up to about 1.36 times the screen's height wide: `sizes` says so (`PAINTING_SIZES`), and
 * `warmDiplomacyArt` warms the file that picks.
 */
/** The widest a covering painting is drawn: the screen's width, or 1.36 times its height on a tall screen. */
export const PAINTING_SIZES = 'max(100vw, 136vh)';

export interface Pic { src: string; x2?: string | null; wide?: boolean }
/** An era's painting across the plate: the 1280 px and 1920 px files by width (`warmDiplomacyArt` warms the same). */
export const eraPic = (era: number): Pic | null => { const a = eraArt(era); return a ? { src: a.small, x2: a.large, wide: true } : null; };
const srcSet = (p: Pic) => !p.x2 || p.x2 === p.src ? undefined : p.wide ? `${p.src} 1280w, ${p.x2} 1920w` : `${p.src} 1x, ${p.x2} 2x`;

/** How long a plate waits for its pictures before it shows anyway (a slow network must never hold a decision). */
const PICTURE_WAIT_MS = 600;

/**
 * The plate is complete the moment it shows: every picture mounted in it (painting, piece, the era's pieces, the
 * podium's portraits) is decoded first, the very file its `srcset` chose, for at most a moment.
 */
function usePicturesReady(root: RefObject<HTMLElement | null>, key: string): boolean {
  const [ready, setReady] = useState(false);
  useLayoutEffect(() => {
    const imgs = [...(root.current?.querySelectorAll('img') ?? [])];
    if (!imgs.length) { setReady(true); return; }
    let live = true;
    setReady(false);
    const done = () => { if (live) setReady(true); };
    const timer = window.setTimeout(done, PICTURE_WAIT_MS);
    Promise.all(imgs.map((img) => img.decode().catch(() => undefined))).then(done);
    return () => { live = false; window.clearTimeout(timer); };
  }, [root, key]);
  return ready;
}

export interface PlateProps {
  testId: string;
  /** The plate's accessible name. */
  label: string;
  /** The painting across the top (an era or a wonder's landscape). */
  art?: Pic | null;
  /** A piece standing on the paper at the painting's faded foot (a wonder, a unit's miniature), or a leader's portrait. */
  figure?: (Pic & { kind: 'building' | 'unit' | 'portrait' }) | null;
  kicker: ReactNode;
  title: ReactNode;
  children?: ReactNode;
  /** The foot: at most one filled button, which takes the focus. */
  actions: ReactNode;
  /** Greyed, for a loss. */
  grey?: boolean;
  /** A tap on the painting (not the words or buttons) closes the plate: only a card with nothing to claim. */
  onBackdrop?: () => void;
  className?: string;
  /** No motion: reduced motion, Animations off, or a tap that skipped it. */
  reduced: boolean;
  /** The first press anywhere on the plate (a score check's tap that skips its tally). */
  onPress?: () => void;
}

export function Plate({ testId, label, art, figure, kicker, title, children, actions, grey, onBackdrop, className, reduced, onPress }: PlateProps) {
  const root = useRef<HTMLElement>(null);
  const ready = usePicturesReady(root, `${art?.src}|${figure?.src}`);
  useEffect(() => { if (ready) root.current?.querySelector<HTMLButtonElement>('[data-primary-action]')?.focus({ preventScroll: true }); }, [ready]);
  return <section ref={root} className={`m-plate${grey ? ' grey' : ''}${reduced ? ' still' : ''}${className ? ` ${className}` : ''}`} role="dialog" aria-modal="true" aria-label={label}
    data-testid={testId} data-game-overlay data-ready={ready || undefined} onPointerDownCapture={onPress}
    onClick={onBackdrop ? (e) => {
      // Swallowed: a tap beside the words closes this card and never reaches the map or End turn under it.
      if ((e.target as Element).closest('.m-plate-body')) return;
      e.preventDefault(); e.stopPropagation(); onBackdrop();
    } : undefined}>
    <div className="m-plate-art" aria-hidden="true">
      {art && <img className="m-plate-paint" src={art.src} srcSet={srcSet(art)} sizes={art.wide ? PAINTING_SIZES : undefined} alt="" loading="eager" decoding="sync" draggable={false} />}
      {figure && (figure.kind === 'portrait'
        ? <img className="m-plate-fig portrait" src={figure.src} srcSet={srcSet(figure)} alt="" loading="eager" decoding="sync" draggable={false} />
        // A piece stands on the paper with a contact shadow under its base, never in the painting's sky.
        : <span className={`m-plate-fig ${figure.kind}`}><img src={figure.src} srcSet={srcSet(figure)} alt="" loading="eager" decoding="sync" draggable={false} /></span>)}
    </div>
    <div className="m-plate-body">
      <p className="m-plate-kick">{kicker}</p>
      <h1>{title}</h1>
      {children}
      <div className="m-plate-acts">{actions}</div>
    </div>
  </section>;
}

/** The plate's one filled button. */
export function PlateButton({ onClick, children, testId, disabled, hostile }: { onClick(): void; children: ReactNode; testId?: string; disabled?: boolean; /** Red: the button itself is hostile (Declare War). */ hostile?: boolean }) {
  return <button type="button" className={`m-plate-go${hostile ? ' hostile' : ''}`} data-primary-action data-testid={testId} disabled={disabled} onClick={onClick}>{children}</button>;
}

/** A quiet choice beside it: a word, never a second filled button. */
export function PlateLink({ onClick, children, testId, renameOpen, danger }: { onClick(): void; children: ReactNode; testId?: string; /** Return on it opens the rename form, not the moment's primary. */ renameOpen?: boolean; /** The destructive choice: red. Every other quiet link is ink. */ danger?: boolean }) {
  return <button type="button" className={`m-plate-link${danger ? ' danger' : ''}`} data-testid={testId} data-naming-rename-open={renameOpen || undefined} onClick={onClick}>{children}</button>;
}

const played = new WeakSet<object>();

/**
 * The film before a plate, once per moment (reopening How to Play or a dialog over it never restarts it). No film under
 * reduced motion or with Map animations off (`url` is null then). For a moment after it ends, Esc and Return are held
 * back from the plate (`data-settling`, which the moment lane's keys respect).
 */
export function PlateFilm({ id, url, title, kicker, note, scene, testId, onStart, children }: { id: object; url: string | null; title: string; kicker?: string; note?: string | null; /** The film and its plate as one scene; the plate shows only when the film can't. */ scene?: FilmScene; testId: string; onStart?(): void; children: ReactNode }) {
  // The film is chosen once: a film marked seen as it starts must not end itself by changing `url`.
  const [src] = useState(url);
  const [done, setDone] = useState(() => !src || played.has(id));
  const [settling, setSettling] = useState(false);
  useEffect(() => {
    if (!settling) return;
    const timer = window.setTimeout(() => setSettling(false), FILM_SETTLE_MS);
    return () => window.clearTimeout(timer);
  }, [settling]);
  if (!done && src) return <div className="moment-film" data-game-overlay="film">
    <Cinematic src={src} title={title} kicker={kicker} note={note} scene={scene} testId={testId} started={() => { played.add(id); onStart?.(); }}
      done={() => { played.add(id); setDone(true); setSettling(true); }} />
  </div>;
  return <div className="m-plate-wrap" data-settling={settling || undefined}>{children}</div>;
}
