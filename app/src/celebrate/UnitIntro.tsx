import { useGuide } from '../ui/guideState';
import { useEffect, useRef } from 'react';
import { useCombatFx } from '../feel';
import { useReducedMotion } from '../ui/useReducedMotion';
import { unitMiniatureUrl } from '../unitArt';
import { Cinematic } from './Cinematic';
import { filmUrl } from './filmManifest';
import { useFilmSettle } from './useFilmSettle';
import { unitIntroCopy, unitScene, unitSceneCaption, type UnitIntroCard } from './unitIntroModel';
import './unitIntro.css';

// Opening How to Play temporarily unmounts the held card; returning must not restart its film.
const played = new WeakSet<UnitIntroCard>();

export function UnitIntro({ card, dismiss }: { card: UnitIntroCard; dismiss(): void }) {
  const reduced = useReducedMotion();
  const animations = useCombatFx((s) => s.enabled);
  const primary = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLElement>(null);
  const url = reduced || !animations ? null : filmUrl(`unit/${card.id}`);
  const { playing, settling, playingUrl, finish } = useFilmSettle({
    url,
    resetKey: card,
    alreadyPlayed: played.has(card),
    onFinish: () => played.add(card),
  });
  useEffect(() => {
    const trap = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if (e.key === 'Tab' && panel.current && !panel.current.querySelector('video')) {
        const buttons = [...panel.current.querySelectorAll<HTMLButtonElement>('button')];
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = (index + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length;
        e.preventDefault();
        e.stopImmediatePropagation();
        buttons[next]?.focus();
      }
    };
    window.addEventListener('keydown', trap, true);
    return () => window.removeEventListener('keydown', trap, true);
  }, []);
  useEffect(() => {
    if (!playing) {
      played.add(card);
      primary.current?.focus({ preventScroll: true });
    }
  }, [playing, card]);
  const copy = unitIntroCopy(card);
  const guide = () => useGuide.getState().show(copy.guide);
  return <section ref={panel} className="unit-intro" role="dialog" aria-modal="true" aria-label={`Introducing the ${copy.name}`} data-testid="unit-intro" data-game-overlay data-settling={settling || undefined}>
    {playing && playingUrl && <Cinematic key={card.id} src={playingUrl} started={() => played.add(card)} {...unitSceneCaption(card, copy)} scene={{ ...unitScene(card, copy), onContinue: dismiss, onGuide: guide }} done={finish} testId="unit-intro-film" />}
    <div className="unit-intro-card" hidden={playing}>
      <img src={unitMiniatureUrl(card.kind, card.faction) ?? undefined} alt="" />
      <div className="unit-intro-copy"><p className="unit-intro-kicker">Your first {copy.name}</p>
        <h2>{copy.name}</h2><p>{copy.summary}</p>
        <dl><div><dt>Strength</dt><dd>{copy.stats.strength}</dd></div>{!copy.aircraft && <div><dt>Movement</dt><dd>{copy.stats.moves}</dd></div>}{copy.aircraft && <div><dt>Strike range</dt><dd>{copy.strikeRange}</dd></div>}
          {!copy.aircraft && copy.stats.ranged > 0 && <><div><dt>Ranged</dt><dd>{copy.stats.ranged}</dd></div><div><dt>Range</dt><dd>{copy.stats.range}</dd></div></>}
        </dl>{copy.description && <p>{copy.description}</p>}
        <p className="unit-intro-note">Select a unit any time to see its orders.</p>
        <button className="btn quiet" data-unit-intro-guide onClick={guide}>How to Play</button>
        <button className="btn primary" ref={primary} onClick={dismiss}>Continue <span className="kbd">Return</span></button>
      </div>
    </div>
  </section>;
}
