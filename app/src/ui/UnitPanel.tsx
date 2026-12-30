import { AskNudge, facesWalls } from './ask/AskLink';
import { recordLine } from '../battleRecord';
import { possessiveName } from '../plural';
import { unseated } from '../capitalMark';
import { classRule, siegeNote, sightSentence } from '../unitNotes';
import { cleanUnitName, unitNameDraftOk, unitNameFits } from '../promotionChoices';
import { RecordTally } from './TallyMarks';
import { ownerName } from '../barbarians';
import { barbariansSpareMe } from '../diplomacy';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useGame } from '../store';
import { feel } from '../feel';
import type { Faction, Order, PlayerView, UnitKind, UnitView } from '../types';
import { UNSUPPLIED_STRENGTH_PERCENT } from '../resources';
import { unsuppliedConverterHint, unsuppliedManufacturedGood, unsuppliedShortageName } from '../industry';
import { improvementName } from '../improvements';
import { ignoresRoughTerrain } from '../path';
import { MovePips } from './MovePips';
import { movesSentence } from '../moveWords';
import { ARTILLERY_HEADLINE, builtInSiege, canAutoExplore, firesIndirect, CLASS_NAME, attacksInMelee, eraName, HARRYING_HEADLINE, isHorseMounted, minCityGap, RULES, ignoresWounds, unitClass, unitEraTier } from '../data';
import { guardLine, occupationLead, occupationNote } from './forecastWarnings';
import { toggleAutoExploreSelected, toggleMoveSelected, cancelSelected, disbandSelected, foundCitySelected, pillageSelected, promoteUnit, releaseHeldUnit, renameUnit, sleepSelected, healSelected, skipSelected, toggleRangedMode, toggleAutoFireSelected } from '../commands';
import { healthColor } from '../theme';
import { Bar, BreakdownTable, Icon, Tip } from './index';
import { Action, UnitBadge } from './UnitAction';
import { PlayerBadge } from './PlayerBadge';
import { useScrollHint } from './useScrollHint';
import { MAX_LEVEL, STRENGTH_PERCENT, perkName, perkSummary, strengthBonus } from '../promotion';
import { Star } from '../brand/ornaments';
import { unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';
import { joinsNote } from '../provinces';
import { coloniaSiteKnown } from '../settlement';
import { COLONIA_REACH, COLONIA_SITE_LEAD, isColoniaFounder } from '../goalCities';
import { UnitImprovements } from './UnitImprovements';
import { cityUpkeepForecast } from './cityUpkeepForecast';
export { upgradeCheck, upgradeStepBreakdown } from './UnitImprovements';
import { RingMedallion } from './ringMedallion';
import './unitPanel.css';
import { Amounts } from './Amounts';
import { GREAT_DEED } from '../data';
import { clearRetire } from '../goalActions';
import { isTopRank } from '../rankInsignia';
import { RankMark } from './RankMark';

/** Disbanding never denies an enemy the kill (core `units::leave_disbanded`). */
const DISBAND_RULE = 'Remove this unit permanently, after this turn’s fighting. If it is destroyed first, the enemy still gets the kill.';
/** The Disband tooltip: when it leaves, and the Gold a turn the engine says this unit's upkeep frees. */
export function disbandTip(saves: number | undefined): string {
  if (saves === undefined) return DISBAND_RULE;
  return saves > 0 ? `${DISBAND_RULE} Saves ${saves} Gold a turn.` : `${DISBAND_RULE} It costs no upkeep.`;
}


export { unitLead, type UnitLead } from './unitCardModel';
import { useUnitCard } from './unitCardModel';
import { useAdvisorCardOpen } from './advisorModel';

export function UnitPanel({ unit, view }: { unit: UnitView; view: PlayerView }) {
  const { scroll, overflow } = useScrollHint();
  useLayoutEffect(() => { if (scroll.current) scroll.current.scrollTop = 0; }, [unit.id, scroll]);
  const { quiet: disconnected, mode, observerActive, mine, over, strengthKey, barbarianStrengthKey, onlyBarbarianStrength, onWater, ground, canFortify, closed, owner, cityHere, roadOwner, onRoad, moves, moveBonus, level, idleLoss, fullStrength, teammate, exploring, pending, pendingPromote, veteranName, canRename, standing, stats, bow, madeBy, fromLabel, col, veteran, retiring, locked, cityFire, doomed, lastShot, upgradeSavesIt, status, broken, why, gold, siegeGold, upgrade, fireLine, siegeBlocked, movePrimary, canFound, readyToFound, foundBlocked, coloniaHere, foundLabel, healBlocked, healOffered, healForecastText, healReasonId, lead, primaryImprovement } = useUnitCard(unit, view);
  // One main button on the screen: while the advisor's card is open its step leads, so the main order here keeps its place
  // but not its fill (#4164).
  const advised = useAdvisorCardOpen();
  const quiet = disconnected || advised;
  // The disabled Found City button gives its own reason, so the Colonia line above it doesn't repeat it.
  const foundOffered = canFound && mine && !over && !doomed;
  const improvements = <UnitImprovements unit={unit} view={view} check={upgrade} primary={advised ? null : primaryImprovement}
    pending={pending?.type} gold={gold} siegeGold={siegeGold} siegeBlocker={siegeBlocked} noSiege={doomed} />;

  // A Scout leads with it; any other land military unit has it beside Move, never as the primary.
  // A garrison held by the occupation lock is offered no movement orders, and exploring is one (its card leads with the lock).
  const exploreAction = canAutoExplore(unit.kind) && !locked && (
    <Action label={exploring ? 'Stop auto-explore' : 'Auto-explore'} hotkey="E" primary={lead === 'explore' && !advised} active={exploring}
      onClick={toggleAutoExploreSelected}
      tip="Explore on its own. The unit steps back from known armies, rests when hurt and asks for orders when nothing is left to explore." />
  );
  const moveAction = movePrimary && !locked && (
    <Action label={mode === 'move' ? 'Cancel targeting' : unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move'}
      primary={lead === 'move' && !advised} onClick={toggleMoveSelected} active={mode === 'move'} hotkey={mode === 'move' ? 'Esc' : undefined}
      tip="Choose a tile on the map. Your route and combat forecast appear before you click. Esc cancels targeting. You can also right-click a destination, or drag from the unit to plot a path." />
  );

  const rangedBeside = !locked && unit.ranged > 0 && lead !== 'ranged', rangedBlocked = closed || onWater;
  const rangedAction = (primary: boolean) => (
    <Action label="Ranged Attack" primary={primary} disabled={closed || onWater} reason={closed ? "Leave closed foreign territory before attacking" : onWater ? "Embarked units cannot make ranged attacks" : undefined} hotkey="R" active={mode === 'ranged' || pending?.type === 'RangedAttack'} onClick={toggleRangedMode} tip={bow ? `Shoot a target ${unit.range === 1 ? 'next to' : `within ${unit.range} tiles of`} this ${fromLabel}, from where it stands: no return fire, and it never moves. A shot cannot take a city. Right-click the target instead to charge it. One order a turn.` : `Pick a target within ${unit.range} tiles. Only if the unit doesn't move this turn.`} />);
  return (
    <div className="panel unit-panel refined-unit-panel paper-grain" data-unit-kind={unit.kind} style={{ ['--pc' as string]: col }}>
      <div className="up-head">
        <UnitBadge unit={unit} faction={madeBy} />
        <div className="up-title">
          <div className="up-kind" title={fromLabel}>{fromLabel}</div>
          {veteranName && <VeteranNameRow unitId={unit.id} name={veteranName} canRename={canRename} />}
          <div className="up-line">
            <div className="up-owner">
              <PlayerBadge id={unit.owner} /> {ownerName(observerActive ? unseated(view) : view, unit.owner)}
              {teammate && <span className="muted"> · teammate</span>}
              {unitClass(unit.kind as UnitKind) && <> · <Tip content={<ClassTip kind={unit.kind as UnitKind} bow={bow} />} className="up-class">{CLASS_NAME[unitClass(unit.kind as UnitKind)!]}</Tip></>}
              {unit.military && <> · <Tip content={`${eraName(unitEra(unit.kind as UnitKind))} era. Every military unit shows this numeral on its base, so you can tell newer units from older ones on the map.`} className="up-era"><EraTab era={unitEra(unit.kind as UnitKind)} /></Tip></>}
            </div>
            {!veteranName && canRename && <VeteranNameRow unitId={unit.id} canRename />}
          </div>
          {cityHere && <p className="up-city" data-testid="unit-open-city">In {cityHere.name}<span aria-hidden="true"> · </span><button className="link" onClick={() => { useGame.getState().select({ kind: 'city', id: cityHere.id }); feel.select(); }}>Open city</button></p>}
          <div className="up-line">
            {unit.military && <PromotionLine unit={unit} faction={owner?.faction} />}
            {(unit.promotions?.length ?? 0) > 0 && (
              <div className="up-perks" data-testid="unit-veteran-perks">
                {unit.promotions!.map((perk) => (
                  <Tip key={perk} as="span" className="up-perk-pill" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>
                    <Star size={9} /> {perkName(perk)}
                  </Tip>
                ))}
              </div>
            )}
          </div>
          {mine && unit.military && recordLine(unit.record) && (
            <p className="up-record" data-testid="unit-battle-record">
              <Tip as="span" content="A unit's third promotion earns a name from this record."><RecordTally record={unit.record} /></Tip>
            </p>
          )}
          {mine && isColoniaFounder(view, unit.id) && <p className="up-colonia" data-testid="unit-colonia"><Icon name="goal-colonia" size={14} /> Can found your Colonia Victrix{coloniaHere ? ' here' : ''}{coloniaHere ? '' : unit.hp < 100 ? (foundOffered ? '' : ' once at full health') : coloniaSiteKnown(view) === false ? `. No site known yet: it must be within ${COLONIA_REACH} tiles of a rival's land.` : ': gilt rings on the Settle lens mark the sites'}</p>}
        </div>
        {status && <div className={`up-status ${broken ? 'bad' : pending ? 'pending' : exploring || unit.goto || standing || disconnected ? 'standing' : ''}`}><Amounts text={status} />{broken && ' · won’t resolve'}</div>}
        {guardLine(view, unit) && <p className="up-status-why up-lock" data-testid="unit-guard">{guardLine(view, unit)}</p>}
        {locked && <p className="up-status-why up-lock" data-testid="occupation-lock"><Icon name="mark-lock" size={14} className="ui-mark" /> {occupationLead(view, unit)}</p>}
        {locked && <p className="up-status-why up-lock-note" data-testid="occupation-lock-note">{occupationNote(view, unit)}</p>}
        {broken && <p className="up-status-why" data-testid="unit-order-error">{why}</p>}
        {cityFire && <p className="up-status-why up-city-fire" role={doomed ? 'alert' : undefined} data-testid="unit-city-fire"><Icon name="ui-alert" size={12} className="ui-mark" /> {fireLine}</p>}
        {(() => {
          const mfg = unsuppliedManufacturedGood(unit);
          if (unit.also_unsupplied && mfg) return <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied-steel"><Icon name="ui-alert" size={12} className="ui-mark" /> −{UNSUPPLIED_STRENGTH_PERCENT}%: short of {unsuppliedShortageName(unit)}.</p>;
          if (unit.unsupplied && mfg) return <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> Idle: short of {unit.unsupplied} and {mfg} ({unsuppliedConverterHint(mfg)}). It fights {UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.</p>;
          if (unit.unsupplied) return <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> Idle: you are short of {unit.unsupplied}. It fights {UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.</p>;
          if (mfg) return <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied-steel"><Icon name="ui-alert" size={12} className="ui-mark" /> −{UNSUPPLIED_STRENGTH_PERCENT}%: no {mfg} supply — {unsuppliedConverterHint(mfg)}.</p>;
          return null;
        })()}
        {onRoad && <p className="up-status-why road" data-testid="open-road-note"><Icon name="building-yamrelaystation" size={14} /> The open road: {possessiveName(ownerName(view, roadOwner!))} Yam Relay Station lets every empire cross their land at Peace. If the Station changes hands this land closes behind you.</p>}
        {unit.military && unit.fortify > 0 && <Tip className="up-resting" content="Resting military units gain +3 defence per full turn without moving or fighting, up to +6. Movement or combat clears it.">Resting defence +{unit.fortify}</Tip>}
      </div>
      <div className="unit-panel-body" ref={scroll} tabIndex={overflow ? 0 : undefined} role="region" aria-label="Unit details and actions">
      <div className="up-stats">
        <Tip content={ignoresWounds(owner?.faction, unit.kind) ? 'Health. Sparta’s melee units fight at full strength when wounded.' : 'Health. Strength drops by 1 per 10 health lost.'} className="up-stat">
          <span className="lbl">Health</span>
          <Bar value={unit.hp} max={100} color={healthColor(unit.hp / 100)} className="hp-bar" />
          <b>{unit.hp}</b>
        </Tip>
        <Tip content={`${movesSentence(moves, unit.max_moves, moveBonus)} ${ignoresRoughTerrain(view, unit) ? 'Hills and Forest cost 1 move (river crossings still add 1)' : 'Forest and hills cost 2'}; a unit can always take one step at full moves.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="mark-move" tone="neutral" size={22} />Moves</span>
          <MovePips moves={moves} max={unit.max_moves} bonus={moveBonus} />
        </Tip>
        {unit.military && (
          <>
            <Tip content={`Melee strength (attack and defence): ${unit.strength} for the unit${level ? `, promotion level ${level} +${strengthBonus(unit.strength, level)}` : ''}.${idleLoss ? ` No ${unsuppliedShortageName(unit) ?? 'supply'} supply: it fights ${UNSUPPLIED_STRENGTH_PERCENT}% weaker (−${idleLoss}) until supply returns.` : ''}`} className="up-stat">
              <span className="lbl"><RingMedallion icon="unit-spearman" tone="neutral" size={22} />Strength</span>
              <b className={idleLoss ? 'bad' : undefined} data-testid={idleLoss ? 'unit-strength-idle' : undefined}>{idleLoss ? fullStrength - idleLoss : fullStrength}</b>
            </Tip>
            {idleLoss > 0 && <div className="up-strength-was muted" data-testid="unit-strength-was">was {fullStrength}: no {unsuppliedShortageName(unit) ?? 'supply'}</div>}
          </>
        )}
        {mine && unit.sight != null && (
          <Tip content={ground === 'Hills' || ground === 'Mountains' ? `${sightSentence(unit.sight, ground)} From here it sees over Forest and Hills.` : `Sees ${unit.sight} tiles. On Hills it sees 1 more, and over Forest and Hills.`} className="up-stat">
            <span className="lbl"><RingMedallion icon="effect-insight" tone="neutral" size={22} />Sight</span>
            <b>{unit.sight}</b>
          </Tip>
        )}
        {unit.ranged > 0 && (
          <Tip content={`Ranged strength, range ${unit.range}. Base ${unit.ranged}${level ? `, promotion level ${level} +${strengthBonus(unit.ranged, level)}` : ''}. The target of a ranged attack can't hit back.`} className="up-stat">
            <span className="lbl"><RingMedallion icon="unit-archer" tone="neutral" size={22} />Ranged</span>
            <b>
              {unit.ranged + strengthBonus(unit.ranged, level)} <span className="muted">r{unit.range}</span>
            </b>
          </Tip>
        )}
        {strengthKey && <Tip className="up-strength-key" content={`Units this unit can attack this turn carry a chip on the map. A rising triangle shows how much stronger they are in that fight, a falling one how much weaker. ${barbarianStrengthKey ? "Barbarian chips use neutral ink because they don't attack the Celts. " : ''}It counts class, promotion and wounds, but not terrain or fortifying (the attack forecast has those).`}>
          <span data-testid="strength-key">Map: <b className={onlyBarbarianStrength ? undefined : 'bad'}>▲</b> stronger · <b className={onlyBarbarianStrength ? undefined : 'good'}>▼</b> weaker{barbarianStrengthKey && ' · barbarians don\'t attack you'}</span>
        </Tip>}
      </div>
      <AskNudge id="siege" when={mine && facesWalls(view, unit)} />
      {mine && !over && (
        <div className="actions">
          {primaryImprovement && improvements}
          {unit.promotion_choices && <VeteranPromotionPicker unit={unit} pending={pendingPromote} />}
          {/* A doomed unit (city fire destroys it before anyone moves) is offered no orders: none could save it. */}
          {!doomed && <>
          {unit.kind === 'Scout' && exploreAction}
          {foundOffered && (
            <Action label={foundLabel} hotkey="B" primary={lead === 'found' && !quiet} active={pending?.type === 'FoundCity'} onClick={foundCitySelected}
              disabled={!!foundBlocked} reason={foundBlocked ?? undefined}
              tip={coloniaHere ? `${COLONIA_SITE_LEAD} This veteran is used up.` : unit.kind === 'Settler' ? `Found a city here, on land you or nobody owns. Cities need ${minCityGap(owner?.faction ?? 'Athens')} tiles between them.` : `Found a city here and consume this level-${unit.level} veteran. Fighting happens first: if this unit is wounded or killed, the city does not appear, and a surviving unit stays. A Legionary starts the city at population 2.`} />
          )}
          {readyToFound && !foundBlocked && joinsNote(view, unit.pos) && <div className="prod-upkeep" data-testid="found-city-joins">{joinsNote(view, unit.pos)}</div>}
          {readyToFound && cityUpkeepForecast(view) && <div className="prod-upkeep paid" data-testid="found-city-upkeep"><Amounts text={cityUpkeepForecast(view)!} /></div>}
          {unit.pillage && (() => {
            const p = unit.pillage;
            const imp = improvementName(p.improvement, undefined);
            const healGain = p.heal ? Math.min(p.heal, Math.max(0, 100 - unit.hp)) : 0;
            const food = p.food;
            const foodCity = food ? view.cities.find((c) => c.id === food.city)?.name ?? 'your nearest city' : '';
            const label = p.gold ? `Pillage ${imp} · +${p.gold} Gold` : food ? `Pillage ${imp} · +${food.food} Food` : healGain > 0 ? `Pillage ${imp} · +${healGain} health` : `Pillage ${imp}`;
            const tip = p.gold
              ? `Spend this turn pillaging the ${imp}: gain ${p.gold} Gold and stop its tile bonus.`
              : food
                ? `Spend this turn pillaging the ${imp}: gain ${food.food} Food in ${foodCity} and stop its tile bonus.`
              : healGain > 0
                ? `Spend this turn pillaging the ${imp}: restore ${healGain} health and stop its tile bonus.`
                : `Spend this turn pillaging the ${imp}: stop its tile bonus until repaired.`;
            return (
              <Action label={label} hotkey="⇧P" active={pending?.type === 'Pillage'} onClick={pillageSelected}
                tip={tip} />
            );
          })()}
          {lead === 'ranged' && rangedAction(!advised)}
          {/* A shot that isn't the lead sits with Move: one row in short windows. Blocked, it keeps a row for its reason. */}
          <div className="unit-movement-actions">{moveAction}{unit.kind !== 'Scout' && exploreAction}{rangedBeside && !rangedBlocked && rangedAction(false)}</div>
          {rangedBeside && rangedBlocked && rangedAction(false)}
          {!locked && unit.ranged > 0 && view.cities.some((c) => c.owner === view.me && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r) && (
            <Action label={standing === 'AutoFire' ? 'Stop auto-fire' : 'Auto-fire from city'} icon="mark-autofire" hotkey="V"
              active={standing === 'AutoFire' || pending?.type === 'SetAutoFire' && pending.enabled}
              onClick={toggleAutoFireSelected}
              tip={`Hold this city and shoot the best enemy in range each turn.${barbariansSpareMe(view) ? ' It never shoots barbarians, because they don\'t attack you.' : ''} It never moves, declares War or spends Gold. Move the unit or turn this off to take control; a shot you order sets this turn’s target.`} />
          )}
          {/* Idle orders follow the unit's immediate actions and come before any secondary improvements. */}
          <div className="unit-orders">
            <div className={`act-pair${healOffered ? ' has-heal' : ''}`}>
              {!locked && <Action label={canFortify ? 'Fortify' : 'Sleep'} icon={canFortify ? 'fortify' : 'mark-sleep'} hotkey="F" active={standing === 'Sleep'} onClick={sleepSelected}
                tip={`Stay here${canFortify ? ', healing and fortifying' : ', healing and resting'}, until you give another order or an enemy military unit newly comes into sight within this unit's movement range. Enemies already that close when you choose this order do not wake it again.${onWater ? ' No fortification bonus while embarked.' : ''}${closed ? ' No fortification or healing in closed foreign territory.' : ''}${unit.ranged > 0 ? ' A unit that is waiting does not fire.' : ''}`} />}
              {healOffered && <Action label="Heal" icon="mark-heal" hotkey="H" active={standing === 'Heal'} onClick={healSelected} disabled={!!healBlocked && standing !== 'Heal'} describedBy={healBlocked ? healReasonId : undefined}
                tip={<>
                  <p>Rests until at full health, then asks for orders again. {healForecastText ?? 'It heals nothing where it stands.'}</p>
                  <p>{canFortify ? 'It fortifies as it rests and wakes' : 'It wakes'} early if an enemy military unit newly comes into sight within its movement range. Any new order replaces it.</p>
                </>} />}
              {!locked && <Action label="Skip this turn" icon="mark-skip" hotkey="Space" active={pending?.type === 'SkipUnit'} onClick={skipSelected} tip="Do nothing this turn. Cancels Fortify, Sleep or Heal, or a destination, and the unit asks for orders again next turn." />}
            </div>
            {healOffered && healBlocked && standing !== 'Heal' && <p className="act-reason" id={healReasonId} data-testid="heal-blocked">{healBlocked}</p>}
          </div>
          </>}
          {/* ...except its last shot, which lands together with the city's fire: it leads unless an upgrade saves the unit. */}
          {lastShot && rangedAction(!primaryImprovement && !quiet)}
          {/* Siege can't save a doomed unit, and Upgrade only when the upgraded unit survives the shot (#1632 item 20). */}
          {!primaryImprovement && (!doomed || upgradeSavesIt) && improvements}
          {veteran && <RetireAction unit={unit} view={view} retiring={retiring} blocker={veteran.blocker} />}
          <div className="unit-dismiss">
            {!locked && <Action label="Disband" onClick={disbandSelected} danger active={pending?.type === 'DisbandUnit'} tip={disbandTip(unit.disband_saves)} quiet />}
            {pending && <Action label="Cancel order" hotkey="⌫" onClick={cancelSelected} quiet tip="Take back the order you gave this unit." />}
          </div>
        </div>
      )}
      {/* Contextual notes stay in the scrolling side panel. */}
      <div className="up-hints">
        {onWater && <div className="hint" data-testid="embarked-note">Embarked on {ground}: no terrain defence or fortification bonus.</div>}
        {isHorseMounted(unit.kind as UnitKind) && <div className="hint" data-testid="harrying-note">{HARRYING_HEADLINE}</div>}
        {(unit.siege || builtInSiege(unit.kind as UnitKind)) && <div className="hint" data-testid="siege-note">{siegeNote(view, unit)}</div>}
        {firesIndirect(unit.kind) && <div className="hint">{ARTILLERY_HEADLINE}</div>}
        {closed && <p className="hint warn">Closed foreign territory: no attacks, healing or fortification. Every move must bring this unit closer to an exit.</p>}
        {mine && !exploring && !closed && !doomed && unit.resting_heal && unit.hp < 100 && <Tip as="div" className="hint" content={<BreakdownTable b={unit.resting_heal} title="Resting healing" unit="health" />}>Rest here: heal up to {Math.min(unit.resting_heal.total, 100 - unit.hp)} health this turn if you neither move nor fight.</Tip>}
        {mode === 'ranged' && <div className="hint warn">Choose a target within range <span className="mouse-only">· Esc to cancel</span><button className="link touch-only" onClick={toggleRangedMode}>Cancel targeting</button></div>}
        {teammate && (
          <div className="hint">
            Commanded by {owner?.name}.{' '}
          </div>
        )}
        {!mine && !teammate && <div className="hint">{stats.blurb}</div>}
      </div>

      </div>
      {overflow && <div className="unit-scroll-hint">Scroll for more unit actions and details ↕</div>}
    </div>
  );
}

/** Honour the Fallen: retire this veteran (at the retire level or higher). Offered only on a veteran; valid only in an own city with an Agoge, which the map marks while he is selected. */
function RetireAction({ unit, view, retiring, blocker }: { unit: UnitView; view: PlayerView; retiring: boolean; blocker: string | null }) {
  const set = useGame((s) => s.set);
  const jumpTo = useGame((s) => s.jumpTo);
  const editOrders = useGame((s) => s.editOrders);
  const r = view.actions!.retire!;
  const goal = GREAT_DEED.Sparta;
  const agoge = view.cities.find((c) => r.shrines.includes(c.id));
  const reason = blocker && (agoge
    ? <>{blocker.split(':')[0]}. The map marks the cities where he can retire. <button className="link" onClick={() => jumpTo(agoge.pos)}>Show on map</button></>
    : 'Build an Agoge first: veterans retire in a city that has one.');
  return <div className="unit-retire"><Action label={goal.unitAction} active={retiring} disabled={!!blocker && !retiring} reason={retiring ? undefined : reason ?? undefined}
    onClick={() => (retiring ? editOrders((o) => clearRetire(o, unit.id)) : set({ goalDialog: 'RetireVeteran', goalDialogUnit: unit.id }))}
    summary={retiring ? 'Leaves the army for good when the turn ends. Choose it again to cancel.' : blocker ? undefined : `${r.retired + 1} of ${r.target} toward ${goal.name}.`}
    tip={<>
      <p>{goal.name}: retire {r.target} veterans (promotion level {r.level} or higher) in a city with an Agoge. Each leaves your army for good.</p>
      <p>{r.retired} of {r.target} retired so far.</p>
    </>} /></div>;
}

/** Level-3+ veteran name display and minimal inline rename control (strictly plain text). */
export function VeteranNameRow({ unitId, name, canRename }: { unitId: number; name?: string | null; canRename: boolean }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name ?? '');
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setEditing(false);
    setDraft(name ?? '');
  }, [unitId]);

  useEffect(() => {
    if (editing && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [editing]);

  const startEdit = () => {
    setDraft(name ?? '');
    setEditing(true);
  };

  // The field goes as the edit ends: hand its focus to the map, not the page.
  const finish = () => {
    setEditing(false);
    document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
  };

  const commit = () => {
    const cleaned = cleanUnitName(draft);
    if (unitNameFits(cleaned)) renameUnit(unitId, cleaned);
    finish();
  };

  if (editing && canRename) {
    return (
      <form
        className="up-rename-form"
        data-testid="unit-rename-form"
        onSubmit={(e) => { e.preventDefault(); commit(); }}
      >
        <input
          ref={inputRef}
          type="text"
          className="up-rename-input"
          data-testid="unit-rename-input"
          aria-label="Veteran unit name"
          value={draft}
          onChange={(e) => {
            const next = e.target.value;
            if (unitNameDraftOk(draft, next)) setDraft(next);
          }}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === 'Escape') {
              e.preventDefault();
              setDraft(name ?? '');
              finish();
            }
          }}
        />
        <button type="submit" className="up-rename-save" data-testid="unit-rename-save">Save</button>
      </form>
    );
  }

  return (
    <div className="up-veteran-name">
      {name && <span className="up-veteran-label" data-testid="unit-veteran-name" title={name}>{name}</span>}
      {canRename && (
        <button
          type="button"
          className="up-rename-btn"
          data-testid="unit-rename-btn"
          aria-label={name ? 'Rename veteran' : 'Name veteran'}
          title={name ? 'Rename veteran' : 'Name veteran'}
          onClick={startEdit}
        >
          <span aria-hidden="true">✎</span>{!name && ' Name unit'}
        </button>
      )}
    </div>
  );
}

