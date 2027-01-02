// A TI4-style faction picker: a full-screen gallery of crests plus a detail sheet for the chosen
// faction (lore, playstyle pips, strengths paired with their price, the painted cards of its special
// unit and buildings, and its mission tree). The click is the selection: clicking a tile (or arrowing to it) makes
// it the seat's faction at once and shows its sheet. There is no hover preview. The one button names the choice
// ("Play as Germany"); it, Return and Esc all close the dialog and the choice stays.
import { useEffect, useId, useRef, useState } from 'react';
import { useMissionTree } from '../missions/catalog';
import { MISSION_ICON } from '../missions/model';
import { FACTIONS, FACTION_INFO, showPeoplesRules } from '../data';
import { FACTION_SHEETS, counteredBy, sheetCards, sheetPairs } from '../factionSheets';
import type { FactionChoice } from '../lobby';
import type { Faction } from '../types';
import { Icon, InfoMark, Kbd } from './bits';
import { Amounts } from './Amounts';
import { MedallionRow, PieceCard, PortraitFrame, PortraitRoundel, StarDivider } from './premium';
import { RANDOM_PORTRAIT_URL } from '../brand/ornaments';
import { Tip } from './Tip';
import { useCoarsePointer } from './useCoarsePointer';
import { AccountDialog } from './AccountDialog';
import { useModalDialog } from './useModalDialog';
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

/** The gallery's two groups, by `FactionSheet.tier`. */
const STANDARD = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'starter');
const ADVANCED = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'account');
const CHOICES: readonly FactionChoice[] = ['Random', ...STANDARD, ...ADVANCED];
export const ADVANCED_TIP = 'Advanced empires change a basic rule of the game, such as how you build or found cities. Recommended for experienced players.';

