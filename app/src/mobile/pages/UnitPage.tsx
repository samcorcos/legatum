// The unit page: what the unit tray's More opens (docs/design/phone-native/02-spec.md, section 7). The unit's record,
// its name with Rename, and its rules text; its orders live on the tray. Only what did not fit the tray's five orbs
// sits here, with Move (never a tray orb: there the tiles are the control), and Disband, armed by a second tap,
// which is never an orb beside the others. A campaign member's page carries its campaign: army, city and Call off.
import { goalVpIn } from '../../missions/model';
import { useEffect, useRef, useState } from 'react';
import { possessiveName } from '../../plural';
import { ownerName } from '../../barbarians';
import { cancelSelected, disbandSelected, renameUnit } from '../../commands';
import { ARTILLERY_HEADLINE, builtInSiege, firesIndirect, ignoresWounds, itemName, SIEGE_USES_IRON } from '../../data';
import { feel } from '../../feel';
import { COLONIA_REACH, isColoniaFounder } from '../../goalCities';
import { perkName, perkSummary } from '../../promotion';
import { cleanUnitName, longestWord, unitNameDraftOk, unitNameFits } from '../../promotionChoices';
import { UNSUPPLIED_STRENGTH_PERCENT } from '../../resources';
import { coloniaSiteKnown } from '../../settlement';
import { useGame } from '../../store';
import type { PlayerView, UnitKind, UnitView } from '../../types';
import { unitCardUrl } from '../../unitArt';
import { classRule, siegeNote } from '../../unitNotes';
import { Icon, Tip } from '../../ui/index';
import { occupationNote } from '../../ui/forecastWarnings';
import { RecordTally } from '../../ui/TallyMarks';
import { useUnitCard } from '../../ui/unitCardModel';
import { CampaignSection } from '../campaigns/Campaigns';
import { OrbButton } from '../trays/UnitTray';
import { moveOrb, splitOrbs, unitOrbs } from '../trays/unitOrbs';
import { improvementReason, openNameField } from '../shared';
import { blockedImprovements, classWords, lowerFirst, rankLine, statTiles } from './unitFacts';

