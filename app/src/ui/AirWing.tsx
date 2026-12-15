import { coarsePointer } from './useCoarsePointer';
import { useLayoutEffect, type ReactNode } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import { airOrderPlane, clearAirOrder, describeOrder, errorsWhere, pendingPromoteOrder, pendingRenameOrder, setAirOrder } from '../orders';
import { RULES, UNIT_NAME, itemName, siegeBonusOf, unitStatsFor } from '../data';
import { distance, hexEq } from '../hex';
import { bearing } from '../empires';
import { ownerName } from '../barbarians';
import { healthColor, playerInk } from '../theme';
import { airHeadline, airRestingHeal, airState, healedToFull, hasUnlimitedAirRange, isFighter, noTargetReason, rebaseOptions, reconBlocker, spotsIn, strikeRange, guardRange, type Spot } from '../airWing';
import { disbandSelected, promptWar } from '../commands';
import type { AirPick, BattleForecast, CityView, Hex, Order, PlayerView, UnitKind } from '../types';

/** What an aircraft upgrade gives, in a few words, for the Improve row. */
function upgradeEffect(to: UnitKind): string {
  switch (to) {
    case 'Fighter': return `Guards ${guardRange('Fighter')} tiles; strikes ${strikeRange('Fighter')} tiles away`;
    case 'JetFighter': return `Guards ${guardRange('JetFighter')} tiles; strikes ${strikeRange('JetFighter')} tiles away`;
    case 'Bomber': return `Strikes ${strikeRange('Bomber')} tiles away, +${siegeBonusOf('Bomber')} against city health`;
    case 'JetBomber': return `Strikes ${strikeRange('JetBomber')} tiles away, +${siegeBonusOf('JetBomber')} against city health`;
    case 'StealthFighter': return 'Guards against Stealth Bombers';
    case 'StealthBomber': return 'Strikes and scouts anywhere on the map; only a Stealth Fighter can stop it';
    default: return hasUnlimitedAirRange(to) ? 'Strikes and scouts anywhere on the map' : `Strikes ${strikeRange(to)} tiles away`;
  }
}
import { Amounts } from './Amounts';
import { forecastWinLabel } from './forecastWarnings';
import { Bar, BreakdownTable, Icon, Tip } from './index';
import { Action, UnitBadge } from './UnitAction';
import { PromotionLine, VeteranNameRow, VeteranPromotionPicker } from './UnitPanel';
import { RecordTally } from './TallyMarks';
import { recordLine } from '../battleRecord';
import { perkName, perkSummary } from '../promotion';
import { ImproveRow } from './UnitImprovements';
import { RelationBadge, RingMedallion } from './ringMedallion';
import { relationKindOf } from '../diplomacy';
import { useScrollHint } from './useScrollHint';
import { Star } from '../brand/ornaments';
import { PlayerBadge } from './PlayerBadge';
import { UNSUPPLIED_STRENGTH_PERCENT, needText, unitNeed } from '../resources';
import { pendingSpend, goldOnHand } from './productionPurchases';

/** `forecast` is null when core cannot forecast it yet: a War declared this turn (`spot.surprise`), or Peace (`spot.peace`: declare War first). */
type Target = { at: Hex; name: string; spot: Spot; peace: boolean; forecast: BattleForecast | null };

/** Everything this aircraft could hit now, one row per tile (`spotsIn`), best first, with the forecast (core `forecast_air_strike`), then the Peace targets that need a War declaration first. */
function strikeTargets(hostile: Spot[], peaceful: Spot[], forecast: (at: Hex) => BattleForecast | null): Target[] {
  const seen: Target[] = [];
  for (const s of hostile) {
    if (seen.some((t) => hexEq(t.at, s.at))) continue;
    const f = forecast(s.at);
    if (f || s.surprise) seen.push({ at: s.at, name: s.name, spot: s, peace: false, forecast: f });
  }
  const damage = (t: Target) => t.forecast?.expected_damage_to_defender ?? -1;
  seen.sort((a, b) => damage(b) - damage(a));
  for (const s of peaceful) if (!seen.some((t) => hexEq(t.at, s.at))) seen.push({ at: s.at, name: s.name, spot: s, peace: true, forecast: null });
  return seen;
}

