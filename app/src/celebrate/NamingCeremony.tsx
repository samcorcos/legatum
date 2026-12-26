// The naming ceremony: a unit's third veteran promotion earns it a name drawn from its battle record (core
// `rules::battle_record`). Held like the unit intro: the player reads it, may rename the unit, then continues.
import { useEffect, useRef, useState } from 'react';
import { itemName } from '../data';
import { renameUnit } from '../commands';
import { useCombatFx } from '../feel';
import { MAX_UNIT_NAME_CHARS } from '../promotion';
import { deedStory } from '../battleRecord';
import { unitMiniatureUrl } from '../unitArt';
import { useReducedMotion } from '../ui/useReducedMotion';
import { TallyMarks } from '../ui/TallyMarks';
import type { NamingCard } from './naming';
import { showNamedUnit } from './momentActions';

export { showNamedUnit };
import './naming.css';

/** Marks per row before "+N": twelve fit the phone card at 22 px. */
const TALLY_CAP = 12;
const clean = (raw: string) => raw.trim().replace(/\s+/g, ' ');

export function NamingCeremony({ card, dismiss }: { card: NamingCard; dismiss(): void }) {
  const reduced = useReducedMotion();
  const animations = useCombatFx((s) => s.enabled);
  const [name, setName] = useState(card.name);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(card.name);
  const primary = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => { if (!editing) primary.current?.focus({ preventScroll: true }); else input.current?.select(); }, [editing]);
  // Protect rename mode even if focus leaves the <form>: Esc cancels editing instead of dismissing the ceremony,
  // and stray Return outside the form does not leak through to the game underneath.
  useEffect(() => {
    if (!editing) return;
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector('dialog[open]')) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        setDraft(name);
        setEditing(false);
        return;
      }
      if (e.key === 'Enter' && !(e.target instanceof Element && e.target.closest('[data-naming-rename]'))) {
        e.preventDefault();
        e.stopPropagation();
        input.current?.focus();
      }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [editing, name]);
  const unitName = itemName({ kind: 'Unit', unit: card.kind }, card.faction);
  const battles = card.record.battles ?? 0, kills = card.record.kills ?? 0, cities = card.record.cities ?? 0;
  // An aircraft never takes a city, so its record has no cities row.
  const rows = ([['battle', 'Battles', battles], ['kill', 'Enemies destroyed', kills], ['city', 'Cities taken', cities]] as const)
    .filter(([kind]) => !card.air || kind !== 'city');
  const save = () => {
    const next = clean(draft);
    if (next && next !== name && Array.from(next).length <= MAX_UNIT_NAME_CHARS && renameUnit(card.unit, next)) setName(next);
    setEditing(false);
  };
  const finish = () => { dismiss(); showNamedUnit(card); };
  return <section className={`naming${reduced || !animations ? ' still' : ''}`} role="dialog" aria-modal="true" aria-label={`Your ${unitName} earned a name: ${name}`} data-testid="naming-ceremony" data-game-overlay>
    <div className="naming-card">
      <img className="naming-art" src={unitMiniatureUrl(card.kind, card.faction) ?? undefined} alt="" />
      <p className="naming-kicker">{card.air ? 'A name earned in the air' : 'A name earned in battle'}</p>
      {editing
        ? <form className="naming-rename" data-naming-rename onSubmit={(e) => { e.preventDefault(); save(); }}
          onKeyDown={(e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setDraft(name); setEditing(false); } }}>
          <input ref={input} type="text" aria-label={card.air ? 'Aircraft name' : 'Unit name'} data-testid="naming-rename-input" value={draft} spellCheck={false} autoComplete="off"
            onChange={(e) => { const next = e.target.value; if (next.length < draft.length || Array.from(clean(next)).length <= MAX_UNIT_NAME_CHARS) setDraft(next); }}
 />
          <button type="submit" className="btn primary" data-testid="naming-rename-save">Save name</button>
        </form>
        : <div className="naming-ribbon"><h2 data-testid="naming-name">{name}</h2></div>}
      <p className="naming-story" data-testid="naming-story">{deedStory(card.deed, card.place, card.air)}</p>
      <dl className="naming-record" data-testid="naming-record">
        {rows.map(([kind, label, n], r) =>
          <div key={kind}><dt>{label}</dt><dd>{n > 0 ? <TallyMarks kind={kind} count={n} cap={TALLY_CAP} size={22} label={String(n)} start={rows.slice(0, r).reduce((sum, row) => sum + Math.min(row[2], TALLY_CAP), 0)} /> : <span className="naming-none">None yet</span>}</dd></div>)}
      </dl>
      <p className="naming-unit">Your {unitName} · Level {card.level}. The name stays with it through every upgrade.</p>
      {!editing && <footer>
        <button className="btn quiet" data-testid="naming-rename" data-naming-rename-open onClick={() => { setDraft(name); setEditing(true); }}>Rename</button>
        <button className="btn primary" ref={primary} data-testid="naming-continue" onClick={finish}>Continue <span className="kbd">Return</span></button>
      </footer>}
    </div>
  </section>;
}