/** Inline binary A/B veteran specialization picker shown when a combat unit or an aircraft has an unpicked tier ready. */
export function VeteranPromotionPicker({ unit, pending, air = false }: { unit: Pick<UnitView, 'id' | 'promotions' | 'promotion_choices'> & { occupation_lock?: number | null }; pending?: Order; air?: boolean }) {
  const choices = unit.promotion_choices;
  if (!choices) return null;
  const tier = (unit.promotions?.length ?? 0) + 1;
  return (
    <section className="unit-promote" aria-label={air ? 'Air promotion' : 'Veteran promotion'} data-testid="veteran-promotion-picker">
      <div className="promote-head">
        <span><Star size={10} /> {air ? 'Air promotion' : 'Promotion'} · Tier {tier}</span>
      </div>
      <div className="promote-choices">
        {choices.map((perk) => {
          const active = pending?.type === 'PromoteUnit' && pending.perk === perk;
          return (
            <Tip key={perk} className="promote-choice-wrap" content={<>
              <p><b>{perkName(perk)}:</b> {perkSummary(perk)}.</p>
              <p>{air ? 'Free action: this aircraft still flies this turn.' : unit.occupation_lock != null ? 'Free action.' : 'Free action: this unit still acts this turn.'} It keeps the promotion when it upgrades.</p>
            </>}>
              <button type="button" className={`promote-choice${active ? ' active' : ''}`} aria-pressed={active} data-testid={`promote-choice-${perk}`} onClick={() => { if (promoteUnit(unit.id, perk)) releaseHeldUnit(); }}>
                <span className="promote-choice-name">{perkName(perk)}</span>
                <small className="promote-choice-effect">{perkSummary(perk)}</small>
              </button>
            </Tip>
          );
        })}
      </div>
    </section>
  );
}

