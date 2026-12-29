// The combat forecast's words and numbers, with no JSX: what a fight does, said once and shared by the desktop forecast
// card (ui/ForecastCard.tsx), the air wing's target list (ui/AirWing.tsx) and the phone's target tags and forecast strip
// (map/targetTags.ts, mobile/trays/ForecastStrip.tsx), so they never disagree. Combat has no roll (rules 103): each
// chance is 0 or 100.
import { ownerName as ownerNameOf } from './barbarians';
import { empireIfMet, factionIfMet, unmetPlayer } from './empires';
import { freedFor } from './foreignCity';
import { withThe } from './resources';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Hex, Order, PlayerView, UnitView } from './types';
import { attacksInMelee, itemName } from './data';
import { assaultAlongside } from './map/battlePreview';
import { capitalMark } from './capitalMark';
import { cityFireStatus } from './format';
import { defenderAt, exactOdds, damage } from './combat';
import { peakAttackCost, previewPath } from './path';
import { attackAftermath } from './aftermath';
import { CITY_DESTROYED, liberationLine, assaultSummary, attackerRisk, lastCityWarning, occupationLockWarning, cityFireOutcome, cityShotTarget, cityStrikeWarning, celticSack, forecastWinLabel, homecoming, homecomingLine } from './ui/forecastWarnings';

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
  /** Who takes more damage, with both numbers: "You take more damage: you lose 37 health; the Spearman loses 23 health." */
  detail: string;
  /** The title's own claim: good when the target dies or the city falls, bad when your unit may die, even otherwise (UI review, PR 157). */
  tone: 'good' | 'bad' | 'even';
  /** The HP trade, which colours the detail line with a ▲/▼ sign: good when you deal more, bad when you take more. */
  tradeTone: 'good' | 'bad' | 'even';
  kind: 'win' | 'loss' | 'survive';
};

