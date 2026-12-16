// The unit tray: the one bottom surface while a unit is selected. The miniature, icon-and-number stats, and the
// unit's orders as orbs; the tiles it can reach are the Move control, so there is no Move orb (02-spec.md, section 7).
import type { ReactNode } from 'react';
import { cancelSelected, disbandSelected, foundCitySelected, healSelected, siegeSelected, skipSelected, sleepSelected,
  toggleAutoExploreSelected, toggleMoveSelected, toggleRangedMode, upgradeSelected } from '../../commands';
import { canAutoExplore } from '../../data';
import { feel } from '../../feel';
import { useGame } from '../../store';
import type { PlayerView, UnitKind, UnitView } from '../../types';
import { unitCardUrl } from '../../unitArt';
import { Amounts } from '../../ui/Amounts';
import { Icon, Tip } from '../../ui/index';
import { occupationLead } from '../../ui/forecastWarnings';
import { useUnitCard } from '../../ui/unitCardModel';

interface Orb { key: string; label: string; icon: string; onClick: () => void; primary?: boolean; on?: boolean; danger?: boolean; disabled?: boolean; why?: string | null; target?: string }

function OrbButton({ o, finished }: { o: Orb; finished: boolean }) {
  return (
    <button type="button" className={`m-orb${o.primary ? ' pri' : ''}${o.on ? ' on' : ''}${o.danger ? ' danger' : ''}`} disabled={finished || o.disabled} aria-pressed={o.on}
      data-primary-action={o.primary || undefined} data-advisor-action={o.target ?? o.key} onClick={() => { o.onClick(); }}>
      <u aria-hidden="true"><Icon name={o.icon} size={22} /></u>
      {o.label}
      {o.disabled && o.why && <small>{o.why}</small>}
    </button>
  );
}

