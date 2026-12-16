// The phone's moment plate (docs/design/phone-native/02-spec.md, sections 12 and 15): full-screen paper with the
// painting on its upper part, then a kicker, the title, at most three lines and one filled button in thumb reach.
// No boxed card, no tracked capitals, no key names. A film plays before it, letterboxed, through the shared player.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { FILM_SETTLE_MS } from '../../celebrate/momentActions';
import { Cinematic } from '../legacy';

/** A picture by pixel density: the 1x file, and a sharper one for dense screens when it exists. */
export interface Pic { src: string; x2?: string | null }
const srcSet = (p: Pic) => p.x2 && p.x2 !== p.src ? `${p.src} 1x, ${p.x2} 2x` : undefined;

/** How long a plate waits for its pictures before it shows anyway (a slow network must never hold a decision). */
const PICTURE_WAIT_MS = 600;

/** The plate is complete the moment it shows: its pictures are fetched and decoded first, for at most a moment. */
function usePicturesReady(urls: (string | null | undefined)[]): boolean {
  const key = urls.filter(Boolean).join('|');
  const [ready, setReady] = useState(!key);
  useLayoutEffect(() => {
    if (!key) { setReady(true); return; }
    let live = true;
    setReady(false);
    const done = () => { if (live) setReady(true); };
    const timer = window.setTimeout(done, PICTURE_WAIT_MS);
    Promise.all(key.split('|').map((src) => { const img = new Image(); img.src = src; return img.decode().catch(() => undefined); })).then(done);
    return () => { live = false; window.clearTimeout(timer); };
  }, [key]);
  return ready;
}

export interface PlateProps {
  testId: string;
  /** The plate's accessible name. */
  label: string;
  /** The painting across the top (an era or a wonder's landscape). */
  art?: Pic | null;
  /** A piece standing on the painting: a wonder, a unit's miniature, a leader's portrait. */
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
  reduced: boolean;
}

export function Plate({ testId, label, art, figure, kicker, title, children, actions, grey, onBackdrop, className, reduced }: PlateProps) {
  const root = useRef<HTMLElement>(null);
  const ready = usePicturesReady([art?.src, figure?.src]);
  useEffect(() => { if (ready) root.current?.querySelector<HTMLButtonElement>('[data-primary-action]')?.focus({ preventScroll: true }); }, [ready]);
  return <section ref={root} className={`m-plate${grey ? ' grey' : ''}${reduced ? ' still' : ''}${className ? ` ${className}` : ''}`} role="dialog" aria-modal="true" aria-label={label}
    data-testid={testId} data-game-overlay data-ready={ready || undefined}
    onClick={onBackdrop ? (e) => {
      // Swallowed: a tap beside the words closes this card and never reaches the map or End turn under it.
      if ((e.target as Element).closest('.m-plate-body')) return;
      e.preventDefault(); e.stopPropagation(); onBackdrop();
    } : undefined}>
    <div className="m-plate-art" aria-hidden="true">
      {art && <img src={art.src} srcSet={srcSet(art)} alt="" loading="eager" decoding="sync" draggable={false} />}
      {figure && <img className={`m-plate-fig ${figure.kind}`} src={figure.src} srcSet={srcSet(figure)} alt="" loading="eager" decoding="sync" draggable={false} />}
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
export function PlateButton({ onClick, children, testId }: { onClick(): void; children: ReactNode; testId?: string }) {
  return <button type="button" className="m-plate-go" data-primary-action data-testid={testId} onClick={onClick}>{children}</button>;
}

/** A quiet choice beside it: a word, never a second filled button. */
export function PlateLink({ onClick, children, testId, renameOpen }: { onClick(): void; children: ReactNode; testId?: string; /** Return on it opens the rename form, not the moment's primary. */ renameOpen?: boolean }) {
  return <button type="button" className="m-plate-link" data-testid={testId} data-naming-rename-open={renameOpen || undefined} onClick={onClick}>{children}</button>;
}

const played = new WeakSet<object>();

/**
 * The film before a plate, once per moment (reopening How to Play or a dialog over it never restarts it). No film under
 * reduced motion or with Map animations off (`url` is null then). For a moment after it ends, Esc and Return are held
 * back from the plate (`data-settling`, which the moment lane's keys respect).
 */
export function PlateFilm({ id, url, title, kicker, testId, onStart, children }: { id: object; url: string | null; title: string; kicker?: string; testId: string; onStart?(): void; children: ReactNode }) {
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
    <Cinematic src={src} title={title} kicker={kicker} testId={testId} started={() => { played.add(id); onStart?.(); }}
      done={() => { played.add(id); setDone(true); setSettling(true); }} />
  </div>;
  return <div className="m-plate-wrap" data-settling={settling || undefined}>{children}</div>;
}
