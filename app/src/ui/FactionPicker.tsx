// A TI4-style faction picker: a full-screen gallery of crests plus a detail sheet for the chosen
// faction (lore, playstyle pips, strengths paired with their price, the painted cards of its special
// unit and buildings, its goal in one block, and its counter). The click is the selection: clicking a tile (or arrowing to it) makes
// it the seat's faction at once and shows its sheet. There is no hover preview and no confirm
// button; Close (or Return, or Esc) just closes the dialog and the choice stays.
import { useEffect, useId, useRef, useState } from 'react';
import { RULES, FACTIONS, FACTION_GOAL, FACTION_INFO, factionGoalTerms, factionGoalVp, type FactionGoal } from '../data';
import { FACTION_SHEETS, sheetCards } from '../factionSheets';
import type { FactionChoice } from '../lobby';
import type { Faction } from '../types';
import { Icon, Kbd } from './bits';
import { Amounts } from './Amounts';
import { MedallionRow, PieceCard, PortraitFrame, PortraitRoundel, StarDivider } from './premium';
import { RANDOM_PORTRAIT_URL, largePortraitUrl, leaderPortraitUrl } from '../brand/ornaments';
import { touchHaptic } from '../feel/haptics';
import { useCoarsePointer } from './useCoarsePointer';
import { usePhoneLayout } from './usePhoneLayout';
import './FactionPicker.css';

function Pips({ label, value, max = 5 }: { label: string; value: number; max?: number }) {
  return (
    <span className="fs-pips" aria-label={`${label} ${value} of ${max}`}>
      <span className="fs-pips-label">{label}</span>
      <span className="fs-pips-dots" aria-hidden="true">
        {Array.from({ length: max }, (_, i) => (
          <span key={i} className={`fs-pip ${i < value ? 'on' : ''}`} />
        ))}
      </span>
    </span>
  );
}