/** Level, XP and what the next level needs. Levels are public; XP is the owner's. */
export function PromotionLine({ unit, faction, inline = false }: { unit: Pick<UnitView, 'level' | 'xp' | 'xp_next'>; faction?: Faction; /** The same words beside the unit's name, without the badge, for a card with no height to spare (the aircraft card). */ inline?: boolean }) {
  const level = unit.level ?? 0;
  const own = unit.xp != null;
  if (!level && !own) return null;
  const next = unit.xp_next ?? null;
  const elite = level === 6 || next !== null && level === 5;
  const p = RULES.promotion;
  const rule = `Surviving a fight earns experience. Each level adds ${STRENGTH_PERCENT}% strength, up to level ${elite ? p.spartaMaxLevel : MAX_LEVEL}.`;
  const progress = !own ? null : next !== null ? `${next - unit.xp!} more experience to reach level ${level + 1}.` : `${unit.xp} experience. Maximum level.`;
  const topRank = isTopRank(faction, level);
  const name = topRank && faction === 'Sparta' ? 'Spartan Veteran' : topRank ? 'Veteran' : level ? `Level ${level} · +${level * STRENGTH_PERCENT}%` : 'Not promoted';
  const detail = topRank ? `Level ${level} · +${level * STRENGTH_PERCENT}%` : own ? next !== null ? `${unit.xp}/${next} Experience` : `${unit.xp} Experience · max level` : '';
  // The card draws progress to the next level as a hairline bar under the rank (the numbers are in the hover).
  const xpBar = !inline && !topRank && own && next !== null && next > 0
    ? <span className="up-xp" role="progressbar" aria-label={`Experience toward level ${level + 1}`} aria-valuemin={0} aria-valuemax={next} aria-valuenow={Math.min(unit.xp!, next)}><i style={{ width: `${Math.min(100, (unit.xp! / next) * 100)}%` }} /></span>
    : null;
  const tip = <><p>{level ? `Promotion level ${level}: +${level * STRENGTH_PERCENT}% strength.` : 'Not promoted yet.'} {xpBar ? `Experience ${unit.xp} of ${next}: ${next! - unit.xp!} more to reach level ${level + 1}.` : progress}</p><p>{rule}</p></>;
  if (inline) return <Tip as="span" className="up-rank-inline" content={tip}>{name}{detail && ` · ${detail}`}</Tip>;
  return (
    <Tip className={`up-rank${topRank ? ' elite' : ''}`} content={tip}>
      <RankMark level={level} faction={faction} />
      <span className="up-rank-text">
        <span>{name}</span>
        {xpBar ?? <span className="muted">{detail}</span>}
      </span>
    </Tip>
  );
}

/** The class triangle in plain words, with the unit's own role first (pillar 5: the bonus is a number, shown in every forecast). */
function ClassTip({ kind, bow = false }: { kind: UnitKind; bow?: boolean }) {
  const cls = classRule(kind)!;
  // The triangle ends at the World War era (unitNotes.ts::classRule): a Tank, Infantry or Combat Drone has no class bonus, so its tip says only that.
  if (unitEraTier(kind) >= RULES.triangleEndsAtEraTier) return <p><b>{cls.name}.</b> {cls.rule}</p>;
  return <>
    <p><b>{cls.name}.</b> {cls.rule}</p>
    {isHorseMounted(kind) && <p><b>Harrying:</b> charges overtake fleeing enemies. <b>Outrider:</b> horses escape melee attackers that started farther away.</p>}
    {bow && <p>When it shoots it fights as a ranged unit: neither the melee line nor a mounted target gets a bonus against its arrows. When it charges it fights as mounted.</p>}
    <p>The triangle: the melee line beats mounted, ranged beats the melee line, mounted beats ranged in a charge. Siege supports.</p>
  </>;
}