/** Opening a picker scrolls it into view, so a long dock card never hides the list it just opened (8.9.25 UI review: the rebase list was clipped at 1000x600). */
const revealPicker = (el: HTMLElement | null) => el?.scrollIntoView?.({ block: 'nearest' });

/**
 * The shared left unit dock for one selected hangar aircraft: what it is doing now and
 * the things it can do: a strike (pick a target with its forecast, on the list or on the map), a recon of a tile
 * (lit tiles on the map), keeping a Fighter on guard, and a rebase to another city of yours with room. One order per aircraft per turn; a
 * Fighter that strikes has used its turn and does not intercept.
 */
/** What a strike that lands does, for the target picker: a certain result named as the card names it ("Drops it to 0
 * health" at a city), else the damage, with a walled city's Walls apart from its health. */
export function strikeOutcome(f: BattleForecast, city: boolean): string {
  // Rules 141: nothing defends it, so the strike blows it up: a camp at once, a city one population at a time.
  if (f.bombard) return f.bombard.camp ? 'Destroys the camp (no Gold)' : f.bombard.destroys ? 'Destroys the city' : `−${f.bombard.population_lost} population`;
  // Rules 147: the strike outlasts the fallen city's garrison, and the rest of it reaches the people.
  if (f.spill) return f.spill.destroys ? 'Destroys the garrison and the city' : `Destroys the garrison · −${f.spill.population_lost} population`;
  if (f.win_chance >= 100) {
    const label = forecastWinLabel(f, city, true, true);
    return label === 'destroy it' ? 'Destroys it' : label === 'destroy the garrison' ? 'Destroys the garrison' : 'Drops it to 0 health';
  }
  const walls = city ? Math.min(f.walls?.expected_damage ?? 0, f.expected_damage_to_defender) : 0;
  const health = f.expected_damage_to_defender - walls;
  if (walls === 0 && health <= 0) return 'No damage';
  return [walls > 0 ? `−${walls} Walls` : null, health > 0 ? `−${health} ${city ? 'city health' : 'health'}` : null]
    .filter(Boolean).join(' · ');
}