export function FactionPicker({
  value,
  onChange,
  label,
  disabled,
  variant = 'select',
  chooseTitle,
  short = false,
  locked,
}: {
  value: FactionChoice;
  onChange: (f: FactionChoice) => void;
  label: string;
  disabled?: boolean;
  /** How the closed picker looks: a select-like box (desktop seats table), or, on the phone setup, your empire as a
   *  large card ('hero') or a rival as a list row ('row'). */
  variant?: 'select' | 'hero' | 'row';
  /** Phone: a seat the player does not play (an opponent, or every seat while watching): the sheet's heading
   *  ("Choose an opponent", "Choose an empire") and a "Choose X" button, never "your empire" or "Play as". */
  chooseTitle?: string;
  /** A row with something beside it (a team): Random reads "Random", the "?" portrait says the rest. */
  short?: boolean;
  /** A human seat when paid factions are switched on (`purchases.ts`): factions this seat may not start with are dimmed,
   *  say "Paid" in place of their tagline, and open their sheet to read without becoming the seat's choice. */
  locked?: (f: Faction) => boolean;
}) {
  const [open, setOpen] = useState(false);
  /** A paid faction this seat can't start with, opened to read its sheet: shown, never chosen. */
  const [preview, setPreview] = useState<Faction | null>(null);
  const touch = useCoarsePointer();
  // Phone: a plain × leaves at the top; the primary, "Play as …", waits at the thumb.
  const phone = usePhoneLayout();
  const choices: FactionChoice[] = ['Random', ...FACTIONS];
  const titleId = useId();
  const sheetId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const tiles = useRef<(HTMLButtonElement | null)[]>([]);
  const current = choices.indexOf(value);
  const isLocked = (f: FactionChoice | undefined) => f !== undefined && f !== 'Random' && locked?.(f) === true;
  /** A locked tile's tagline: it says the faction is paid, on every layout, in place of its identity. */
  const paidLine = <span className="fs-paid" data-testid="fs-paid"><Icon name="mark-lock" size={10} className="ui-mark" /> Paid</span>;

  useEffect(() => {
    const el = dialog.current;
    if (!el) return;
    if (open && !el.open) {
      el.showModal();
      tiles.current[current]?.focus({ preventScroll: true });
      tiles.current[current]?.scrollIntoView({ block: 'nearest' });
    } else if (!open && el.open) el.close();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const close = () => {
    setOpen(false);
    setPreview(null);
    trigger.current?.focus();
  };
  // Arrow keys move the selection: the next faction becomes the seat's choice, same as a click.
  // `step` is the way to look for a choosable tile when the target is locked (End looks back from the end).
  const move = (to: number, step: 1 | -1) => {
    setPreview(null);
    let next = (to + choices.length) % choices.length;
    // A paid faction a human seat does not own can't be chosen: skip over it.
    for (let tries = 0; isLocked(choices[next]) && tries < choices.length; tries++) next = (next + step + choices.length) % choices.length;
    const choice = choices[next];
    if (!choice) return;
    onChange(choice);
    tiles.current[next]?.focus({ preventScroll: true });
    tiles.current[next]?.scrollIntoView({ block: 'nearest' });
  };

  const shown: FactionChoice = preview ?? value;
  const shownLocked = isLocked(shown);
  const shownName = shown === 'Random' ? 'Random' : FACTION_INFO[shown].name;

  return (
    <div className="faction-picker">
      <button
        ref={trigger}
        className={variant === 'select' ? 'lobby-select faction-current' : `faction-current faction-${variant}`}
        aria-haspopup="dialog"
        aria-label={`${label}: ${value === 'Random' ? value : FACTION_INFO[value].name}`}
        disabled={disabled}
        onClick={() => { if (variant !== 'select') touchHaptic('select'); setOpen(true); }}
      >
        {/* Eager: a lazy image in a button that is on screen from the first frame can stay blank in iOS WebKit. */}
        <PortraitRoundel faction={value} size={variant === 'hero' ? 76 : variant === 'row' ? 44 : 48} eager />
        <span className="faction-current-text">
          <span className="faction-current-name">{value === 'Random' ? (variant === 'select' || short ? value : 'Random people') : FACTION_INFO[value].name}</span>
          {(variant !== 'row' || value !== 'Random') && <span className="faction-current-identity">{value === 'Random' ? 'Decided by the map seed' : isLocked(value) ? paidLine : FACTION_SHEETS[value].identity}</span>}
        </span>
        {variant !== 'select' && <span className="faction-chevron" aria-hidden="true" />}
      </button>
      <dialog
        ref={dialog}
        className="faction-stage"
        aria-labelledby={titleId}
        data-testid="faction-stage"
        onCancel={(e) => { e.preventDefault(); close(); }}
        onClose={close}
        // A click on the dimmed backdrop lands on the dialog element itself: it closes, keeping the choice.
        onClick={(e) => { if (e.target === e.currentTarget) close(); }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === 'Tab') {
            const stops = e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled):not([tabindex="-1"])');
            const first = stops[0], last = stops[stops.length - 1];
            if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
            else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
          } else if (['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft', 'Home', 'End'].includes(e.key)) {
            e.preventDefault();
            if (e.key === 'Home') move(0, 1);
            else if (e.key === 'End') move(choices.length - 1, -1);
            else { const step = e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : -1; move(current + step, step); }
          } else if (e.key === 'Enter') {
            e.preventDefault();
            close();
          }
        }}
      >
        <header className="fs-head">
          <h1 id={titleId}>{phone && chooseTitle ? chooseTitle : 'Choose your empire'}</h1>
          <span className="fs-chosen" role="status" data-testid="faction-chosen">
            <Icon name="ui-check" size={14} className="ui-mark" />
            <span>Chosen: <strong>{value === 'Random' ? 'Random' : FACTION_INFO[value].name}</strong></span>
          </span>
          {phone
            ? <button type="button" className="fs-close fs-x" onClick={close} aria-label="Close faction picker">×</button>
            : <button className="btn primary fs-close" onClick={close} aria-label="Close faction picker">
              Close {!touch && <Kbd>Return</Kbd>}
            </button>}
        </header>
        <div className="fs-body">
          <div className="fs-gallery" role="listbox" aria-label={label}>
            {choices.map((f, i) => (
              <button
                key={f}
                ref={(el) => { tiles.current[i] = el; }}
                role="option"
                data-faction={f}
                tabIndex={current === i ? 0 : -1}
                aria-selected={current === i}
                aria-disabled={isLocked(f) || undefined}
                aria-describedby={current === i ? sheetId : undefined}
                className={`fs-tile ${current === i ? 'on' : ''} ${isLocked(f) ? 'locked' : ''} ${preview === f ? 'previewing' : ''}`}
                // The click is the selection. Focus is set by hand because Safari does not focus a
                // button on click, and the arrow keys need to start from the clicked tile.
                onClick={(e) => {
                  if (isLocked(f)) {
                    // Read it, don't choose it: the seat keeps its faction.
                    setPreview(f as Faction);
                    e.currentTarget.focus({ preventScroll: true });
                    return;
                  }
                  setPreview(null);
                  if (phone && f !== value) touchHaptic('select');
                  onChange(f);
                  e.currentTarget.focus({ preventScroll: true });
                }}
              >
                <PortraitRoundel faction={f} size={phone ? 52 : 36} className="fs-thumb" eager={phone} />
                <span className="fs-tile-text">
                  <span className="fs-tile-name">{f === 'Random' ? 'Random' : FACTION_INFO[f].name}{f !== 'Random' && FACTION_SHEETS[f].early && <span className="fs-early-tag">Early design</span>}{f !== 'Random' && FACTION_SHEETS[f].beta && <span className="fs-early-tag" data-testid="fs-beta" title="Beta factions are excluded from Random.">Beta</span>}</span>
                  <span className="fs-tile-identity">{f === 'Random' ? 'Decided by the map seed' : isLocked(f) ? paidLine : FACTION_SHEETS[f].identity}</span>
                </span>
                {current === i && <Icon name="ui-check" size={14} className="ui-mark fs-tile-check" />}
              </button>
            ))}
          </div>
          {shown === 'Random' ? (
            <div className="fs-sheet paper-grain" id={sheetId} data-testid="faction-sheet">
              {phone && <SheetBanner src={RANDOM_PORTRAIT_URL} />}
              <div className="fs-hero">
                <PortraitFrame faction={null} className="fs-portrait fs-portrait-random">
                  {RANDOM_PORTRAIT_URL ? <img src={RANDOM_PORTRAIT_URL} alt="" draggable={false} /> : <Icon name="ui-random" size={72} className="random-mark" />}
                </PortraitFrame>
                <div className="fs-hero-text">
                  <div className="fs-sheet-name">Random</div>
                  <div className="fs-sheet-motto">Decided by the map seed</div>
                  <StarDivider />
                  <p className="fs-lore">A faction picked from the map seed when the game begins.</p>
                </div>
              </div>
              <section className="fs-random-candidates" aria-label="Possible factions">
                <div className="fs-random-label">Could be any of these</div>
                <div className="fs-random-seals">
                  {FACTIONS.filter((f) => !FACTION_SHEETS[f].beta && !isLocked(f)).map((f) => <span key={f} className="fs-random-seal">
                    <PortraitRoundel faction={f} size={52} />
                    <span className="fs-random-seal-text">
                      <b>{FACTION_INFO[f].name}</b>
                      <small>{FACTION_SHEETS[f].identity}</small>
                    </span>
                  </span>)}
                </div>
                <p>The seed chooses one when the game begins.</p>
              </section>
            </div>
          ) : (
            <FactionSheetView faction={shown} sheetId={sheetId} banner={phone} noKeys={touch || phone} paid={shownLocked} />
          )}
        </div>
        {phone && <footer className="fs-foot">
          <button className="btn primary fs-confirm" disabled={shownLocked} onClick={() => { touchHaptic('commit'); close(); }} data-testid="faction-play">{shownLocked ? `${shownName} is a paid faction` : chooseTitle ? (shown === 'Random' ? 'Choose a random people' : `Choose ${shownName}`) : shown === 'Random' ? 'Play a random people' : `Play as ${shownName}`}</button>
        </footer>}
      </dialog>
    </div>
  );
}