/** At most five orbs fit a 320 px tray; the unit's full card holds the rest. */
const MAX_ORBS = 5;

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
      <Tip className="m-st" content={`${m.moves} of ${unit.max_moves} moves this turn.`} summary={`${m.moves} moves`}>
        {unit.max_moves <= 6
          ? <span className="m-pips" role="img" aria-label={`${m.moves} moves`}>{Array.from({ length: Math.max(unit.max_moves, m.moves) }, (_, i) => <i key={i} className={i < m.moves ? '' : 'o'} />)}</span>
          : <><Icon name="mark-move" size={14} /><b>{m.moves}</b></>}
      </Tip>
      {unit.military && strength > 0 && <Tip className="m-st" content={`Strength ${strength} in attack and defence.${m.idleLoss ? ` No ${unit.unsupplied} supply, so it fights weaker (${m.fullStrength} with it).` : ''}`} summary={`Strength ${strength}`}>
        <Icon name="fortify" size={14} /><b className={m.idleLoss ? 'm-neg' : undefined}>{strength}</b>
      </Tip>}
      {unit.ranged > 0 && <Tip className="m-st" content={`Ranged strength ${unit.ranged}, range ${unit.range}.`} summary={`Ranged ${unit.ranged}`}>
        <Icon name="unit-archer" size={14} /><b>{unit.ranged}</b>
      </Tip>}
    </div>
  );
  const shell = (body: ReactNode) => (
    <section className="m-fl m-tray" data-testid="mobile-unit-tray" data-advisor-actions aria-label={`${m.fromLabel} actions`} data-lead={m.lead ?? undefined}>{body}</section>
  );

  // Aiming: the tray steps back to one line so the map is the control.
  if (m.mine && m.mode !== 'normal') return shell(
    <div className="m-aim">
      <p data-testid="phone-targeting">{m.mode === 'ranged' ? 'Tap a target in range' : 'Tap a tile on the map'}<small>{m.fromLabel}</small></p>
      <button type="button" className="m-btn" onClick={m.mode === 'ranged' ? toggleRangedMode : toggleMoveSelected}>Cancel</button>
    </div>,
  );
  if (!m.mine) return shell(<>{head}{stats}<p className="m-line">{m.teammate ? `Commanded by ${m.owner?.name}` : m.stats.blurb}</p></>);

  const pending = m.pending;
  const orbs: Orb[] = [];
  if (m.doomed) {
    // City fire destroys it before anyone moves: only what can still matter is offered.
    if (m.upgradeSavesIt && m.upgrade) orbs.push({ key: 'upgrade', label: `Upgrade`, icon: 'ui-trend-up', onClick: upgradeSelected, on: pending?.type === 'UpgradeUnit',
      primary: !m.upgrade.blocker && !pending, disabled: !!m.upgrade.blocker && pending?.type !== 'UpgradeUnit', why: m.upgrade.blocker ? 'Not now' : null });
    if (m.lastShot) orbs.push({ key: 'ranged', label: 'Shoot', icon: 'unit-archer', onClick: toggleRangedMode, on: pending?.type === 'RangedAttack',
      primary: !pending && !(m.upgradeSavesIt && m.upgrade && !m.upgrade.blocker) });
  } else {
    const slot = m.peekSlot;
    if (m.lead === 'promote') orbs.push({ key: 'promote', label: 'Promote', icon: 'effect-insight', onClick: () => useGame.getState().set({ promotionModalOpen: true, mode: 'normal' }) });
    if (m.canShoot && !pending) orbs.push({ key: 'ranged', label: 'Shoot', icon: 'unit-archer', onClick: toggleRangedMode });
    if (slot === 'upgrade' && m.upgrade) orbs.push({ key: 'upgrade', label: `Upgrade`, icon: 'ui-trend-up', onClick: upgradeSelected, on: pending?.type === 'UpgradeUnit' });
    if (slot === 'siege') orbs.push({ key: 'siege', label: 'Siege', icon: 'ui-siege', onClick: siegeSelected, on: pending?.type === 'UpgradeSiege' });
    if (m.canFound) orbs.push({ key: 'found', label: m.foundLabel, icon: 'mark-found', onClick: foundCitySelected, on: pending?.type === 'FoundCity', disabled: !!m.foundBlocked, why: m.foundBlocked?.replace(/\.$/, '') });
    if (canAutoExplore(unit.kind) && !m.locked) orbs.push({ key: 'explore', label: m.exploring ? 'Stop exploring' : 'Explore', icon: 'unit-scout', onClick: toggleAutoExploreSelected, on: m.exploring });
    if (m.healOffered) orbs.push({ key: 'heal', label: 'Heal', icon: 'mark-heal', onClick: healSelected, on: m.standing === 'Heal', disabled: !!m.healBlocked && m.standing !== 'Heal', why: m.healBlocked ? 'Not here' : null });
    if (!m.canFound) orbs.push({ key: 'rest', label: m.canFortify ? 'Fortify' : 'Sleep', icon: m.canFortify ? 'fortify' : 'mark-sleep', onClick: sleepSelected, on: m.standing === 'Sleep' && !m.released, target: 'fortify' });
    orbs.push({ key: 'skip', label: 'Skip turn', icon: 'mark-skip', onClick: skipSelected, on: pending?.type === 'SkipUnit' });
    for (const o of orbs) if (o.key === m.lead && !o.disabled) o.primary = true;
    const first = orbs.findIndex((o) => o.key === (m.lead ?? slot));
    if (first > 0) orbs.unshift(...orbs.splice(first, 1));
  }
  const bankruptcy = view.economy.bankruptcy;
  const disbanding = pending?.type === 'DisbandUnit';
  const anyDisbandQueued = m.orders.some((o) => o.type === 'DisbandUnit' && view.units.some((u) => u.id === o.unit && u.owner === view.me));
  const bankruptcyTarget = !m.over && !m.locked && !!bankruptcy && bankruptcy.gold.total < 0 && bankruptcy.disband?.unit === unit.id && (!anyDisbandQueued || disbanding);
  if ((bankruptcyTarget || disbanding) && !m.over && !m.locked) orbs.unshift({ key: 'disband', label: 'Disband', icon: 'ui-cross', onClick: () => disbandSelected(false), on: disbanding, danger: true });
  if (pending && !m.over) orbs.push({ key: 'cancel', label: 'Cancel order', icon: 'ui-cross', onClick: cancelSelected });
  const shown = orbs.slice(0, MAX_ORBS - 1);
  shown.push({ key: 'more', label: 'More', icon: 'ui-chevron-up', onClick: () => { onMore(); feel.select(); } });
  const line = m.doomed ? <p className="m-line warn" role="alert" data-testid="phone-city-fire">{m.fireLine}</p>
    : bankruptcyTarget || disbanding ? <p className="m-line warn" role="alert" data-testid="phone-bankruptcy"><Amounts text={disbanding ? 'Disbands at turn end.' : `Next turn −${Math.abs(bankruptcy!.gold.total)} Gold: this unit will be disbanded.`} /></p>
    : m.broken ? <p className="m-line warn" role="alert">{m.why}</p>
    : pending && m.status ? <p className="m-line" data-testid="phone-order-status">{m.status}</p>
    : m.locked ? <p className="m-line">{occupationLead(view, unit)}</p>
    : null;
  return shell(<>
    {head}
    {stats}
    {line}
    <div className="m-orbs">{shown.map((o) => <OrbButton key={o.key} o={o} finished={view.finished} />)}</div>
  </>);
}
