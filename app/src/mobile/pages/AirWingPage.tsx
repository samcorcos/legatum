// The air wing page: what the air tray's More opens (docs/design/phone-native/02-spec.md, "Air wing"; issue 2142). A
// sheet like the unit page: the aircraft's painting and name (Rename once it has earned one), its figures as tiles
// (health, range, strength, hangar, supply), its perks and record, the rules of its strike, the other aircraft based
// with it, Rebase as a row per city, the upgrade as orbs, and Disband as red text armed by a second tap. Its orders and
// their state are the desktop card's own (airWing.ts::airChoices, airUpgrades), never re-derived here.
import { useEffect, useRef, useState } from 'react';
import { airChoices, airRestingHeal, airUpgrades, guardRange, upgradeEffect, withoutAsk } from '../../airWing';
import { renameUnit } from '../../commands';
import { RULES, itemName, siegeBonusOf, unitStatsFor } from '../../data';
import { distance } from '../../hex';
import { feel } from '../../feel';
import { airOrderPlane, clearAirOrder, pendingRenameOrder, setAirOrder } from '../../orders';
import { perkName, perkSummary } from '../../promotion';
import { cleanUnitName, longestWord, unitNameDraftOk, unitNameFits } from '../../promotionChoices';
import { UNSUPPLIED_STRENGTH_PERCENT, unitNeed, unsuppliedPenalty } from '../../resources';
import { isIndustryMode, unitMachinesNeed, unsuppliedManufacturedGood, unsuppliedShortageName } from '../../industry';
import { isReadOnlyObserver, useGame } from '../../store';
import type { AircraftView, CityView, Order, PlayerView } from '../../types';
import { unitCardUrl, unitThumbUrl } from '../../unitArt';
import { Icon, Tip } from '../../ui/index';
import { RecordTally } from '../../ui/TallyMarks';
import { openNameField, useConnectionOver } from '../shared';
import { OrbButton } from '../trays/UnitTray';
import type { Orb } from '../trays/unitOrbs';
import '../trays/combat.css';

/** The tray's overflow orders as the page shows them: the live ones, and never Rebase when the page lists a Rebase row per
 * city (one control per action). */
export function pageOverflow(rest: readonly Orb[], rebaseRows: boolean): Orb[] {
  return rest.filter((o) => !o.disabled && !(rebaseRows && o.key === 'rebase'));
}

