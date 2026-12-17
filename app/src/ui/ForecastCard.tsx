import { ownerName as ownerNameOf } from '../barbarians';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Faction, Hex, Order, PlayerView, UnitKind, UnitView } from '../types';
import { attacksInMelee, itemName, RULES, unitClass } from '../data';
import { distance, hexEq } from '../hex';
import { isCalmRouteNote } from '../path';
import { BreakdownTable } from './bits';
import { GOAL_CITY_ICON, goalCityCaptureLine, goalCityCaptures } from '../goalCities';
import { RingMedallion } from './ringMedallion';
import { VpSeal } from './vpParts';
import { captureHoldLine } from '../holdSources';
import { capitalMark } from '../capitalMark';
import { playerColor } from '../theme';
import { useGame } from '../store';
import { cityFireStatus } from '../format';
import { CITY_HEAL, defenderAt, siegeTier, exactOdds, damage, outriderBlocks } from '../combat';
import { attackAftermath } from '../aftermath';
import { WALLS_STONE } from '../map/siegeMark';
import { assaultShareLines, assaultSummary, compassFrom, attackerRisk, bombardText, spillLine, lastCityWarning, occupationLockWarning, cityEntryWarning, cityFireOutcome, homecoming, homecomingLine, cityShotTarget, cityStrikeWarning, forecastWinLabel, garrisonHeadline, wallsLine } from './forecastWarnings';
import { usePlacedCard, type CardAnchor } from './usePlacedCard';
import { forecastEraHeadline, outclasses, unitEra } from '../map/unitEra';
import { EraTab } from './EraTab';
import { RankMark } from './RankMark';
import { captureUpkeepForecast } from './cityUpkeepForecast';
import { Amounts } from './Amounts';

/** The target's name for titles ("Attack Sunken India"), never raw coordinates. */
export function forecastTargetName(view: PlayerView, target: Hex): string | null {
  const d = defenderAt(view, target);
  return d.unit || d.city ? d.name : null;
}

/** The later-turn card's heading: with a shot still possible this turn, only the melee attack waits. */
export const laterAttackTitle = (canShoot: boolean) => canShoot ? 'No melee attack this turn' : 'No attack this turn';

/** A melee attack whose route reaches the target only on a later turn (#1551): this turn the unit only moves, so the card claims no fight. */
export function laterAttackText(unitLabel: string, target: string, turns: number): string {
  return `Your ${unitLabel} reaches ${target} ${turns === 2 ? 'next turn' : `in ${turns} turns`} and attacks then. This turn it only moves.`;
}

export type ForecastHeadline = {
  /** What happens, in a few words: "Both units survive", "You will destroy the Spearman". */
  title: string;
  /** Who takes more damage, with both numbers: "You take more damage: you lose 37 health, the Spearman 23." */
  detail: string;
  /** The title's own claim: good when the target dies or the city falls, bad when your unit may die, even otherwise (UI review, PR 157). */
  tone: 'good' | 'bad' | 'even';
  /** The HP trade, which colours the detail line with a ▲/▼ sign: good when you deal more, bad when you take more. */
  tradeTone: 'good' | 'bad' | 'even';
  kind: 'win' | 'loss' | 'survive';
};

/** The forecast's win label as an action on this target: "destroy the Spearman", "capture Rome". */
export function winAction(winLabel: string, defName: string, cityName: string | null): string {
  if (/capture/.test(winLabel)) return `capture ${cityName ?? defName}`;
  if (winLabel === 'drop it to 0 health') return `drop ${cityName ?? defName} to 0 health`;
  if (winLabel === 'destroy it') return `destroy the ${defName}`;
  return winLabel;
}

/**
 * The plain-words outcome that leads the card (user, 2026-11-25). The odds and the strength tables stay below it as the detail;
 * this only says them in words: whether anything is destroyed, and who takes more damage.
 */
