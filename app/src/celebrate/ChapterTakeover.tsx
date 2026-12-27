// An Age that opens a chapter of your mission tree: its three missions, side by side, held until you go on. The filled
// button opens the first of them; Continue is the quiet one.
import { useEffect, useRef } from 'react';
import { feel } from '../feel';
import { chapterRule } from '../missions/model';
import { MissionArt } from '../missions/parts';
import { useReducedMotion } from '../ui/useReducedMotion';
import { eraArt } from './eraArt';
import { momentPrimary } from './momentActions';
import type { Moment } from './moments';
import './eraTakeover.css';
import './chapterTakeover.css';

export function ChapterTakeover({ moment, dismiss }: { moment: Moment; dismiss(): void }) {
  const card = moment.chapter!, reduced = useReducedMotion(), art = eraArt(card.missions[0]!.age - 1), primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, [moment.id]);
  const see = () => { feel.select(); momentPrimary(moment).act(); dismiss(); };
  return <div className={`era-takeover ch-takeover ${reduced ? 'reduced' : ''}`} role="dialog" aria-modal="true" aria-label={`${moment.kicker}. ${moment.effect}`} data-testid="chapter-takeover">
    <div className="et-art" aria-hidden="true">{art && <img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" draggable={false} />}</div>
    <div className="ch-wash" aria-hidden="true" />
    <div className="ch-body">
      <p className="ch-kicker">{moment.kicker}</p>
      <h2>{card.tree}: chapter {card.chapter}</h2>
      <ul>{card.missions.map((m) => <li key={m.route}>
        <MissionArt faction={card.faction} text={m} eager seal={64} />
        <b>{m.name}</b><span>{m.vp} VP{m.held ? ' while held' : ''}</span>
      </li>)}</ul>
      <p className="ch-rule">{chapterRule(card.chapter)}</p>
      <footer>
        <button type="button" className="btn" onClick={() => { feel.select(); dismiss(); }}>Continue <span className="kbd">Esc</span></button>
        <button ref={primary} type="button" className="btn primary" data-primary-action onClick={see}>See your missions <span className="kbd">Return</span></button>
      </footer>
    </div>
  </div>;
}