export function FactionPicker({
  value,
  onChange,
  label,
  own = false,
  disabled,
  locked,
  randomFrom = FACTIONS,
  peoplesTest,
}: {
  value: FactionChoice;
  onChange: (f: FactionChoice) => void;
  label: string;
  /** The seat is the player's own: the button says "Play as …", else "Choose …". */
  own?: boolean;
  disabled?: boolean;
  /** A human seat without an account (`access.ts`): factions that need one wear a lock. A click
   *  opens the sheet to read, with a button to sign up, and does not become the seat's choice until the player has. */
  locked?: (f: Faction) => boolean;
  /** What this seat's Random draws from. An online room's list, whatever the guest's own account opens. */
  randomFrom?: readonly Faction[];
  /** The setup option "New rules for peoples" is on, so the sheets say its rules. */
  peoplesTest?: boolean;
}) {
  const [open, setOpen] = useState(false);
  /** A faction that needs an account, opened to read its sheet: shown, never chosen. */
  const [preview, setPreview] = useState<Faction | null>(null);
  const touch = useCoarsePointer();
  const isLocked = (f: FactionChoice | undefined) => f !== undefined && f !== 'Random' && locked?.(f) === true;
  const choices = CHOICES;
  const someLocked = ADVANCED.some(isLocked);
  const [signingUp, setSigningUp] = useState(false);
  const confirmButton = useRef<HTMLButtonElement>(null);
  // The button that opened the form is gone after a sign-up, so the focus goes to the one that finishes the choice,
  // once the form has closed: until then the browser keeps the focus inside it.
  const justSignedUp = useRef(false);
  useEffect(() => {
    if (signingUp || !justSignedUp.current) return;
    justSignedUp.current = false;
    confirmButton.current?.focus({ preventScroll: true });
  }, [signingUp]);
  const titleId = useId();
  const sheetId = useId();
  const standardId = useId();
  const tiles = useRef<(HTMLButtonElement | null)[]>([]);
  const current = choices.indexOf(value);

  const close = () => {
    setOpen(false);
    setPreview(null);
  };
  // Arrow keys move the selection: the next faction becomes the seat's choice, same as a click.
  // `step` is the way to look for a choosable tile when the target is locked (End looks back from the end).
  const move = (to: number, step: 1 | -1) => {
    setPreview(null);
    let next = (to + choices.length) % choices.length;
    // A faction that needs an account can't be chosen without one: skip over it.
    for (let tries = 0; isLocked(choices[next]) && tries < choices.length; tries++) next = (next + step + choices.length) % choices.length;
    const choice = choices[next];
    if (!choice) return;
    onChange(choice);
    tiles.current[next]?.focus({ preventScroll: true });
    tiles.current[next]?.scrollIntoView({ block: 'nearest' });
  };

  const { dialogProps } = useModalDialog({
    open, onClose: close, restoreFocus: true, backdrop: 'click',
    onOpen: () => { tiles.current[current]?.focus({ preventScroll: true }); tiles.current[current]?.scrollIntoView({ block: 'nearest' }); },
    trapKeys: {
      escape: false,
      onKeyDown: (e) => {
        if (['ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft', 'Home', 'End'].includes(e.key)) {
          e.preventDefault();
          if (e.key === 'Home') move(0, 1);
          else if (e.key === 'End') move(choices.length - 1, -1);
          else { const step = e.key === 'ArrowDown' || e.key === 'ArrowRight' ? 1 : -1; move(current + step, step); }
          return true;
        }
        // Return on a sign-up button, or on the Close of what Advanced means, presses that button.
        if (e.key === 'Enter' && !(e.target as HTMLElement).closest('[data-sign-up], .tip-close')) { e.preventDefault(); close(); return true; }
      },
    },
  });

  const shown: FactionChoice = preview ?? value;
  const shownLocked = isLocked(shown);
  // Always the seat's real choice, never a faction opened only to read; a seat left on one it can't start with
  // gets no "Play as".
  const confirm = isLocked(value) ? 'Close' : value === 'Random'
    ? `${own ? 'Play' : 'Choose'} a random empire`
    : `${own ? 'Play as' : 'Choose'} ${FACTION_INFO[value].name}`;

  /** The faction being read becomes the seat's choice: it is what the player signed up for. */
  const signedUp = () => {
    setSigningUp(false);
    if (preview) onChange(preview);
    setPreview(null);
    justSignedUp.current = true;
  };

  const tile = (f: FactionChoice) => {
    const i = choices.indexOf(f);
    return (
      <button
        key={f}
        ref={(el) => { tiles.current[i] = el; }}
        role="option"
        data-faction={f}
        tabIndex={current === i ? 0 : -1}
        aria-selected={current === i}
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
          onChange(f);
          e.currentTarget.focus({ preventScroll: true });
        }}
      >
        <PortraitRoundel faction={f} size={36} className="fs-thumb" />
        <span className="fs-tile-text">
          <span className="fs-tile-name">{f === 'Random' ? 'Random' : FACTION_INFO[f].name}{f !== 'Random' && FACTION_SHEETS[f].early && <span className="fs-early-tag">Early design</span>}{f !== 'Random' && FACTION_SHEETS[f].beta && <span className="fs-early-tag" data-testid="fs-beta" title="Beta factions are excluded from Random.">Beta</span>}</span>
          <span className="fs-tile-identity">{f === 'Random' ? 'Decided by the map seed' : FACTION_SHEETS[f].identity}</span>
        </span>
        {current === i && <Icon name="ui-check" size={14} className="ui-mark fs-tile-check" />}
        {isLocked(f) && <Icon name="mark-lock" size={12} className="ui-mark fs-tile-lock" />}
      </button>
    );
  };

  return (
    <div className="faction-picker">
      <button
        className="lobby-select faction-current"
        aria-haspopup="dialog"
        aria-label={`${label}: ${value === 'Random' ? value : FACTION_INFO[value].name}`}
        disabled={disabled}
        onClick={(e) => { e.currentTarget.focus({ preventScroll: true }); setOpen(true); }}
      >
        {/* Eager: a lazy image in a button that is on screen from the first frame can stay blank in iOS WebKit. */}
        <PortraitRoundel faction={value} size={48} eager />
        <span className="faction-current-text">
          <span className="faction-current-name">{value === 'Random' ? value : FACTION_INFO[value].name}</span>
          <span className="faction-current-identity">{value === 'Random' ? 'Decided by the map seed' : isLocked(value) ? <span className="fs-locked-line"><Icon name="mark-lock" size={10} className="ui-mark" /> Needs a free account</span> : FACTION_SHEETS[value].identity}</span>
        </span>
      </button>
      <dialog
        {...dialogProps}
        className="faction-stage"
        aria-labelledby={titleId}
        data-testid="faction-stage"
      >
        <header className="fs-head">
          <h1 id={titleId}>{own ? 'Choose your empire' : 'Choose an empire'}</h1>
          <button ref={confirmButton} className={`btn fs-confirm${shownLocked ? '' : ' primary'}`} onClick={close} data-testid="faction-confirm">
            {confirm} {!touch && <Kbd>Return</Kbd>}
          </button>
        </header>
        <div className="fs-body">
          <div className="fs-gallery">
            <div className="fs-group" role="listbox" aria-label={label}>
              {tile('Random')}
              <div className="fs-group" role="group" aria-labelledby={standardId}>
                <div className="fs-group-head" role="presentation"><b id={standardId}>Standard</b></div>
                {STANDARD.map(tile)}
              </div>
            </div>
            {/* Its own list: the explanation and the sign-up button can't stand inside one. */}
            <div className="fs-group-head" data-testid="fs-advanced">
              <Tip content={ADVANCED_TIP} placement="top"><b>Advanced</b><span aria-hidden="true"><InfoMark /></span></Tip>
              {someLocked && <button type="button" data-sign-up data-testid="fs-sign-up" onClick={() => setSigningUp(true)}>Create a free account</button>}
            </div>
            <div className="fs-group" role="listbox" aria-label={`${label}, Advanced${someLocked ? ', needs a free account' : ''}`}>{ADVANCED.map(tile)}</div>
          </div>
          {shown === 'Random' ? (
            <div className="fs-sheet paper-grain" id={sheetId} data-testid="faction-sheet">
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
                  {randomFrom.filter((f) => !FACTION_SHEETS[f].beta).map((f) => <span key={f} className="fs-random-seal">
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
            <FactionSheetView faction={shown} sheetId={sheetId} peoplesTest={peoplesTest} onSignUp={shownLocked ? () => setSigningUp(true) : undefined} />
          )}
        </div>
      </dialog>
      {/* Outside the picker's dialog, so keys typed in the sign-up form are not the picker's shortcuts. */}
      {signingUp && <AccountDialog onClose={() => setSigningUp(false)} onSignedIn={signedUp} />}
    </div>
  );
}


const FACT_ICONS = { lose: 'ui-trend-down', counter: 'unit-spearman' } as const;

export function FactionSheetView({
  faction,
  sheetId,
  onSignUp,
  peoplesTest,
}: {
  faction: Exclude<FactionChoice, 'Random'>;
  sheetId: string;
  /** A faction that needs an account: a line under the name says so, with the button that opens the sign-up form. */
  onSignUp?: () => void;
  peoplesTest?: boolean;
}) {
  // The pieces below read their names and pictures from it. The store sets it again for the game on screen.
  showPeoplesRules(!!peoplesTest);
  const info = FACTION_INFO[faction];
  const sheet = FACTION_SHEETS[faction];
  const counter = counteredBy(faction, { peoples_test: peoplesTest });
  const pairs = sheetPairs(faction, { peoples_test: peoplesTest }).filter((p) => !p.onCard);
  const cards = sheetCards(faction);
  const tree = useMissionTree(faction);
  return (
    <div className="fs-sheet paper-grain" id={sheetId} data-testid="faction-sheet" data-faction={faction}>
      <div className="fs-hero">
        <PortraitFrame faction={faction} className="fs-portrait" />
        <div className="fs-hero-text">
          <div className="fs-sheet-name">{info.name}{sheet.early && <span className="fs-early-tag" data-testid="fs-early">Early design</span>}{sheet.beta && <span className="fs-early-tag" data-testid="fs-beta" title="Beta factions are excluded from Random.">Beta</span>}</div>
          <div className="fs-sheet-motto">{sheet.identity}</div>
          {onSignUp && (
            <div className="fs-unlock" data-testid="fs-unlock">
              <span><Icon name="mark-lock" size={12} className="ui-mark" /> Playing as {info.name} needs a free account.</span>
              <button className="btn primary" data-sign-up onClick={onSignUp}>Create a free account</button>
            </div>
          )}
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
          {pairs.map((p, i) => p.strength && p.strengthIcon && <MedallionRow key={i} icon={p.strengthIcon} tone="good" sign="Strength" className="fs-trait">{p.strength}</MedallionRow>)}
        </div>
        <div className="fs-col fs-col-bad" data-testid="fs-prices">
          <span className="fs-col-lbl bad">Drawbacks</span>
          {pairs.map((p, i) => p.price && p.priceIcon && <MedallionRow key={i} icon={p.priceIcon} tone="bad" sign="Price" className="fs-trait">{p.price}</MedallionRow>)}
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
              peoplesTest={peoplesTest}
              name={card.name}
              factionName={info.name}
              replaces={card.replaces}
              text={card.text}
            />)}
          </div>
        </div>
        <div className="fs-facts">
          {tree && (
            <div className="fs-fact fs-goal" data-testid="fs-missions">
              <span className="lbl"><Icon name={MISSION_ICON} size={13} />Missions</span>
              <div className="fs-goal-head"><b>{tree.title}</b></div>
              <p>{tree.ambition}</p>
            </div>
          )}
          {(counter || sheet.lose) && (
            <div className="fs-facts-col">
              {sheet.lose && (
                <div className="fs-fact">
                  <span className="lbl"><Icon name={FACT_ICONS.lose} size={13} />How you lose</span>
                  <p><Amounts text={sheet.lose} /></p>
                </div>
              )}
              {counter && (
                <div className="fs-fact">
                  <span className="lbl"><Icon name={FACT_ICONS.counter} size={13} />Countered by</span>
                  <p><Amounts text={counter} /></p>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