export function forecastHeadline(p: {
  win: number; loss: number; winLabel: string; unitLabel: string; defName: string; cityName: string | null;
  youLose: number; theyLose: number; ranged: boolean;
  /** What the hit takes off a city's Walls (breakable Walls, rules 62): the Walls take it before the health. */
  wallsLose?: number;
  /** A visible Air Defence meets an air strike: it does not land (core `forecast::AirDefenceForecast`). */
  intercepted?: boolean;
  /** The Walls and health figures are the whole pooled assault on the city, not this attack alone (#2114 review). */
  pooled?: boolean;
}): ForecastHeadline {
  const action = winAction(p.winLabel, p.defName, p.cityName);
  const target = p.cityName && /capture|0 health/.test(p.winLabel) ? p.cityName : `the ${p.defName}`;
  const walls = p.wallsLose ?? 0;
  const theyTotal = p.theyLose + walls;
  const tradeTone: ForecastHeadline['tone'] = p.youLose > theyTotal ? 'bad' : theyTotal > p.youLose ? 'good' : 'even';
  // A walled city's loss names its Walls: "Berlin loses 9 Walls" (and its health, once a hit gets past them).
  const theirs = walls > 0 ? `${target} loses ${walls} Walls${p.theyLose > 0 ? ` and ${p.theyLose} city health` : ''}` : null;
  const pooledTake = [walls > 0 ? `${walls} Walls` : null, p.theyLose > 0 ? `${p.theyLose} city health` : null].filter(Boolean).join(' and ');
  const detail = p.pooled && pooledTake
    // Your unit's own loss is in its column and the city-fire line: the headline says what the whole assault does (#2114 review).
    ? `Your attacks take ${pooledTake}.`
    : walls > 0
    ? p.youLose > theyTotal
      ? `You take more damage: you lose ${p.youLose} health, ${theirs}.`
      : `You deal more damage: ${theirs}; you lose ${p.youLose} health.`
    : p.youLose <= 0
    ? `You deal more damage: ${target} loses ${p.theyLose} health, you none.`
    : p.youLose > p.theyLose
      ? `You take more damage: you lose ${p.youLose} health, ${target} ${p.theyLose}.`
      : p.theyLose > p.youLose
        ? `You deal more damage: ${target} loses ${p.theyLose} health, you ${p.youLose}.`
        : `An even trade: you each lose ${p.youLose} health.`;
  // Combat has no roll (rules 103): each chance is 0 or 100, so the outcome is certain.
  if (p.intercepted) {
    return p.loss >= 100
      ? { kind: 'loss', tone: 'bad', tradeTone: 'bad', detail: `Air Defence stops the strike: ${target} takes no damage.`, title: `Your ${p.unitLabel} will be destroyed` }
      : { kind: 'survive', tone: 'bad', tradeTone: 'bad', detail: `Your ${p.unitLabel} loses ${p.youLose} health; ${target} takes no damage.`, title: 'Air Defence stops the strike' };
  }
  // Both die: a melee kill whose counterattack also destroys the attacker. Nothing advances.
  if (p.win >= 100 && p.loss >= 100 && !p.cityName) {
    return { kind: 'loss', tone: 'bad', tradeTone: 'even', detail: `Your ${p.unitLabel} destroys ${target}, and its counterattack destroys your ${p.unitLabel}.`, title: 'Both units will be destroyed' };
  }
  if (p.loss >= 100) {
    // The loss line gives only what the target takes: an HP left would read as surviving.
    // Never a green "you deal more damage" under a red headline: the unit is lost either way.
    const Target = `${target.charAt(0).toUpperCase()}${target.slice(1)}`;
    const lossDetail = p.pooled && pooledTake ? `Your attacks take ${pooledTake}.`
      : walls > 0 && theirs ? `${theirs.charAt(0).toUpperCase()}${theirs.slice(1)}.`
      : p.youLose > p.theyLose ? `${Target} loses only ${p.theyLose} health.` : `${Target} loses ${p.theyLose} health.`;
    return { kind: 'loss', tone: 'bad', tradeTone: 'bad', detail: lossDetail, title: `Your ${p.unitLabel} will be destroyed` };
  }
  if (p.win >= 100) return { kind: 'win', tone: 'good', tradeTone, detail, title: `You will ${action}` };
  const title = p.cityName && /capture|0 health/.test(p.winLabel) ? `${p.cityName} holds this turn` : 'Both units survive';
  return { kind: 'survive', tone: 'even', tradeTone, detail, title };
}

