import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useCombatFx } from '../feel';
import { useReducedMotion } from '../ui/useReducedMotion';
import { Cinematic } from './Cinematic';
import { filmUrl } from './filmManifest';
import { FILM_SETTLE_MS } from './EraUpTakeover';
import { WONDER_INFO } from '../wonders';
import type { Moment } from './moments';
import './momentFilm.css';

// A Guide/dialog can temporarily unmount a held moment. Its film must not restart.
const played = new WeakSet<Moment>();
export function MomentFilm({ moment, children }: { moment: Moment; children: ReactNode }) {
  const reduced = useReducedMotion();
  const animations = useCombatFx(s => s.enabled);
  const leadFaction = moment.meeting?.members[0]?.faction;
  const id = leadFaction
    ? `first-contact/${leadFaction.toLowerCase()}`
    : moment.wonder
      ? `wonders/${moment.wonder}`
      : moment.naturalWonder
        ? `natural-wonders/${WONDER_INFO[moment.naturalWonder].slug}`
        : null;
  const url = !reduced && animations && id ? filmUrl(id) : null;
  const [done, setDone] = useState(() => played.has(moment));
  const ended = useRef(0);
  const [settling, setSettling] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const playing = !!url && !done;
  useEffect(() => {
    if (!playing) {
      played.add(moment);
      setDone(true);
      panel.current?.querySelector<HTMLButtonElement>('[data-primary-action]')?.focus({ preventScroll: true });
    }
  }, [playing, moment]);
  useEffect(() => {
    if (!settling) return;
    const timer = setTimeout(() => setSettling(false), FILM_SETTLE_MS);
    return () => clearTimeout(timer);
  }, [settling]);
  useEffect(() => {
    const guard = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      // Stop the key used to skip (and its repeat) from immediately dismissing the card.
      // Pointer Continue remains immediately available.
      if (ended.current && performance.now() - ended.current < FILM_SETTLE_MS && (e.key === 'Enter' || e.key === 'Escape')) {
        e.preventDefault(); e.stopImmediatePropagation(); return;
      }
      if (e.key === 'Tab' && !panel.current?.querySelector('video') && panel.current?.querySelector('[aria-modal="true"]')) {
        const buttons = [...(panel.current?.querySelectorAll<HTMLElement>('button, a[href], summary') ?? [])]
          .filter(el => !el.closest('details:not([open])') || el.matches('summary'));
        const index = buttons.indexOf(document.activeElement as HTMLElement);
        if (buttons.length) {
          e.preventDefault(); e.stopImmediatePropagation();
          buttons[(index + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length]?.focus();
        }
      }
    };
    window.addEventListener('keydown', guard, true);
    return () => window.removeEventListener('keydown', guard, true);
  }, []);
  return <div ref={panel} style={{ display: 'contents' }} data-settling={settling || undefined}>
    {playing ? <div className="moment-film" data-game-overlay="film"><Cinematic src={url!} title={moment.title} kicker={moment.kicker ?? (leadFaction ? 'First contact' : moment.wonder ? 'World wonder' : undefined)} testId="moment-film" started={() => played.add(moment)} done={() => {
      played.add(moment); ended.current = performance.now(); setDone(true); setSettling(true);
    }} /></div> : children}
  </div>;
}
