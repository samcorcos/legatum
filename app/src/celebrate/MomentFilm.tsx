import { useEffect, useRef, type ReactNode } from 'react';
import { useCombatFx } from '../feel';
import { useReducedMotion } from '../ui/useReducedMotion';
import { Cinematic } from './Cinematic';
import { filmUrl } from './filmManifest';
import { useFilmSettle } from './useFilmSettle';
import { WONDER_INFO } from '../wonders';
import type { Moment } from './moments';
import './momentFilm.css';

// A Guide/dialog can temporarily unmount a held moment. Its film must not restart.
const played = new WeakSet<Moment>();

export function MomentFilm({ moment, children }: { moment: Moment; children: ReactNode }) {
  const reduced = useReducedMotion();
  const animations = useCombatFx((s) => s.enabled);
  const leadFaction = moment.meeting?.members[0]?.faction;
  const id = leadFaction
    ? `first-contact/${leadFaction.toLowerCase()}`
    : moment.wonder
      ? `wonders/${moment.wonder}`
      : moment.naturalWonder
        ? `natural-wonders/${WONDER_INFO[moment.naturalWonder].slug}`
        : moment.eliminated
          ? `fall/${moment.eliminated.toLowerCase()}`
          : null;
  const url = !reduced && animations && id ? filmUrl(id) : null;
  const panel = useRef<HTMLDivElement>(null);
  const { playing, settling, playingUrl, finish } = useFilmSettle({
    url,
    resetKey: moment,
    alreadyPlayed: played.has(moment),
    onFinish: () => played.add(moment),
  });
  useEffect(() => {
    if (!playing) {
      played.add(moment);
      panel.current?.querySelector<HTMLButtonElement>('[data-primary-action]')?.focus({ preventScroll: true });
    }
  }, [playing, moment]);
  useEffect(() => {
    const trap = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if (e.key === 'Tab' && !panel.current?.querySelector('video') && panel.current?.querySelector('[aria-modal="true"]')) {
        const buttons = [...(panel.current?.querySelectorAll<HTMLElement>('button, a[href], summary') ?? [])]
          .filter((el) => !el.closest('details:not([open])') || el.matches('summary'));
        const index = buttons.indexOf(document.activeElement as HTMLElement);
        if (buttons.length) {
          e.preventDefault();
          e.stopImmediatePropagation();
          buttons[(index + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length]?.focus();
        }
      }
    };
    window.addEventListener('keydown', trap, true);
    return () => window.removeEventListener('keydown', trap, true);
  }, []);
  return <div ref={panel} style={{ display: 'contents' }} data-settling={settling || undefined}>
    {playing && playingUrl ? <div className="moment-film" data-game-overlay="film"><Cinematic src={playingUrl} title={moment.title} kicker={moment.kicker ?? (leadFaction ? 'First contact' : moment.wonder ? 'World wonder' : moment.eliminated ? 'Empire conquered' : undefined)} testId="moment-film" started={() => played.add(moment)} done={finish} /></div> : children}
  </div>;
}