/** `rest`: the air tray's orders past its fourth orb (Recon, Rebase…), which sit at the page's foot before Upgrade. */
export function AirWingPage({ plane, city, view, rest: overflow = [], onClose }: { plane: AircraftView; city: CityView; view: PlayerView; rest?: Orb[]; onClose: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const held = useGame((s) => s.airHeld[view.me]);
  const readOnly = useGame(isReadOnlyObserver);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState('');
  const [armed, setArmed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const disarm = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(disarm.current), []);
  useEffect(() => { if (editing && input.current) openNameField(input.current); }, [editing]);

  const faction = view.players.find((p) => p.id === plane.owner)?.faction;
  const kindName = itemName({ kind: 'Unit', unit: plane.kind }, faction);
  const planeName = pendingRenameOrder(orders, plane.id)?.name ?? plane.name ?? null;
  const name = planeName ?? kindName;
  const quiet = useConnectionOver();
  const c = airChoices(view, city, plane, orders, errors, held, null, readOnly);
  const mine = plane.owner === view.me && !readOnly;
  const over = !mine || view.finished;
  const canRename = mine && !view.finished && (plane.level ?? 0) >= 3;
  const art = unitCardUrl(plane.kind, faction);
  const stats = unitStatsFor(faction ?? 'India', plane.kind);
  const supply = unitNeed(plane.kind);
  const based = (view.aircraft ?? []).filter((a) => a.city === city.id);
  const cap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
  const rest = airRestingHeal(plane, orders);
  const { options: upgrades } = airUpgrades(view, plane, c.state, orders, errors);
  const disbanding = c.state.kind === 'ordered' && c.state.order.type === 'DisbandUnit';
  const editOrders = useGame.getState().editOrders;
  const order = (o: Order) => {
    editOrders((ord) => setAirOrder(ord, o), 'commit');
    useGame.getState().set({ air: { plane: null, what: null, hover: null } });
    if (o.type !== 'DisbandUnit') useGame.getState().airAnswered(airOrderPlane(o) ?? plane.id);
    feel.commit();
  };

  const save = () => {
    const cleaned = cleanUnitName(draft);
    if (unitNameFits(cleaned)) { renameUnit(plane.id, cleaned); feel.commit(); }
    setEditing(false);
  };
  const disband = () => {
    if (disbanding) { editOrders((ord) => clearAirOrder(ord, plane.id)); feel.select(); return; }
    if (!armed) { setArmed(true); feel.select(); window.clearTimeout(disarm.current); disarm.current = window.setTimeout(() => setArmed(false), 4000); return; }
    order({ type: 'DisbandUnit', unit: plane.id });
    onClose();
  };

  // The strike's rules in a few words; a blocked upgrade says why here, as the unit page does for a blocked order.
  const rules: string[] = [
    c.unlimited ? 'Strikes and scouts anywhere on the map.' : c.fighter ? `Strikes up to ${stats.range} tiles from ${city.name}, and guards ${guardRange(plane.kind)} tiles around it.`
      : `Strikes up to ${stats.range} tiles from ${city.name}, +${siegeBonusOf(plane.kind)} against city health.`,
    'The target can’t hit back.',
    plane.kind === 'StealthBomber' ? 'Only a Stealth Fighter on guard can stop it.' : c.fighter ? 'Fighters duel over raids first, then intercept Bombers. Strike or Heal takes this Fighter off patrol.' : 'After dogfights, a free Fighter can stop this strike without taking damage.',
  ];
  if (mine && rest && plane.hp < 100 && !c.healing && rest.total > 0) rules.push(`Heals ${Math.min(rest.total, 100 - plane.hp)} health a turn while it rests in its hangar.`);
  for (const u of upgrades) if (u.blocker) rules.push(`Can’t upgrade to ${u.name}. ${u.blocker}`);

  const upgradeOrbs: Orb[] = over ? [] : upgrades.filter((u) => !u.blocker).map((u) => ({
    key: `upgrade-${u.via}`, label: upgrades.length > 1 ? u.name : 'Upgrade', sub: `${u.cost} Gold`, icon: 'ui-trend-up', target: 'upgrade',
    onClick: () => { order({ type: 'UpgradeAircraft', plane: plane.id, ...(upgrades.length > 1 ? { to: u.via } : {}) }); onClose(); },
  }));
  const rebases = over || c.state.kind === 'ordered' ? [] : c.rebases;
  const orbs: Orb[] = [...(over ? [] : pageOverflow(overflow, rebases.length > 0)), ...upgradeOrbs];
  const industryMachines = isIndustryMode(view) && unitMachinesNeed(plane.kind);
  const mfg = unsuppliedManufacturedGood(plane);
  const short = unsuppliedShortageName(plane);
  const strikeLoss = short ? unsuppliedPenalty(stats.ranged) : 0;
  const strikeStrength = stats.ranged - strikeLoss;
  const tiles = [
    { key: 'hp', icon: 'mark-heal', word: 'Health', value: `${plane.hp}`, bad: plane.hp < 35, tip: `Health ${plane.hp} of 100.` },
    { key: 'range', icon: 'mark-move', word: 'Range', value: c.unlimited ? 'Map' : `${stats.range}`, tip: c.unlimited ? 'Strikes and scouts anywhere on the map.' : `Strikes up to ${stats.range} tiles from its city.` },
    { key: 'str', icon: 'title-strongest-army', word: 'Strength', value: `${strikeStrength}`, bad: Boolean(short),
      tip: c.fighter && stats.strength !== stats.ranged && !short ? `Strikes use strength ${stats.ranged}, with no city bonus. Against other aircraft, its strength is ${stats.strength}.`
        : `Air strike strength ${strikeStrength}${short ? ` (${stats.ranged} once supplied; short of ${short})` : ''}. ${c.fighter ? 'It gets no bonus against city health.' : `It gets +${siegeBonusOf(plane.kind)} against city health.`}` },
    { key: 'hangar', icon: 'unit-bomber', word: 'Hangar', value: `${based.length}/${cap}`, tip: `Aircraft based in ${city.name}: ${based.length} of ${cap} hangar slots used.` },
    // Supply is a cost, so it reads as one: −1 Machines / −1 Oil / −1 Silicon.
    ...(industryMachines
      ? [
          { key: 'machines', icon: 'resource-machines', word: 'Machines', value: '−1', tip: 'Uses 1 Machines supply (1 Steel and 1 Oil) while based.' },
          ...(supply === 'Silicon' ? [{ key: 'silicon', icon: 'resource-silicon', word: 'Silicon', value: '−1', tip: 'Uses 1 Silicon supply while based.' }] : []),
        ]
      : supply ? [{ key: 'supply', icon: `resource-${supply.toLowerCase()}`, word: supply, value: '−1', tip: `Uses 1 ${supply} supply while based.` }] : []),
  ];

  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-unit-page m-air-page" role="dialog" aria-label={name} data-testid="air-wing-page" data-game-overlay="" data-dismissible="unit-page" data-plane={plane.id}>
      <header className="m-unit-head">
        {editing ? null : art ? <img className="m-unit-mini" src={art} alt="" width={64} height={64} draggable={false} /> : <span className="m-unit-mini" />}
        <span className="m-unit-who">
          {editing ? (
            <form className="m-rename" data-testid="air-rename-form" onSubmit={(e) => { e.preventDefault(); save(); }}>
              <input ref={input} type="text" aria-label="Aircraft name" data-testid="air-rename-input" value={draft} enterKeyHint="done"
                onChange={(e) => { if (unitNameDraftOk(draft, e.target.value)) setDraft(e.target.value); }}
                onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') { e.preventDefault(); setEditing(false); } }} />
              <button type="submit" className="m-btn" data-testid="air-rename-save">Save</button>
            </form>
          ) : (
            <span className="m-unit-name" style={{ ['--word' as string]: longestWord(name) }}>
              <h2>{name}</h2>
              {canRename && <button type="button" className="m-link m-rename-btn" data-testid="air-rename-btn" data-advisor-target="renameVeteran"
                onClick={() => { setDraft(planeName ?? ''); setEditing(true); feel.select(); }}>{planeName ? 'Rename' : 'Name it'}</button>}
            </span>
          )}
          <span className="m-mut">{planeName ? `${kindName} · ` : ''}Based in {city.name}</span>
        </span>
        <button type="button" className="m-x" aria-label={`Close ${name}`} data-testid="air-wing-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-sheet-body">
        <div className={`m-tiles${tiles.length >= 5 ? ' m-tiles-many' : ''}`} data-testid="air-stat-tiles">
          {tiles.map((t) => <Tip key={t.key} className="m-tile" content={t.tip} summary={`${t.word} ${t.value}`}>
            <span className="m-tile-num"><Icon name={t.icon} size={15} /><b className={t.bad ? 'm-neg' : undefined}>{t.value}</b></span>
            <small>{t.word}</small>
          </Tip>)}
        </div>
        {mine && <p className={`m-air-status${c.refused ? ' bad' : ''}`} data-testid="air-page-status">{quiet ? withoutAsk(c.status) : c.status}{plane.unsupplied && mfg ? ` · No ${plane.unsupplied} or ${mfg}: −${UNSUPPLIED_STRENGTH_PERCENT}% strength` : plane.unsupplied ? ` · No ${plane.unsupplied}: −${UNSUPPLIED_STRENGTH_PERCENT}% strength` : mfg ? ` · −${UNSUPPLIED_STRENGTH_PERCENT}%: no ${mfg} supply` : ''}</p>}
        {((plane.promotions?.length ?? 0) > 0 || (plane.record?.battles ?? 0) > 0) && <div className="m-unit-record" data-testid="air-record">
          {(plane.promotions?.length ?? 0) > 0 && <ul className="m-chips">
            {plane.promotions!.map((perk) => <li key={perk}><Tip as="span" className="m-chip" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>{perkName(perk)}</Tip></li>)}
          </ul>}
          {(plane.record?.battles ?? 0) > 0 && <p><RecordTally record={plane.record} size={15} /></p>}
        </div>}
        {based.length > 1 && <>
          <h3 className="m-sec">In {city.name} · {based.length} of {cap}</h3>
          <ul className="m-rows" aria-label={`Aircraft based in ${city.name}`}>
            {based.filter((a) => a.id !== plane.id).map((a) => {
              const thumb = unitThumbUrl(a.kind, faction) ?? unitCardUrl(a.kind, faction);
              const ac = airChoices(view, city, a, orders, errors, held, null, readOnly);
              return <li key={a.id}><button type="button" className="m-row" data-testid={`air-page-plane-${a.id}`}
                onClick={() => { onClose(); useGame.getState().select({ kind: 'air', id: a.id }, true); feel.select(); }}>
                {thumb ? <img className="m-row-art" src={thumb} alt="" width={40} height={40} draggable={false} /> : <span className="m-row-art" />}
                <span className="m-row-text"><span className="m-row-line"><b>{a.name ?? itemName({ kind: 'Unit', unit: a.kind }, faction)}</b></span><small>{quiet ? withoutAsk(ac.status) : ac.status}</small></span>
                <span className="m-row-val"><Icon name="mark-heal" size={14} /><b className={a.hp < 35 ? 'm-neg' : undefined}>{a.hp}</b></span>
              </button></li>;
            })}
          </ul>
        </>}
        {rebases.length > 0 && <>
          <h3 className="m-sec">Rebase</h3>
          <ul className="m-rows" aria-label="Rebase to" data-testid="air-rebase-rows">
            {rebases.map((r) => <li key={r.city.id}><button type="button" className="m-row" disabled={!r.available} data-testid="air-rebase-row"
              onClick={() => { order({ type: 'Rebase', plane: plane.id, to: r.city.id }); onClose(); }}>
              <span className="m-row-art m-emblem"><Icon name="city" size={18} /></span>
              <span className="m-row-text"><span className="m-row-line"><b>{r.city.name}</b></span>
                <small>{distance(r.city.pos, city.pos)} tiles away · {r.available ? `${r.cap - r.count} of ${r.cap} free${r.queued ? ' after your rebase' : ''}` : r.razingFinalTurn ? 'being razed this turn' : 'hangar full'}</small></span>
              {r.available && <Icon name="ui-chevron-down" size={14} className="m-chev" />}
            </button></li>)}
          </ul>
        </>}
        {upgrades.length > 1 && upgradeOrbs.length > 0 && <p className="m-air-status">Choose one: {upgrades.map((u) => u.name).join(' or ')}. The upgrade cannot be undone.</p>}
        {upgradeOrbs.length > 0 && <p className="m-air-status">{upgrades.filter((u) => !u.blocker).map((u) => `${u.name}: ${upgradeEffect(u.to)}.${u.needs.includes('Machines') ? ` Requires ${u.needs.join(' and ')}.` : ''}`).join(' ')}</p>}
        <p className="m-unit-rules" data-testid="air-rules">{rules.join(' ')}</p>
        {orbs.length > 0 && <div className="m-orbs m-unit-orbs" data-advisor-actions data-testid="air-page-orders">
          {orbs.map((o) => <OrbButton key={o.key} o={o} finished={view.finished} />)}
        </div>}
        {!over && <div className="m-unit-foot">
          <button type="button" className={`m-link m-danger${armed ? ' armed' : ''}`} data-testid="air-disband" onClick={disband}>
            {disbanding ? 'Disbands at turn end · Keep it' : armed ? 'Tap again to disband' : 'Disband'}
          </button>
          {!disbanding && <span className="m-mut">{armed ? 'It is gone for good' : `Frees a hangar slot${industryMachines ? (supply === 'Silicon' ? ', 1 Machines and 1 Silicon' : ' and 1 Machines') : supply ? ` and 1 ${supply}` : ''}`}</span>}
        </div>}
      </div>
    </section>
  </>;
}
