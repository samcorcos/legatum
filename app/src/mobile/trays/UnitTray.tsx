// The unit tray: the one bottom surface while a unit is selected. The miniature, icon-and-number stats, and the
// unit's orders as orbs; the tiles it can reach are the Move control, so there is no Move orb (02-spec.md, section 7).
import type { ReactNode } from 'react';
import { toggleMoveSelected, toggleRangedMode } from '../../commands';
import { feel } from '../../feel';
import { joinsNote } from '../../provinces';
import { unsuppliedShortageName } from '../../industry';
import { moveCount, movesSentence } from '../../moveWords';
import { useGame } from '../../store';
import type { PlayerView, UnitKind, UnitView } from '../../types';
import { unitCardUrl } from '../../unitArt';
import { classRule } from '../../unitNotes';
import { Amounts } from '../../ui/Amounts';
import { Icon, Tip } from '../../ui/index';
import { occupationLead } from '../../ui/forecastWarnings';
import { useUnitCard } from '../../ui/unitCardModel';
import { MAX_MOVE_PIPS, MovePips } from '../shared';
import { bankruptcyTarget, splitOrbs, unitOrbs, type Orb } from './unitOrbs';

export function OrbButton({ o, finished }: { o: Orb; finished: boolean }) {
  return (
    <button type="button" className={`m-orb${o.primary ? ' pri' : ''}${o.on ? ' on' : ''}${o.danger ? ' danger' : ''}`} disabled={finished || o.disabled} aria-pressed={o.on}
      data-primary-action={o.primary || undefined} data-advisor-action={o.target ?? o.key} onClick={() => { o.onClick(); }}>
      <u aria-hidden="true"><Icon name={o.icon} size={22} /></u>
      {o.label}
      {o.disabled && o.why ? <small>{o.why}</small> : o.sub && !o.disabled ? <small className="sub">{o.sub}</small> : null}
    </button>
  );
}

export function UnitTray({ unit, view, onMore }: { unit: UnitView; view: PlayerView; onMore: () => void }) {
  const m = useUnitCard(unit, view, true);
  const close = () => useGame.getState().select(null);
  const art = unitCardUrl(unit.kind as UnitKind, m.madeBy);
  const strength = m.idleLoss ? m.fullStrength - m.idleLoss : m.fullStrength;
  const head = (
    <>
      {art && <img className="m-mini" src={art} alt="" width={76} height={76} draggable={false} />}
      <div className={`m-th${art ? ' art' : ''}`}>
        <h2>{unit.name ?? m.fromLabel}</h2>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label={`Close ${m.fromLabel}`} onClick={close}><Icon name="ui-cross" size={16} /></button>
      </div>
    </>
  );
  const stats = (
    <div className={`m-stats${art ? ' art' : ''}`}>
      <Tip className="m-st" content={`Health ${unit.hp} of 100.`} summary={`Health ${unit.hp}`}>
        <span className={`m-meter${unit.hp < 35 ? ' low' : unit.hp < 70 ? ' mid' : ''}`} role="img" aria-label={`Health ${unit.hp}`}><i style={{ width: `${unit.hp}%` }} /></span><b>{unit.hp}</b>
      </Tip>
      <Tip className="m-st" content={movesSentence(m.moves, unit.max_moves, m.moveBonus)} summary={moveCount(m.moves)}>
        {unit.max_moves <= 6 && m.moves <= MAX_MOVE_PIPS
          ? <MovePips moves={m.moves} max={unit.max_moves} bonus={m.moveBonus} />
          : <><Icon name="mark-move" size={14} /><b>{m.moves}</b></>}
      </Tip>
      {unit.military && strength > 0 && <Tip className="m-st" content={`Strength ${strength} in attack and defence.${m.idleLoss ? ` No ${unsuppliedShortageName(unit) ?? 'supply'} supply, so it fights weaker (${m.fullStrength} with it).` : ''}`} summary={`Strength ${strength}`}>
        <Icon name="fortify" size={14} /><b className={m.idleLoss ? 'm-neg' : undefined}>{strength}</b>
      </Tip>}
      {unit.ranged > 0 && <Tip className="m-st" content={`Ranged strength ${unit.ranged}, range ${unit.range}.`} summary={`Ranged ${unit.ranged}`}>
        <Icon name="unit-archer" size={14} /><b>{unit.ranged}</b>
      </Tip>}
    </div>
  );
  const shell = (body: ReactNode) => (
    <section className="m-fl m-tray m-unit" data-testid="mobile-unit-tray" data-advisor-actions aria-label={`${m.fromLabel} actions`} data-lead={m.lead ?? undefined}>{body}</section>
  );

  // Aiming: the tray steps back to one line so the map is the control.
  if (m.mine && m.mode !== 'normal') return shell(
    <div className="m-aim">
      <p data-testid="phone-targeting">{m.mode === 'ranged' ? 'Tap a target in range' : 'Tap a tile on the map'}<small>{m.fromLabel}</small></p>
      <button type="button" className="m-btn" onClick={m.mode === 'ranged' ? toggleRangedMode : toggleMoveSelected}>Cancel</button>
    </div>,
  );
  if (!m.mine) {
    const cls = !m.teammate && unit.military ? classRule(unit.kind as UnitKind) : null;
    return shell(<>{head}{stats}<p className="m-line">
      {cls && <><Tip content={<p><b>{cls.name}.</b> {cls.rule}</p>} summary={cls.name}><span className="m-look-why">{cls.name}</span></Tip>{' · '}</>}
      {m.teammate ? `Commanded by ${m.owner?.name}` : m.stats.blurb}
    </p></>);
  }

  const pending = m.pending;
  const { shown } = splitOrbs(unitOrbs(m, unit, view));
  shown.push({ key: 'more', label: 'More', icon: 'ui-chevron-up', onClick: () => { onMore(); feel.select(); } });
  const bankruptcy = view.economy.bankruptcy;
  const disbanding = pending?.type === 'DisbandUnit';
  const bankrupt = bankruptcyTarget(m, unit, view);
  const joins = m.readyToFound && !m.foundBlocked ? joinsNote(view, unit.pos) : undefined;
  const line = m.doomed ? <p className="m-line warn" role="alert" data-testid="phone-city-fire">{m.fireLine}</p>
    : bankrupt || disbanding ? <p className="m-line warn" role="alert" data-testid="phone-bankruptcy"><Amounts text={disbanding ? 'Disbands at turn end.' : `Next turn −${Math.abs(bankruptcy!.gold.total)} Gold: this unit will be disbanded.`} /></p>
    : m.broken ? <p className="m-line warn" role="alert">{m.why}</p>
    : pending && m.status ? <p className="m-line" data-testid="phone-order-status">{m.status}</p>
    : m.locked ? <p className="m-line">{occupationLead(view, unit)}</p>
    : joins ? <p className="m-line" data-testid="found-city-joins">{joins}</p>
    : null;
  return shell(<>
    {head}
    {stats}
    {line}
    <div className="m-orbs">{shown.map((o) => <OrbButton key={o.key} o={o} finished={view.finished} />)}</div>
  </>);
}