export function UnitPage({ unit, view, onClose }: { unit: UnitView; view: PlayerView; onClose: () => void }) {
  const m = useUnitCard(unit, view, true);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState('');
  const [armed, setArmed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const disarm = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(disarm.current), []);
  useEffect(() => { if (editing && input.current) openNameField(input.current); }, [editing]);

  const art = unitCardUrl(unit.kind as UnitKind, m.madeBy);
  const name = m.veteranName ?? m.fromLabel;
  const tiles = statTiles(unit, { moves: m.moves, moveBonus: m.moveBonus, fullStrength: m.fullStrength, idleLoss: m.idleLoss, level: m.level, mine: m.mine, onHills: m.onHills, woundsIgnored: ignoresWounds(m.owner?.faction, unit.kind) });
  const { rank, next } = rankLine(unit, m.owner?.faction);
  const perks = unit.promotions ?? [];
  const move = moveOrb(m, unit);
  // A blocked order is not offered on the page: its sentence in the rules text says why (the tray dashes it when it has room).
  const rest = [...(move ? [move] : []), ...splitOrbs(unitOrbs(m, unit, view)).rest.filter((o) => !o.disabled)];
  const disbanding = m.pending?.type === 'DisbandUnit';
  const canDisband = m.mine && !m.over && !m.locked && m.campaignCity === null;
  const cls = unit.military ? classRule(unit.kind as UnitKind) : null;

  const save = () => {
    const cleaned = cleanUnitName(draft);
    if (unitNameFits(cleaned)) { renameUnit(unit.id, cleaned); feel.commit(); }
    setEditing(false);
  };
  const disband = () => {
    if (disbanding) { cancelSelected(); return; }
    if (!armed) { setArmed(true); feel.select(); window.clearTimeout(disarm.current); disarm.current = window.setTimeout(() => setArmed(false), 4000); return; }
    disbandSelected(false);
    onClose();
  };

  // The rules text: what the unit is for, its class, then whatever is true of it where it stands now.
  const notes: string[] = [];
  notes.push(m.stats.blurb);
  if (unit.siege || builtInSiege(unit.kind as UnitKind)) notes.push(siegeNote(view, unit));
  if (firesIndirect(unit.kind)) notes.push(ARTILLERY_HEADLINE);
  if (m.mine) {
    if (m.locked) { const lock = occupationNote(view, unit); if (lock) notes.push(lock); }
    if (m.onWater) notes.push('Embarked on Coast: no terrain defence or fortification bonus.');
    if (m.closed) notes.push('Closed foreign territory: no attacks, healing or fortification. Every move must bring it closer to an exit.');
    if (unit.unsupplied && unit.unsupplied_steel) notes.push(`Short of ${unit.unsupplied} and Steel (needs a working Factory): it fights ${UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.`);
    else if (unit.unsupplied) notes.push(`Short of ${unit.unsupplied}: it fights ${UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.`);
    else if (unit.unsupplied_steel) notes.push(`−${UNSUPPLIED_STRENGTH_PERCENT}%: no Steel supply — needs a working Factory.`);
    if (m.onRoad) notes.push(`The open road: ${possessiveName(ownerName(view, m.roadOwner!))} Yam Relay Station lets every empire cross their land at Peace.`);
    const colonia = isColoniaFounder(view, unit.id), wounded = unit.hp < 100;
    if (colonia) notes.push(`Can found your Colonia Victrix${goalVpIn(view, 'Rome') ? ` (+${goalVpIn(view, 'Rome')} VP)` : ''}${wounded ? ' once at full health' : coloniaSiteKnown(view) === false ? `. No site known yet: it must be within ${COLONIA_REACH} tiles of a rival's land` : ': the Settle lens rings the sites'}.`);
    if (unit.military && unit.fortify > 0) notes.push(`Resting defence +${unit.fortify}.`);
    if (!m.exploring && !m.closed && !m.doomed && unit.resting_heal && unit.hp < 100) notes.push(`Resting here heals up to ${Math.min(unit.resting_heal.total, 100 - unit.hp)} health a turn.`);
    if (m.healOffered && m.healBlocked && m.standing !== 'Heal') notes.push(m.healBlocked);
    // A blocked order has no orb here: its sentence says what it would do and why not now.
    const upgrade = m.doomed ? null : m.upgrade;
    notes.push(...blockedImprovements(upgrade ? itemName({ kind: 'Unit', unit: upgrade.to }, m.madeBy) : '',
      improvementReason(upgrade?.blocker ?? null, upgrade?.need, view),
      improvementReason(unit.siege_offer ? m.siegeBlocked : null, SIEGE_USES_IRON ? 'Iron' : null, view)));
    // Sparta's Retire: the core's own sentence names the Agoge ("Lucerne has no Agoge: build one to retire veterans here").
    if (m.veteran?.blocker && !m.retiring) notes.push(`${m.veteran.blocker.replace(/\.$/, '')}.`);
    // A wounded Colonia founder's line above already gives the reason.
    if (m.canFound && m.foundBlocked && !(colonia && wounded)) notes.push(`${m.foundLabel}: ${lowerFirst(m.foundBlocked)}.`);
  }

  // It covers the map but asks no decision (data-dismissible): the advisor keeps teaching, and rings what is on it.
  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-unit-page" role="dialog" aria-label={name} data-testid="unit-page" data-game-overlay="" data-dismissible="unit-page">
      <header className="m-unit-head">
        {/* While you type a name, its field takes the picture's room. */}
        {editing ? null : art ? <img className="m-unit-mini" src={art} alt="" width={64} height={64} draggable={false} /> : <span className="m-unit-mini" />}
        <span className="m-unit-who">
          {editing ? (
            <form className="m-rename" data-testid="unit-rename-form" onSubmit={(e) => { e.preventDefault(); save(); }}>
              <input ref={input} type="text" aria-label="Veteran unit name" data-testid="unit-rename-input" value={draft} enterKeyHint="done"
                onChange={(e) => { if (unitNameDraftOk(draft, e.target.value)) setDraft(e.target.value); }}
                onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); setEditing(false); } }} />
              <button type="submit" className="m-btn" data-testid="unit-rename-save">Save</button>
            </form>
          ) : (
            <span className="m-unit-name" style={{ ['--word' as string]: longestWord(name) }}>
              <h2 data-testid={m.veteranName ? 'unit-veteran-name' : undefined}>{name}</h2>
              {m.canRename && <button type="button" className="m-link m-rename-btn" data-testid="unit-rename-btn" data-advisor-target="renameVeteran"
                onClick={() => { setDraft(m.veteranName ?? ''); setEditing(true); feel.select(); }}>{m.veteranName ? 'Rename' : 'Name unit'}</button>}
            </span>
          )}
          {/* The class in words; a tap gives its rule in the triangle (law 4). */}
          {cls ? <Tip className="m-mut m-unit-class" content={<p><b>{cls.name}.</b> {cls.rule}</p>} summary={cls.name}>{m.veteranName ? `${m.fromLabel} · ` : ''}{classWords(unit.kind as UnitKind, unit.military)}</Tip>
            : <span className="m-mut">{m.veteranName ? `${m.fromLabel} · ` : ''}{classWords(unit.kind as UnitKind, unit.military)}</span>}
        </span>
        <button type="button" className="m-x" aria-label={`Close ${name}`} onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        <div className="m-tiles" data-testid="unit-stat-tiles">
          {tiles.map((t) => (
            <Tip key={t.key} className="m-tile" content={t.tip} summary={`${t.word} ${t.value}`}>
              <span className="m-tile-num"><Icon name={t.icon} size={15} /><b className={t.bad ? 'm-neg' : undefined}>{t.value}</b></span>
              <small>{t.word}</small>
            </Tip>
          ))}
        </div>
        {(() => {
          // Its rank, what the next level needs, and its battles, as one record: words joined, never an empty bar.
          const fought = (unit.record?.battles ?? 0) > 0 || (unit.record?.cities ?? 0) > 0;
          // A unit with a level earned it somewhere: "No battles yet" is for one that has neither.
          const quiet = [next, unit.military && !fought && !rank ? 'No battles yet' : null].filter(Boolean).join(' · ');
          if (!rank && !quiet && !perks.length && !fought) return null;
          return <div className="m-unit-record" data-testid="unit-record">
            {rank && <p data-testid="unit-rank"><b>{rank}</b></p>}
            {quiet && <p className="m-mut" data-testid="unit-next">{quiet}</p>}
            {perks.length > 0 && <ul className="m-chips" data-testid="unit-veteran-perks">
              {perks.map((perk) => <li key={perk}><Tip as="span" className="m-chip" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>{perkName(perk)}</Tip></li>)}
            </ul>}
            {fought && <p data-testid="unit-battle-record"><RecordTally record={unit.record} size={15} /></p>}
          </div>;
        })()}
        {m.cityHere && <ul className="m-rows">
          {m.cityHere && <li data-testid="unit-open-city"><button type="button" className="m-row" data-advisor-target="openCity"
            onClick={() => { useGame.getState().select({ kind: 'city', id: m.cityHere!.id }); feel.select(); }}>
            <span className="m-row-art m-emblem"><Icon name="city" size={20} /></span>
            <span className="m-row-text"><span className="m-row-line">In <b>{m.cityHere.name}</b></span><small>Open the city</small></span>
            <Icon name="ui-chevron-down" size={14} className="m-chev" />
          </button></li>}
        </ul>}
        {/* A campaign member: its army, the city it besieges and Call off (mobile/campaigns/Campaigns.tsx). */}
        {m.campaignCity !== null && <CampaignSection view={view} unit={unit} onClose={onClose} />}
        <p className="m-unit-rules" data-testid="unit-rules">{notes.join(' ')}</p>
        {rest.length > 0 && <div className="m-orbs m-unit-orbs" data-advisor-actions data-testid="unit-more-orders">
          {rest.map((o) => <OrbButton key={`${o.key}-${o.label}`} o={o} finished={view.finished} />)}
        </div>}
        {canDisband && <div className="m-unit-foot">
          <button type="button" className={`m-link m-danger${armed ? ' armed' : ''}`} data-testid="unit-disband" onClick={disband}>
            {disbanding ? 'Disbands at turn end · Keep it' : armed ? 'Tap again to disband' : 'Disband'}
          </button>
          {!disbanding && <span className="m-mut">{armed ? 'It is gone for good' : unit.disband_saves === undefined ? null : unit.disband_saves > 0 ? `Saves ${unit.disband_saves} Gold a turn` : 'It costs no upkeep'}</span>}
        </div>}
      </div>
    </section>
  </>;
}

