import { coarsePointer } from './useCoarsePointer';
import { useLayoutEffect } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import { airOrderPlane, clearAirOrder, describeOrder, errorsWhere, pendingPromoteOrder, pendingRenameOrder, setAirOrder } from '../orders';
import { RULES, itemName, siegeBonusOf, unitStatsFor } from '../data';
import { distance, hexEq } from '../hex';
import { bearing } from '../empires';
import { ownerName } from '../barbarians';
import { factionIfMet } from '../empires';
import { healthColor, playerInk } from '../theme';
import { airChoices, airRestingHeal, airUpgrades, noTargetReason, peaceStrikeText, spotTitle, strikeRange, strikeTargets, guardRange, upgradeEffect, withoutAsk } from '../airWing';
import { disbandSelected, promptWar } from '../commands';
import { thousands } from '../score';
import type { AirPick, CityView, Hex, Order, PlayerView } from '../types';

import { Amounts } from './Amounts';
import { strikeOutcome } from '../forecastModel';
import { Bar, BreakdownTable, Icon, Tip } from './index';
import { Action, UnitBadge } from './UnitAction';
import { PromotionLine, VeteranNameRow, VeteranPromotionPicker } from './UnitPanel';
import { RecordTally } from './TallyMarks';
import { recordLine } from '../battleRecord';
import { perkName, perkSummary } from '../promotion';
import { ImproveRow } from './UnitImprovements';
import { warForecast } from '../map/targetTags';
import { RelationBadge, RingMedallion } from './ringMedallion';
import { relationKindOf } from '../diplomacy';
import { useConnectionOver } from './turnLead';
import { useScrollHint } from './useScrollHint';
import { Star } from '../brand/ornaments';
import { PlayerBadge } from './PlayerBadge';
import { UNSUPPLIED_STRENGTH_PERCENT, needText, unitNeed, unsuppliedPenalty } from '../resources';
import { isIndustryMode, unitMachinesNeed } from '../industry';

/** Opening a picker scrolls it into view, so a long dock card never hides the list it just opened (8.9.25 UI review: the rebase list was clipped at 1000x600). */
const revealPicker = (el: HTMLElement | null) => el?.scrollIntoView?.({ block: 'nearest' });

/**
 * The shared left unit dock for one selected hangar aircraft: what it is doing now and
 * the things it can do: a strike (pick a target with its forecast, on the list or on the map), a recon of a tile
 * (lit tiles on the map), keeping a Fighter on guard, and a rebase to another city of yours with room. One order per aircraft per turn; a
 * Fighter that strikes has used its turn and does not intercept.
 */
/** What a strike that lands does (shared with the phone's target list: forecastModel.ts). */
export { strikeOutcome };