/** The forecast's win label as an action on this target: "destroy the Spearman", "capture Rome". */
export function winAction(winLabel: string, defName: string, cityName: string | null, sacked = false, freed = false): string {
  // A Celtic capture burns the city (core `rules/battle.rs`): it is sacked, never held.
  if (/capture/.test(winLabel)) return `${sacked ? 'sack' : freed ? 'free' : 'capture'} ${cityName ?? defName}`;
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
  /** A teammate's strike could meet that Air Defence first (`air_defence_teammate`): the words say "may". */
  mayPass?: boolean;
  /** With `mayPass`: what this strike takes off the Walls and the health if it lands. Omitted when that is not known. */
  through?: { walls: number; health: number };
  /** A Celtic capture: the city burns for Gold (the core sends `sack_gold`). */
  sacked?: boolean;
  /** A friend's city: it goes back to them. */
  freed?: boolean;
  /** The Walls and health figures are the whole pooled assault on the city, not this attack alone (#2114 review). */
  pooled?: boolean;
  /** The city owner's name for its Walls ("Alpine Redoubt"); "Walls" when omitted (#2183). */
  wallsName?: string;
  /** The city is at 0 health, so the hit lands on the garrison inside it: the damage line names that unit, not the city (#2167).
   *  Written with the city's name ("Thessalonica's Spearman garrison"), never "its": one title this line sits under names your
   *  own unit. "Spearman garrison" is the one name the whole-fight block below uses too (#2180). */
  garrisonHit?: boolean;
}): ForecastHeadline {
  const action = winAction(p.winLabel, p.defName, p.cityName, p.sacked, p.freed);
  const target = p.garrisonHit && p.cityName ? `${p.cityName}'s ${p.defName} garrison` : p.cityName ?? `the ${p.defName}`;
  const walls = p.wallsLose ?? 0;
  const theyTotal = p.theyLose + walls;
  const tradeTone: ForecastHeadline['tone'] = p.youLose > theyTotal ? 'bad' : theyTotal > p.youLose ? 'good' : 'even';
  // A walled city's loss names its Walls as the thing that loses health: "Berlin's Walls lose 9 health" (and the city's own
  // health, once a hit gets past them). "Berea loses 14 Alpine Redoubt" read as if the city lost a building (#2539).
  const wallsName = p.wallsName ?? 'Walls';
  const wallsHit = (hit: number, health: number) => `${p.cityName ?? target}'s ${wallsName} ${wallsName === 'Walls' ? 'lose' : 'loses'} ${hit} health${health > 0 ? ` and the city loses ${health} health` : ''}`;
  const theirs = walls > 0 ? wallsHit(walls, p.theyLose) : null;
  // "Your attacks take 32 health from the Walls and 9 from the city" (#2539: "take 32 Alpine Redoubt" read as taking a building).
  // The card already names the city, and its name here cost the tallest card a line.
  const pooledTake = walls > 0
    ? `${walls} health from the ${wallsName}${p.theyLose > 0 ? ` and ${p.theyLose} from the city` : ''}`
    : p.theyLose > 0 ? `${p.theyLose} health from ${target}` : '';
  const detail = p.pooled && pooledTake
    // Your unit's own loss is in its column and the city-fire line: the headline says what the whole assault does (#2114 review).
    ? `Your attacks take ${pooledTake}.`
    : walls > 0
    ? p.youLose > theyTotal
      ? `You take more damage: you lose ${p.youLose} health; ${theirs}.`
      : `You deal more damage: ${theirs}; you lose ${p.youLose > 0 ? p.youLose : 'no'} health.`
    : p.youLose <= 0
    ? `You deal more damage: ${target} loses ${p.theyLose} health; you lose no health.`
    : p.youLose > p.theyLose
      ? `You take more damage: you lose ${p.youLose} health; ${target} loses ${p.theyLose} health.`
      : p.theyLose > p.youLose
        ? `You deal more damage: ${target} loses ${p.theyLose} health; you lose ${p.youLose} health.`
        : `An even trade: you each lose ${p.youLose} health.`;
  // Combat has no roll (rules 103): each chance is 0 or 100, so the outcome is certain.
  if (p.intercepted && p.mayPass) {
    // Both outcomes: only the bad one made a strike that may well land read as pointless (#2539).
    const t = p.through;
    const lands = !t || t.walls + t.health <= 0 ? '' : ` If not, ${t.walls > 0 ? wallsHit(t.walls, t.health) : `${target} loses ${t.health} health`}.`;
    return p.loss >= 100
      ? { kind: 'loss', tone: 'bad', tradeTone: 'bad', detail: `If Air Defence stops the strike, ${target} takes no damage.${lands}`, title: `Your ${p.unitLabel} may be destroyed` }
      : { kind: 'survive', tone: 'bad', tradeTone: 'bad', detail: lands ? `If Air Defence stops it, you lose ${p.youLose} health.${lands}` : `If Air Defence stops it, your ${p.unitLabel} loses ${p.youLose} health and ${target} takes no damage.`, title: 'Air Defence may stop the strike' };
  }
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
  // When the attack captures the city, a red "You take more damage" comparison (e.g. losing 16 health to finish a 1-health city)
  // sends a mixed signal next to the green capture headline: state your unit's own cost plainly instead (#2159).
  if (p.win >= 100 && !!p.cityName && /capture/.test(p.winLabel)) {
    const captureDetail = p.pooled && pooledTake
      ? detail
      : `Your ${p.unitLabel} ${p.youLose > 0 ? `loses ${p.youLose} health` : 'takes no damage'}.`;
    return { kind: 'win', tone: 'good', tradeTone: p.pooled || p.youLose <= 0 ? 'good' : 'even', detail: captureDetail, title: `You will ${action}` };
  }
  if (p.win >= 100) return { kind: 'win', tone: 'good', tradeTone, detail, title: `You will ${action}` };
  const title = p.cityName && (!p.garrisonHit || /capture|0 health/.test(p.winLabel)) ? `${p.cityName} holds this turn` : 'Both units survive';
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

export function forecastModel(f: BattleForecast, ranged: boolean, view: PlayerView, unit: UnitView, target: Hex, orders: Order[], assault: CityAssaultForecast | null = null, partners: readonly PartnerForecast[] | null = null, combined: CombinedUnitForecast | null = null) {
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
  const destroyed = !!assault?.city_destroyed;
  const pooledReply = destroyed || (!ranged && !!assault && assault.attacks > 1);
  const sharedCounter: number | null = combinedMe ? combinedMe.damage_to_attacker
    : pooledReply ? assault?.reply ?? 0
    : attackers === 1 ? fullCounter
    : city ? assault?.reply ?? null
    : Math.trunc(reply / attackers) + (strongest.unit === unit.id ? reply % attackers : 0);
  const shared = combinedMe
    ? attackers > 1 || combinedMe.damage_to_attacker !== fullCounter || preContactDamage > 0 || killedBeforeContact || skippedAfterLethal
    : pooledReply || (attackers > 1 && sharedCounter !== null);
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
    // A city on 0 health: the garrison takes every queued attack directly, so its column pools them too (#2682).
    : assault?.garrison && assault.garrison.unit === defUnit?.id ? assault.garrison.hp_after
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
  // Walls that take the whole hit leave the city's own health as it was: no "200 → 200" on the card or the touch summary (#2696).
  const wallsTakeAll = wallsLoss > 0 && defAfter === f.defender_hp;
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
        ? `This attack can deal up to ${dealt} damage.`
        : `This attack deals ${dealt} damage.`
      : combinedRawPotential
        ? youLose <= 0
          ? `This attack can deal up to ${dealt} damage; you lose no health.`
          : `This attack can deal up to ${dealt} damage; you lose ${youLose} health.`
        : youLose <= 0
          ? `This attack deals ${dealt} damage; you lose no health.`
          : `This attack deals ${dealt} damage; you lose ${youLose} health.`
    : null;
  // The defender's column (the city, or a fallen city's garrison) pools every attack queued on it this turn: the words say so (#2114 review).
  const pooledCity = !!assault && !!city && assault.attacks > 1 && (!defUnit?.military || assault.garrison?.unit === defUnit.id);
  // What a strike that a teammate's may shield does if it lands: this strike alone, so not with other attacks on the same target.
  const throughWalls = city && !defUnit?.military ? f.walls?.expected_damage ?? 0 : 0;
  const through = intercept && f.air_defence_teammate && !pooledCity && !combined
    ? { walls: throughWalls, health: Math.min(f.defender_hp, Math.max(0, f.expected_damage_to_defender - throughWalls)) }
    : undefined;
  // An omitted pool amount is authoritative (including on older hosts). While it loads,
  // never quote the lone melee amount if another attack could change it.
  const sackGold = assault ? assault.sack_gold
    : !ranged && f.sack_gold != null && !mates.length && !assaultAlongside(view, unit.id, target, orders).some((a) => a.unit !== unit.id)
      ? f.sack_gold : undefined;
  const sacked = sackGold != null || (!!city && celticSack(view, city, unit.owner));
  const takenNow = assault ? assault.can_capture && assault.capture_chance >= 100
    : !ranged && win >= 100 && /capture/.test(winLabel);
  // A friend's city goes back to them, so nothing a capture brings applies (core `forecast::freed_for`).
  const freed = city && !destroyed && !ranged && attacksInMelee(unit.kind) ? freedFor(view, city) : null;
  const freedTo = freed === null ? null : withThe(empireIfMet(view, freed));
  const baseHeadline = forecastHeadline({
    win, loss, winLabel, unitLabel, defName, cityName: city?.name ?? null,
    youLose, theyLose: !city && combined ? ownDefLoss : f.defender_hp - defAfter, ranged,
    wallsLose: wallsLoss, intercepted: !!intercept, mayPass: f.air_defence_teammate, through, sacked, freed: freedTo !== null,
    pooled: pooledCity, garrisonHit: !!city && !!defUnit?.military,
    wallsName: city ? itemName({ kind: 'Building', building: 'Walls' }, factionIfMet(view, city.owner)) : undefined,
  });
  const combinedTradeTone: ForecastHeadline['tradeTone'] = loss >= 100
    ? 'bad'
    : youLose > dealt ? 'bad' : dealt > youLose ? 'good' : 'even';
  // The card opens with what happens, in words (user, 2026-11-25: a new player read "Risky, 0% / 0%" and had no idea what it meant).
  const headline: ForecastHeadline = destroyed && city
    ? { ...baseHeadline, kind: 'survive', title: `Destroys ${city.name}`, tone: 'even' }
    : killedBeforeContact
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
  // A melee winner advances onto the defender's tile, so what waits there next turn is part of the headline (p881 horseman).
  // The forecast assumes a fortified defender stays fortified. A ranged unit that fires first loses
  // it (core `rules/battle.rs`: an attacker's fortify is cleared), and the p881 Archer did.
  const fortified = defUnit && !ranged ? f.defender_strength.parts.find(([label, amount]) => label === 'Fortified' && amount > 0)?.[1] ?? 0 : 0;
  const unfortified = fortified > 0
    ? exactOdds(f.attacker_strength.total, f.defender_strength.total - fortified, Math.max(1, f.attacker_hp - (fire?.fire ?? 0)), f.defender_hp, false).win
    : null;
  // A unit its own fight destroys (or that is skipped after lethal earlier waves) never advances, so it has no aftermath.
  const peak = !ranged && peakAttackCost(view, unit, target) !== null
    ? 'Your unit stays beside the Mountain even if it wins.' : null;
  const approach = peak ? previewPath(view, unit.pos, target, orders, unit.id) : null;
  const landing = !peak ? target : approach?.length === 1 ? unit.pos : approach?.at(-2);
  const aftermath = ranged || !landing || loss >= 100 || skippedAfterLethal ? null
    : attackAftermath(view, unit, target, f, hpAfter, win > 0 || (unfortified ?? 0) > 0, unfortified, landing);
  // Occupation lock experiment: a capture that can happen this turn also locks the capturing unit and freezes the city.
  // Taking an empire's last city eliminates it, which lifts the occupation lock at once: only one of the two rows applies.
  const rebelWarning = city && assault?.can_capture && assault.capture_chance > 0 ? lastCityWarning(view, city) : null;
  // A sacked city burns: no garrison stays, so no lock.
  const exposed = (assault ?? f).garrison_at_risk;
  const lockWarning = exposed ? 'Visible ranged units can kill your new garrison next turn. Send relief or lose the city.'
    : !rebelWarning && !sacked && city && assault?.can_capture && assault.capture_chance > 0 ? occupationLockWarning(view, unit, city) : null;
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
            : `${preContactDamage > 0 ? `Enemy city fire deals −${preContactDamage} health before contact. ` : ''}${combinedReplyingCount - 1} other unit${combinedReplyingCount - 1 === 1 ? '' : 's'} also make${combinedReplyingCount - 1 === 1 ? 's' : ''} contact in this round, so you share the counterattack: ${Math.min(combinedMe.damage_to_attacker, hpBeforeReply)} health${combinedMe.damage_to_attacker >= fullCounter ? '' : `, not ${fullCounter}`}.`
    : attackers === 1 ? null
      // None of the counterattack reaches you: no line, or "you lose 0 health" reads against a headline loss from city fire (#2114 review).
      : sharedCounter === 0 ? null
      : `${mates.length} other unit${mates.length === 1 ? '' : 's'} also attack${mates.length === 1 ? 's' : ''}, so you share the counterattack${sharedCounter === null
        ? '. Until your share is known, this card shows this attack alone.'
        : `: ${Math.min(sharedCounter, f.attacker_hp)} health${sharedCounter >= fullCounter ? '' : `, not ${fullCounter}`}.`}`;
  // Core's table starts with the unit's name as its people call it: a stranger's says the plain kind, as `defName` does (#2805).
  // A city's has its Walls under their own name too.
  const plain = defUnit ? { kind: 'Unit' as const, unit: defUnit.kind } : { kind: 'Building' as const, building: 'Walls' as const };
  const peoples = unmetPlayer(view, defOwner) ? itemName(plain, view.players.find((p) => p.id === defOwner)?.faction) : null;
  const theirs = peoples === null ? f.defender_strength
    : { ...f.defender_strength, parts: f.defender_strength.parts.map(([label, n]): [string, number] => [label.replace(peoples, itemName(plain)), n]) };
  // The two strengths that fight: a strike an Air Defence stops is its duel with the Air Defence, never with the target.
  const strengths = intercept
    ? { you: { total: intercept.striker_strength, parts: intercept.striker_parts ?? [] }, them: { total: intercept.interceptor_strength, parts: intercept.interceptor_parts ?? [] } }
    : { you: f.attacker_strength, them: theirs };
  return {
    strengths, intercepted: !!intercept,
    city, defUnit, defOwner, defName, unitLabel, fire, win, winLabel, loss, taken, dealt, verdict, tone: headline.tone, strike,
    preContactDamage,
    // The whole-fight block earns its room when a garrison stands under the city or other attacks are pooled; a lone attack on an empty city is already the card above.
    assault: city && assault && (assault.garrison || assault.attacks > 1) ? assault : null,
    counterText,
    ownerName: unmetPlayer(view, defOwner) ? 'Unknown empire' : ownerNameOf(view, defOwner),
    defMax, defAfter, pooledCity, sharedCounter, combinedDefDelta, interceptedWithCombined, wallsLoss, wallsTakeAll, headline,
    // The headline already names the loss: the red risk row would only repeat it.
    risk: headline.kind === 'loss' ? null : risk,
    hpAfter, peak, aftermath, lockWarning, rebelWarning,
    // The words say "sack".
    sacked, sackGold, takenNow,
    // A city you founded comes home with its full population when you retake it (#2105).
    home: !destroyed && !!city && homecoming(city, unit, ranged),
    /** Whom this attack frees the city for, by name; null for an ordinary capture. */
    freedTo,
    homeLine: destroyed || !city ? null : freedTo ? `If you take it, ${city.name} returns to ${freedTo}.` : homecomingLine(city, unit, ranged),
    fortify: fortified > 0 && unfortified !== null && defUnit
      ? { bonus: fortified, win: unfortified, shoots: defUnit.ranged > 0 }
      : null,
    elsewhereText: city && elsewhere ? `${city.name} fires at the unit with the least health in range: likely your ${elsewhereName} (${elsewhere.hp} health), not this ${unitLabel}.` : null,
    // Only walled cities fire: say so when attacking one that can't, so no shot is expected.
    quiet: !!city && !city.walls && cityFireStatus(view, city) !== null,
  };
}

/**
 * Your unit's health loss split into what fires before the fight and what the fight itself costs ("−27 city fire, −13 attack").
 * The two always sum to the loss in your column: the attack part is that loss less the fire, so a shared counterattack shows your
 * share, never the unshared counter (UI review of #2114). Null when nothing fires first; the card shows the line only when
 * the attack part is above 0.
 */
export function healthSplit(f: BattleForecast, m: ReturnType<typeof forecastModel>): { fire: number; attack: number } | null {
  const before = m.fire?.fire ?? (m.preContactDamage > 0 ? m.preContactDamage : null);
  if (before === null) return null;
  const fire = Math.min(before, f.attacker_hp);
  return { fire, attack: Math.max(0, f.attacker_hp - m.hpAfter - fire) };
}

/** The assault block's words for this model (null when the target is not a city with a pooled assault). `home`: a city you
 * founded, which comes home with its full population (`homecoming`, #2105). */
export function assaultText(m: ReturnType<typeof forecastModel>, view: PlayerView, home = false) {
  if (!m.city || !m.assault) return null;
  const g = m.assault.garrison;
  const garrisonName = g ? itemName({ kind: 'Unit', unit: g.kind }, factionIfMet(view, g.owner)) : null;
  // The defender's column has its health already, unless it shows a strike an Air Defence stops while other attacks land.
  const summary = assaultSummary(m.assault, m.city.name, garrisonName, home, m.sacked, m.defAfter === m.assault.city_hp_after);
  if (m.assault.liberated_to != null) {
    const freed = capturedNow(m);
    summary.capture = liberationLine(view, m.city.name, m.assault.liberated_to, freed);
    summary.captureTone = freed || m.assault.liberated_to === view.me ? 'good' : 'plain';
  }
  // A fallen city's garrison is that column itself, so it gets no second row (#2682).
  const own = !!g && m.defUnit?.id === g.unit && m.defAfter === g.hp_after;
  // A row whose health does not change says nothing: the capture line already says what the garrison keeps (#2696).
  return { ...summary, rows: summary.rows.filter((r) => r.hp !== r.after && !(own && r.key === 'garrison')) };
}

/** Whether core's pooled assault takes the city this turn: a homecoming then rides in the capture line (#2105 review). */
export function capturedNow(m: ReturnType<typeof forecastModel>): boolean {
  return !!m.assault && m.assault.can_capture && m.assault.capture_chance >= 100;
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

/** Whether capturing this city gives the unit's owner the original-capital VP to hold: it is a rival of the founder and does not hold the city already (core `scoring::capitals_held`). */
export function capturePointFor(view: PlayerView, city: { id: number; owner: number; original_capital?: boolean; original_capital_of?: number | null }, captor: number): boolean {
  const mark = capitalMark(view, city);
  if (!mark || mark.own || mark.teammate || city.owner === captor) return false;
  const captorTeam = view.players.find((p) => p.id === captor)?.team;
  return captorTeam === undefined || view.players.find((p) => p.id === mark.founder)?.team !== captorTeam;
}

/** What a strike that lands does, for the target picker: a certain result named as the card names it ("Drops it to 0
 * health" at a city), else the damage, with a walled city's Walls apart from its health. */
/** `walls`: the city owner's name for its Walls ("Alpine Redoubt"). */
export function strikeOutcome(f: BattleForecast, city: boolean, walls = 'Walls'): string {
  // Rules 141: nothing defends it, so the strike blows it up: a camp at once, a city one population at a time.
  if (f.bombard) return f.bombard.camp ? 'Destroys the camp (no Gold)' : f.bombard.destroys ? 'Destroys the city' : `−${f.bombard.population_lost} population`;
  // Rules 147: the strike outlasts the fallen city's garrison, and the rest of it reaches the people.
  if (f.spill) return f.spill.destroys ? 'Destroys the garrison and the city' : `Destroys the garrison · −${f.spill.population_lost} population`;
  if (f.win_chance >= 100) {
    const label = forecastWinLabel(f, city, true, true);
    return label === 'destroy it' ? 'Destroys it' : label === 'destroy the garrison' ? 'Destroys the garrison' : 'Drops it to 0 health';
  }
  const wallsHit = city ? Math.min(f.walls?.expected_damage ?? 0, f.expected_damage_to_defender) : 0;
  const health = f.expected_damage_to_defender - wallsHit;
  if (wallsHit === 0 && health <= 0) return 'No damage';
  return [wallsHit > 0 ? `−${wallsHit} ${walls}` : null, health > 0 ? `−${health} ${city ? 'city health' : 'health'}` : null]
    .filter(Boolean).join(' · ');
}

/** The phone's target tag: the expected result of attacking this target, as a number and a mark (02-spec.md, Attack and
 * the forecast). `kill`: the target is destroyed (or a city falls to 0 health or is captured); `loss`: your unit is
 * destroyed (drawn with ▼; both destroyed reads `−44 ✕`); `stopped`: an Air Defence stops a strike the plane survives;
 * `hit`: both stand. Combat is exact (rules 103): each chance is 0 or 100. */
export interface TargetTag { text: string; tone: 'kill' | 'hit' | 'loss' | 'stopped' }

export function targetTag(f: BattleForecast, m: ReturnType<typeof forecastModel> | null): TargetTag {
  // Rules 141: nothing defends it, so a hit takes population, and the last one (or an empty camp) is destroyed.
  if (m?.assault?.city_destroyed) return { text: '✕', tone: 'kill' };
  if (f.bombard) return f.bombard.camp || f.bombard.destroys ? { text: '✕', tone: 'kill' } : { text: `−${f.bombard.population_lost}`, tone: 'hit' };
  const lost = (m ? m.loss : f.loss_chance) >= 100;
  if (f.air_defence) return { text: f.air_defence_teammate ? 'Stopped?' : 'Stopped', tone: lost && !f.air_defence_teammate ? 'loss' : 'stopped' };
  const walls = m ? m.wallsLoss : 0;
  // When other attacks are pooled on a city, match the forecast strip's pooled Walls and health figures (#2159).
  const pooledHpLoss = m?.pooledCity ? Math.max(0, f.defender_hp - m.defAfter) : null;
  const dealt = pooledHpLoss !== null ? walls + pooledHpLoss : m ? m.dealt : f.expected_damage_to_defender;
  const killed = (m ? m.win : f.win_chance) >= 100;
  if (killed) return { text: `−${dealt} ✕`, tone: lost ? 'loss' : 'kill' };
  if (lost) return { text: `−${dealt}`, tone: 'loss' };
  // A walled city takes the hit on its Walls first: the tag says so when the health is untouched.
  if (walls > 0 && (pooledHpLoss !== null ? pooledHpLoss === 0 : dealt <= walls)) return { text: `Walls −${walls}`, tone: 'hit' };
  // Past the Walls, the number is the city's health lost, as on the strip's health bar (the Walls' share is in the strip).
  return { text: `−${pooledHpLoss ?? Math.max(0, dealt - walls)}`, tone: 'hit' };
}

/** One side of the phone's forecast strip: health before and after (a lost side says so), and a city's Walls first. */
export interface StripSide {
  name: string; hp: number; after: number; max: number; lost: boolean; walls: { hp: number; after: number; max: number } | null;
}

/** Why a strike lands on a city whose Air Defence stops one strike a turn. With a teammate's older aircraft in reach, the one stopped may be theirs. */
export const airDefenceSpentText = (f: BattleForecast): string | null =>
  !f.air_defence_spent ? null : f.air_defence_teammate ? 'Air Defence stops another strike, not this one.' : 'Air Defence stops your other strike, not this one.';

/** The phone's forecast strip, from the same model as the desktop card: the outcome in words, both sides as numbers on
 * health bars, the strengths for "Why?", and the one order the strip gives. */
export interface ForecastStrip {
  /** `later`: a melee route that reaches the target on a later turn (no fight this turn); `bombard`: rules 141. */
  mark: 'win' | 'loss' | 'survive' | 'later' | 'bombard';
  title: string;
  tone: 'good' | 'bad' | 'even';
  /** One plain line under the title when the numbers cannot say it (a later attack, a bombardment). */
  line: string | null;
  you: StripSide | null;
  them: StripSide | null;
  strength: [number, number] | null;
  verb: 'Attack' | 'Ranged Attack' | 'Bombard' | 'Strike' | 'Move';
}

export function forecastStrip(f: BattleForecast, m: ReturnType<typeof forecastModel>, o: { ranged: boolean; air?: boolean; reachTurns?: number; canShoot?: boolean; doomed?: boolean; bombard?: { title: string; detail: string } | null }): ForecastStrip {
  const verb: ForecastStrip['verb'] = o.air ? 'Strike' : f.bombard && m.sackGold == null ? 'Bombard' : o.ranged ? 'Ranged Attack' : 'Attack';
  if (f.bombard && o.bombard && m.sackGold == null) return { mark: 'bombard', title: o.bombard.title, tone: 'good', line: o.bombard.detail, you: null, them: null, strength: null, verb };
  if (!o.ranged && o.reachTurns && o.reachTurns > 1) {
    return { mark: 'later', title: laterAttackTitle(!!o.canShoot), tone: 'even', line: o.doomed ? null : laterAttackText(m.unitLabel, m.city ? m.city.name : `the enemy ${m.defName}`, o.reachTurns), you: null, them: null, strength: null, verb: 'Move' };
  }
  const lost = m.loss >= 100;
  // A Celtic capture sacks the city (rules 160: the core sends no sack for an original capital, which cannot burn).
  const sack = m.city && m.takenNow && m.sackGold != null ? (m.sackGold > 0 ? `The city burns: +${m.sackGold} Gold.` : 'The city burns.') : null;
  // A city you founded comes home whole (#2105): said with the capture, or as "If you take it" when it holds, as on the desktop card.
  const taken = m.win >= 100 && /capture/.test(m.winLabel);
  const home = taken && m.freedTo ? `It returns to ${m.freedTo}.` : taken && m.home ? 'It keeps its full population (you founded it).' : m.homeLine;
  // Why a strike on a defended city fails or gets through. A stopped one the aircraft survives has it as its title.
  const airDefence = airDefenceSpentText(f) ?? (m.intercepted && (lost || f.air_defence_teammate) ? m.headline.detail : null);
  const cityHeld = !!m.city && !(m.defUnit && m.defUnit.military);
  const walls = cityHeld && f.walls && (f.walls.max_hp ?? 0) > 0 ? { hp: f.walls.hp ?? 0, after: (f.walls.hp ?? 0) - m.wallsLoss, max: f.walls.max_hp ?? 0 } : null;
  return {
    mark: m.headline.kind, title: m.headline.title, tone: m.tone, line: m.assault?.city_destroyed ? CITY_DESTROYED : airDefence ?? sack ?? home ?? m.peak, verb,
    you: { name: m.unitLabel, hp: f.attacker_hp, after: lost ? 0 : m.hpAfter, max: 100, lost, walls: null },
    // A unit the attack destroys is lost; a city keeps its tile at 0 health (or is captured: the title says which).
    them: { name: m.defName, hp: f.defender_hp, after: m.defAfter, max: m.defMax, lost: !!m.assault?.city_destroyed || (!cityHeld && m.win >= 100), walls },
    strength: [m.strengths.you.total, m.strengths.them.total],
  };
}
