import { ownerName as ownerNameOf } from '../barbarians';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Faction, Hex, PlayerView, UnitKind, UnitView } from '../types';
import { attacksInMelee, itemName, RULES, unitClass } from '../data';
import { distance, hexEq } from '../hex';
import { isCalmRouteNote } from '../path';
import { BreakdownTable } from './bits';
import { GOAL_CITY_ICON, goalCityCaptureLine, goalCityCaptures } from '../goalCities';
import { RingMedallion } from './ringMedallion';
import { VpSeal } from './vpParts';
import { captureHoldLine } from '../holdSources';
import { playerColor } from '../theme';
import { useGame } from '../store';
import { CITY_HEAL, siegeTier, outriderBlocks } from '../combat';
import { WALLS_STONE } from '../map/siegeMark';
import { assaultShareLines, bombardText, compassFrom, spillLine, cityEntryWarning, garrisonHeadline, homecoming, homecomingLine, wallsLine } from './forecastWarnings';
import { usePlacedCard, type CardAnchor } from './usePlacedCard';
import { forecastEraHeadline, outclasses, unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';
import { RankMark } from './RankMark';
import { captureUpkeepForecast } from './cityUpkeepForecast';
import { Amounts } from './Amounts';
import { assaultText, capturedNow, capturePointFor, combinedSummary, forecastModel, healthSplit, killHeals, laterAttackText, laterAttackTitle, tradeMark, type PartnerForecast } from '../forecastModel';

// The forecast's words and numbers live in the shared pure module (forecastModel.ts), which the phone's forecast strip
// also reads; these names stay importable from here.
export { assaultText, combinedSummary, forecastHeadline, forecastModel, forecastTargetName, killHeals, laterAttackText, laterAttackTitle, tradeMark, winAction } from '../forecastModel';
export type { ForecastHeadline, PartnerForecast } from '../forecastModel';

/** "If it destroys the Archer, your Horseman moves into its tile": the tile it advances into, with the risk word (p881 horseman). */
export function AftermathLine({ m }: { m: ReturnType<typeof forecastModel> }) {
  const a = m.aftermath;
  if (!a) return null;
  return (
    <div className={`forecast-shield forecast-aftermath${a.severe ? ' severe' : ''}`} data-testid="forecast-aftermath" data-risk={a.risk} role={a.severe ? 'alert' : undefined}>
      {a.line}
    </div>
  );
}


/**
 * The whole fight at a city in one place (user, 2026-10-19, T187 Lugano): the city, the garrison under it, whether it is
 * captured this turn and what your unit is left with. Every number is core's (`CityAssaultForecast`), pooled with the
 * attacks you have queued on the same city.
 */
function AssaultBlock({ m, view, unit, home }: { m: ReturnType<typeof forecastModel>; view: PlayerView; unit: UnitView; home: boolean }) {
  const t = assaultText(m, view, home);
  if (!t) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  // Always shown: nothing in a hover card can be clicked (pointer-events: none), so the list is kept short instead (#2114 review).
  const shares = assaultShareLines(m.assault!, m.city!.name, (x) => shareLabel(view, x, unit.id, m.city!.pos), (k) => itemName({ kind: 'Unit', unit: k }, faction), unit.id);
  return (
    <div className="forecast-assault" data-testid="forecast-assault" data-capture={m.assault!.capture_chance} data-attacks={m.assault!.attacks}>
      <div className="forecast-assault-title">{t.title}</div>
      {t.rows.map((r) => (
        <div key={r.key} className={`forecast-assault-row ${r.key}`} data-testid={`forecast-assault-${r.key}`}>
          <span className="forecast-assault-name">{r.label}</span>
          <span className="forecast-assault-hp"><span className="fside-hp-word">Health</span> {r.hp} → <b>{r.after}</b>{r.note ? <em className={r.key === 'city' ? 'carry' : undefined} data-testid={r.key === 'city' ? 'forecast-assault-carried' : undefined}> {r.note}</em> : null}</span>
        </div>
      ))}
      {shares.length > 0 && <div className="forecast-assault-shares" data-testid="forecast-assault-shares">
        <b className="forecast-assault-name">Each attack</b>
        <ul>{shares.map((line, i) => <li key={i} className={line.startsWith('Not needed') ? 'idle' : undefined}>{line}</li>)}</ul>
      </div>}
      <div className={`forecast-assault-capture ${t.captureTone}`} data-testid="forecast-assault-capture">{t.capture}</div>
    </div>
  );
}

/**
 * Names one pooled attack (#2114 review): the selected unit is "This Spearman"; the others by where they come from, an
 * aircraft by its hangar's city ("Bomber from Kyoto"), a unit by its side of the city ("Archer from the north-west").
 */
export function shareLabel(view: PlayerView, x: { unit: number; kind: UnitKind; air?: boolean }, selected: number, cityPos: Hex): string {
  const name = itemName({ kind: 'Unit', unit: x.kind }, view.players.find((p) => p.id === view.me)?.faction);
  if (x.unit === selected) return `This ${name}`;
  if (x.air) {
    const home = view.aircraft?.find((a) => a.id === x.unit)?.city;
    const city = home === undefined ? undefined : view.cities.find((c) => c.id === home);
    return city ? `${name} from ${city.name}` : name;
  }
  const u = view.units.find((v) => v.id === x.unit);
  return u && !hexEq(u.pos, cityPos) ? `${name} from the ${compassFrom(cityPos, u.pos)}` : name;
}


function CombinedBlock({ combined, hideTitle }: { combined: CombinedUnitForecast; hideTitle?: boolean }) {
  const s = combinedSummary(combined);
  return (
    <div className="forecast-assault forecast-combined" data-testid="forecast-combined" data-attacks={s.totalCount} data-killed={combined.killed ? '1' : '0'}>
      {!hideTitle && (
        <div className="forecast-assault-title">
          {s.title} · <span className="fside-hp-word">Health</span> {combined.defender_hp} → <b>{combined.hp_after}</b>
        </div>
      )}
      {s.rows.map((r) => (
        <div key={r.key} className={`forecast-assault-row ${r.key}`} data-testid={`forecast-combined-${r.key}`}>
          <span className="forecast-assault-name">{r.label}</span>
          <span className="forecast-assault-hp"><b>{r.detail}</b>{r.note ? <em className="carry"> {r.note}</em> : null}</span>
        </div>
      ))}
      <div className={`forecast-assault-capture ${s.tone}`} data-testid="forecast-combined-outcome">{s.outcome}</div>
    </div>
  );
}

/** Standalone combined forecast card when hovering/inspecting a target with 2+ queued attacks and no unit selected. */
export function CombinedForecastCard({
  combined,
  anchor,
  view,
}: {
  combined: CombinedUnitForecast;
  anchor?: CardAnchor;
  view: PlayerView;
}) {
  const placed = usePlacedCard<HTMLDivElement>(anchor);
  const s = combinedSummary(combined);
  const defFaction = view.players.find((p) => p.id === combined.defender_owner)?.faction;
  const defName = itemName({ kind: 'Unit', unit: combined.defender_kind }, defFaction);
  const ownerName = ownerNameOf(view, combined.defender_owner);
  return (
    <div className="forecast forecast-combined-card" ref={placed.ref} style={placed.style} data-testid="forecast-combined-card" data-verdict={combined.killed ? 'win' : 'even'}>
      <div className={`forecast-head ${s.tone}`}>
        <span className="forecast-kind">{s.title}</span>
        <div className="forecast-verdict" data-testid="forecast-combined-headline">{combined.killed ? `${defName} destroyed` : `${defName} survives`}</div>
        <div className={`forecast-outcome ${s.tone}`} data-testid="forecast-combined-hp">
          {ownerName} {defName}: health {combined.defender_hp} → {combined.hp_after}
        </div>
      </div>
      <CombinedBlock combined={combined} hideTitle />
      <div className="forecast-foot forecast-note">Simultaneous turn: rival moves, fire, or healing can still change the result.</div>
    </div>
  );
}

/** The kill chance assumes a fortified defender stays fortified: say so, and what happens if it loses the bonus. */
export function FortifyLine({ m }: { m: ReturnType<typeof forecastModel> }) {
  const fortify = m.fortify;
  if (!fortify) return null;
  const fires = fortify.shoots && fortify.win !== m.win;
  return (
    <div className="forecast-shield forecast-fortify" data-testid="forecast-fortify">
      This assumes the {m.defName} stays fortified (+{fortify.bonus} strength).
      {fires && (fortify.win >= 100 ? ` If it fires first, it loses that bonus, and then you destroy it.` : ` If it fires first, it loses that bonus.`)}
    </div>
  );
}


/** Civ-style combat preview shown when hovering an enemy with a military unit selected. */
export function ForecastCard({
  forecast: f,
  anchor,
  ranged,
  view,
  unit,
  target,
  routeWarning,
  bowNote,
  shot,
  touch,
  assault,
  combined,
  partners,
  reachTurns,
  doomed,
}: {
  forecast: BattleForecast;
  anchor?: CardAnchor;
  ranged: boolean;
  view: PlayerView;
  unit: UnitView;
  target: Hex;
  /** The previewed route may halt before the attack (path.ts:routeRiskText). */
  routeWarning?: string;
  /** Why a unit that could also shoot (the Keshig) has no shot at this target: said beside the charge, never silently. */
  bowNote?: string;
  /** A unit that can also shoot this target (the Keshig): the card is the charge, with the shot as one line under its head. */
  shot?: BattleForecast;
  /** Last input was touch: key hints name the button and a tap, never a keyboard key or a click. */
  touch?: boolean;
  /** The whole fight at an enemy city with your other queued attacks on it (core `forecast_city_assault`). */
  assault?: CityAssaultForecast | null;
  /** Wave-based combined forecast against a visible hostile field unit when 2+ attacks/city fire target it. */
  combined?: CombinedUnitForecast | null;
  /** Your other units queued to attack the same tile in melee, with their forecasts: the shared counterattack is then exact. */
  partners?: readonly PartnerForecast[] | null;
  /** Turn the melee route reaches the target (1 = this turn). Later: the card says there is no attack this turn and shows no numbers. */
  reachTurns?: number;
  /** Walled-city fire destroys the unit before anyone moves (cityFire.ts): a later attack is never promised. */
  doomed?: boolean;
}) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const placed = usePlacedCard<HTMLDivElement>(anchor);
  if (f.bombard) return <BombardCard f={f} view={view} unit={unit} target={target} placed={placed} />;
  const m = forecastModel(f, ranged, view, unit, target, orders, assault, partners, combined);
  const shotM = shot ? forecastModel(shot, true, view, unit, target, orders) : null;
  const { city, fire, strike } = m;
  const split = healthSplit(f, m);
  // The general rule line, only when the card cannot draw the exact heal (a shared or uncertain kill). It is a payoff, so never a fine-print note (#2113 review).
  const spartaKill = killHeals(view, unit, m) && !m.ownHealTo;
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const defFaction = view.players.find((p) => p.id === m.defOwner)?.faction;
  // A strike Air Defence stops never reaches the Walls: no Walls line, so no "This hit breaks them".
  const walls = city && !f.air_defence ? wallsLine(f, city.name, m.unitLabel, siegeTier(view.research.known), m.dealt) : null;
  const outriderEscapes = !ranged && !!m.defUnit
    && outriderBlocks(unit.kind as UnitKind, m.defUnit.kind as UnitKind, distance(unit.pos, target));
  const shotAlt = shot && shotM && <div className="forecast-alt" data-testid="forecast-shot-alt">
    {/* The other order for the same target, in one line: one order a turn, so the player picks (pillar 5: nothing chosen silently). */}
    <div className="forecast-alt-head"><b>Or shoot instead</b> <span className="forecast-key">{touch ? 'Ranged Attack, then tap' : 'R, then click'}</span></div>
    <div className="forecast-alt-line">
      Strength <b className="num">{shot.attacker_strength.total}</b> vs <b className="num">{shot.defender_strength.total}</b> · <span className={`forecast-alt-title ${shotM.tone}`}>{shotM.headline.title}.</span>{' '}
      <span className={`forecast-outcome ${shotM.headline.tradeTone}`}>{tradeMark(shotM.headline.tradeTone)}{shotM.headline.detail}</span>
    </div>
    {city && <div className="forecast-alt-note">A shot can't take a city.</div>}
  </div>;
  if (!ranged && reachTurns && reachTurns > 1) {
    return (
      <div className="forecast" ref={placed.ref} style={placed.style} data-verdict="later">
        <div className="forecast-head even">
          <span className="forecast-kind">Attack</span>
          <div className="forecast-verdict" data-testid="forecast-headline">{laterAttackTitle(!!shotAlt)}</div>
          {!doomed && <div className="forecast-outcome" data-testid="forecast-outcome">{laterAttackText(m.unitLabel, m.city ? m.city.name : `the enemy ${m.defName}`, reachTurns)}</div>}
        </div>
        {shotAlt}
        {routeWarning && <div className={isCalmRouteNote(routeWarning) ? 'forecast-shield route-note' : 'forecast-risk bad'} role={isCalmRouteNote(routeWarning) ? undefined : 'alert'} data-testid="route-warning">{routeWarning}</div>}
      </div>
    );
  }
  return (
    <div className="forecast" ref={placed.ref} style={placed.style} data-verdict={m.verdict}>
      <div className={`forecast-head ${m.tone}`}>
        <span className="forecast-kind">{ranged ? 'Ranged strike' : shot ? <>Charge <span className="forecast-key">{touch ? 'Tap twice' : 'Right-click'}</span></> : 'Attack'}</span>
        <div className="forecast-verdict" data-testid="forecast-headline">{m.headline.title}</div>
        <div className={`forecast-outcome ${m.headline.tradeTone}`} data-testid="forecast-outcome">{tradeMark(m.headline.tradeTone)}{m.headline.detail}</div>
      </div>
      {shotAlt}
      {city && capturePointFor(view, city, unit.owner) && !ranged &&
        // The point a capture scores leads the card, in gilt under the header: it can decide the attack (8.9.23 review: it sat in the grey footnotes).
        <div className="forecast-vp" data-testid="forecast-capital-vp"><VpSeal vp={1} className="inline" /><span>+1 VP while you hold {city.name}</span></div>}
      {city && !ranged && !(faction === 'Celts' && city.founder !== unit.owner) && goalCityCaptures(view, city.id, unit.owner).map(({ g, vp }) =>
        // A goal city's points go with a capture (Rome's Colonia, Egypt's tomb), the same gilt line as the capital's.
        <div key={g.kind} className="forecast-vp" data-testid={`forecast-goal-${g.kind}`}><RingMedallion icon={GOAL_CITY_ICON[g.kind]} tone="gilt" size={22} /><span>{goalCityCaptureLine(view, g, vp)}</span></div>)}
      {city && !ranged && attacksInMelee(unit.kind) && <CaptureHold view={view} city={city} />}
      {city && homecomingLine(city, unit, ranged, capturedNow(m)) && <div className="forecast-vp" data-testid="forecast-homecoming">{homecomingLine(city, unit, ranged, capturedNow(m))}</div>}
      {city && !ranged && attacksInMelee(unit.kind) && city.owner !== unit.owner && !(faction === 'Celts' && city.founder !== unit.owner) && captureUpkeepForecast(view) && <div className="forecast-risk" data-testid="capture-city-upkeep"><Amounts text={captureUpkeepForecast(view)!} /></div>}
      {outriderEscapes && <div className="forecast-risk forecast-outrider" data-testid="forecast-outrider">If the {m.defName} moves this turn, it gets away.</div>}
      {m.aftermath?.severe && <AftermathLine m={m} />}
      {m.defUnit?.military && outclasses(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, faction, f.defender_strength.total, f.attacker_strength.total) && (
        // A newer, stronger unit leads the card (user, 2026-10-11: he attacked a Phalangite with a Hoplite without noticing).
        <div className="forecast-era bad" data-testid="forecast-era">
          {forecastEraHeadline(m.defUnit.kind as UnitKind, defFaction, unit.kind as UnitKind, f.defender_strength.total, f.attacker_strength.total)}
        </div>
      )}
      <div className="forecast-sides">
        <Side
          name={m.unitLabel}
          level={unit.level}
          faction={faction}
          owner="You"
          era={unit.military ? unitEra(unit.kind as UnitKind) : undefined}
          color={playerColor(unit.owner)}
          strength={f.attacker_strength.total}
          hp={f.attacker_hp}
          max={100}
          after={m.hpAfter}
          healTo={m.ownHealTo || undefined}
          fire={split?.fire}
          attack={split?.attack}
          lost={m.headline.kind === 'loss'}
        />
        <div className="forecast-vs">vs</div>
        <Side
          name={m.defName}
          level={m.defUnit?.level}
          faction={defFaction}
          owner={m.ownerName}
          era={m.defUnit?.military ? unitEra(m.defUnit.kind as UnitKind) : undefined}
          color={playerColor(m.defOwner)}
          strength={f.defender_strength.total}
          hp={f.defender_hp}
          max={m.defMax}
          after={m.defAfter}
          healTo={m.spartaHeal ? m.defAfter + m.spartaHeal : undefined}
          deltaText={m.combinedDefDelta}
          omitEndingHealth={m.interceptedWithCombined}
          walls={city && !(m.defUnit && m.defUnit.military) && f.walls && (f.walls.max_hp ?? 0) > 0
            ? { hp: f.walls.hp ?? 0, max: f.walls.max_hp ?? 0, loss: m.wallsLoss } : undefined}
          right
        />
      </div>
      {m.aftermath && !m.aftermath.severe && <AftermathLine m={m} />}
      {city && m.assault && <AssaultBlock m={m} view={view} unit={unit} home={homecoming(city, unit, ranged)} />}
      {!city && combined && <CombinedBlock combined={combined} />}
      {m.lockWarning && <div className="forecast-risk bad" role="alert" data-testid="forecast-occupation-lock">{m.lockWarning}</div>}
      {m.rebelWarning && <div className="forecast-risk bad" role="alert" data-testid="forecast-last-city">{m.rebelWarning}</div>}
      {city && !m.assault && f.garrison && <div className="forecast-shield" data-testid="forecast-garrison">{garrisonHeadline(f, view, city.name, ranged, unitClass(unit.kind as UnitKind) === 'Air')}</div>}
      {city && f.spill && <div className={f.spill.destroys ? 'forecast-risk bad' : 'forecast-shield'} data-testid="forecast-spill">{spillLine(f.spill, city.name)}</div>}
      {city && walls && <div className={`forecast-shield forecast-walls${walls.tone === 'good' ? ' good' : ''}`} data-testid="forecast-walls">{walls.text}</div>}
      {city && city.hp > 0 && city.hp < city.max_hp && m.dealt > 0 && <div className="forecast-foot forecast-note" data-testid="forecast-city-heal">Damaging {city.name} stops its +{CITY_HEAL} health end-of-turn heal this turn.</div>}
      {m.counterText && <div className="forecast-foot forecast-counter" data-testid="forecast-counter-split">{m.counterText}</div>}
      {/* The city's shot changes the outcome, so it is a red risk row up top, never a footnote. */}
      {fire && city && strike && <div className="forecast-risk bad forecast-city-fire" data-testid="forecast-city-fire" role="alert">
        City fire: {city.name} {f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first, −{fire.fire} health to your {m.unitLabel}{strike.deadly ? ', which destroys it' : ''}. <span className="forecast-included">Included in your unit’s health loss above.</span>
      </div>}
      {routeWarning && <div className={isCalmRouteNote(routeWarning) ? 'forecast-shield route-note' : 'forecast-risk bad'} role={isCalmRouteNote(routeWarning) ? undefined : 'alert'} data-testid="route-warning">{routeWarning}</div>}
      {bowNote && <div className="forecast-shield forecast-bow-note" data-testid="forecast-shot-why">{bowNote}</div>}
      {m.risk && <div className="forecast-risk bad" role="alert">{m.risk}</div>}
      <FortifyLine m={m} />
      <div className="forecast-bd">
        <BreakdownTable b={f.attacker_strength} title="Your strength" />
        <BreakdownTable b={f.defender_strength} title="Their strength" />
      </div>
      {city && f.sack_gold !== undefined && <div className="forecast-foot" data-testid="forecast-sack">Sack: +{f.sack_gold} Gold ({RULES.celtsSackGoldPerPopulation} per population)</div>}
      {fire && strike && <details className="forecast-foot forecast-strike"><summary>How city fire works</summary><span className="forecast-strike-math">It fires at the unit with the least health in range. {strike.details}{ranged ? '' : ' Your attack then fights at the reduced health.'}</span></details>}
      {strike && !fire && <div className="forecast-foot forecast-strike" data-testid="forecast-city-fire-elsewhere">
        {m.elsewhereText ?? strike.text} <details><summary>How city fire works</summary><span className="forecast-strike-math">{strike.details}</span></details>
      </div>}
      {city && !strike && m.quiet && <div className="forecast-foot" data-testid="forecast-no-city-fire">{city.name} cannot fire back: it has no standing Walls.</div>}
      {spartaKill && <div className="forecast-foot forecast-perk" data-testid="forecast-sparta-kill-heal">A kill heals up to 100 health, shared by your melee units that hit the target.</div>}
      {!ranged && <div className="forecast-foot forecast-note">Based on visible positions. Incoming units can change the defender and fight without terrain or fortify bonuses.</div>}
      {/* With the whole-fight block the card already says whether the city is captured; the capture rules fold away (they scroll open when wanted). */}
      {city && !m.assault && !f.spill?.destroys && <div className={`forecast-foot${ranged || !attacksInMelee(unit.kind) ? '' : ' forecast-note'}`}>{cityEntryWarning(unit, ranged)}</div>}
      {city && m.assault && <details className="forecast-foot forecast-strike forecast-note" data-testid="forecast-capture-rules"><summary>How capture works</summary><span className="forecast-strike-math">{cityEntryWarning(unit, ranged)}</span></details>}
      {!ranged && <div className="forecast-foot forecast-pursuit forecast-note">
        {outriderEscapes
          ? `If it rides away, your ${m.unitLabel} stops where it is and needs orders. If it stays, your ${m.unitLabel} attacks once.`
          : `One attack this turn, then your ${m.unitLabel} needs orders.`}
        {!city && m.defUnit && !outriderEscapes ? ` It targets the ${m.defName}, not its tile: if the ${m.defName} moves this turn, your ${m.unitLabel} pursues it and attacks where it stops, if it can reach it.` : ''}
      </div>}
    </div>
  );
}

/**
 * Phone and tablet: the forecast's headline where you confirm (playtest-6 H2): verdict, both HP
 * results (city fire included) and the odds, in a few lines above Confirm. The full card follows.
 */
export function ForecastSummary({ forecast: f, ranged, view, unit, target, assault, combined, partners, reachTurns, canShoot, doomed }: { forecast: BattleForecast; ranged: boolean; view: PlayerView; unit: UnitView; target: Hex; assault?: CityAssaultForecast | null; combined?: CombinedUnitForecast | null; partners?: readonly PartnerForecast[] | null; reachTurns?: number; canShoot?: boolean; doomed?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const bombard = bombardText(f, view.cities.find((c) => hexEq(c.pos, target))?.name ?? null, unitClass(unit.kind as UnitKind) === 'Air');
  if (bombard) {
    return (
      <div className="forecast-summary" data-testid="forecast-summary" data-verdict="bombard">
        <div className="forecast-summary-line"><b className="forecast-summary-verdict">{bombard.title}</b><span>{bombard.detail}</span></div>
        {bombard.note && <div className="forecast-summary-shield" data-testid="forecast-bombard-note">{bombard.note}</div>}
      </div>
    );
  }
  const m = forecastModel(f, ranged, view, unit, target, orders, assault, partners, combined);
  if (!ranged && reachTurns && reachTurns > 1) {
    return (
      <div className="forecast-summary" data-testid="forecast-summary" data-verdict="later">
        <div className="forecast-summary-line"><b className="forecast-summary-verdict even">{laterAttackTitle(!!canShoot)}</b></div>
        {!doomed && <div className="forecast-summary-line forecast-outcome">{laterAttackText(m.unitLabel, m.city ? m.city.name : `the enemy ${m.defName}`, reachTurns)}</div>}
      </div>
    );
  }
  // The general rule line, only when the card cannot draw the exact heal (a shared or uncertain kill). It is a payoff, so never a fine-print note (#2113 review).
  const spartaKill = killHeals(view, unit, m) && !m.ownHealTo;
  const combinedText = !m.city && combined ? combinedSummary(combined) : null;
  return (
    <div className="forecast-summary" data-testid="forecast-summary" data-verdict={m.verdict}>
      <div className="forecast-summary-line">
        <b className={`forecast-summary-verdict ${m.tone}`}>{m.headline.title}</b>
        <span>Your <RankMark level={unit.level ?? 0} faction={view.players.find((p) => p.id === unit.owner)?.faction} compact /> {m.unitLabel}: health <b>{f.attacker_hp} → {m.headline.kind === 'loss' ? 'lost' : m.ownHealTo ? `${m.hpAfter !== f.attacker_hp ? `${m.hpAfter} → ` : ''}${m.ownHealTo}` : m.hpAfter}</b></span>
        {!m.interceptedWithCombined && (
          <span><RankMark level={m.defUnit?.level ?? 0} faction={view.players.find((p) => p.id === m.defOwner)?.faction} compact />{m.defName}: health <b>{f.defender_hp} → {m.defAfter}{m.spartaHeal ? ` → ${m.defAfter + m.spartaHeal}` : ''}</b></span>
        )}
      </div>
      {/* This turn's cost to your unit, before the capture and occupation lines (UI review of #2114: it fell below the fold). */}
      {m.fire && m.city && <div className="forecast-summary-fire bad">City fire: {m.city.name} {f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first, −{m.fire.fire} health</div>}
      <div className={`forecast-summary-line forecast-outcome ${m.headline.tradeTone}`}>{tradeMark(m.headline.tradeTone)}{m.headline.detail}</div>
      {combined && combinedText && <div className={`forecast-summary-shield forecast-assault-capture ${combinedText.tone}`} data-testid="forecast-combined-summary">{combinedText.title}: health {combined.defender_hp} → <b>{combined.hp_after}</b> · {combinedText.outcome}</div>}
      {m.aftermath && <div className={`forecast-summary-shield forecast-aftermath${m.aftermath.severe ? ' severe' : ''}`} data-testid="forecast-aftermath" data-risk={m.aftermath.risk}>{m.aftermath.line}</div>}
      {m.fortify && <div className="forecast-summary-shield forecast-fortify" data-testid="forecast-fortify">This assumes the {m.defName} stays fortified (+{m.fortify.bonus} strength).</div>}
      {m.city && m.assault && <div className={`forecast-summary-shield forecast-assault-capture ${assaultText(m, view, homecoming(m.city, unit, ranged))!.captureTone}`} data-testid="forecast-assault">{assaultText(m, view, homecoming(m.city, unit, ranged))!.capture}</div>}
      {m.city && !ranged && attacksInMelee(unit.kind) && <CaptureHold view={view} city={m.city} />}
      {m.city && homecomingLine(m.city, unit, ranged, capturedNow(m)) && <div className="forecast-vp" data-testid="forecast-homecoming">{homecomingLine(m.city, unit, ranged, capturedNow(m))}</div>}
      {m.city && !ranged && attacksInMelee(unit.kind) && m.city.owner !== unit.owner && !(view.players.find((p) => p.id === unit.owner)?.faction === 'Celts' && m.city.founder !== unit.owner) && captureUpkeepForecast(view) && <div className="forecast-summary-shield" data-testid="capture-city-upkeep"><Amounts text={captureUpkeepForecast(view)!} /></div>}
      {m.lockWarning && <div className="forecast-summary-shield" data-testid="forecast-occupation-lock">{m.lockWarning}</div>}
      {m.rebelWarning && <div className="forecast-summary-shield" data-testid="forecast-last-city">{m.rebelWarning}</div>}
      {m.city && !m.assault && f.garrison && <div className="forecast-summary-shield">{garrisonHeadline(f, view, m.city.name, ranged, unitClass(unit.kind as UnitKind) === 'Air')}</div>}
      {/* The touch card has no room to spare: it names the walls only when Siege changes the fight; the numbers above already show the halving. */}
      {m.city && !f.air_defence && f.walls && f.walls.covered > 0 && <div className="forecast-summary-shield" data-testid="forecast-walls">{wallsLine(f, m.city.name, m.unitLabel, siegeTier(view.research.known))!.text}</div>}
      {m.counterText && <div className="forecast-summary-shield">{m.counterText}</div>}
      {spartaKill && <div className="forecast-summary-line" data-testid="forecast-sparta-kill-heal">A kill heals up to 100 health, shared by your melee units that hit the target.</div>}
    </div>
  );
}

/**
 * Rules 141: a hit on what has no defence left (a city at 0 health with nobody inside, or an empty barbarian camp).
 * No strengths to compare, so the card is the outcome alone: what is destroyed, and the one thing that can change it.
 */
function BombardCard({ f, view, unit, target, placed }: { f: BattleForecast; view: PlayerView; unit: UnitView; target: Hex; placed: ReturnType<typeof usePlacedCard<HTMLDivElement>> }) {
  const city = view.cities.find((c) => hexEq(c.pos, target));
  const t = bombardText(f, city?.name ?? null, unitClass(unit.kind as UnitKind) === 'Air')!;
  return (
    <div className="forecast forecast-bombard" ref={placed.ref} style={placed.style} data-verdict="bombard" data-testid="forecast-bombard">
      <div className="forecast-head good">
        <span className="forecast-kind">Ranged strike</span>
        <div className="forecast-verdict" data-testid="forecast-headline">{t.title}</div>
        <div className="forecast-outcome" data-testid="forecast-outcome">{t.detail}</div>
      </div>
      {t.note && <div className="forecast-shield" data-testid="forecast-bombard-note">{t.note}</div>}
    </div>
  );
}

function Side({
  name,
  level,
  faction,
  owner,
  color,
  strength,
  hp,
  max,
  after,
  deltaText,
  healTo,
  omitEndingHealth,
  fire,
  attack,
  right,
  lost,
  era,
  walls,
}: {
  name: string;
  level?: number;
  faction?: Faction;
  owner: string;
  color: string;
  strength: number;
  hp: number;
  max: number;
  after: number;
  /** Optional override for the health-loss delta label (e.g. "−58 combined"). */
  deltaText?: string;
  /** Sparta's kill heal: the health this side ends the turn on, after the fight's damage (#2113 review). */
  healTo?: number;
  /** When true (e.g. intercepted air strike with other queued attacks), show current health only and leave ending health to the conditional combined forecast. */
  omitEndingHealth?: boolean;
  /** The city's shot, when it is folded into this side's result. */
  fire?: number;
  attack?: number;
  right?: boolean;
  /** A lost fight: the side says "lost", never a health figure that reads as surviving (UI review, PR 157). */
  lost?: boolean;
  /** The unit's era (0-6): the same tab its miniature wears on the map. */
  era?: number;
  /** A walled city's Walls bar, which takes the hit before its health (rules 62). */
  walls?: { hp: number; max: number; loss: number };
}) {
  const shot = Math.min(fire ?? 0, hp);
  return (
    <div className={`fside ${right ? 'right' : ''}`}>
      <div className="fside-name" style={{ color }}>
        <RankMark level={level ?? 0} faction={faction} compact />{name}
      </div>
      <div className="fside-owner">{owner}{era !== undefined && <> <EraTab era={era} /></>}</div>
      <div className="fside-str">{right ? <><span className="fside-str-label">Strength</span>{strength}</> : <>{strength}<span className="fside-str-label">Strength</span></>}</div>
      {walls && <>
        {/* The Walls take the hit first, so their stone bar and before → after come above health (UI review, PR 212). */}
        <div className="hpbar fside-walls-bar">
          <div className="hp-after" style={{ width: `${((walls.hp - walls.loss) / walls.max) * 100}%`, background: WALLS_STONE }} />
          <div className="hp-lost" style={{ width: `${(walls.loss / walls.max) * 100}%` }} />
        </div>
        <div className="fside-hp" data-testid="forecast-defender-walls">
          <span className="fside-hp-word">Walls</span> {walls.hp} → <b>{walls.hp - walls.loss}</b>
        </div>
        {walls.loss > 0 && <div className="fside-lost fside-delta">−{walls.loss} Walls</div>}
      </>}
      <div className="hpbar">
        <div className="hp-after" style={{ width: `${(lost ? 0 : after / max) * 100}%` }} />
        <div className="hp-lost" style={{ width: `${((lost ? hp - shot : hp - after - shot) / max) * 100}%` }} />
        {shot > 0 && <div className="hp-lost hp-fire" style={{ width: `${(shot / max) * 100}%` }} />}
      </div>
      {/* Health in words, not colour alone (user, 2026-11-25: a new player read neither the bar colours nor "HP"). */}
      <div className="fside-hp" data-testid={right ? 'forecast-defender-hp' : 'forecast-attacker-hp'} data-after={omitEndingHealth ? undefined : after}>
        <span className="fside-hp-word">Health</span> {omitEndingHealth ? <b>{hp}</b> : <>{hp} → {lost ? <b className="fside-lost">lost</b> : healTo ? <>{after !== hp && <>{after} → </>}<b>{healTo}</b></> : <b>{after}</b>}</>}
      </div>
      {!omitEndingHealth && !lost && hp > after && <div className="fside-lost fside-delta">{deltaText ?? `−${hp - after} health`}</div>}
      {/* Only a real split: with no attack part the health line above already says it (UI review of #2114: "−27" three times). */}
      {fire !== undefined && !!attack && <div className="fside-split">−{fire} city fire, −{attack} attack</div>}
    </div>
  );
}

function CaptureHold({ view, city }: { view: PlayerView; city: PlayerView['cities'][number] }) {
  const line = captureHoldLine(view, city);
  return line && <div className="forecast-vp" data-testid="forecast-hold">{line}</div>;
}

