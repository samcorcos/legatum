import { useGuide } from '../ui/guideState';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useCombatFx } from '../feel';
import { useReducedMotion } from '../ui/useReducedMotion';
import { unitMiniatureUrl } from '../unitArt';
import { Cinematic } from './Cinematic';
import { filmUrl } from './filmManifest';
import { FILM_SETTLE_MS } from './EraUpTakeover';
import { unitIntroCopy, type UnitIntroCard } from './unitIntroModel';
import './unitIntro.css';

// Opening How to Play temporarily unmounts the held card; returning must not restart its film.
const played = new WeakSet<UnitIntroCard>();
export function UnitIntro({ card, dismiss }: { card: UnitIntroCard; dismiss(): void }) {
  const reduced = useReducedMotion();
  const animations = useCombatFx(s => s.enabled);
  const [done, setDone] = useState(() => played.has(card));
  const [settling, setSettling] = useState(false);
  const ended = useRef(0);
  const primary = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLElement>(null);
  const url = reduced || !animations ? null : filmUrl(`unit/${card.id}`);
  const playing = !!url && !done;
  const finish = useCallback(() => { played.add(card); ended.current = performance.now(); setDone(true); setSettling(true); }, [card]);
  useEffect(() => {
    const guard = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if (e.key === 'Tab' && panel.current && !panel.current.querySelector('video')) {
        const buttons = [...panel.current.querySelectorAll<HTMLButtonElement>('button')];
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = (index + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length;
        e.preventDefault(); e.stopImmediatePropagation(); buttons[next]?.focus();
      }
      if (ended.current && performance.now() - ended.current < FILM_SETTLE_MS && (e.key === 'Enter' || e.key === 'Escape')) {
        e.preventDefault(); e.stopImmediatePropagation();
      }
    };
    window.addEventListener('keydown', guard, true);
    return () => window.removeEventListener('keydown', guard, true);
  }, []);
  useEffect(() => {
    if (!settling) return;
    const timer = setTimeout(() => setSettling(false), FILM_SETTLE_MS);
    return () => clearTimeout(timer);
  }, [settling]);
  useEffect(() => { if (!playing) primary.current?.focus({ preventScroll: true }); }, [playing]);
  const copy = unitIntroCopy(card);
  return <section ref={panel} className="unit-intro" role="dialog" aria-modal="true" aria-label={`Introducing the ${copy.name}`} data-testid="unit-intro" data-game-overlay data-settling={settling || undefined}>
    {playing && <Cinematic src={url!} started={() => played.add(card)} title={copy.name} kicker="Your first" done={finish} testId="unit-intro-film" />}
    <div className="unit-intro-card" hidden={playing}>
      <img src={unitMiniatureUrl(card.kind, card.faction) ?? undefined} alt="" />
      <div className="unit-intro-copy"><p className="unit-intro-kicker">Your first {copy.name}</p>
        <h2>{copy.name}</h2><p>{copy.summary}</p>
        <dl><div><dt>Strength</dt><dd>{copy.stats.strength}</dd></div>{!copy.aircraft && <div><dt>Movement</dt><dd>{copy.stats.moves}</dd></div>}{copy.aircraft && <div><dt>Strike range</dt><dd>{copy.strikeRange}</dd></div>}
          {!copy.aircraft && copy.stats.ranged > 0 && <><div><dt>Ranged</dt><dd>{copy.stats.ranged}</dd></div><div><dt>Range</dt><dd>{copy.stats.range}</dd></div></>}
        </dl>{copy.description && <p>{copy.description}</p>}
        <p className="unit-intro-note">Select a unit any time to see its orders.</p>
        <button className="btn quiet" data-unit-intro-guide onClick={() => useGuide.getState().show(copy.guide)}>How to Play</button>
        <button className="btn primary" ref={primary} onClick={dismiss}>Continue <span className="kbd">Return</span></button>
      </div>
    </div>
  </section>;
}