/** Phone: the faction's painting across the full width at the top of its sheet, fading into the paper. */
function SheetBanner({ src, large }: { src: string | null; large?: string | null }) {
  if (!src) return null;
  return (
    <figure className="fs-banner" aria-hidden="true">
      <img key={src} src={large ?? src} srcSet={large ? `${src} 360w, ${large} 512w` : undefined} sizes={large ? '100vw' : undefined} alt="" draggable={false} />
    </figure>
  );
}

const FACT_ICONS = { lose: 'ui-trend-down', counter: 'unit-spearman' } as const;

/** Where in the game a goal is acted on (only goals with an action of their own). */
const goalWhere = (faction: Exclude<FactionChoice, 'Random'>, goal: FactionGoal, noKeys = false): string | null => {
  const key = noKeys ? '' : ' (G)';
  if (faction === 'Sparta') return `In the game: Retire this veteran on its unit card, or use the Victory race${key}.`;
  if (faction === 'Rome') return `In the game: select a level ${RULES.coloniaLevel} melee veteran and open the Settle lens; gilt rings mark the sites.`;
  return goal.action ? `In the game: ${goal.action} in the Victory race${key}.` : null;
};

export function FactionSheetView({
  faction,
  sheetId,
  banner = false,
  noKeys = false,
  paid = false,
}: {
  faction: Exclude<FactionChoice, 'Random'>;
  sheetId: string;
  /** Phone: the painting as a full-width banner above the name (the framed portrait beside it is hidden). */
  banner?: boolean;
  /** A touch screen has no keys: the goal line drops "(G)". */
  noKeys?: boolean;
  /** A paid faction this seat can't start with: one line under the name says so. */
  paid?: boolean;
}) {
  const info = FACTION_INFO[faction];
  const sheet = FACTION_SHEETS[faction];
  const cards = sheetCards(faction);
  // A faction with no goal yet (an early design) says so in the goal block's place.
  const goal: FactionGoal | undefined = factionGoalVp(faction) > 0 ? FACTION_GOAL[faction] : undefined;
  const where = goal && goalWhere(faction, goal, noKeys);
  return (
    <div className="fs-sheet paper-grain" id={sheetId} data-testid="faction-sheet" data-faction={faction}>
      {banner && <SheetBanner src={leaderPortraitUrl(faction)} large={largePortraitUrl(faction)} />}
      <div className="fs-hero">
        <PortraitFrame faction={faction} className="fs-portrait" />
        <div className="fs-hero-text">
          <div className="fs-sheet-name">{info.name}{sheet.early && <span className="fs-early-tag" data-testid="fs-early">Early design</span>}{sheet.beta && <span className="fs-early-tag" data-testid="fs-beta" title="Beta factions are excluded from Random.">Beta</span>}</div>
          <div className="fs-sheet-motto">{sheet.identity}</div>
          {paid && <p className="fs-paid fs-paid-note" data-testid="fs-paid-note"><Icon name="mark-lock" size={12} className="ui-mark" /> A paid faction. AI empires can play it.</p>}
          <p className="fs-lore">{sheet.lore}</p>
          <div className="fs-ratings">
            <Pips label="Aggression" value={sheet.ratings.aggression} />
            <Pips label="Economy" value={sheet.ratings.economy} />
            <Pips label="Complexity" value={sheet.ratings.complexity} />
          </div>
        </div>
      </div>
      <div className="fs-pairs">
        <div className="fs-col fs-col-good" data-testid="fs-strengths">
          <span className="fs-col-lbl good">Strengths</span>
          {sheet.pairs.filter((p) => !p.onCard).map((p, i) => p.strength && p.strengthIcon && <MedallionRow key={i} icon={p.strengthIcon} tone="good" sign="Strength" className="fs-trait">{p.strength}</MedallionRow>)}
        </div>
        <div className="fs-col fs-col-bad" data-testid="fs-prices">
          <span className="fs-col-lbl bad">Drawbacks</span>
          {sheet.pairs.filter((p) => !p.onCard).map((p, i) => p.price && p.priceIcon && <MedallionRow key={i} icon={p.priceIcon} tone="bad" sign="Price" className="fs-trait">{p.price}</MedallionRow>)}
        </div>
      </div>
      <div className="fs-lower">
        <div className="fs-pieces-band">
          <span className="fs-col-lbl">{cards.length === 1 ? 'Unique unit' : 'Unique pieces'}</span>
          <div className="fs-cards" data-count={cards.length}>
            {cards.map((card) => <PieceCard
              key={card.name}
              faction={faction}
              piece={card.item}
              name={card.name}
              factionName={info.name}
              replaces={card.replaces}
              text={card.text}
            />)}
          </div>
        </div>
        <div className="fs-facts">
          {goal && (
            <div className="fs-fact fs-goal">
              <span className="lbl"><Icon name={goal.icon} size={13} />Goal</span>
              <div className="fs-goal-head"><b>{goal.name}</b><span><Amounts text={factionGoalTerms(faction)} /></span></div>
              <p><Amounts text={`${(goal.sheet ?? goal.detail)()}.`} /></p>
              {where && <p className="fs-goal-location">{where}</p>}
            </div>
          )}
          {!goal && sheet.early && (
            <div className="fs-fact fs-goal fs-goal-early" data-testid="fs-goal-early">
              <span className="lbl"><Icon name="ui-alert" size={13} />Goal</span>
              <p>Early design: no faction goal yet.</p>
            </div>
          )}
          {(sheet.counteredBy || sheet.lose) && (
            <div className="fs-facts-col">
              {sheet.lose && (
                <div className="fs-fact">
                  <span className="lbl"><Icon name={FACT_ICONS.lose} size={13} />How you lose</span>
                  <p><Amounts text={sheet.lose} /></p>
                </div>
              )}
              {sheet.counteredBy && (
                <div className="fs-fact">
                  <span className="lbl"><Icon name={FACT_ICONS.counter} size={13} />Countered by</span>
                  <p><Amounts text={sheet.counteredBy} /></p>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
