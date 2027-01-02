import { ownerName as ownerNameOf } from '../barbarians';
import { factionIfMet, unmetPlayer } from '../empires';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Faction, Hex, PlayerView, UnitKind, UnitView } from '../types';
import { attacksInMelee, itemName, unitClass } from '../data';
import { compassFrom, hexEq } from '../hex';
import { Amounts } from './Amounts';
import { BreakdownTable } from './bits';
import { RingMedallion } from './ringMedallion';
import { VpSeal } from './vpParts';
import { captureHoldLine } from '../holdSources';
import { playerInk } from '../theme';
import { useGame } from '../store';
import { acceptedOrders } from '../orders';
import { WALLS_STONE } from '../map/siegeMark';
import { teammateMayMeetDefence } from '../airWing';
import { knownFighterWarning } from '../knownFighters';
import { assaultShareLines, bombardText, garrisonHeadline, homecoming, liberationLine, type AssaultHealth } from './forecastWarnings';
import { usePlacedCard, type CardAnchor } from './usePlacedCard';
import { unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';
import { RankMark } from './RankMark';
import { forecastLines, fortifyText, type WhyNote, type WhyRule } from '../forecastWhy';
import { assaultText, capturedNow, combinedCampEntry, combinedSummary, forecastModel, garrisonHealth, healthSplit, laterAttackText, laterAttackTitle, tradeMark } from '../forecastModel';

// The forecast's words and numbers live in the shared pure module (forecastModel.ts); these names stay importable from here.
export { assaultText, combinedSummary, forecastHeadline, forecastModel, forecastTargetName, laterAttackText, laterAttackTitle, tradeMark, winAction } from '../forecastModel';
export type { ForecastHeadline } from '../forecastModel';

function useForecastOrders() {
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  return acceptedOrders(orders ?? [], errors);
}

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

/** The widths a hover forecast tries to clear the unit card, missions and turn dock: 300 px fits beside a 1000 px map's
 * unit card, and the tallest whole-fight card needs 320 px to keep its foot (#2539). */
const NARROW = [300, 320];

/**
 * The whole fight at a city in one place (user, 2026-10-19, T187 Lugano): each queued attack, whether the city is
 * captured this turn and what your unit is left with. Every number is core's (`CityAssaultForecast`), pooled with the
 * attacks you have queued on the same city. The health of the city and its garrison is in the right-hand column (#5029).
 */
function AssaultBlock({ m, view, unit, home }: { m: ReturnType<typeof forecastModel>; view: PlayerView; unit: UnitView; home: boolean }) {
  const t = assaultText(m, view, home);
  if (!t) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  // Always shown: nothing in a hover card can be clicked (pointer-events: none), so the list is kept short instead (#2114 review).
  const shares = assaultShareLines(m.assault!, m.city!.name, (x) => shareLabel(view, x, unit.id, m.city!.pos), (k) => itemName({ kind: 'Unit', unit: k }, faction), unit.id, itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, m.city!.owner)), (x) => teammateMayMeetDefence(view, x.unit, m.city!.pos));
  // The headline already says it ("You will capture Berea"): short windows drop the repeat under a list of attacks (#2539).
  const repeatsHead = m.headline.title === `You will ${m.sacked ? 'sack' : 'capture'} ${m.city!.name}` && t.capture === `${m.city!.name} is ${m.sacked ? 'sacked' : 'captured'} this turn.`;
  return (
    <div className="forecast-assault" data-testid="forecast-assault" data-capture={m.assault!.capture_chance} data-attacks={m.assault!.attacks}>
      <div className="forecast-assault-title">{t.title}</div>
      {shares.length > 0 && <div className="forecast-assault-shares" data-testid="forecast-assault-shares">
        <b className="forecast-assault-name">Each attack</b>
        <ul>{shares.map((line, i) => <li key={i} className={line.startsWith('Not needed') ? 'idle' : undefined}>{line}</li>)}</ul>
      </div>}
      <div className={`forecast-assault-capture ${t.captureTone}${repeatsHead ? ' repeats-head' : ''}`} data-testid="forecast-assault-capture">{t.capture}</div>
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


function CombinedBlock({ combined, view, target, selectedUnitId, hideTitle }: { combined: CombinedUnitForecast; view: PlayerView; target?: Hex; selectedUnitId?: number; hideTitle?: boolean }) {
  const s = combinedSummary(combined);
  const campEntry = combinedCampEntry(view, target, combined, selectedUnitId);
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
          <span className="forecast-assault-hp"><b>{r.detail}</b></span>
          {r.note && <em className="forecast-assault-note carry">{r.note}</em>}
        </div>
      ))}
      <div className={`forecast-assault-capture ${s.tone}`} data-testid="forecast-combined-outcome">{s.outcome}</div>
      {campEntry && <div className="forecast-assault-capture good" data-testid="forecast-combined-camp-entry"><Amounts text={campEntry} /></div>}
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
  const defFaction = factionIfMet(view, combined.defender_owner);
  const defName = itemName({ kind: 'Unit', unit: combined.defender_kind }, defFaction);
  const ownerName = unmetPlayer(view, combined.defender_owner) ? 'Unknown empire' : ownerNameOf(view, combined.defender_owner);
  const target = view.units.find((u) => u.id === combined.defender)?.pos;
  return (
    <div className="forecast forecast-combined-card" ref={placed.ref} style={placed.style} data-testid="forecast-combined-card" data-verdict={combined.killed ? 'win' : 'even'}>
      <div className={`forecast-head ${s.tone}`}>
        <span className="forecast-kind">{s.title}</span>
        <div className="forecast-verdict" data-testid="forecast-combined-headline">{combined.killed ? `${defName} destroyed` : `${defName} survives`}</div>
        <div className={`forecast-outcome ${s.tone}`} data-testid="forecast-combined-hp">
          {defName} ({ownerName}): health {combined.defender_hp} → {combined.hp_after}
        </div>
      </div>
      <CombinedBlock combined={combined} view={view} target={target} hideTitle />
      <div className="forecast-foot forecast-note">Simultaneous turn: rival moves, fire, or healing can still change the result.</div>
    </div>
  );
}

