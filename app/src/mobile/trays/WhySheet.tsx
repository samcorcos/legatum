// "Why?" on the forecast strip (docs/design/phone-native/02-spec.md, "Attack and the forecast"; issue 2142): a kit sheet
// over the dimmed map with every number of the fight and where it comes from, as rows of an icon and a figure (pillar
// 5): what a capture scores, each side's health before and after with what took it, each side's strength term by term,
// the whole-fight block when other attacks share the target, then the other lines that change the decision and, quiet,
// the rules it rests on. The content is `forecastWhy.ts`, which reads the same model and warnings as the desktop
// forecast card.
import { useEffect, useRef } from 'react';
import type { ForecastWhy, WhyHealth, WhyNote, WhyTerm } from '../../forecastWhy';
import { Icon } from '../../ui/index';

const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

function Strength({ who, total, terms }: { who: string; total: number; terms: WhyTerm[] }) {
  return <section className="m-why-sec" aria-label={`${who} strength ${total}`}>
    <h3 className="m-sec m-why-total"><span>{who} strength</span><b className="m-num">{total}</b></h3>
    <ul className="m-why-terms">
      {terms.map((t, i) => <li key={`${t.label}-${i}`} className={t.value === 0 ? 'm-mut' : undefined} data-testid="why-term">
        <Icon name={t.icon} size={16} /><span className="m-why-label">{t.label}</span>
        <b className={`m-num${!t.base && t.value < 0 ? ' m-neg' : !t.base && t.value > 0 ? ' m-pos' : ''}`}>{t.base ? t.value : signed(t.value)}</b>
      </li>)}
    </ul>
  </section>;
}

function Health({ h }: { h: WhyHealth }) {
  const after = h.after ?? 0;
  const loss = h.hp - after;
  return <li data-testid="why-health">
    <span className="m-why-hp-name"><Icon name={h.walls ? 'ui-siege' : 'mark-heal'} size={16} /><span className="m-why-label">{h.label}</span>
      <span className="m-num">{h.after === h.hp ? <b>{h.hp}</b> : <>{h.hp} → {h.after === null ? <b>lost</b> : <b>{after}</b>}</>}</span>{h.after !== null && loss > 0 && <b className="m-num m-neg">−{loss}</b>}</span>
    {h.split.length > 0 && <small className="m-why-split">{h.split.map((s) => `${s.label} −${s.value}`).join(' · ')}</small>}
  </li>;
}

function Notes({ notes, lead, label }: { notes: WhyNote[]; lead?: boolean; label: string }) {
  if (!notes.length) return null;
  return <ul className={`m-why-notes${lead ? ' m-why-lead' : ''}`} aria-label={label}>
    {notes.map((n) => <li key={n.key} className={`note-${n.tone}`} data-testid={`why-note-${n.key}`}>
      <span className={`m-row-art m-emblem${n.tone === 'bad' ? ' bad' : ''}`}><Icon name={n.icon} size={16} /></span><span>{n.text}</span>
    </li>)}
  </ul>;
}

export function WhySheet({ why, onClose }: { why: ForecastWhy; onClose: () => void }) {
  const sheet = useRef<HTMLElement>(null);
  useEffect(() => {
    sheet.current?.focus({ preventScroll: true });
    // Capture phase: Escape closes Why first, before the map puts the aim away.
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); onClose(); } };
    window.addEventListener('keydown', esc, true);
    return () => window.removeEventListener('keydown', esc, true);
  }, [onClose]);
  // data-map-aim: a tap in here keeps the aimed attack (map/MapCards.tsx `useTouchDismiss` clears it on a tap anywhere else off the map).
  return <div className="m-aim-host" data-map-aim>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section ref={sheet} tabIndex={-1} className="m-fl m-sheet m-why-sheet" role="dialog" aria-label={`Why: ${why.title}`} data-testid="forecast-why">
      <header className="m-sh">
        <h2 className={`m-fhead ${why.tone}`}>{why.title}</h2><span className="m-grow" />
        <button type="button" className="m-x" aria-label="Close Why?" data-testid="forecast-why-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        {/* What a capture scores can decide the attack: under the headline, in gilt, as on the desktop card. */}
        <Notes lead label="What a capture scores" notes={why.notes.filter((n) => n.tone === 'vp')} />
        {why.detail && <p className={`m-line m-why-detail ${why.detailTone}`} data-testid="why-detail">{why.detail}</p>}
        {why.health.length > 0 && <section className="m-why-sec" aria-label="Health">
          <h3 className="m-sec">Health</h3>
          <ul className="m-why-terms m-why-health">{why.health.map((h) => <Health key={h.label} h={h} />)}</ul>
          {why.result && <p className={`m-line m-why-result ${why.result.tone}`} data-testid="why-result">{why.result.text}</p>}
        </section>}
        {why.strength && <div className="m-why-pair">
          <Strength who="Your" total={why.strength.you.total} terms={why.strength.you.terms} />
          <Strength who={why.strength.them.who} total={why.strength.them.total} terms={why.strength.them.terms} />
        </div>}
        {why.blocks.map((b) => <section key={b.key} className="m-why-sec" data-testid={`why-${b.key}`} aria-label={b.title}>
          <h3 className="m-sec">{b.title}</h3>
          {b.rows.length > 0 && <ul className="m-why-terms">{b.rows.map((r) => <li key={r.key}><span className="m-why-label">{r.label}</span><b className="m-num">{r.value}</b>{r.note && <small className="m-mut">{r.note}</small>}</li>)}</ul>}
          {b.result && <p className={`m-line m-why-result ${b.tone}`}>{b.result}</p>}
        </section>)}
        <Notes label="What changes the decision" notes={why.notes.filter((n) => n.tone !== 'vp')} />
        {why.rules.length > 0 && <div className="m-why-rules">{why.rules.map((r) => <p key={r.key}>{r.lead ? `${r.lead}: ` : ''}{r.text}</p>)}</div>}
      </div>
    </section>
  </div>;
}