export function AirWing({ city, view, planeId }: { city: CityView; view: PlayerView; planeId: number }) {
  const { scroll, overflow } = useScrollHint();
  useLayoutEffect(() => { if (scroll.current) scroll.current.scrollTop = 0; }, [planeId, scroll]);
  const observerActive = useGame(isReadOnlyObserver);
  const planes = (view.aircraft ?? []).filter((a) => a.city === city.id && (observerActive || a.owner === view.me) && a.id === planeId);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const client = useGame((s) => s.client);
  const editOrders = useGame((s) => s.editOrders);
  const holdAir = useGame((s) => s.holdAir);
  const sleepAir = useGame((s) => s.sleepAir);
  const healAir = useGame((s) => s.healAir);
  const air = useGame((s) => s.air);
  const held = useGame((s) => s.airHeld[view.me]);
  const quiet = useConnectionOver();
  const plane = planes[0];
  if (!plane) return null;
  const setAir = (plane: number | null, what: AirPick | null, hover: Hex | null = null) => useGame.getState().set({ air: { plane, what, hover } });
  const ring = (at: Hex | null) => { const s = useGame.getState(); s.set({ air: { ...s.air, hover: at } }); };
  const faction = view.players.find((p) => p.id === plane.owner)?.faction;
  const order = (o: Order) => { editOrders((ord) => setAirOrder(ord, o), 'commit'); setAir(null, null); if (o.type !== 'DisbandUnit') useGame.getState().airAnswered(airOrderPlane(o) ?? plane.id); };
  const cancel = (id: number) => editOrders((ord) => clearAirOrder(ord, id));
  const why = errorsWhere(orders, errors, (o) => airOrderPlane(o) === plane.id);
  const range = strikeRange(plane.kind);
  const shown = !observerActive && air.plane === plane.id ? air.what : null;
  // What it can be told and which answer leads (airWing.ts::airChoices, shared with the phone's air tray).
  const { state, fighter, unlimited, reach, inReach, heldNow, asleep, healing, unanswered, answered, rebases, canRebase, reconWhy,
    healOffered, healPrimary, holdLabel, showHold, showSkip, strikePrimary, holdPrimary, status, refused, stopped, holdSleeps } = airChoices(view, city, plane, orders, errors, held, shown, observerActive);
  const name = itemName({ kind: 'Unit', unit: plane.kind }, faction);
  // Air promotions and its nose-art name (core `rules::promotion`, `battle_record::earned_air_name`).
  const pendingPromote = pendingPromoteOrder(orders, plane.id);
  const planeName = pendingRenameOrder(orders, plane.id)?.name ?? plane.name ?? null;
  const canRename = !observerActive && !view.finished && plane.owner === view.me && (plane.level ?? 0) >= 3;
  const supply = unitNeed(plane.kind);
  const based = (view.aircraft ?? []).filter((a) => a.city === city.id);
  const hangar = based.length;
  // Two of a kind in one hangar are told apart by their slot: "Bomber 2 of 2 · Bern".
  const twins = based.filter((a) => a.kind === plane.kind);
  const slot = twins.length > 1 ? `${name} ${twins.indexOf(plane) + 1} of ${twins.length} · ` : 'Air · ';
  const hangarCap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
  // Heal (H): offered to a damaged aircraft (or one already healing, to stop it). It heals in its hangar on any turn it takes no order.
  const restingHeal = airRestingHeal(plane, orders);
  const heal = restingHeal?.total ?? 0;
  const healRate = `Heals ${heal} health a turn.`;
  // What a strike order is aimed at, in words: "the Byzantium Spearman 3 tiles W".
  const struck = (to: Hex) => {
    const spot = [...reach.hostile, ...reach.peaceful].find((s) => hexEq(s.at, to));
    const [what, owner] = spot?.name.split(' · ') ?? [];
    return `${!spot ? 'the target' : spot.city ? spot.name : `the ${owner} ${what}`} ${distance(to, city.pos)} tiles ${bearing(city.pos, to)}`;
  };
  const noTarget = noTargetReason(view, city, plane.kind, orders);
  const hint = healing ? `${healRate} Asks for orders again at full health.`
    : state.kind === 'ordered'
    ? (state.order.type === 'AirStrike' ? `Strikes ${struck(state.order.target)}. You see the ${RULES.reconRadius} tiles around it next turn.`
      : state.order.type === 'AirRecon' ? `Scouts the tile ${distance(state.order.target, city.pos)} tiles ${bearing(city.pos, state.order.target)}: you see the ${RULES.reconRadius} tiles around it next turn only, so a strike can be ordered then.${fighter ? ' It still guards this turn.' : ''}`
      : <Amounts text={describeOrder(state.order, view)} />)
    : state.kind === 'ready'
      ? (fighter ? "Strike with no city bonus, and the target can't hit back. Or stay on guard to intercept." : `Strike: the target can't hit back, and the strike gets +${siegeBonusOf(plane.kind)} against city health. ${plane.kind === 'StealthBomber' ? 'Only a Stealth Fighter on guard can stop the strike.' : 'A Fighter on guard can intercept the strike.'}`)
      : state.kind === 'guard'
        ? (asleep ? `Waiting on guard: it intercepts enemy air strikes and wakes when an enemy is within ${range} tiles.`
          : heldNow ? `On guard: it intercepts enemy air strikes within ${guardRange(plane.kind)} tiles of this city${plane.kind === 'StealthFighter' ? ', Stealth Bombers included' : ', except a Stealth Bomber’s strike'}.`
            : `${noTarget} Stay on guard to intercept enemy air strikes${canRebase ? ', or rebase it' : ''}.`)
        : (asleep ? (unlimited ? 'Waiting: it wakes when an enemy is visible.' : `Waiting: it wakes when an enemy is within ${range} tiles.`) : heldNow ? 'Waiting this turn.' : noTarget);
  const togglePick = (what: AirPick) => shown === what ? setAir(null, null) : setAir(plane.id, what);
  const toggleHold = () => holdSleeps ? sleepAir(plane.id) : holdAir(plane.id);
  const stats = unitStatsFor(faction ?? 'India', plane.kind);
  // One row per line it can upgrade along (airWing.ts::airUpgrades, shared with the phone's air wing page).
  const { options: upgrades, gold: goldBefore } = airUpgrades(view, plane, state, orders, errors);
  return <section aria-label="Aircraft unit card" data-testid="air-wing" className="panel unit-panel refined-unit-panel paper-grain" style={{ ['--pc' as string]: playerInk(plane.owner) }}
    data-selected-plane={planeId} data-plane={plane.id} data-air-state={state.kind}>
    <div className="up-head">
      <UnitBadge unit={{ kind: plane.kind, owner: plane.owner, military: true }} faction={faction} />
      <div className="up-title">
        <div className="up-kind-row"><div className="up-kind" title={name}>{name}</div><PromotionLine unit={plane} faction={faction} inline /></div>
        {planeName && <VeteranNameRow unitId={plane.id} name={planeName} canRename={canRename} />}
        <div className="up-line">
          <div className="up-owner"><PlayerBadge id={plane.owner} /> {ownerName(view, plane.owner)} · {slot}{city.name}</div>
          {!planeName && canRename && <VeteranNameRow unitId={plane.id} canRename />}
        </div>
        {(plane.promotions?.length ?? 0) > 0 && <div className="up-perks" data-testid="air-veteran-perks">
          {plane.promotions!.map((perk) => <Tip key={perk} as="span" className="up-perk-pill" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>
            <Star size={9} /> {perkName(perk)}
          </Tip>)}
        </div>}
        {!observerActive && recordLine(plane.record) && <p className="up-record" data-testid="air-battle-record">
          <Tip as="span" content={planeName ? 'Strikes and interceptions it has fought, and the enemy units it destroyed.' : "An aircraft's third promotion gives it a name."}><RecordTally record={plane.record} /></Tip>
        </p>}
      </div>
      <div className={`up-status ${!observerActive && (why.length || stopped) ? 'bad' : !observerActive && state.kind === 'ordered' ? 'pending' : !observerActive && unanswered && !quiet ? '' : 'standing'}`}>{quiet ? withoutAsk(status) : status}</div>
      {!observerActive && why.length > 0 && <p className="up-status-why" data-testid="unit-order-error">{why[0]}</p>}
      {plane.unsupplied && plane.unsupplied_steel && <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> No {plane.unsupplied} or Steel supply (needs a working Factory): strikes and interceptions are {UNSUPPLIED_STRENGTH_PERCENT}% weaker.</p>}
      {plane.unsupplied && !plane.unsupplied_steel && <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> No {plane.unsupplied} supply: strikes and interceptions are {UNSUPPLIED_STRENGTH_PERCENT}% weaker.</p>}
      {!plane.unsupplied && plane.unsupplied_steel && <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied-steel"><Icon name="ui-alert" size={12} className="ui-mark" /> −{UNSUPPLIED_STRENGTH_PERCENT}%: no Steel supply — needs a working Factory.</p>}
    </div>
    <div className="unit-panel-body" ref={scroll} tabIndex={overflow ? 0 : undefined} role="region" aria-label="Unit details and actions">
      <div className="up-stats">
        <Tip content="Health." className="up-stat">
          <span className="lbl">Health</span>
          <Bar value={plane.hp} max={100} color={healthColor(plane.hp / 100)} className="hp-bar" />
          <b>{plane.hp}</b>
        </Tip>
        <Tip content={unlimited ? 'Strikes visible enemies and scouts anywhere on the map.' : fighter ? `Strikes up to ${range} tiles from its city, and guards ${guardRange(plane.kind)} tiles around it.` : `Strikes up to ${range} tiles from its city.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="unit-archer" tone="neutral" size={22} />Range</span>
          <b>{unlimited ? 'Map' : range}</b>
        </Tip>
        {(() => {
          const short = plane.unsupplied && plane.unsupplied_steel
            ? `${plane.unsupplied} and Steel`
            : plane.unsupplied ?? (plane.unsupplied_steel ? 'Steel' : null);
          const loss = short ? unsuppliedPenalty(stats.ranged) : 0;
          const strike = stats.ranged - loss;
          const airLoss = short ? unsuppliedPenalty(stats.strength) : 0;
          const airStr = stats.strength - airLoss;
          const tip = short
            ? `Air strike strength ${strike} (${stats.ranged} once supplied; short of ${short}).${fighter && stats.strength !== stats.ranged ? ` Against other aircraft, its strength is ${airStr} (${stats.strength} once supplied).` : fighter ? ' No city bonus.' : ` +${siegeBonusOf(plane.kind)} against city health.`} The target can't hit back.`
            : fighter && stats.strength !== stats.ranged
              ? `Strikes use strength ${stats.ranged}, with no city bonus, and the target can't hit back. Against other aircraft, its strength is ${stats.strength}.`
              : `Air strike strength ${stats.ranged}${fighter ? ', with no city bonus' : `, +${siegeBonusOf(plane.kind)} against city health`}. The target can't hit back.`;
          return <Tip content={tip} className="up-stat">
            <span className="lbl"><RingMedallion icon="unit-spearman" tone="neutral" size={22} />Strength</span>
            <b className={short ? 'neg' : undefined} data-testid="air-strength">{strike}</b>
          </Tip>;
        })()}
        <Tip content={`Aircraft based in ${city.name}: ${hangar} of ${hangarCap} hangar slots used.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="unit-bomber" tone="neutral" size={22} />Hangar</span>
          <b>{hangar}/{hangarCap}</b>
        </Tip>
        {(supply || (isIndustryMode(view) && unitMachinesNeed(plane.kind))) && <Tip content={isIndustryMode(view) && unitMachinesNeed(plane.kind) ? `Uses 1 Machines supply${supply === 'Silicon' ? ' and 1 Silicon' : ''} while based.` : `Uses 1 ${supply} supply while based.`} className="up-stat up-stat-wide">
          <span className="lbl"><RingMedallion icon={isIndustryMode(view) && unitMachinesNeed(plane.kind) ? 'yield-production' : `resource-${supply!.toLowerCase()}`} tone="neutral" size={22} />Supply</span>
          <b><Amounts text={isIndustryMode(view) && unitMachinesNeed(plane.kind) ? (supply === 'Silicon' ? 'Uses 1 Machines · 1 Silicon' : 'Uses 1 Machines') : needText(supply!)} /></b>
        </Tip>}
      </div>
      {!observerActive && !healing && plane.hp < 100 && heal > 0 && restingHeal && <div data-testid="air-heal-hint"><Tip as="div" className="hint" content={<BreakdownTable b={restingHeal} title="Resting healing" unit="health" />}>
        Heals {Math.min(heal, 100 - plane.hp)} health a turn while it rests in its hangar (no strike, scout or rebase).
      </Tip></div>}
      {!observerActive && <div className="actions">
        {plane.promotion_choices && !view.finished && <VeteranPromotionPicker unit={plane} pending={pendingPromote} air />}
        {state.kind !== 'ordered' && inReach > 0 && <Action label="Strike…" hotkey="S" keyShortcuts="S" primary={strikePrimary && !quiet} expanded={shown === 'strike'} disabled={view.finished}
          onClick={() => togglePick('strike')}
          tip={`${unlimited ? 'Choose a visible enemy from the list or map.' : `Pick a target within ${range} tiles, on the list or on the map.`} The target can't hit back.${fighter ? ' A Fighter that strikes does not intercept this turn.' : ''}`} />}
        {state.kind !== 'ordered' && <Action label="Recon…" icon="unit-scout" hotkey="A" keyShortcuts="A" expanded={shown === 'recon'} disabled={!!reconWhy}
          reason={reconWhy ?? undefined}
          onClick={() => togglePick('recon')}
          tip={unlimited ? 'Scout any tile on the map to reveal its surroundings next turn.' : `Scout a tile within ${range} tiles to reveal its surroundings next turn.`} />}
        {upgrades.length > 0 && <section className="unit-improve" aria-label="Improve unit">
          <h3><Star size={10} /> Improve <span /></h3>
          {upgrades.length > 1 && <p className="act-reason improve-reason">Choose one: Fighter or Bomber. The upgrade cannot be undone.</p>}
          {upgrades.map((u) => <div key={u.via}>
            <ImproveRow label={`Upgrade to ${u.name}`} effect={upgradeEffect(u.to)} icon="ui-trend-up" cost={u.cost} resource={u.need ?? undefined}
              primary={false} active={false} blocked={view.finished || !!u.blocker} reasonId={u.blocker ? `upgrade-why-${plane.id}-${u.via}` : undefined}
              onClick={() => order({ type: 'UpgradeAircraft', plane: plane.id, ...(upgrades.length > 1 ? { to: u.via } : {}) })}
              tip={<>{u.need && <p>A {u.name} uses 1 {u.need} supply while it exists.</p>}<p>Treasury: <Amounts text={`${thousands(goldBefore)} Gold → ${thousands(goldBefore - u.cost)} Gold`} />.</p></>} />
            {u.blocker && <p className="act-reason improve-reason" id={`upgrade-why-${plane.id}-${u.via}`}>{u.blocker}</p>}
          </div>)}
        </section>}
        <div className="unit-orders">
          {(showHold || showSkip || healOffered) && <div className={`act-pair${healOffered ? ' has-heal' : ''}${showHold ? '' : ' no-hold'}`}>
            {showHold && <Action label={holdLabel} icon={fighter && !asleep ? 'fortify' : 'mark-sleep'} hotkey="F" keyShortcuts="F" disabled={view.finished}
              primary={holdPrimary && !quiet} active={answered}
              onClick={toggleHold}
              tip={asleep ? 'Ask for orders again now.' : fighter ? `Stay on guard: it intercepts enemy air strikes within ${guardRange(plane.kind)} tiles of this city, and wakes when an enemy comes within ${range} tiles.` : unlimited ? 'Wait: it stops asking each turn and wakes when an enemy is visible.' : `Wait: it stops asking each turn and wakes when an enemy is within ${range} tiles.`} />}
            {healOffered && <Action label="Heal" icon="mark-heal" hotkey="H" keyShortcuts="H" disabled={view.finished} primary={healPrimary && !quiet} active={healing}
              onClick={() => healAir(plane.id)}
              tip="Rests in its hangar until full health, then asks for orders again." />}
            {showSkip && <Action label="Skip this turn" icon="mark-skip" hotkey="Space" keyShortcuts="Space" disabled={view.finished} active={answered}
              onClick={() => holdAir(plane.id)}
              tip="Do nothing this turn. It asks for orders again next turn." />}
          </div>}
          {state.kind !== 'ordered' && <Action label="Rebase…" icon="mark-move" hotkey="R" keyShortcuts="R" expanded={shown === 'rebase'} disabled={view.finished || !canRebase}
            reason={canRebase ? undefined
              : rebases.length
                ? rebases.some((r) => r.razingFinalTurn)
                  ? rebases.every((r) => r.razingFinalTurn)
                    ? 'Rebase unavailable: every other city is being razed this turn.'
                    : 'Rebase unavailable: no other city has a free hangar (full or being razed this turn).'
                  : 'Rebase unavailable: every other city hangar is full.'
                : 'Rebase unavailable: no other city of yours.'}
            onClick={() => togglePick('rebase')}
            tip="Move it to another city of yours with a free hangar slot." />}
          <div className="unit-dismiss">
            <Action label="Disband" onClick={disbandSelected} danger quiet disabled={view.finished} keyShortcuts="Shift+X"
              active={state.kind === 'ordered' && state.order.type === 'DisbandUnit'}
              tip={`Remove this aircraft permanently at turn end. Frees a hangar slot${isIndustryMode(view) && unitMachinesNeed(plane.kind) ? (supply === 'Silicon' ? ', 1 Machines and 1 Silicon supply' : ' and 1 Machines supply') : supply ? ` and any ${supply} supply it uses` : ''}.`} />
            {(state.kind === 'ordered' || refused) && <Action label="Cancel order" onClick={() => cancel(plane.id)} quiet tip="Clear this aircraft's order." />}
          </div>
        </div>
      </div>}
      {shown === 'strike' && client && <ul ref={revealPicker} className="air-targets" aria-label={unlimited ? `${name} targets on the map` : `${name} targets within ${range} tiles`}>
        {(() => {
          // The badge shows the real relation (an ally reads Alliance), apart from whether a strike needs a declaration first.
          const w = warForecast(client, view, orders, errors);
          const promote = pendingPromote ? [{ unit: plane.id, perk: pendingPromote.perk }] : undefined;
          const targets = strikeTargets(reach.hostile, reach.peaceful, (at) => w.forecast(plane.id, at, 'Ranged', promote))
            .map((t) => ({ ...t, relation: t.peace ? relationKindOf(view, t.spot.owner) ?? 'Peace' : 'War' as const }));
          return targets.length === 0
            ? <li className="hint">{noTargetReason(view, city, plane.kind, orders)}</li>
            : targets.map((t) => <li key={`${t.at.q},${t.at.r}`}>
              <button className={`air-target ${t.peace ? 'at-peace' : 'at-war'}${air.hover && hexEq(air.hover, t.at) ? ' lit' : ''}`} data-relation={t.relation} onPointerEnter={() => ring(t.at)} onPointerLeave={() => ring(null)} onFocus={() => ring(t.at)} onBlur={() => ring(null)}
                onClick={() => (t.peace ? promptWar(t.spot.team, plane.id, t.at, true, true) : order({ type: 'AirStrike', plane: plane.id, target: t.at }))}>
                <b>{spotTitle(t.name)}</b>
                <span className="muted air-where">{distance(t.at, city.pos)} tiles {bearing(city.pos, t.at)}</span>
                <span className="air-forecast">{t.peace ? <RelationBadge kind={t.relation === 'Alliance' ? 'Alliance' : 'Peace'} quiet />
                  : <RelationBadge kind="War" text={t.forecast ? 'War' : 'War declared'} quiet />}
                  <span className="air-sep" aria-hidden="true">·</span>
                  {t.peace ? peaceStrikeText(view, t.spot.team, orders)
                  : !t.forecast ? 'The strike happens once the War starts'
                  : t.forecast.air_defence ? <>{t.forecast.air_defence_teammate ? 'Air Defence may stop it: your' : 'Air Defence stops it: your'} {name} {t.forecast.air_defence.loss_chance >= 100 ? 'is destroyed' : <>loses <Amounts text={`${t.forecast.air_defence.expected_damage_to_attacker} health`} /></>}{t.forecast.air_defence_teammate
                    // Both outcomes, as on the card (#2539): what this strike alone does if the Air Defence meets another first.
                    ? <> (your strength {t.forecast.air_defence.striker_strength} against {t.forecast.air_defence.interceptor_strength}). If not: <Amounts text={strikeOutcome({ ...t.forecast, ...t.forecast.landed }, view.cities.some((c) => hexEq(c.pos, t.at)), itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, t.spot.owner)))} /></>
                    : <> · your strength {t.forecast.air_defence.striker_strength} against {t.forecast.air_defence.interceptor_strength}</>}</>
                  : <><Amounts text={strikeOutcome(t.forecast, view.cities.some((c) => hexEq(c.pos, t.at)), itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, t.spot.owner)))} />{t.forecast.win_chance < 100 && t.forecast.city_hp_percent != null ? ` · ${name}s deal ${t.forecast.city_hp_percent}% damage to city health` : ''}</>}</span>
              </button>
            </li>);
        })()}
      </ul>}
      {shown === 'rebase' && <ul ref={revealPicker} className="air-targets air-rebase-targets" aria-label={`${name} rebase cities`}>
        {rebases.map(({ city: destination, count, queued, cap, razingFinalTurn, available }) => <li key={destination.id}>
          <button className="air-target" disabled={!available} onPointerEnter={() => ring(destination.pos)} onPointerLeave={() => ring(null)} onFocus={() => ring(destination.pos)} onBlur={() => ring(null)}
            onClick={() => order({ type: 'Rebase', plane: plane.id, to: destination.id })}>
            <b>{destination.name}</b><span className="muted air-where">{distance(destination.pos, city.pos)} tiles away</span>
            {available
              ? <span className="air-forecast">{cap - count} of {cap} hangar slots free{queued ? ' after your queued rebase' : ''}</span>
              : razingFinalTurn
                ? <span className="hint warn">{destination.name}: being razed this turn</span>
                : <span className="hint warn">{destination.name}: hangar full, {count} of {cap}{queued ? ' with your queued rebase' : ' aircraft'}</span>}
          </button>
        </li>)}
      </ul>}
      {shown === 'recon' && <p className="hint" data-testid="recon-hint">{coarsePointer() ? 'Tap' : 'Click'} a highlighted tile on the map to scout it: the {RULES.reconRadius} tiles around it are visible next turn only.{coarsePointer() ? '' : ' Esc cancels.'}</p>}
      {!observerActive && <div className="up-hints"><div className="hint" hidden={!!shown}>{hint}</div></div>}
    </div>
    {overflow && <div className="unit-scroll-hint">Scroll for more unit actions and details ↕</div>}
  </section>;
}