/** The kill chance assumes a fortified defender stays fortified: say so, and what happens if it loses the bonus. */
export function FortifyLine({ m }: { m: ReturnType<typeof forecastModel> }) {
  const text = fortifyText(m);
  return text && <div className="forecast-shield forecast-fortify" data-testid="forecast-fortify">{text}</div>;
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
  /** Field combat with multiple sources or city fire on the selected melee attacker. */
  combined?: CombinedUnitForecast | null;
  /** Other melee attackers while the city forecast is pending. */
  partners?: number | null;
  /** Turn the melee route reaches the target (1 = this turn). Later: the card says there is no attack this turn and shows no numbers. */
  reachTurns?: number;
  /** Walled-city fire destroys the unit before anyone moves (cityFire.ts): a later attack is never promised. */
  doomed?: boolean;
}) {
  const orders = useForecastOrders();
  const placed = usePlacedCard<HTMLDivElement>(anchor, NARROW);
  // The hover card can't be clicked (`pointer-events: none`), so it leaves out the lines you open.
  const opens = !anchor;
  if (f.bombard && assault?.sack_gold == null) return <BombardCard f={f} view={view} unit={unit} target={target} placed={placed} />;
  const m = forecastModel(f, ranged, view, unit, target, orders, assault, partners, combined);
  const shotM = shot ? forecastModel(shot, true, view, unit, target, orders) : null;
  const { city, fire, strike } = m;
  const split = healthSplit(f, m), garrison = garrisonHealth(m);
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const defFaction = factionIfMet(view, m.defOwner);
  // Which lines show, and their words, come from forecastWhy.ts::forecastLines; the card only places them. The shot alternative keeps its own block here (it carries the key to press).
  const lines = forecastLines(f, m, view, unit, target, { ranged, routeWarning: m.otherFire ?? routeWarning, bowNote });
  const n: Partial<Record<string, WhyNote>> = Object.fromEntries(lines.notes.map((x) => [x.key, x]));
  const rule = (key: WhyRule['key']) => lines.rules.find((r) => r.key === key)?.text;
  const shotHit = shot ? bombardText(shot, city?.name ?? null, false) : null;
  const shotAlt = shot && shotM && <div className="forecast-alt" data-testid="forecast-shot-alt">
    {/* The other order for the same target, in one line: one order a turn, so the player picks (pillar 5: nothing chosen silently). */}
    <div className="forecast-alt-head"><b>Or shoot instead</b> <span className="forecast-key">{touch ? 'Ranged Attack, then tap' : 'R, then click'}</span></div>
    {shotHit ? <div className="forecast-alt-line"><span className="forecast-alt-title">{shotHit.title}.</span> {shotHit.note}</div> : <div className="forecast-alt-line">
      Strength <b className="num">{shot.attacker_strength.total}</b> vs <b className="num">{shot.defender_strength.total}</b> · <span className={`forecast-alt-title ${shotM.tone}`}>{shotM.headline.title}.</span>{' '}
      <span className={`forecast-outcome ${shotM.headline.tradeTone}`}>{tradeMark(shotM.headline.tradeTone)}{shotM.headline.detail}</span>
    </div>}
    {city && !shotHit && <div className="forecast-alt-note">A shot can't take a city.</div>}
  </div>;
  if (!ranged && (doomed || (reachTurns && reachTurns > 1))) {
    return (
      <div className="forecast" ref={placed.ref} style={placed.style} data-verdict="later">
        <div className="forecast-head even">
          <span className="forecast-kind">Attack</span>
          <div className="forecast-verdict" data-testid="forecast-headline">{laterAttackTitle(!!shotAlt)}</div>
          {!doomed && reachTurns && <div className="forecast-outcome" data-testid="forecast-outcome">{laterAttackText(m.unitLabel, m.city ? { city: m.city.name, turns: reachTurns } : { unit: `the enemy ${m.defName}` })}</div>}
        </div>
        {shotAlt}
        {n.route && <div className={n.route.tone === 'plain' ? 'forecast-shield route-note' : 'forecast-risk bad'} role={n.route.tone === 'plain' ? undefined : 'alert'} data-testid="route-warning">{n.route.text}</div>}
      </div>
    );
  }
  return (
    <div className="forecast" ref={placed.ref} style={placed.style} data-verdict={m.verdict}>
      <div className="forecast-result">
      <div className={`forecast-head ${m.tone}`}>
        <span className="forecast-kind">{ranged ? 'Ranged strike' : shot ? <>Charge <span className="forecast-key">{touch ? 'Tap twice' : 'Right-click'}</span></> : 'Attack'}</span>
        <div className="forecast-verdict" data-testid="forecast-headline">{m.headline.title}</div>
        <div className={`forecast-outcome ${m.headline.tradeTone}`} data-testid="forecast-outcome">{tradeMark(m.headline.tradeTone)}{m.headline.detail}</div>
      </div>
      {shotAlt}
      {m.flowerWars && <div className="forecast-vp" data-testid="forecast-flower-wars">{m.flowerWars}</div>}
      {n['capital-vp'] &&
        // The point a capture scores leads the card, in gilt under the header: it can decide the attack (8.9.23 review: it sat in the grey footnotes).
        <div className="forecast-vp" data-testid="forecast-capital-vp"><VpSeal vp={1} className="inline" /><span>{n['capital-vp'].text}</span></div>}
      {lines.notes.filter((g) => g.key.startsWith('goal-')).map((g) =>
        // A goal city's points go with a capture (Rome's Colonia, Egypt's tomb), the same gilt line as the capital's.
        <div key={g.key.slice('goal-'.length)} className="forecast-vp" data-testid={`forecast-${g.key}`}><RingMedallion icon={g.icon} tone="gilt" size={22} /><span>{g.text}</span></div>)}
      {n.hold && <div className="forecast-vp" data-testid="forecast-hold">{n.hold.text}</div>}
      {n.homecoming && <div className="forecast-vp" data-testid="forecast-homecoming">{n.homecoming.text}</div>}
      {n.peak && <div className="forecast-shield" data-testid="forecast-peak">{n.peak.text}</div>}
      {n.outrider && <div className="forecast-risk forecast-outrider" data-testid="forecast-outrider">{n.outrider.text}</div>}
      {m.aftermath?.severe && <AftermathLine m={m} />}
      {n.era &&
        // A newer, stronger unit leads the card (user, 2026-10-11: he attacked a Phalangite with a Hoplite without noticing).
        <div className="forecast-era bad" data-testid="forecast-era">{n.era.text}</div>}
      </div>
      <div className="forecast-figures">
      <div className="forecast-sides">
        <Side
          name={m.unitLabel}
          level={unit.level}
          faction={faction}
          owner="You"
          era={unit.military ? unitEra(unit.kind as UnitKind) : undefined}
          color={playerInk(unit.owner)}
          strength={m.strengths?.you.total}
          hp={f.attacker_hp}
          max={100}
          after={m.hpAfter}
          fire={split?.fire}
          attack={split?.attack}
          lost={m.loss >= 100}
        />
        <div className="forecast-vs">vs</div>
        <Side
          name={m.defName}
          level={m.defUnit?.level}
          faction={defFaction}
          owner={m.ownerName}
          era={m.defUnit?.military ? unitEra(m.defUnit.kind as UnitKind) : undefined}
          color={unmetPlayer(view, m.defOwner) ? undefined : playerInk(m.defOwner)}
          strength={m.strengths?.them.total}
          strengthLabel={m.intercepted ? 'Air Defence' : undefined}
          hp={f.defender_hp}
          max={m.defMax}
          after={m.defAfter}
          deltaText={m.combinedDefDelta}
          omitEndingHealth={m.interceptedWithCombined || m.wallsTakeAll}
          walls={city && !(m.defUnit && m.defUnit.military) && f.walls && (f.walls.max_hp ?? 0) > 0
            ? { hp: f.walls.hp ?? 0, max: f.walls.max_hp ?? 0, loss: m.wallsLoss } : undefined}
          garrison={garrison}
          right
        />
      </div>
      {m.aftermath && !m.aftermath.severe && <AftermathLine m={m} />}
      {city && m.assault && <AssaultBlock m={m} view={view} unit={unit} home={homecoming(city, unit, ranged)} />}
      {m.combinedInfo && combined && <CombinedBlock combined={combined} view={view} target={target} selectedUnitId={unit.id} />}
      {n.lock && <div className="forecast-risk bad" role="alert" data-testid="forecast-occupation-lock">{n.lock.text}</div>}
      {n['last-city'] && <div className="forecast-risk bad" role="alert" data-testid="forecast-last-city">{n['last-city'].text}</div>}
      {n.conquests && <div className="forecast-risk bad" data-testid="forecast-conquests">{n.conquests.text}</div>}
      {n.garrison && <div className="forecast-shield" data-testid="forecast-garrison">{n.garrison.text}</div>}
      {n.spill && <div className={n.spill.tone === 'bad' ? 'forecast-risk bad' : 'forecast-shield'} data-testid="forecast-spill">{n.spill.text}</div>}
      {n.walls && <div className={`forecast-shield forecast-walls${n.walls.tone === 'good' ? ' good' : ''}`} data-testid="forecast-walls">{n.walls.text}</div>}
      {n['city-heal'] && <div className="forecast-foot forecast-note" data-testid="forecast-city-heal">{n['city-heal'].text}</div>}
      {n['air-defence'] && <div className={`forecast-shield${n['air-defence'].tone === 'good' ? ' good' : ''}`} data-testid="forecast-air-defence">{n['air-defence'].text}</div>}
      {n['known-fighter'] && <div className="forecast-shield" data-testid="forecast-known-fighter">{n['known-fighter'].text}</div>}
      {n['air-superiority'] && <div className="forecast-foot forecast-note" data-testid="forecast-air-superiority">{n['air-superiority'].text}</div>}
      {n.counter && <div className="forecast-foot forecast-counter" data-testid="forecast-counter-split">{n.counter.text}</div>}
      {/* The city's shot changes the outcome, so it is a red risk row up top, never a footnote. */}
      {n['city-fire'] && <div className="forecast-risk bad forecast-city-fire" data-testid="forecast-city-fire" role="alert">
        {n['city-fire'].text} <span className="forecast-included">Included in your unit’s health loss above.</span>
      </div>}
      {n.route && <div className={n.route.tone === 'plain' ? 'forecast-shield route-note' : 'forecast-risk bad'} role={n.route.tone === 'plain' ? undefined : 'alert'} data-testid="route-warning">{n.route.text}</div>}
      {n.bow && <div className="forecast-shield forecast-bow-note" data-testid="forecast-shot-why">{n.bow.text}</div>}
      {n.risk && <div className="forecast-risk bad" role="alert">{n.risk.text}</div>}
      <FortifyLine m={m} />
      {m.strengths && <div className="forecast-bd">
        <BreakdownTable b={m.strengths.you} title="Your strength" />
        <BreakdownTable b={m.strengths.them} title={m.intercepted ? 'Air Defence strength' : 'Their strength'} />
      </div>}
      {n.sack && <div className="forecast-foot" data-testid="forecast-sack">{n.sack.text}</div>}
      {opens && fire && strike && <details className="forecast-foot forecast-strike"><summary>How city fire works</summary><span className="forecast-strike-math">{rule('city-fire-how')}</span></details>}
      {n['city-fire-elsewhere'] && <div className="forecast-foot forecast-strike" data-testid="forecast-city-fire-elsewhere">
        {n['city-fire-elsewhere'].text} {opens && <details><summary>How city fire works</summary><span className="forecast-strike-math">{rule('city-fire-how')}</span></details>}
      </div>}
      {n['no-city-fire'] && <div className="forecast-foot" data-testid="forecast-no-city-fire">{n['no-city-fire'].text}</div>}
      {rule('visible') && <div className="forecast-foot forecast-note">{rule('visible')}</div>}
      {/* With the whole-fight block the card already says whether the city is captured; the capture rules fold away (they scroll open when wanted). */}
      {city && !m.assault && rule('capture') && <div className={`forecast-foot${ranged || !attacksInMelee(unit.kind) ? '' : ' forecast-note'}`}>{rule('capture')}</div>}
      {opens && city && m.assault && <details className="forecast-foot forecast-strike forecast-note" data-testid="forecast-capture-rules"><summary>{m.sacked ? 'How sacking works' : 'How capture works'}</summary><span className="forecast-strike-math">{rule('capture')}</span></details>}
      {rule('pursuit') && <div className="forecast-foot forecast-pursuit forecast-note">{rule('pursuit')}</div>}
      </div>
    </div>
  );
}

/**
 * Touch: the forecast's headline where you confirm (playtest-6 H2): verdict, both HP
 * results (city fire included) and the odds, in a few lines above Confirm. The full card follows.
 */
export function ForecastSummary({ compact, forecast: f, ranged, view, unit, target, assault, combined, partners, reachTurns, canShoot, doomed }: { compact?: boolean; forecast: BattleForecast; ranged: boolean; view: PlayerView; unit: UnitView; target: Hex; assault?: CityAssaultForecast | null; combined?: CombinedUnitForecast | null; partners?: number | null; reachTurns?: number; canShoot?: boolean; doomed?: boolean }) {
  const orders = useForecastOrders();
  const bombard = bombardText(f, view.cities.find((c) => hexEq(c.pos, target))?.name ?? null, unitClass(unit.kind as UnitKind) === 'Air');
  if (bombard && assault?.sack_gold == null) {
    return (
      <div className="forecast-summary" data-testid="forecast-summary" data-verdict="bombard">
        <div className="forecast-summary-line"><b className="forecast-summary-verdict">{bombard.title}</b><span>{f.liberated_to != null ? liberationLine(view, view.cities.find((c) => hexEq(c.pos, target))!.name, f.liberated_to) : bombard.detail}</span></div>
        {bombard.note && <div className="forecast-summary-shield" data-testid="forecast-bombard-note">{bombard.note}</div>}
      </div>
    );
  }
  const m = forecastModel(f, ranged, view, unit, target, orders, assault, partners, combined);
  const garrison = garrisonHealth(m);
  if (!ranged && (doomed || (reachTurns && reachTurns > 1))) {
    return (
      <div className="forecast-summary" data-testid="forecast-summary" data-verdict="later">
        <div className="forecast-summary-line"><b className="forecast-summary-verdict even">{laterAttackTitle(!!canShoot)}</b></div>
        {!doomed && reachTurns && <div className="forecast-summary-line forecast-outcome">{laterAttackText(m.unitLabel, m.city ? { city: m.city.name, turns: reachTurns } : { unit: `the enemy ${m.defName}` })}</div>}
      </div>
    );
  }
  // The same line as the card, which leaves it out when your attacks break the Walls together.
  const wallsNote = f.walls && f.walls.covered > 0 ? forecastLines(f, m, view, unit, target, { ranged }).notes.find((x) => x.key === 'walls') : undefined;
  const hold = m.city && !m.sacked && !ranged && attacksInMelee(unit.kind) ? captureHoldLine(view, m.city, compact) : null;
  const brief = compact && hold, unhurt = brief && !!garrison && garrison.after === garrison.hp;
  const warnings = <>
    {m.lockWarning && <div className="forecast-summary-shield" data-testid="forecast-occupation-lock">{m.lockWarning}</div>}
    {m.rebelWarning && <div className="forecast-summary-shield" data-testid="forecast-last-city">{m.rebelWarning}</div>}
    {m.conquestWarning && <div className="forecast-summary-shield" data-testid="forecast-conquests">{m.conquestWarning}</div>}
  </>;
  const combinedText = m.combinedInfo;
  const campEntry = combined && combinedText ? combinedCampEntry(view, target, combined, unit.id) : null;
  return (
    <div className="forecast-summary" data-testid="forecast-summary" data-verdict={m.verdict}>
      <div className="forecast-summary-line">
        <b className={`forecast-summary-verdict ${m.tone}`}>{m.headline.title}</b>
        <span>Your {!brief && <><RankMark level={unit.level ?? 0} faction={view.players.find((p) => p.id === unit.owner)?.faction} compact /> {m.unitLabel}: </>}health <b>{m.loss >= 100 ? `${f.attacker_hp} → lost` : m.hpAfter === f.attacker_hp ? f.attacker_hp : `${f.attacker_hp} → ${m.hpAfter}`}</b></span>
        {!m.interceptedWithCombined && (
          <span>{brief ? (m.defUnit ? 'Garrison ' : 'City ') : <><RankMark level={m.defUnit?.level ?? 0} faction={factionIfMet(view, m.defOwner)} compact />{m.defName}: </>}health <b>{m.wallsTakeAll || m.defAfter === f.defender_hp ? f.defender_hp : `${f.defender_hp} → ${m.defAfter}`}</b>{unhurt && !m.fire && ', garrison unhurt'}</span>
        )}
        {/* On the shortest card an unhurt garrison shares another line (`unhurt`). */}
        {garrison && !unhurt && <span>Garrison: {garrison.after === garrison.hp ? <b>no damage</b> : <>health <b>{garrison.hp} → {garrison.after}</b></>}</span>}
      </div>
      {m.flowerWars && <div className="forecast-vp" data-testid="forecast-flower-wars">{m.flowerWars}</div>}
      {/* This turn's cost to your unit, before the capture and occupation lines (UI review of #2114: it fell below the fold). */}
      {m.fire && m.city && <div className="forecast-summary-fire bad">{brief ? 'City' : `City fire: ${m.city.name}`} {f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first, −{m.fire.fire} health{unhurt && <span className="forecast-summary-unhurt"> · garrison unhurt</span>}</div>}
      {m.otherFire && <div className="forecast-summary-fire bad">{m.otherFire}</div>}
      {hold && <div className="forecast-vp forecast-countdown" data-testid="forecast-hold">{hold}</div>}
      {hold && warnings}
      <div className={`forecast-summary-line forecast-outcome ${m.headline.tradeTone}`}>{tradeMark(m.headline.tradeTone)}{m.headline.detail}</div>
      {combined && combinedText && <div className={`forecast-summary-shield forecast-assault-capture ${combinedText.tone}`} data-testid="forecast-combined-summary">{combinedText.title}: health {combined.defender_hp} → <b>{combined.hp_after}</b> · {combinedText.outcome}</div>}
      {campEntry && <div className="forecast-summary-shield forecast-assault-capture good" data-testid="forecast-combined-camp-entry"><Amounts text={campEntry} /></div>}
      {m.peak && <div className="forecast-summary-shield">{m.peak}</div>}
      {m.aftermath && <div className={`forecast-summary-shield forecast-aftermath${m.aftermath.severe ? ' severe' : ''}`} data-testid="forecast-aftermath" data-risk={m.aftermath.risk}>{m.aftermath.line}</div>}
      {m.fortify && <div className="forecast-summary-shield forecast-fortify" data-testid="forecast-fortify">This assumes the {m.defName} stays fortified (+{m.fortify.bonus} strength).</div>}
      {m.city && m.assault && <div className={`forecast-summary-shield forecast-assault-capture ${assaultText(m, view, homecoming(m.city, unit, ranged))!.captureTone}`} data-testid="forecast-assault">{assaultText(m, view, homecoming(m.city, unit, ranged))!.capture}</div>}
      {m.homeLine && !capturedNow(m) && <div className="forecast-vp" data-testid="forecast-homecoming">{m.homeLine}</div>}
      {!hold && warnings}
      {m.city && !m.assault && f.garrison && <div className="forecast-summary-shield">{garrisonHeadline(f, view, m.city.name, ranged, unitClass(unit.kind as UnitKind) === 'Air', m.sacked)}</div>}
      {/* The touch card has no room to spare: it names the walls only when Siege changes the fight; the numbers above already show the halving. */}
      {wallsNote && <div className="forecast-summary-shield" data-testid="forecast-walls">{wallsNote.text}</div>}
      {m.counterText && <div className="forecast-summary-shield">{m.counterText}</div>}
    </div>
  );
}

/**
 * Rules 141: a hit on what has no defence left (a city at 0 health with nobody inside, or an empty barbarian camp).
 * No strengths to compare, so the card is the outcome alone: what is destroyed, and the one thing that can change it.
 */
function BombardCard({ f, view, unit, target, placed }: { f: BattleForecast; view: PlayerView; unit: UnitView; target: Hex; placed: ReturnType<typeof usePlacedCard<HTMLDivElement>> }) {
  const city = view.cities.find((c) => hexEq(c.pos, target));
  const air = unitClass(unit.kind as UnitKind) === 'Air';
  const t = bombardText(f, city?.name ?? null, air)!;
  const fighter = air ? knownFighterWarning(view, unit.kind as UnitKind, target) : null;
  return (
    <div className="forecast forecast-bombard" ref={placed.ref} style={placed.style} data-verdict="bombard" data-testid="forecast-bombard">
      <div className={`forecast-head ${f.bombard!.camp || f.bombard!.population_lost > 0 ? 'good' : 'even'}`}>
        <span className="forecast-kind">Ranged strike</span>
        <div className="forecast-verdict" data-testid="forecast-headline">{t.title}</div>
        <div className="forecast-outcome" data-testid="forecast-outcome">{f.liberated_to != null && city ? liberationLine(view, city.name, f.liberated_to) : t.detail}</div>
      </div>
      {t.note && <div className="forecast-shield" data-testid="forecast-bombard-note">{t.note}</div>}
      {fighter && <div className="forecast-shield" data-testid="forecast-known-fighter">{fighter}.</div>}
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
  strengthLabel = 'Strength',
  hp,
  max,
  after,
  deltaText,
  omitEndingHealth,
  fire,
  attack,
  right,
  lost,
  era,
  walls,
  garrison,
}: {
  name: string;
  level?: number;
  faction?: Faction;
  owner: string;
  color?: string;
  strength?: number;
  /** Whose strength it is, when it is not this side's own (an Air Defence fights for its city). */
  strengthLabel?: string;
  hp: number;
  max: number;
  after: number;
  /** Optional override for the health-loss delta label (e.g. "−58 combined"). */
  deltaText?: string;
  /** Show current health only: the Walls take the whole hit, or an intercepted strike leaves the ending health to the conditional combined forecast. */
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
  /** The unit inside a city: its own bar under the city's, so it is plain which of the two is hit (#5029). */
  garrison?: AssaultHealth | null;
}) {
  const shot = Math.min(fire ?? 0, hp);
  return (
    <div className={`fside ${right ? 'right' : ''}`}>
      <div className="fside-name" style={{ color: color && `color-mix(in srgb, ${color} 75%, var(--ink))` }}>
        <RankMark level={level ?? 0} faction={faction} compact />{name}
      </div>
      <div className="fside-owner">{owner}{era !== undefined && <> <EraTab era={era} /></>}</div>
      {strength != null && <div className="fside-str">{right ? <><span className="fside-str-label">{strengthLabel}</span>{strength}</> : <>{strength}<span className="fside-str-label">{strengthLabel}</span></>}</div>}
      {walls && <>
        {/* The Walls take the hit first, so their stone bar and before → after come above health (UI review, PR 212). */}
        <div className="hpbar fside-walls-bar">
          <div className="hp-after" style={{ width: `${((walls.hp - walls.loss) / walls.max) * 100}%`, background: WALLS_STONE }} />
          <div className="hp-lost" style={{ width: `${(walls.loss / walls.max) * 100}%` }} />
        </div>
        <div className="fside-hp fside-walls-hp" data-testid="forecast-defender-walls">
          <span className="fside-hp-word">{itemName({ kind: 'Building', building: 'Walls' }, faction)}</span> <span className="fside-hp-figures">{walls.loss === 0 ? <b>{walls.hp}</b> : <>{walls.hp} → <b>{walls.hp - walls.loss}</b></>}</span>
        </div>
        {walls.loss > 0 && <div className="fside-lost fside-delta">−{walls.loss} {itemName({ kind: 'Building', building: 'Walls' }, faction)}</div>}
      </>}
      <div className="hpbar">
        <div className="hp-after" style={{ width: `${(lost ? 0 : after / max) * 100}%` }} />
        <div className="hp-lost" style={{ width: `${((lost ? hp - shot : hp - after - shot) / max) * 100}%` }} />
        {shot > 0 && <div className="hp-lost hp-fire" style={{ width: `${(shot / max) * 100}%` }} />}
      </div>
      {/* Health in words, not colour alone (user, 2026-11-25: a new player read neither the bar colours nor "HP"). */}
      <div className="fside-hp" data-testid={right ? 'forecast-defender-hp' : 'forecast-attacker-hp'} data-after={omitEndingHealth ? undefined : after}>
        <span className="fside-hp-word">{garrison ? 'City' : 'Health'}</span> {garrison && !deltaText && after === hp ? <b>{hp}, no damage</b> : omitEndingHealth || (!lost && after === hp) ? <b>{hp}</b> : <>{hp} → {lost ? <b className="fside-lost">lost</b> : <b>{after}</b>}</>}
      </div>
      {!omitEndingHealth && !lost && hp > after && <div className="fside-lost fside-delta">{deltaText ?? `−${hp - after} health`}</div>}
      {garrison && <div className="fside-garrison" data-testid="forecast-assault-garrison">
        <div className="hpbar">
          <div className="hp-after" style={{ width: `${garrison.after}%` }} />
          <div className="hp-lost" style={{ width: `${garrison.hp - garrison.after}%` }} />
        </div>
        <div className="fside-hp"><span className="fside-hp-word">Garrison</span> {garrison.after === garrison.hp ? <b>no damage</b> : <>{garrison.hp} → <b>{garrison.after}</b></>}</div>
        {garrison.hp > garrison.after && <div className="fside-lost fside-delta">−{garrison.hp - garrison.after} health</div>}
      </div>}
      {/* Only a real split: with no attack part the health line above already says it (UI review of #2114: "−27" three times). */}
      {fire !== undefined && !!attack && <div className="fside-split">−{fire} city fire, −{attack} attack</div>}
    </div>
  );
}