/** The detail line's sign: ▲ when you come out ahead on HP, ▼ when behind, so the colour is never alone. */
export function tradeMark(t: ForecastHeadline['tradeTone']): string {
  return t === 'good' ? '▲ ' : t === 'bad' ? '▼ ' : '';
}

/**
 * Everything the forecast says, with a walled city's shot folded into the headline numbers
 * (playtest-6 H1, pillar 5): the attacker's HP result, the odds and the verdict all count it.
 */
/** Another of your units queued to attack the same tile in melee, with its own core forecast there. */
export type PartnerForecast = { unit: number; forecast: BattleForecast };

export function forecastModel(f: BattleForecast, ranged: boolean, view: PlayerView, unit: UnitView, target: Hex, _orders: Order[], assault: CityAssaultForecast | null = null, partners: readonly PartnerForecast[] | null = null, combined: CombinedUnitForecast | null = null) {
  const { city, unit: defUnit, owner: defOwner, name: defName } = defenderAt(view, target);
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const unitLabel = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  // The shot goes to your unit with the least health in range: fold it in only when that is this one.
  const shotTarget = city && f.city_strike ? cityShotTarget(view, city) : null;
  const elsewhere = shotTarget && shotTarget.id !== unit.id ? shotTarget : null;
  const fire = elsewhere ? null : cityFireOutcome(f, faction, unit.kind);
  // Your other melee attacks on this tile that land this turn, each with its own core forecast (useBattlePreview
  // counts a partner only if it reaches the target this turn). Without them the card shows this attack alone.
  const mates = ranged ? [] : partners ?? [];
  const attackers = mates.length + 1;
  const fullCounter = fire ? fire.attack : f.expected_damage_to_attacker;
  // When core's combined wave forecast includes this unit, align the card's headline outcome and
  // defender health with the combined result (just as pooled city assaults do), plus exact
  // contact-round retaliation and pre-contact city fire for melee units.
  const combinedRow = !city && combined
    ? combined.attacks.find((a) => a.unit === unit.id) ?? null
    : null;
  const combinedMe = !ranged && combinedRow?.attack_kind === 'Melee' ? combinedRow : null;
  const preContactDamage = combinedMe?.damage_before_contact ?? 0;
  const killedBeforeContact = !!combinedMe?.killed_before_contact;
  const skippedAfterLethal = !!combinedMe?.skipped_after_lethal_volley;
  // At a city, core's pooled assault gives this attacker's exact share of the counterattack after the city's shot
  // (which can wound or remove an attacker first). Elsewhere, core replies once against the strongest melee
  // attacker (highest attack strength, then lowest unit id), uncapped by health, and splits it evenly; the
  // strongest also takes the remainder (rules/battle.rs split_counterattacks).
  const strongest = [{ unit: unit.id, forecast: f }, ...mates].reduce((x, y) => y.forecast.attacker_strength.total > x.forecast.attacker_strength.total
    || (y.forecast.attacker_strength.total === x.forecast.attacker_strength.total && y.unit < x.unit) ? y : x);
  const reply = damage(strongest.forecast.defender_strength.total, strongest.forecast.attacker_strength.total, 100);
  // null: the shared share is not known yet (the city's pooled assault has not arrived), so the card shows the lone fight.
  const sharedCounter: number | null = combinedMe ? combinedMe.damage_to_attacker
    : attackers === 1 ? fullCounter
    : city ? assault?.reply ?? null
    : Math.trunc(reply / attackers) + (strongest.unit === unit.id ? reply % attackers : 0);
  const shared = combinedMe
    ? attackers > 1 || combinedMe.damage_to_attacker !== fullCounter || preContactDamage > 0 || killedBeforeContact || skippedAfterLethal
    : attackers > 1 && sharedCounter !== null;
  // An air strike met by a visible Air Defence does not land (core forecast::AirDefenceForecast).
  const intercept = f.air_defence ?? null;
  // At a city the headline chance is the one that matters: capturing it this turn, from core's pooled assault.
  // Against a field unit, keep `win` as this unit's own kill chance so aftermath/advance and fortify lines
  // stay accurate to the selected unit; the headline shares a combined kill explicitly below.
  const win = intercept ? 0
    : combinedMe && (killedBeforeContact || skippedAfterLethal) ? 0
    : city && assault
      ? assault.can_capture ? assault.capture_chance : assault.garrison ? assault.garrison.destroyed_chance : fire?.win ?? f.win_chance
      : fire?.win ?? f.win_chance;
  const spillWin = f.spill && city
    ? f.spill.destroys ? `destroy the garrison and ${city.name}`
      : f.spill.population_lost > 0 ? `destroy the garrison and kill ${f.spill.population_lost} population`
      : null
    : null;
  const winLabel = city && assault
    ? assault.can_capture ? 'capture the city' : spillWin ?? (assault.garrison ? 'destroy the garrison' : 'drop it to 0 health')
    : spillWin ?? forecastWinLabel(f, !!city, ranged, !attacksInMelee(unit.kind));
  // An upper bound never becomes certain death: only an exact share decides the loss.
  const taken = intercept ? intercept.expected_damage_to_attacker
    : combinedMe ? preContactDamage + combinedMe.damage_to_attacker
    : (fire?.fire ?? 0) + (sharedCounter ?? fullCounter);
  const loss = intercept ? intercept.loss_chance
    : killedBeforeContact ? 100
    : shared ? (taken >= f.attacker_hp ? 100 : 0)
    : fire?.loss ?? f.loss_chance;
  // Core's expected_damage_to_defender is the Walls bar's share plus the city's health loss; the city fire
  // projection reports the two apart. `dealt` is the whole hit, `hpDealt` only what reaches the health.
  const ownWalls = city && !defUnit?.military && !intercept ? fire ? fire.walls : f.walls?.expected_damage ?? 0 : 0;
  const dealt = intercept ? 0
    : combinedMe ? (killedBeforeContact || skippedAfterLethal ? 0 : combinedMe.damage_to_defender)
    : combinedRow ? combinedRow.damage_to_defender
    : fire ? fire.dealt + fire.walls : f.expected_damage_to_defender;
  const hpDealt = intercept ? 0 : Math.max(0, dealt - ownWalls);
  const verdict = win >= 80 ? 'Decisive' : win >= 40 ? 'Favorable' : loss >= 40 ? 'Costly' : dealt > taken ? 'Advantage' : 'Risky';
  const risk = shared
    ? loss > 0 ? (fire || preContactDamage > 0) ? `Your ${unitLabel} will be destroyed (city fire included).` : `Your ${unitLabel} will be destroyed: it loses ${sharedCounter} health to the counterattack.` : null
    : fire
      ? fire.canDie ? `Your ${unitLabel} will be destroyed (city fire included).` : null
      : attackerRisk(f, unitLabel);
  const strike = city ? cityStrikeWarning(f, city.name, unitLabel, fire?.fire) : null;
  const hpAfter = killedBeforeContact ? 0 : fire && !shared ? fire.hpAfter : Math.max(0, f.attacker_hp - taken);
  const defMax = city && !(defUnit && defUnit.military) ? city.max_hp : 100;
  // When a combined field-unit forecast is active, show one ending-health figure for the combined
  // sequence rather than projecting a conflicting single-attack ending health.
  const defAfter = intercept ? f.defender_hp
    : !city && combined ? combined.hp_after
    : assault && city && !defUnit?.military ? assault.city_hp_after
    : Math.max(0, f.defender_hp - hpDealt);
  const combinedDefDelta = !city && combined && !intercept && f.defender_hp > combined.hp_after
    ? `−${f.defender_hp - combined.hp_after} combined`
    : undefined;
  const interceptedWithCombined = !!intercept && !city && !!combined;
  // The Walls bar pools the same way as the city's health: with other attacks queued on the city, core's assault says what is left of it.
  const pooledWalls = assault && city && !defUnit?.military && (assault.attacks > 1 || !f.walls) && (assault.walls_hp ?? 0) > 0;
  const wallsLoss = city && !(defUnit && defUnit.military) && !intercept
    ? pooledWalls && assault ? Math.max(0, (assault.walls_hp ?? 0) - (assault.walls_hp_after ?? 0)) : Math.min(f.walls?.hp ?? 0, ownWalls)
    : 0;
  const combinedInfo = !city && combined ? combinedSummary(combined) : null;
  const youLose = f.attacker_hp - hpAfter;
  const ownDefLoss = Math.min(f.defender_hp, hpDealt);
  const combinedRawPotential = (() => {
    if (!combinedRow || !combined || killedBeforeContact || skippedAfterLethal) return false;
    if (combinedRow.attack_kind === 'Melee') {
      if (!combined.killed) return false;
      const rowIdx = combined.attacks.findIndex((a) => a.unit === unit.id);
      const earlierMelee = combined.attacks
        .slice(0, rowIdx)
        .filter((a) => a.attack_kind === 'Melee')
        .reduce((sum, a) => sum + a.damage_to_defender, 0);
      const hpRemainingBefore = Math.max(0, combined.hp_after_ranged - earlierMelee);
      return combinedRow.damage_to_defender > hpRemainingBefore;
    }
    return combined.killed_in_ranged
      && (combined.ranged_damage + combined.city_fire_damage > combined.defender_hp
        || combinedRow.damage_to_defender > combined.defender_hp);
  })();
  const combinedDetail = combinedRow && combined && !intercept && !killedBeforeContact && !skippedAfterLethal
    ? loss >= 100
      ? combinedRawPotential
        ? `This attack deals up to ${dealt} damage (raw potential).`
        : `This attack deals ${dealt} damage.`
      : combinedRawPotential
        ? youLose <= 0
          ? `This attack deals up to ${dealt} damage (raw potential), you none.`
          : `This attack deals up to ${dealt} damage (raw potential); you lose ${youLose} health.`
        : youLose <= 0
          ? `This attack deals ${dealt} damage, you none.`
          : `This attack deals ${dealt} damage; you lose ${youLose} health.`
    : null;
  // The city's Walls and health bars pool every attack queued on it this turn: the words say so (#2114 review).
  const pooledCity = !!assault && !!city && !defUnit?.military && assault.attacks > 1;
  const baseHeadline = forecastHeadline({
    win, loss, winLabel, unitLabel, defName, cityName: city?.name ?? null,
    youLose, theyLose: !city && combined ? ownDefLoss : f.defender_hp - defAfter, ranged,
    wallsLose: wallsLoss, intercepted: !!intercept,
    pooled: pooledCity,
  });
  const combinedTradeTone: ForecastHeadline['tradeTone'] = loss >= 100
    ? 'bad'
    : youLose > dealt ? 'bad' : dealt > youLose ? 'good' : 'even';
  // The card opens with what happens, in words (user, 2026-11-25: a new player read "Risky, 0% / 0%" and had no idea what it meant).
  const headline: ForecastHeadline = killedBeforeContact
    ? {
        kind: 'loss',
        tone: 'bad',
        tradeTone: 'bad',
        title: `Your ${unitLabel} will be destroyed`,
        detail: `Enemy city fire destroys your ${unitLabel} (−${preContactDamage} health) before it reaches the ${defName}.`,
      }
    : skippedAfterLethal
      ? {
          kind: 'survive',
          tone: 'good',
          tradeTone: taken > 0 ? 'bad' : 'even',
          title: `Earlier attacks destroy the ${defName}`,
          detail: taken > 0
            ? `This ${unitLabel} does not fight, but takes ${taken} health from enemy city fire.`
            : `This ${unitLabel} does not fight and takes no counterattack.`,
        }
      : combinedRow && combinedInfo && combinedDetail
        ? combined!.killed && win < 100 && loss < 100
          ? {
              kind: 'win',
              tone: 'good',
              tradeTone: combinedTradeTone,
              title: `Queued attacks destroy the ${defName} ${combinedInfo.qualifier}`,
              detail: combinedDetail,
            }
          : {
              ...baseHeadline,
              tradeTone: combinedTradeTone,
              detail: combinedDetail,
            }
        : baseHeadline;
  // Sparta kills heal (see `killHeals`); a melee winner advances onto the defender's tile, so what
  // waits there next turn is part of the headline (p881 horseman).
  const heals = faction === 'Sparta' && !!defUnit?.military && !(city && city.hp > 0);
  // The forecast assumes a fortified defender stays fortified. A ranged unit that fires first loses
  // it (core `rules/battle.rs`: an attacker's fortify is cleared), and the p881 Archer did.
  const fortified = defUnit && !ranged ? f.defender_strength.parts.find(([label, amount]) => label === 'Fortified' && amount > 0)?.[1] ?? 0 : 0;
  const unfortified = fortified > 0
    ? exactOdds(f.attacker_strength.total, f.defender_strength.total - fortified, Math.max(1, f.attacker_hp - (fire?.fire ?? 0)), f.defender_hp, false).win
    : null;
  // A unit its own fight destroys (or that is skipped after lethal earlier waves) never advances, so it has no aftermath.
  const aftermath = ranged || loss >= 100 || skippedAfterLethal ? null : attackAftermath(view, unit, target, f, hpAfter, heals, win > 0 || (unfortified ?? 0) > 0, unfortified);
  // Occupation lock experiment: a capture that can happen this turn also locks the capturing unit and freezes the city.
  // Taking an empire's last city eliminates it, which lifts the occupation lock at once: only one of the two rows applies.
  const rebelWarning = city && assault?.can_capture && assault.capture_chance > 0 ? lastCityWarning(view, city) : null;
  const lockWarning = !rebelWarning && city && assault?.can_capture && assault.capture_chance > 0 ? occupationLockWarning(view, unit, city) : null;
  const elsewhereName = elsewhere ? itemName({ kind: 'Unit', unit: elsewhere.kind }, view.players.find((p) => p.id === elsewhere.owner)?.faction) : null;
  const combinedReplyingCount = combinedMe
    ? combined!.attacks.filter((a) => a.attack_kind === 'Melee' && a.damage_to_attacker > 0).length
    : 0;
  const hpBeforeReply = Math.max(0, f.attacker_hp - preContactDamage);
  const counterText = combinedMe
    ? killedBeforeContact
      ? `Enemy city fire destroys this unit (−${preContactDamage} health) before contact, so it deals 0 damage.`
      : skippedAfterLethal
        ? preContactDamage > 0
          ? `Your earlier attacks already destroy the target, so this unit does not fight (takes −${preContactDamage} health from enemy city fire).`
          : 'Your earlier attacks already destroy the target, so this unit does not fight and takes no counterattack.'
        : combinedMe.damage_to_attacker === 0
          ? preContactDamage > 0
            ? `Enemy city fire deals −${preContactDamage} health before contact; an earlier contact round spends the counterattack (0 health in reply).`
            : 'An earlier contact round spends the counterattack, so this unit takes 0 health in reply.'
          : combinedReplyingCount <= 1
            ? attackers > 1 || preContactDamage > 0
              ? `${preContactDamage > 0 ? `Enemy city fire deals −${preContactDamage} health before contact. ` : ''}This unit makes first contact alone and takes the full counterattack (${Math.min(combinedMe.damage_to_attacker, hpBeforeReply)} health).`
              : null
            : `${preContactDamage > 0 ? `Enemy city fire deals −${preContactDamage} health before contact. ` : ''}${combinedReplyingCount - 1} other unit${combinedReplyingCount - 1 === 1 ? '' : 's'} also make${combinedReplyingCount - 1 === 1 ? 's' : ''} contact in this round, so you share the counterattack. ${combinedMe.damage_to_attacker >= fullCounter ? `You lose ${Math.min(combinedMe.damage_to_attacker, hpBeforeReply)} health to it.` : `You lose ${Math.min(combinedMe.damage_to_attacker, hpBeforeReply)} health, not ${fullCounter}.`}`
    : attackers === 1 ? null
      // None of the counterattack reaches you: no line, or "you lose 0 health" reads against a headline loss from city fire (#2114 review).
      : sharedCounter === 0 ? null
      : `${mates.length} other unit${mates.length === 1 ? '' : 's'} also attack${mates.length === 1 ? 's' : ''}, so you share the counterattack. ${sharedCounter === null
        ? 'Until your share is known, this card shows this attack alone.'
        : sharedCounter >= fullCounter ? `You lose ${Math.min(sharedCounter, f.attacker_hp)} health to it.`
        : `You lose ${Math.min(sharedCounter, f.attacker_hp)} health, not ${fullCounter}.`}`;
  return {
    city, defUnit, defOwner, defName, unitLabel, fire, win, winLabel, loss, taken, dealt, verdict, tone: headline.tone, strike,
    preContactDamage,
    combinedReply: combinedMe?.damage_to_attacker ?? 0,
    // The whole-fight block earns its room when a garrison stands under the city or other attacks are pooled; a lone attack on an empty city is already the card above.
    assault: city && assault && (assault.garrison || assault.attacks > 1) ? assault : null,
    counterText,
    ownerName: ownerNameOf(view, defOwner),
    defMax, defAfter, pooledCity, combinedDefDelta, interceptedWithCombined, wallsLoss, headline,
    // The headline already names the loss: the red risk row would only repeat it.
    risk: headline.kind === 'loss' ? null : risk,
    hpAfter, aftermath, lockWarning, rebelWarning,
    fortify: fortified > 0 && unfortified !== null && defUnit
      ? { bonus: fortified, win: unfortified, shoots: defUnit.ranged > 0 }
      : null,
    elsewhereText: city && elsewhere ? `${city.name} fires at the unit with the least health in range: likely your ${elsewhereName} (${elsewhere.hp} health), not this ${unitLabel}.` : null,
    // Only walled cities fire: say so when attacking one that can't, so no shot is expected.
    quiet: !!city && !city.walls && cityFireStatus(view, city) !== null,
  };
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

/** The assault block's words for this model (null when the target is not a city with a pooled assault). */
function assaultText(m: ReturnType<typeof forecastModel>, view: PlayerView, home = false) {
  if (!m.city || !m.assault) return null;
  const g = m.assault.garrison;
  const garrisonName = g ? itemName({ kind: 'Unit', unit: g.kind }, view.players.find((p) => p.id === g.owner)?.faction) : null;
  return assaultSummary(m.assault, m.city.name, garrisonName, home);
}

/** Whether core's pooled assault takes the city this turn: a homecoming then rides in the capture line (#2105 review). */
function capturedNow(m: ReturnType<typeof forecastModel>): boolean {
  return !!m.assault && m.assault.can_capture && m.assault.capture_chance >= 100;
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
        <span className="forecast-assault-name">Each attack</span>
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

/** Plain-language wave summary for a combined field-unit forecast (core `forecast_combined_attack`). */
export function combinedSummary(c: CombinedUnitForecast) {
  const cityFire = c.city_fire ?? [];
  const totalCount = c.attacks.length + cityFire.length;
  const rangedCount = c.attacks.filter((a) => a.attack_kind === 'Ranged' || a.attack_kind === 'Air').length;
  const meleeCount = c.attacks.filter((a) => a.attack_kind === 'Melee').length;
  const title = `Combined (${totalCount} attacks)`;
  const airCount = c.attacks.filter((a) => a.attack_kind === 'Air').length;
  const qualifier = airCount > 1
    ? 'if the air strikes get through and it stays in reach'
    : airCount === 1
      ? 'if the air strike gets through and it stays in reach'
      : 'if it stays in reach';
  const outcome = c.killed_in_ranged
    ? `Destroyed in ranged wave ${qualifier}`
    : c.killed
      ? `Destroyed ${qualifier}`
      : `Survives at ${c.hp_after} health ${qualifier}`;
  const tone: 'good' | 'mid' = c.killed ? 'good' : 'mid';
  const rows: { key: string; label: string; detail: string; note?: string }[] = [];
  if (rangedCount > 0) {
    const hasAir = airCount > 0;
    const hasRanged = c.attacks.some((a) => a.attack_kind === 'Ranged');
    const waveLabel = hasAir && hasRanged ? 'Air & ranged wave' : hasAir ? 'Air strike wave' : 'Ranged wave';
    rows.push({
      key: 'ranged',
      label: `${waveLabel} (${rangedCount})`,
      detail: `−${c.ranged_damage} health`,
      note: meleeCount > 0 && !c.killed_in_ranged ? `(${c.hp_after_ranged} left)` : undefined,
    });
  }
  if (cityFire.length > 0) {
    const names = cityFire.map((cf) => cf.city_name).join(', ');
    rows.push({
      key: 'city-fire',
      label: `${names} city fire`,
      detail: `−${c.city_fire_damage} health`,
      note: '(least health in range)',
    });
  }
  if (meleeCount > 0) {
    const replyingAttackers = c.attacks.filter((a) => a.attack_kind === 'Melee' && a.damage_to_attacker > 0).length;
    rows.push({
      key: 'melee',
      label: `Melee wave (${meleeCount})`,
      detail: c.killed_in_ranged ? '0 damage' : `−${c.melee_damage} health`,
      note: c.killed_in_ranged
        ? '(ranged wave already destroys target)'
        : c.total_reply > 0
          ? `(reply −${c.total_reply}${replyingAttackers > 1 ? ' split' : ''})`
          : undefined,
    });
  }
  return { title, outcome, qualifier, tone, rows, totalCount };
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

/** Spartan melee infantry heal on kills: say so when an eligible Melee unit can destroy military (not a city with HP). */
export function killHeals(view: PlayerView, unit: UnitView, m: ReturnType<typeof forecastModel>): boolean {
  return view.players.find((p) => p.id === unit.owner)?.faction === 'Sparta'
    && !view.rule_experiments?.faction_rules_off?.includes('sparta_kill_heal')
    && unitClass(unit.kind) === 'Melee'
    && !!m.defUnit?.military && !(m.city && m.city.hp > 0);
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
  const spartaKill = killHeals(view, unit, m);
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
          fire={fire?.fire ?? (m.preContactDamage > 0 ? m.preContactDamage : undefined)}
          attack={fire ? fire.attack : m.preContactDamage > 0 ? m.combinedReply : undefined}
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
      {spartaKill && <div className="forecast-foot forecast-note" data-testid="forecast-sparta-kill-heal">A kill restores up to 100 health, shared by your surviving melee infantry that hit the target.</div>}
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
  const spartaKill = killHeals(view, unit, m);
  const combinedText = !m.city && combined ? combinedSummary(combined) : null;
  return (
    <div className="forecast-summary" data-testid="forecast-summary" data-verdict={m.verdict}>
      <div className="forecast-summary-line">
        <b className={`forecast-summary-verdict ${m.tone}`}>{m.headline.title}</b>
        <span>Your <RankMark level={unit.level ?? 0} faction={view.players.find((p) => p.id === unit.owner)?.faction} compact /> {m.unitLabel}: health <b>{f.attacker_hp} → {m.headline.kind === 'loss' ? 'lost' : m.hpAfter}</b></span>
        {!m.interceptedWithCombined && (
          <span><RankMark level={m.defUnit?.level ?? 0} faction={view.players.find((p) => p.id === m.defOwner)?.faction} compact />{m.defName}: health <b>{f.defender_hp} → {m.defAfter}</b></span>
        )}
      </div>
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
      {m.fire && m.city && <div className="forecast-summary-fire bad">City fire: {m.city.name} {f.walls && f.walls.covered > 0 ? 'still ' : ''}fires first, −{m.fire.fire} health</div>}
      {spartaKill && <div className="forecast-summary-line" data-testid="forecast-sparta-kill-heal">A kill restores up to 100 health, shared by your surviving melee infantry that hit the target.</div>}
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
        <span className="fside-hp-word">Health</span> {omitEndingHealth ? <b>{hp}</b> : <>{hp} → {lost ? <b className="fside-lost">lost</b> : <b>{after}</b>}</>}
      </div>
      {!omitEndingHealth && !lost && hp > after && <div className="fside-lost fside-delta">{deltaText ?? `−${hp - after} health`}</div>}
      {fire !== undefined && <div className="fside-split">−{fire} city fire{attack ? `, −${attack} attack` : ''}</div>}
    </div>
  );
}

function CaptureHold({ view, city }: { view: PlayerView; city: PlayerView['cities'][number] }) {
  const line = captureHoldLine(view, city);
  return line && <div className="forecast-vp" data-testid="forecast-hold">{line}</div>;
}

/** Whether capturing this city gives the unit's owner the original-capital VP to hold: it is a rival of the founder and does not hold the city already (core `scoring::capitals_held`). */
function capturePointFor(view: PlayerView, city: { id: number; owner: number; original_capital?: boolean; original_capital_of?: number | null }, captor: number): boolean {
  const mark = capitalMark(view, city);
  if (!mark || mark.own || mark.teammate || city.owner === captor) return false;
  const captorTeam = view.players.find((p) => p.id === captor)?.team;
  return captorTeam === undefined || view.players.find((p) => p.id === mark.founder)?.team !== captorTeam;
}