export function AirWing({ city, view, planeId, peek = false }: { city: CityView; view: PlayerView; planeId: number; peek?: boolean }) {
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
  const acceptedOrders = orders.filter((_, index) => !errors.some((error) => error.index === index));
  const plane = planes[0];
  if (!plane) return null;
  const setAir = (plane: number | null, what: AirPick | null, hover: Hex | null = null) => useGame.getState().set({ air: { plane, what, hover } });
  const ring = (at: Hex | null) => { const s = useGame.getState(); s.set({ air: { ...s.air, hover: at } }); };
  const faction = view.players.find((p) => p.id === plane.owner)?.faction;
  const order = (o: Order) => { editOrders((ord) => setAirOrder(ord, o), 'commit'); setAir(null, null); };
  const cancel = (id: number) => editOrders((ord) => clearAirOrder(ord, id));
  // One primary button for the whole wing, on the first aircraft that still wants an answer: Strike when something is in reach
  // (hostile or at Peace), otherwise Hold, so a card with nothing to strike still shows what to do next.
  const asking = (p: typeof planes[number]) => { const s = airState(view, city, p, acceptedOrders, held); return s.kind === 'ready' || ((s.kind === 'guard' || s.kind === 'idle') && !s.held); };
  const firstAsking = planes.find(asking)?.id;
  const why = errorsWhere(orders, errors, (o) => airOrderPlane(o) === plane.id);
  const state = airState(view, city, plane, acceptedOrders, held);
  const fighter = isFighter(plane.kind);
  const unlimited = hasUnlimitedAirRange(plane.kind);
  const range = strikeRange(plane.kind);
  const shown = !observerActive && air.plane === plane.id ? air.what : null;
  const reach = spotsIn(view, city, unlimited ? Infinity : range, orders);
  const inReach = reach.hostile.length + reach.peaceful.length;
  const heldNow = (state.kind === 'guard' || state.kind === 'idle') && state.held;
  const asleep = (state.kind === 'guard' || state.kind === 'idle') && state.asleep;
  const healing = (state.kind === 'guard' || state.kind === 'idle') && state.healing;
  const unanswered = state.kind === 'ready' || ((state.kind === 'guard' || state.kind === 'idle') && !state.held);
  const rebases = rebaseOptions(view, city, orders, errors);
  const canRebase = rebases.some((r) => r.available);
  const reconWhy = reconBlocker(view, city, plane, orders);
  const name = itemName({ kind: 'Unit', unit: plane.kind }, faction);
  // Air promotions and its nose-art name (core `rules::promotion`, `battle_record::earned_air_name`).
  const pendingPromote = pendingPromoteOrder(orders, plane.id);
  const planeName = pendingRenameOrder(orders, plane.id)?.name ?? plane.name ?? null;
  const canRename = !observerActive && !view.finished && plane.owner === view.me && (plane.level ?? 0) >= 3;
  const supply = unitNeed(plane.kind);
  const hangar = (view.aircraft ?? []).filter((a) => a.city === city.id).length;
  const hangarCap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
  const ready = state.kind === 'ready';
  // Held for this turn only (an aircraft put to sleep is waiting, not answered).
  const answered = heldNow && !asleep && !healing;
  // Heal (H): offered to a damaged aircraft (or one already healing, to stop it). It heals in its hangar on any turn it takes no order.
  const restingHeal = airRestingHeal(plane, orders);
  const heal = restingHeal?.total ?? 0;
  const healOffered = state.kind !== 'ordered' && (plane.hp < 100 || healing);
  const healRate = `Heals ${heal} health a turn.`;
  const healPrimary = healOffered && !healing && unanswered && inReach === 0 && plane.id === firstAsking && !shown;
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
      ? (fighter ? "Strike with its own strength (no city bonus), and the target can't hit back. Or stay on guard to intercept." : `Strike: the target can't hit back, and the strike gets +${siegeBonusOf(plane.kind)} against city health. ${plane.kind === 'StealthBomber' ? 'Only a Stealth Fighter on guard can stop the strike.' : 'A Fighter on guard can intercept the strike.'}`)
      : state.kind === 'guard'
        ? (asleep ? `Waiting on guard: it intercepts enemy air strikes and wakes when an enemy is within ${range} tiles.`
          : heldNow ? `On guard: it intercepts enemy air strikes within ${guardRange(plane.kind)} tiles of this city${plane.kind === 'StealthFighter' ? ', Stealth Bombers included' : ', except a Stealth Bomber’s strike'}.`
            : `${noTarget} Stay on guard to intercept enemy air strikes${canRebase ? ', or rebase it' : ''}.`)
        : (asleep ? (unlimited ? 'Waiting: it wakes when an enemy is visible.' : `Waiting: it wakes when an enemy is within ${range} tiles.`) : heldNow ? 'Holding this turn.' : `${noTarget} Wait for a target, ${canRebase ? 'rebase it, ' : ''}or skip this turn.`);
  const holdLabel = asleep ? 'Wake' : fighter ? 'Stay on guard' : 'Wait for target';
  // Hold (F) and Skip (Space) end in the same order when a target is in reach, so that card shows only the one that names the aircraft's job.
  const showHold = asleep || (unanswered && (!ready || fighter)) || (answered && fighter);
  const showSkip = (unanswered && !(ready && fighter)) || (answered && !fighter);
  // The status line, from the refused order itself when one will not resolve; an aircraft that still needs an answer says so.
  const refused = orders.find((o, i) => airOrderPlane(o) === plane.id && errors.some((e) => e.index === i));
  const refusedText = refused?.type === 'Rebase' ? `Rebasing to ${view.cities.find((c) => c.id === refused.to)?.name ?? 'another city'}`
    : refused ? describeOrder(refused, view).replace(/^[^:]*: /, '').replace(/^./, (c) => c.toUpperCase()) : '';
  const headline = airHeadline(plane, city, state, view, orders);
  const status = observerActive
    ? (fighter ? `Based in ${city.name} · guards ${guardRange(plane.kind)} tiles` : `Based in ${city.name}`)
    : why.length ? `${refusedText} · won’t resolve`
    : unanswered && healedToFull(held, plane) ? 'Healed to full · needs orders'
    : state.kind === 'guard' && unanswered ? `Needs orders · on guard over ${guardRange(plane.kind)} tiles around ${city.name}`
    : state.kind === 'idle' && unanswered ? `Needs orders · ${state.peaceful.length ? headline : unlimited ? 'no visible targets' : `no targets within ${range} tiles`}`
    : headline;
  const stats = unitStatsFor(faction ?? 'India', plane.kind);
  const spend = pendingSpend(view, orders, errors);
  const beforeUpgrade = spend.available({ type: 'UpgradeAircraft', plane: plane.id });
  // One row per line it can upgrade along (a Biplane: Fighter or Bomber, the player's choice). The new form's resource is a
  // supply it keeps using, not part of the price: the price is Gold, and a refusal says which need is short.
  const upgrades = state.kind === 'ordered' ? [] : (plane.upgrade_options ?? []).map((option) => {
    const need = unitNeed(option.to);
    const spare = need && need !== supply
      ? (view.supply?.find((s) => s.resource === need)?.spare ?? 0) + (spend.released.get(need) ?? 0) - (beforeUpgrade.supply.get(need) ?? 0) : 1;
    const blocker = beforeUpgrade.gold < option.cost ? `Not enough Gold: the upgrade costs ${option.cost} and ${goldOnHand(beforeUpgrade.gold, view)}.`
      : spare <= 0 ? `Needs 1 spare ${need} supply, and you have none.` : null;
    return { ...option, need, blocker, name: UNIT_NAME[option.to] };
  });
  if (peek) {
    if (observerActive) return <div className="phone-primary-actions" aria-label={`${name} actions`}><p className="hint">{status}</p></div>;
    if (shown) {
      const prompt = shown === 'strike' ? 'Tap a target on the map, or pull up for the list.'
        : shown === 'recon' ? 'Tap a tile to scout.'
        : 'Tap a city on the map, or pull up for the list.';
      return <div className="phone-primary-actions" aria-label={`${name} actions`}>
        <p className="hint warn phone-targeting" data-testid="phone-targeting">
          <span>{prompt}</span>
          <button type="button" className="link" onClick={() => setAir(null, null)}>Cancel</button>
        </p>
      </div>;
    }
    const promoteLead = !view.finished && !!plane.promotion_choices && !pendingPromote;
    const strikePrimary = !promoteLead && state.kind !== 'ordered' && inReach > 0 && unanswered && plane.id === firstAsking && shown !== 'rebase';
    const healIsPrimary = !promoteLead && healPrimary;
    const holdPrimary = !promoteLead && unanswered && inReach === 0 && plane.id === firstAsking && !shown && !healPrimary;
    const buttons: { key: string; primary: boolean; el: () => ReactNode }[] = [
      ...(promoteLead ? [{
        key: 'promote', primary: true,
        el: () => <button key="promote" className="btn primary" data-primary-action disabled={view.finished}
          onClick={() => useGame.getState().set({ promotionModalOpen: true, mode: 'normal' })}>Promote</button>,
      }] : []),
      ...(state.kind !== 'ordered' && inReach > 0 ? [{
        key: 'strike', primary: strikePrimary,
        el: () => <button key="strike" className={`btn${strikePrimary ? ' primary' : ''}`} data-primary-action={strikePrimary || undefined}
          disabled={view.finished} aria-expanded={false} onClick={() => setAir(plane.id, 'strike')}>Strike…</button>,
      }] : []),
      ...(state.kind !== 'ordered' && !reconWhy ? [{
        key: 'recon', primary: false,
        el: () => <button key="recon" className="btn" disabled={view.finished} aria-expanded={false}
          onClick={() => setAir(plane.id, 'recon')}>Recon…</button>,
      }] : []),
      ...(healOffered ? [{
        key: 'heal', primary: healIsPrimary,
        el: () => <button key="heal" className={`btn${healIsPrimary ? ' primary' : ''}`} data-primary-action={healIsPrimary || undefined}
          disabled={view.finished} aria-pressed={healing} onClick={() => healAir(plane.id)}>Heal</button>,
      }] : []),
      ...(showHold ? [{
        key: 'hold', primary: holdPrimary,
        el: () => <button key="hold" className={`btn${holdPrimary ? ' primary' : ''}`} data-primary-action={holdPrimary || undefined}
          disabled={view.finished} aria-pressed={answered}
          onClick={() => asleep || (unanswered && !ready) ? sleepAir(plane.id) : holdAir(plane.id)}>{holdLabel}</button>,
      }] : []),
      ...(state.kind !== 'ordered' && canRebase ? [{
        key: 'rebase', primary: false,
        el: () => <button key="rebase" className="btn" disabled={view.finished} aria-expanded={false}
          onClick={() => setAir(plane.id, 'rebase')}>Rebase…</button>,
      }] : []),
      ...(showSkip ? [{
        key: 'skip', primary: false,
        el: () => <button key="skip" className="btn" disabled={view.finished} aria-pressed={answered}
          onClick={() => holdAir(plane.id)}>Skip this turn</button>,
      }] : []),
    ];
    const leadIdx = buttons.findIndex((b) => b.primary);
    const orderedButtons = leadIdx > 0 ? [buttons[leadIdx]!, ...buttons.filter((_, i) => i !== leadIdx)] : buttons;
    const hasOrderOrRefusal = state.kind === 'ordered' || !!refused;
    return <div className="phone-primary-actions" aria-label={`${name} actions`} data-count={orderedButtons.length} data-lead={leadIdx >= 0 ? buttons[leadIdx]!.key : undefined}>
      {hasOrderOrRefusal ? (
        <p className={`hint phone-order-status${why.length ? ' warn' : ''}`} data-testid="phone-order-status">
          <span>{why.length > 0 ? `${status} — ${why[0]}` : status}</span>
          <button type="button" className="link" disabled={view.finished} onClick={() => cancel(plane.id)}>Cancel order</button>
        </p>
      ) : (
        <p className="hint phone-air-status" data-testid="phone-air-status">{status}</p>
      )}
      {plane.unsupplied && <p className="hint warn phone-action-why" data-testid="unit-unsupplied">No {plane.unsupplied} supply: {UNSUPPLIED_STRENGTH_PERCENT}% weaker.</p>}
      {orderedButtons.map((b) => b.el())}
    </div>;
  }
  return <section aria-label="Aircraft unit card" data-testid="air-wing" className="panel unit-panel refined-unit-panel paper-grain" style={{ ['--pc' as string]: playerInk(plane.owner) }}
    data-selected-plane={planeId} data-plane={plane.id} data-air-state={state.kind}>
    <div className="up-head">
      <UnitBadge unit={{ kind: plane.kind, owner: plane.owner, military: true }} faction={faction} />
      <div className="up-title">
        <div className="up-kind-row"><div className="up-kind" title={name}>{name}</div><PromotionLine unit={plane} faction={faction} inline /></div>
        <div className="up-owner"><PlayerBadge id={plane.owner} /> {ownerName(view, plane.owner)} · Air · {city.name}</div>
        {(planeName || canRename) && <VeteranNameRow unitId={plane.id} name={planeName} canRename={canRename} />}
        {(plane.promotions?.length ?? 0) > 0 && <div className="up-perks" data-testid="air-veteran-perks">
          {plane.promotions!.map((perk) => <Tip key={perk} as="span" className="up-perk-pill" content={`${perkName(perk)}: ${perkSummary(perk)}. Kept when it upgrades.`}>
            <Star size={9} /> {perkName(perk)}
          </Tip>)}
        </div>}
        {!observerActive && recordLine(plane.record) && <p className="up-record" data-testid="air-battle-record">
          <Tip as="span" content={planeName ? 'Strikes and interceptions it has fought, and the enemy units it destroyed.' : "An aircraft's third promotion gives it a name."}><RecordTally record={plane.record} /></Tip>
        </p>}
      </div>
      <div className={`up-status ${!observerActive && why.length ? 'bad' : !observerActive && state.kind === 'ordered' ? 'pending' : !observerActive && unanswered ? '' : 'standing'}`}>{status}</div>
      {!observerActive && why.length > 0 && <p className="up-status-why" data-testid="unit-order-error">{why[0]}</p>}
      {plane.unsupplied && <p className="up-status-why up-unsupplied" data-testid="unit-unsupplied"><Icon name="ui-alert" size={12} className="ui-mark" /> No {plane.unsupplied} supply: strikes and interceptions are {UNSUPPLIED_STRENGTH_PERCENT}% weaker.</p>}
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
        <Tip content={`Air strike strength ${stats.ranged}${fighter ? ', with no city bonus' : `, +${siegeBonusOf(plane.kind)} against city health`}. The target can't hit back.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="unit-spearman" tone="neutral" size={22} />Strength</span>
          <b>{stats.ranged}</b>
        </Tip>
        <Tip content={`Aircraft based in ${city.name}: ${hangar} of ${hangarCap} hangar slots used.`} className="up-stat">
          <span className="lbl"><RingMedallion icon="unit-bomber" tone="neutral" size={22} />Hangar</span>
          <b>{hangar}/{hangarCap}</b>
        </Tip>
        {supply && <Tip content={`Uses 1 ${supply} supply while based.`} className="up-stat up-stat-wide">
          <span className="lbl"><RingMedallion icon={`resource-${supply.toLowerCase()}`} tone="neutral" size={22} />Supply</span>
          <b><Amounts text={needText(supply)} /></b>
        </Tip>}
      </div>
      {!observerActive && !healing && plane.hp < 100 && heal > 0 && restingHeal && <div data-testid="air-heal-hint"><Tip as="div" className="hint" content={<BreakdownTable b={restingHeal} title="Resting healing" unit="health" />}>
        Heals {Math.min(heal, 100 - plane.hp)} health a turn while it rests in its hangar (no strike, scout or rebase).
      </Tip></div>}
      {!observerActive && <div className="actions">
        {plane.promotion_choices && !view.finished && <VeteranPromotionPicker unit={plane} pending={pendingPromote} air />}
        {state.kind !== 'ordered' && inReach > 0 && <Action label="Strike…" hotkey="S" keyShortcuts="S" primary={unanswered && plane.id === firstAsking && shown !== 'rebase'} expanded={shown === 'strike'} disabled={view.finished}
          onClick={() => (shown === 'strike' ? setAir(null, null) : setAir(plane.id, 'strike'))}
          tip={`${unlimited ? 'Choose a visible enemy from the list or map.' : `Pick a target within ${range} tiles, on the list or on the map.`} The target can't hit back.${fighter ? ' A Fighter that strikes does not intercept this turn.' : ''}`} />}
        {state.kind !== 'ordered' && <Action label="Recon…" icon="unit-scout" hotkey="A" keyShortcuts="A" expanded={shown === 'recon'} disabled={!!reconWhy}
          reason={reconWhy ?? undefined}
          onClick={() => (shown === 'recon' ? setAir(null, null) : setAir(plane.id, 'recon'))}
          tip={unlimited ? 'Scout any tile on the map to reveal its surroundings next turn.' : `Scout a tile within ${range} tiles to reveal its surroundings next turn.`} />}
        {upgrades.length > 0 && <section className="unit-improve" aria-label="Improve unit">
          <h3><Star size={10} /> Improve <span /></h3>
          {upgrades.length > 1 && <p className="act-reason improve-reason">Choose one: Fighter or Bomber. The upgrade cannot be undone.</p>}
          {upgrades.map((u) => <div key={u.via}>
            <ImproveRow label={`Upgrade to ${u.name}`} effect={upgradeEffect(u.to)} icon="ui-trend-up" cost={u.cost} resource={u.need ?? undefined}
              primary={false} active={false} blocked={view.finished || !!u.blocker} reasonId={u.blocker ? `upgrade-why-${plane.id}-${u.via}` : undefined}
              onClick={() => order({ type: 'UpgradeAircraft', plane: plane.id, ...(upgrades.length > 1 ? { to: u.via } : {}) })}
              tip={<>{u.need && <p>A {u.name} uses 1 {u.need} supply while it exists.</p>}<p>Treasury: <Amounts text={`${beforeUpgrade.gold} Gold → ${beforeUpgrade.gold - u.cost} Gold`} />.</p></>} />
            {u.blocker && <p className="act-reason improve-reason" id={`upgrade-why-${plane.id}-${u.via}`}>{u.blocker}</p>}
          </div>)}
        </section>}
        <div className="unit-orders">
          {(showHold || showSkip || healOffered) && <div className={`act-pair${healOffered ? ' has-heal' : ''}${showHold ? '' : ' no-hold'}`}>
            {showHold && <Action label={holdLabel} icon={fighter && !asleep ? 'fortify' : 'mark-sleep'} hotkey="F" keyShortcuts="F" disabled={view.finished}
              primary={unanswered && inReach === 0 && plane.id === firstAsking && !shown && !healPrimary} active={answered}
              onClick={() => asleep || (unanswered && !ready) ? sleepAir(plane.id) : holdAir(plane.id)}
              tip={asleep ? 'Ask for orders again now.' : fighter ? `Stay on guard: it intercepts enemy air strikes within ${guardRange(plane.kind)} tiles of this city, and wakes when an enemy comes within ${range} tiles.` : unlimited ? 'Wait: it stops asking each turn and wakes when an enemy is visible.' : `Wait: it stops asking each turn and wakes when an enemy is within ${range} tiles.`} />}
            {healOffered && <Action label="Heal" icon="mark-heal" hotkey="H" keyShortcuts="H" disabled={view.finished} primary={healPrimary} active={healing}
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
            onClick={() => (shown === 'rebase' ? setAir(null, null) : setAir(plane.id, 'rebase'))}
            tip="Move it to another city of yours with a free hangar slot." />}
          <div className="unit-dismiss">
            <Action label="Disband" onClick={disbandSelected} danger quiet disabled={view.finished} keyShortcuts="Shift+X"
              active={state.kind === 'ordered' && state.order.type === 'DisbandUnit'}
              tip={`Remove this aircraft permanently at turn end. Frees a hangar slot${supply ? ` and any ${supply} supply it uses` : ''}.`} />
            {(state.kind === 'ordered' || refused) && <Action label="Cancel order" onClick={() => cancel(plane.id)} quiet tip="Clear this aircraft's order." />}
          </div>
        </div>
      </div>}
      {shown === 'strike' && client && <ul ref={revealPicker} className="air-targets" aria-label={unlimited ? `${name} targets on the map` : `${name} targets within ${range} tiles`}>
        {(() => {
          // The badge shows the real relation (an ally reads Alliance), apart from whether a strike needs a declaration first.
          const targets = strikeTargets(reach.hostile, reach.peaceful, (at) => client.forecast(view.me, plane.id, at, 'Ranged', pendingPromote ? [{ unit: plane.id, perk: pendingPromote.perk }] : undefined))
            .map((t) => ({ ...t, relation: t.peace ? relationKindOf(view, t.spot.owner) ?? 'Peace' : 'War' as const }));
          return targets.length === 0
            ? <li className="hint">{noTargetReason(view, city, plane.kind, orders)}</li>
            : targets.map((t) => <li key={`${t.at.q},${t.at.r}`}>
              <button className={`air-target ${t.peace ? 'at-peace' : 'at-war'}${air.hover && hexEq(air.hover, t.at) ? ' lit' : ''}`} data-relation={t.relation} onPointerEnter={() => ring(t.at)} onPointerLeave={() => ring(null)} onFocus={() => ring(t.at)} onBlur={() => ring(null)}
                onClick={() => (t.peace ? promptWar(t.spot.team, plane.id, t.at, true, true) : order({ type: 'AirStrike', plane: plane.id, target: t.at }))}>
                <b>{t.name}</b>
                <span className="muted air-where">{distance(t.at, city.pos)} tiles {bearing(city.pos, t.at)}</span>
                <span className="air-forecast">{t.peace ? <RelationBadge kind={t.relation === 'Alliance' ? 'Alliance' : 'Peace'} quiet />
                  : <RelationBadge kind="War" text={t.forecast ? 'War' : 'War declared'} quiet />}
                  <span className="air-sep" aria-hidden="true">·</span>
                  {t.peace ? 'Declare War and strike'
                  : !t.forecast ? 'The strike happens once the war begins'
                  : t.forecast.air_defence ? <>Air Defence stops the strike: your {name} loses <Amounts text={`${t.forecast.air_defence.expected_damage_to_attacker} health`} />{t.forecast.air_defence.loss_chance > 0 ? ' and is destroyed' : ''} · its strength {t.forecast.air_defence.interceptor_strength} against your {t.forecast.air_defence.striker_strength}</>
                  : <><Amounts text={strikeOutcome(t.forecast, view.cities.some((c) => hexEq(c.pos, t.at)))} />{t.forecast.win_chance < 100 && t.forecast.city_hp_percent != null ? ` · ${name}s deal ${t.forecast.city_hp_percent}% damage to city health` : ''}</>}</span>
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
