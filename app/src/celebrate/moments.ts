import { cityChangedHands, cityReturn } from '../cityChanges';
import type { Alarm } from './alarms';
import type { UnitIntroCard } from './unitIntroModel';
import { pluralName, upperFirst, verbFor } from '../plural';
import type { NamingCard } from './naming';
import type { BuildingKind, CityView, Event, Faction, Hex, PlayerId, PlayerView, ProductionItem, Resource, RuinResearch, RuinReward, TeamId, TileContestRule, TreatyKind, UnitKind, Wonder } from '../types';
import { ageName, BUILDING_NAME, BUILDING_STATS, buildingCardStats, RULES, techName, isGreatWork, itemName, wallLevelLabel, isNoGoldPlayer, eraWords } from '../data';
import { isIndustryMode } from '../industry';
import { TECH_QUOTE } from '../techQuotes';
import { claimedTile, growthUnlocks } from '../milestones';
import { yieldsText } from '../cityProgress';
import { empireIfMet, empireLocation, empireNameOf, empireOfPlayer, empireTitle, knownPlayers, placeName, UNKNOWN_EMPIRE, unmetTeam, upkeepWaiver, type EmpireLocation } from '../empires';
import { isBarbarian } from '../barbarians';
import { distance, fromOffset, hexAt, hexEq } from '../hex';
import { turnsWord } from '../victoryHold';
import { allianceUpkeep } from '../treaties';
import { unlockCardFor, type UnlockCard } from './unlockCard';
import { eraUpCardFor, type EraUpCard } from './eraUp';
import { droppedWords, missionText, missionTree, payerWords, prizeGiven, type MissionText } from '../missions/catalog';
import { missionNode, missionSummary, standWords, viewOf, winRule, type Slot } from '../missions/model';
import { eraName } from '../ui/eraResearch';
import { KEPT, ownHeldWith, vpCardFor, type VpCard, type VpGain } from './vpCards';
import { WONDER_INFO, wonderArt, wonderBonusSentence, wonderDiscoveryLine, wonderRewardText } from '../wonders';
import { isAircraft, readyNotice } from '../airText';
import { revealedByTech, withThe } from '../resources';
import { isOccupied, offerAct } from '../limitedWars';
import { othersLost } from '../buyCity';
import { LOSSES_KICKER, LOSSES_TIER, lossesCard, type LossEntry } from './losses';
import { GOAL_CITY_ICON, tombSites } from '../goalCities';

export type Tier = 'minor' | 'notable' | 'major' | 'legendary';
export type Counter = 'gold' | 'science' | 'population' | 'vp';
export const TIER_ORDER: Record<Tier, number> = { minor: 0, notable: 1, major: 2, legendary: 3 };
export const DURATION: Record<Tier, number> = { minor: 1000, notable: 3500, major: 5000, legendary: 6000 };
export const RAIDER_SACK_KICKER = 'A city sacked';
/**
 * The engraved emblem a reward kind wears on its card (`assets/rewards/`). A faction goal wears its goal mark
 * (the Royal Tomb standing wears `emblem-tomb` through `goalMark`), or else the player's faction crest.
 */
export type Emblem = 'camp' | 'hall' | 'ruin' | 'captured' | 'founded' | 'growth' | 'milestone' | 'greatwork' | 'tech' | 'tomb';
/** One thing a reward gave you: a yield or item icon (`yield-gold`, `unit-scout`) and its text ("+50 Gold"). */
export interface Gain { icon: string; text: string }
/** The two missions an Age brings in your people's tree. `win`: the first pair repeats how the game is won (#3566). */
export interface ChapterCard { faction: Faction; tree: string; ageName: string; age: number; missions: MissionText[]; rule: string; win?: string;
  /** The pair before, shown because the Age's own is locked: the first that can begin, and where each stands when only one can. */
  earlier?: { first: Slot; stands?: string[] } }
export interface Moment {
  id: string; eventIndex: number; tier: Tier; owner: PlayerId; faction: Faction;
  /** About an empire this seat has not met: the card wears a "?" in place of its crest and never names it. */
  unknown?: boolean;
  partner: boolean; at: Hex | null; title: string; effect: string; lore: string;
  details: string[]; deltas: { counter: Counter; amount: number }[]; loss?: boolean;
  scout?: { unit: number; to: Hex }; kicker?: string;
  /** Your own finished technology: the centred unlock card, which waits for you rather than timing out. */
  unlock?: UnlockCard;
  unitIntro?: UnitIntroCard;
  /** Your unit earned its name this turn: the naming ceremony (`NamingCeremony`), held like the unit intro. */
  naming?: NamingCard;
  /** Only the viewer completing a current world wonder opens its film and held reward card. */
  wonder?: BuildingKind;
  /** Only the viewer discovering a natural wonder opens its discovery film and held reward card. */
  naturalWonder?: Wonder;
  /** The viewer's team knocked this rival out of the game: one held scene over its film (`fall/<faction>`), or a card without one. */
  eliminated?: Faction;
  /** A natural wonder card already claimed by another empire: a tap beside it closes it. */
  noReward?: boolean;
  /** Your own entry into a new era: held like the unlock card (phase C replaces its rendering, `EraUpTakeover`). */
  eraUp?: EraUpCard;
  /** Mission trees: an Age opened a chapter of your own tree (its two missions). Waits for you. */
  chapter?: ChapterCard;
  /** First contact with another empire: the full-screen meeting (`MeetingTakeover`), held like the era-up. */
  meeting?: MeetingCard;
  /** Your team gained VP: the full-screen victory point takeover (`VpTakeover`), held like the era-up and never folded away. */
  vp?: VpCard;
  /** Your team lost this many VP: a sober card that is never folded into "+N more". */
  vpLost?: number;
  /** Barbarians looted or burned one of your own cities: the raid film (`RaidFilm`), held, played before that city's card the first time only. */
  raid?: true;
  /** A treaty took effect for your team: the card shows both empires' crests either side of its emblem, and any deal Gold. */
  treaty?: TreatyCard;
  emblem?: Emblem;
  /** What you won, listed in full under the title (camps and ruins); other cards state `effect` alone. */
  gains?: Gain[];
  art?: string;
  /** The revealed resource; its medallion is resolved by the card renderer. */
  resource?: Resource;
  /** A unit's painted miniature as the card's picture (the card resolves the image: this module stays free of Vite-only imports). */
  unit?: { kind: UnitKind; faction?: Faction };
  /** The card's picture is this faction's paired people portrait, greyed: the empire that lost the city. */
  frame?: Faction;
  /** A VP seal on the picture: the points this card scores (signed by `loss`). */
  seal?: number;
  /** A goal's mark (`goal-colonia`, `goal-royal-tomb`): the card's medallion, with the empire's crest as its corner badge. */
  goalMark?: string;
  /** The city a wonder card is about, shown under its title (the kicker names the event). */
  place?: string;
  /** Keep `.moment-details` visible on short windows (1000x600). */
  keepDetails?: true;
  /**
   * The turn's Losses card (`losses.ts`): each loss, a tap shows it on the map. It is not part of the story: it stays
   * beside it until closed or the next turn resolves, owns no Return key and is never folded into "+N more".
   */
  losses?: LossEntry[];
}

/** A treaty that took effect for the viewer's team this turn (an accepted offer), with the Gold its deal moved. */
export interface TreatyCard {
  kind: TreatyKind;
  /** The two empires' leaders, the viewer's team first. */
  ours: { id: PlayerId; faction: Faction };
  theirs: { id: PlayerId; faction: Faction };
  /** Deals: the Gold that changed hands, from the viewer's side ("+40 Gold from Athens", "−40 Gold to the Celts"). */
  gold?: { amount: number; received: boolean; text: string };
  /** An Alliance: the Gold a turn the viewer starts paying now; 0 while it is waived. */
  upkeep?: number;
}

/** An Alliance's upkeep on its signing card and strip; null for the other treaties. */
export const treatyUpkeep = (t: TreatyCard | undefined): string | null =>
  t?.upkeep === undefined ? null : t.upkeep ? `Upkeep −${t.upkeep} Gold a turn` : 'No upkeep for now';

/**
 * An offer between the viewer's team and another that was accepted at `index` (core `ProposalAccepted`,
 * then `GoldGiven` when its deal moved Gold, then the treaty's own event): one small card, never a takeover.
 */
export function treatyMoment(events: readonly Event[], index: number, viewer: PlayerId, after: PlayerView, before: PlayerView | null = null): Omit<Moment, 'id' | 'eventIndex' | 'owner' | 'faction' | 'partner'> | null {
  const e = events[index];
  if (e?.type !== 'ProposalAccepted') return null;
  const p = e.proposal;
  const other = p.from === after.team ? p.to : p.to === after.team ? p.from : null;
  if (other === null) return null;
  const leader = (team: TeamId) => after.players.filter((x) => x.team === team).sort((a, b) => Number(b.id === viewer) - Number(a.id === viewer) || a.id - b.id)[0];
  const us = leader(after.team), them = leader(other);
  if (!us || !them) return null;
  const kind: TreatyKind = p.kind ?? 'Peace';
  const name = withThe(empireNameOf(after.players.filter((x) => x.team === other), knownPlayers(after)));
  const next = events[index + 1];
  const paid = next?.type === 'GoldGiven' ? next : null;
  const mine = new Set(after.players.filter((x) => x.team === after.team).map((x) => x.id));
  let gold: TreatyCard['gold'];
  if (paid && (mine.has(paid.to) || mine.has(paid.from))) {
    const received = mine.has(paid.to);
    const teammate = (id: PlayerId) => id === viewer ? '' : 'Your teammate: ';
    gold = { amount: paid.amount, received, text: received
      ? `${teammate(paid.to)}+${paid.amount} Gold from ${name}`
      : `${teammate(paid.from)}−${paid.amount} Gold to ${name}` };
  }
  const peace = kind === 'Peace' ? events.slice(index + 1).flatMap((x) => x.type === 'PeaceEstablished' ? [x.relation] : [])
    .find((r) => [r.a, r.b].includes(other) && [r.a, r.b].includes(after.team)) : undefined;
  const imposed = !!p.settlement?.imposed, onUs = imposed && p.to === after.team;
  // Limited wars: terms that took a team's last city ended it, read on the board they were signed on.
  const act = before ? offerAct(before, p) : 'offer', over = act === 'annex' || act === 'surrender';
  const theyAre = `${upperFirst(name)} ${pluralName(empireTitle(after, other)) ? 'are' : 'is'}`;
  const effect = over && p.to === other ? `${theyAre} out of the game.` : act === 'surrender' ? 'You have no city left: you are out of the game.' : onUs ? 'All your cities were occupied, so you couldn’t refuse.' : kind === 'Peace' ? (peace ? `No War between you through turn ${peace.guarantee_until - 1}.` : 'The war between you is over.')
    : kind === 'Alliance' ? 'You defend each other, share sight and cross each other’s borders.'
    : kind === 'Trade' ? 'Trade terms are now active; borders and relations are unchanged.'
    : 'Your units may enter each other’s land.';
  const title = act === 'annex' ? (onUs ? `${upperFirst(name)} annexed you` : `You annexed ${name}`)
    : act === 'surrender' ? (p.to === other ? `${upperFirst(name)} surrendered` : `You surrendered to ${name}`)
    : onUs ? `Peace imposed by ${name}` : imposed ? `Peace imposed on ${name}` : `${kind === 'OpenBorders' ? 'Open Borders' : kind === 'Trade' ? 'Trade deal' : kind} with ${name}`;
  // The Alliance upkeep that starts now, priced as Diplomacy prices it. Why it is
  // waived stays in Diplomacy: at 1000x600 a second line is cut off by the card.
  const upkeep = kind !== 'Alliance' || isNoGoldPlayer(after) ? undefined : upkeepWaiver(after, other) ? 0 : allianceUpkeep(after, other);
  // An Alliance is a big moment (the framed card); Peace and Open Borders stay small. No kicker: the title names the event.
  return { tier: kind === 'Alliance' ? 'major' : 'notable', at: null, title, effect, lore: '', details: [],
    deltas: gold && (paid!.to === viewer || paid!.from === viewer) ? [{ counter: 'gold', amount: gold.received ? gold.amount : -gold.amount }] : [],
    treaty: { kind, ours: { id: us.id, faction: us.faction }, theirs: { id: them.id, faction: them.faction }, ...(gold ? { gold } : {}), ...(upkeep === undefined ? {} : { upkeep }) } };
}

/** An empire met for the first time this turn (from the viewer's `diplomacy.met`, which only grows). */
export interface MeetingCard {
  team: TeamId;
  /** The empire's members (one player, or a two-player team), leader first. */
  members: { id: PlayerId; faction: Faction }[];
  /** Where the viewer knows them to be now (their nearest city, else a unit in sight); null when only their borders were seen. */
  where: EmpireLocation | null;
}

/** Whether a moment waits for the player (its own controls, Return or Esc close it) instead of timing out. */
export const heldMoment = (m: Moment | null | undefined): boolean => !!(m?.wonder || m?.naturalWonder || m?.eliminated || m?.unitIntro || m?.naming || m?.unlock || m?.eraUp || m?.chapter || m?.meeting || m?.raid || m?.vp);

/**
 * A map reveal can precede discovery. Show a timed notice while the reward is open and save the film for the payout.
 * When a `WonderDiscovered` event already produced a card for that tile (own discovery or shared-vision
 * teammate payout), attach `naturalWonder` to that card so there is one card with the right reward
 * attribution. Later explorers who see an already-claimed wonder get a held discovery card without a
 * second payout. On load/rejoin (`before === null`), already-known tiles are baselined with no replay.
 */
function attachNaturalWondersForTurn(out: Moment[], before: PlayerView | null, after: PlayerView, viewer: PlayerId, base: number): void {
  if (!before || before.tiles.length !== after.tiles.length) return;
  const me = after.players.find((p) => p.id === viewer);
  if (!me) return;
  let extra = 0;
  for (let idx = 0; idx < after.tiles.length; idx++) {
    const tile = after.tiles[idx];
    if (!tile?.explored || !tile.wonder) continue;
    const wonder = tile.wonder;
    const prev = before.tiles[idx];
    const at = fromOffset(idx % after.width, Math.floor(idx / after.width));
    const existing = out.find((m) => m.kicker === 'Natural wonder discovered' && m.at && hexEq(m.at, at));
    if (existing) {
      existing.naturalWonder = wonder;
      continue;
    }
    if (prev?.explored && prev.wonder) continue;
    const name = WONDER_INFO[wonder].name;
    const claimed = !!tile.wonder_found;
    const bonus = `${wonderBonusSentence(wonder)} It scores no VP.`;
    out.push({
      id: `${after.turn}:nw:${idx}`,
      eventIndex: base + extra++,
      tier: claimed ? 'major' : 'notable',
      owner: viewer,
      faction: me.faction,
      partner: false,
      at,
      title: name,
      kicker: claimed ? 'Natural wonder discovered' : 'Natural wonder on the map',
      effect: claimed ? 'Another empire found it first.' : `Unclaimed. Move a unit within sight first to earn ${wonderRewardText(wonder, isNoGoldPlayer(after, viewer))}.`,
      lore: claimed ? 'A landmark enters the atlas, and the first witness carries its story home.' : '',
      details: claimed ? [bonus, wonderDiscoveryLine(wonder, true)] : [bonus],
      deltas: [],
      art: wonderArt(wonder, 'a'),
      keepDetails: true,
      ...(claimed ? { naturalWonder: wonder, noReward: true } : {}),
    });
  }
}

/**
 * The empires the viewer met this turn, one held meeting card each. Only a turn played with its earlier view known
 * counts: a loaded game, a replayed card or turn one says nothing, so nobody is met twice.
 */
export function meetingsForTurn(before: PlayerView | null, after: PlayerView, base: number): Moment[] {
  if (!before?.diplomacy?.met || !after.diplomacy?.met) return [];
  const known = new Set(before.diplomacy.met);
  return after.diplomacy.met.filter((t) => !known.has(t) && t !== after.team).flatMap((team, i) => {
    const members = after.players.filter((p) => p.team === team && p.alive).sort((a, b) => a.id - b.id);
    const lead = members[0];
    if (!lead) return [];
    const where = empireLocation(after, team);
    return [{ id: `${after.turn}:meet:${team}`, eventIndex: base + i, tier: 'major' as const, owner: lead.id, faction: lead.faction, partner: false,
      at: where?.at ?? null, title: `You meet ${empireNameOf(members, knownPlayers(after))}`, effect: '', lore: '', details: [], deltas: [],
      meeting: { team, members: members.map((p) => ({ id: p.id, faction: p.faction })), where } }];
  });
}

/** Why the other empire got the tile, after "… bought it the same turn, and": the rule that decided it. */
export const TILE_CONTEST_REASON: Record<TileContestRule, string> = {
  Closer: 'its city is closer',
  Larger: 'its city is just as close but larger',
  Older: 'its city is just as close and as large, but older',
  PaidMore: 'its city paid a higher price',
  Draw: 'a random draw broke an exact tie',
};

/** "Rome bought it the same turn, and its city is closer": the reason a tile purchase failed. */
export function tileBuyLostReason(winner: string, rule: TileContestRule): string {
  const reason = TILE_CONTEST_REASON[rule];
  return `${winner} bought it the same turn, and ${winner === 'you' ? reason.replace('its city', 'your city') : reason}`;
}

/** What a failed tile purchase leaves you to do. */
export const TILE_BUY_LOST_NEXT = 'You keep your Gold and can buy another tile next turn.';

function ruinResearchDetails(research: RuinResearch, amount: number, bonusScience: number, industry: boolean): string[] {
  const total = amount + bonusScience;
  const label = techName(research.tech, industry);
  if (research.progress_before >= research.cost) {
    // The bank already paid for this turn's tech (one completes per turn), so the find carries over.
    const kept = amount > 0 && bonusScience > 0
      ? `The +${total} Science (+${amount} from the ruin, +${bonusScience} from Athens) is kept`
      : `The +${total} is kept`;
    return [
      `${label} completed this turn with Science you had stored.`,
      `${kept}: ${research.progress_before + total - research.cost} Science stored toward your next research.`,
    ];
  }
  const split = amount > 0 && bonusScience > 0 ? ` (+${amount} from the ruin, +${bonusScience} from Athens)` : '';
  return [
    research.completes ? `${label} completed this turn.`
      : research.turns_saved === null ? `Stored toward ${label}; no ongoing Science income.`
      : `${label}: ${research.turns_saved} future turn${research.turns_saved === 1 ? '' : 's'} saved at this turn’s income.`,
    `${research.progress_before} → ${research.progress_before + total} / ${research.cost} Science before this turn’s research is counted${split}; includes ${research.income} income this turn.`,
  ];
}

export function ruinText(
  reward: RuinReward,
  cityName: (id: number) => string,
  faction?: Faction,
  industry = false,
  bonusScience = 0,
  bonusResearch: RuinResearch | null = null,
): { title: string; effect: string; lore: string; details: string[]; tier: Tier; deltas: Moment['deltas']; gains: Gain[]; emblem: Emblem } {
  const text: ReturnType<typeof ruinText> = (() => { switch (reward.kind) {
    case 'Gold': return {
      title: 'The buried hoard', effect: `+${reward.amount} Gold`,
      lore: 'The hoard outlived its keepers. It opened for yours.',
      details: [`Treasury at discovery: ${reward.balance} Gold.`, ...(reward.affordable
        ? [`Made affordable: ${itemName(reward.affordable.item, faction)}, ${reward.affordable.cost} Gold in ${cityName(reward.affordable.city)}.`]
        : ['Banked for your next Buy order.'])],
      tier: reward.affordable ? 'major' : 'notable', deltas: [{ counter: 'gold', amount: reward.amount }],
      gains: [{ icon: 'yield-gold', text: `+${reward.amount} Gold` }], emblem: 'ruin',
    };
    case 'Science': return {
      title: 'An archive still awake', effect: `+${reward.amount} stored Science`,
      lore: 'Beneath the dust, a voice had kept its vigil.',
      details: reward.research
        ? ruinResearchDetails(reward.research, reward.amount, bonusScience, industry)
        : ['Stored for your next research.'],
      tier: reward.research?.completes ? 'major' : 'notable', deltas: [{ counter: 'science', amount: reward.amount + bonusScience }],
      gains: [{ icon: 'yield-science', text: `+${reward.amount} stored Science` }], emblem: 'ruin',
    };
    case 'Population': {
      const yields = Object.entries(reward.yields).filter(([, n]) => n !== 0)
        .map(([key, n]) => `${n > 0 ? '+' : ''}${n} ${key === 'food' ? 'Food before consumption' : key.charAt(0).toUpperCase() + key.slice(1)}`).join(', ');
      return { title: 'The last census', effect: `+${reward.amount} population · ${cityName(reward.city)} reaches ${reward.population}`,
        lore: 'They had waited for an heir to call them home.',
        details: [`Yield change at discovery: ${yields || 'no change'}.`, `Additional Food consumption: ${2 * reward.amount} per turn.`],
        tier: 'major', deltas: [{ counter: 'population', amount: reward.amount }],
        gains: [{ icon: 'city', text: `+${reward.amount} population in ${cityName(reward.city)}` }], emblem: 'ruin' };
    }
    case 'FreeScout': return {
      title: 'The dormant sentinel', effect: `+1 free ${itemName({ kind: 'Unit', unit: 'Scout' }, faction)} beside the ruin`,
      lore: 'Its watch was over. Its journey had just begun.',
      details: [`Ready to move next turn. Ordinary ${itemName({ kind: 'Unit', unit: 'Scout' }, faction)} upkeep and rules apply.`], tier: 'major', deltas: [],
      gains: [{ icon: 'unit-scout', text: `+1 free ${itemName({ kind: 'Unit', unit: 'Scout' }, faction)}` }], emblem: 'ruin',
    };
  } })();
  if (bonusScience <= 0) return text;
  const bonusLabel = `+${bonusScience} Science (Athens)`;
  const bonusDetails = reward.kind === 'Science'
    ? (reward.research ? [] : [`${bonusLabel}.`])
    : [`${bonusLabel}.`, ...(bonusResearch ? ruinResearchDetails(bonusResearch, 0, bonusScience, industry) : [])];
  return {
    ...text,
    effect: `${text.effect} · ${bonusLabel}`,
    tier: text.tier === 'major' || bonusResearch?.completes ? 'major' : 'notable',
    details: [...text.details, ...bonusDetails],
    deltas: reward.kind === 'Science' ? text.deltas : [...text.deltas, { counter: 'science', amount: bonusScience }],
    gains: [...text.gains, { icon: 'yield-science', text: bonusLabel }],
  };
}

/** "+1 Production in Bukhara": what a completed world wonder adds to its city, or null when it adds no yield. */
function wonderYieldLine(building: Parameters<typeof isGreatWork>[0], city: string, builder?: Faction): string | null {
  const text = yieldsText({ food: 0, production: 0, gold: 0, science: 0, ...(builder ? buildingCardStats(builder, building) : BUILDING_STATS[building]).yields });
  return text === 'no yield' ? null : `${text} in ${city}`;
}

/** Presentation only. Caller supplies this viewer's fog-filtered events and views. */
/** A completed item's card title and line; a Walls upgrade names the level reached ("Walls III", "Raised in Agra"). */
function wallsTitle(item: ProductionItem, city: CityView | undefined, owner: Faction | undefined, place: string): { title: string; effect: string } {
  const level = city ? city.walls_level ?? Number(city.walls) : 0;
  if (item.kind === 'Building' && item.building === 'UpgradeWalls' && level > 1) {
    return { title: `${itemName({ kind: 'Building', building: 'Walls' }, owner)} ${wallLevelLabel(level)}`, effect: `Raised in ${place}` };
  }
  return { title: itemName(item, owner), effect: `Completed in ${place}` };
}

type Blow = Extract<Event, { type: 'CityCaptured' }> | Extract<Event, { type: 'CityRazed' }>;
interface Fall { blow: Blow; actor: PlayerId; capital?: Extract<Event, { type: 'CapitalFell' }> }

/**
 * The rivals this team knocked out, by the index of each `PlayerEliminated`, and the events whose own cards the scene
 * replaces. Only core's `decisive` mark credits the blow: a later loss out of our sight is missing from these events.
 */
function fallsIn(events: readonly Event[], viewer: PlayerId, team: ReadonlySet<PlayerId>, unknown: (id: PlayerId) => boolean, after: PlayerView): { falls: Map<number, Fall>; folded: Set<number> } {
  const falls = new Map<number, Fall>();
  const folded = new Set<number>();
  // A watched game has no side, and a player who fell this turn sees the defeat instead.
  if (after.observer || events.some((e) => e.type === 'PlayerEliminated' && e.player === viewer)) return { falls, folded };
  events.forEach((e, i) => {
    if (e.type !== 'PlayerEliminated' || team.has(e.player) || unknown(e.player)) return;
    const at = events.findIndex((x, j) => j < i && (x.type === 'CityCaptured' || x.type === 'CityRazed') && !!x.decisive?.includes(e.player));
    if (at < 0) return;
    const blow = events[at] as Blow;
    const actor = blow.type === 'CityCaptured' ? blow.to : blow.by;
    if (!team.has(actor)) return;
    // Constantinople took the rest with it: its summary is the same news.
    const fell = events.findIndex((x) => x.type === 'CapitalFell' && x.player === e.player);
    folded.add(at);
    if (fell >= 0) folded.add(fell);
    falls.set(i, { blow, actor, capital: fell < 0 ? undefined : events[fell] as Fall['capital'] });
  });
  return { falls, folded };
}

export function momentsForTurn(events: readonly Event[], viewer: PlayerId, before: PlayerView | null, after: PlayerView): Moment[] {
  const team = new Set(after.players.filter((p) => p.team === after.team).map((p) => p.id));
  const cities = new Map([...(before?.cities ?? []), ...after.cities].map((c) => [c.id, c]));
  const cityName = (id: number) => cities.get(id)?.name ?? 'your city';
  // A rival's city can fall unseen: count those, never name one or call it yours.
  const scatteredNames = (ids: readonly number[], camps?: boolean) => {
    const names = ids.flatMap((id) => cities.get(id)?.name ?? []);
    const unseen = ids.length - names.length;
    return `${camps ? 'Now barbarian camps' : 'Destroyed'}: ${[...names, ...(unseen ? [`${unseen} you had not seen`] : [])].join(', ')}.`;
  };
  const faction = (owner: PlayerId) => after.players.find((p) => p.id === owner)?.faction;
  const capital = (owner: number) => [...cities.values()].find((c) => c.owner === owner && c.is_capital)?.pos ?? null;
  const founded = new Map(after.players.map((p) => [p.id, before?.players.find((b) => b.id === p.id)?.cities ?? p.cities]));
  const out: Moment[] = [];
  // An empire this seat has not met is "an unknown empire", as in Civ: no name, crest or portrait (`unmetTeam`).
  const unknown = (id: PlayerId) => unmetTeam(after, after.players.find((p) => p.id === id)?.team ?? -1);
  const label = (id: PlayerId) => (unknown(id) ? UNKNOWN_EMPIRE : empireOfPlayer(after, id));
  // As a sentence names it: "Captured from the Mongols", "The Mongols took Sarai".
  const empire = (id: PlayerId) => withThe(label(id));
  const Empire = (id: PlayerId) => upperFirst(empire(id));
  // Every VP the team gained or lost this turn, in event order: each gain becomes a takeover that counts up to the new total.
  const points: { moment: Moment; amount: number; gain?: VpGain }[] = [];
  // "You" for the viewer's own deed, the teammate's name for theirs: the point counts for the team either way.
  const You = (id: PlayerId) => (id === viewer ? 'You' : after.players.find((p) => p.id === id)?.name ?? 'Your teammate');
  const push = (index: number, owner: number, input: Omit<Moment, 'id' | 'eventIndex' | 'owner' | 'faction' | 'partner'> & { gain?: VpGain }) => {
    const { gain, ...value } = input;
    const player = after.players.find((p) => p.id === owner);
    if (!player || !team.has(owner) || (owner !== viewer && value.tier === 'minor')) return;
    const moment: Moment = { ...value, id: `${after.turn}:${index}:${owner}`, eventIndex: index, owner, faction: player.faction,
      partner: owner !== viewer, title: owner === viewer ? value.title : `${player.name} · ${value.title}`,
      // A partner's resources must never fly into the viewer's private counters.
      deltas: owner === viewer ? value.deltas : [],
    };
    const amount = value.deltas.reduce((n, d) => n + (d.counter === 'vp' ? d.amount : 0), 0);
    if (amount < 0) moment.vpLost = -amount;
    if (amount) points.push({ moment, amount, gain });
    out.push(moment);
  };
  // A card every empire sees about another empire (a rival's Colonia, Royal Tomb or Walls of Constantinople): it wears that empire's crest.
  const publicCard = (index: number, owner: PlayerId, value: Omit<Moment, 'id' | 'eventIndex' | 'owner' | 'faction' | 'partner'>) => {
    const player = after.players.find((p) => p.id === owner);
    if (player) out.push({ ...value, id: `${after.turn}:${index}:${owner}`, eventIndex: index, owner, faction: player.faction, partner: false, ...(unknown(owner) ? { unknown: true } : {}) });
  };
  // A captured city's resistance, for a VP takeover: it replaces the city-taken card, which says this in its effect.
  const idle = (city: number) => {
    const left = after.cities.find((c) => c.id === city)?.detail?.resistance;
    return left ? ` The city makes nothing for ${turnsWord(left).replace(' ', '\u00a0')}.` : '';
  };
  // A rival's new count on the public track ("Rome: 6 of 10 VP."): every card about a rival's point states where it leaves them.
  const countOf = (id: PlayerId) => {
    const s = after.standings?.find((x) => x.members.includes(id));
    return s ? `${upperFirst(label(id))}: ${s.vp} of ${s.target} VP.` : null;
  };
  // Where an empire's Royal Tomb under construction will stand (public while the work is on).
  const tombSiteOf = (player: PlayerId) => tombSites(after).find((g) => g.of === player);
  const siteOf = (player: PlayerId) => tombSiteOf(player)?.at ?? null;
  const { falls, folded } = fallsIn(events, viewer, team, unknown, after);
  events.forEach((e, i) => {
    switch (e.type) {
      // Egypt's Royal Tomb work is public: every empire learns when it starts and when it pauses.
      case 'TombStarted': {
        if (team.has(e.player)) break; // Egypt's own team ordered it: the report line is enough.
        const left = Math.max(0, RULES.tombTurns - e.turns);
        publicCard(i, e.player, { tier: 'major', at: siteOf(e.player) ?? capital(e.player), goalMark: GOAL_CITY_ICON.tomb, title: 'The Royal Tomb', kicker: Empire(e.player),
          effect: `${Empire(e.player)} is building its Royal Tomb${tombSiteOf(e.player) ? ` in ${tombSiteOf(e.player)!.name}` : ''}. ${left} ${left === 1 ? 'turn' : 'turns'} of work left.`,
          lore: 'The valley falls quiet while the tomb is cut.',
          details: ['Its cities do not build or grow while the work is on. It may pause and keep its count.'], deltas: [] });
        break;
      }
      case 'TombPaused': {
        if (team.has(e.player)) break;
        publicCard(i, e.player, { tier: 'notable', at: capital(e.player), goalMark: GOAL_CITY_ICON.tomb, title: 'The Royal Tomb', kicker: Empire(e.player),
          effect: `${Empire(e.player)} paused its Royal Tomb at ${e.turns} of ${RULES.tombTurns} turns: its cities build and grow again.`,
          lore: 'The work stops. The count is kept.', details: [], deltas: [] });
        break;
      }
      case 'WonderDiscovered': {
        const name = WONDER_INFO[e.wonder].name;
        const reward = e.gold ? `+${e.gold} Gold` : `+${e.science} stored Science`;
        push(i, e.owner, { tier: 'major', at: e.at, title: name,
          kicker: 'Natural wonder discovered', effect: reward,
          lore: 'A landmark enters the atlas, and the first witness carries its story home.',
          details: [`${wonderBonusSentence(e.wonder)} It scores no VP.`],
          deltas: [{ counter: e.gold ? 'gold' : 'science', amount: e.gold || e.science }],
          gains: [{ icon: e.gold ? 'yield-gold' : 'yield-science', text: reward }],
          art: wonderArt(e.wonder, 'a'),
          keepDetails: true,
        }); break;
      }
      case 'RuinExplored': {
        const ownerFaction = faction(e.owner);
        const industry = isIndustryMode(after);
        const bonusScience = e.bonus_science ?? 0;
        const text = ruinText(e.reward, cityName, ownerFaction, industry, bonusScience, e.bonus_research ?? null);
        if (e.owner === viewer && e.reward.kind === 'Gold') {
          const buys = after.cities.filter((c) => c.owner === viewer && c.detail?.producing && c.detail.buy_cost !== null)
            .sort((a, b) => a.detail!.buy_cost! - b.detail!.buy_cost! || a.id - b.id);
          const city = buys[0];
          const affordable = e.reward.affordable && after.economy.gold >= e.reward.affordable.cost
            ? [`Made affordable: ${itemName(e.reward.affordable.item, ownerFaction)}, ${e.reward.affordable.cost} Gold in ${cityName(e.reward.affordable.city)}.`]
            : [];
          const buyLine = city
            ? `Current Buy: ${itemName(city.detail!.producing!, faction(city.owner))}, ${city.detail!.buy_cost} Gold in ${city.name}. ${after.economy.gold >= city.detail!.buy_cost! ? 'Affordable now.' : `${city.detail!.buy_cost! - after.economy.gold} more Gold needed.`}`
            : 'Choose a city’s production to see its current Buy price.';
          text.details = [
            `Treasury: ${after.economy.gold} Gold.`,
            ...affordable,
            buyLine,
            ...(bonusScience > 0 ? [`+${bonusScience} Science (Athens).`] : []),
            ...(bonusScience > 0 && e.bonus_research ? ruinResearchDetails(e.bonus_research, 0, bonusScience, industry) : []),
          ];
        }
        const reward = e.reward;
        const scout = reward.kind === 'FreeScout' ? after.units.find((u) => u.id === reward.unit) : undefined;
        push(i, e.owner, { ...text, at: e.at,
          ...(scout ? { scout: { unit: scout.id, to: scout.pos } } : {}) }); break;
      }
      case 'BarbarianCampCleared': {
        // Borders growing over an empty camp pays nothing: the minor report line already covers it.
        if (e.unit === null) break;
        const place = placeName(after, e.at, Infinity);
        const food = e.food;
        const reward = food ? `+${food.food} Food${food.city != null ? ` in ${cityName(food.city)}` : ''}` : `+${e.gold} Gold`;
        const deltas: Moment['deltas'] = food ? [] : [{ counter: 'gold', amount: e.gold }];
        push(i, e.by, { tier: 'notable', at: e.at, title: 'The raiders’ camp falls',
          effect: reward,
          lore: food ? 'Their fires are cold. Their stores feed your people now.' : 'Their fires are cold. What they hoarded is yours now.',
          details: [place ? `Cleared ${place}.` : 'Cleared in the field.'],
          deltas, emblem: 'camp',
          gains: [{ icon: food ? 'yield-food' : 'yield-gold', text: reward }] }); break;
      }
      case 'CityFounded': {
        const first = (founded.get(e.owner) ?? 0) === 0;
        founded.set(e.owner, (founded.get(e.owner) ?? 0) + 1);
        push(i, e.owner, { tier: first ? 'major' : 'notable', at: e.at, title: e.name,
          effect: first ? 'Your first city is founded' : 'A new city is founded', lore: 'Here, the inheritance takes root.', details: [], deltas: [], emblem: 'founded' }); break;
      }
      case 'FlowerWars': {
        push(i, e.owner, { tier: 'notable', at: cities.get(e.city)?.pos ?? null, kicker: 'Flower Wars',
          title: `${cityName(e.city)} gains 1 population`, effect: `Population ${e.population - 1} → ${e.population}`,
          lore: '', details: [], deltas: [{ counter: 'population', amount: 1 }], emblem: 'growth' }); break;
      }
      case 'CityGrew': {
        // A growth that unlocks something (the Settler at 2) is worth a card; any other growth is a
        // light map slip with the counter tick.
        const unlocked = e.owner === viewer ? growthUnlocks(after, e.city, e.population) : null;
        push(i, e.owner, { tier: unlocked ? 'notable' : 'minor', at: cities.get(e.city)?.pos ?? null, kicker: 'A city grows',
          title: `${cityName(e.city)} grew to ${e.population}`, effect: unlocked ? `Unlocks ${unlocked}` : `Population ${e.population}`,
          lore: unlocked ? 'More hands, and new work for them.' : '', details: [], deltas: [{ counter: 'population', amount: 1 }], emblem: 'growth' }); break;
      }
      case 'TileBuyLost': {
        // Only your own failed purchase: the card says who got the tile, the rule that decided it, and
        // the next step, all in the effect line so short windows keep it.
        if (e.owner !== viewer) break;
        push(i, e.owner, { tier: 'notable', at: e.tile, kicker: 'Tile purchase', title: `${cityName(e.city)} did not get the tile`,
          effect: `${tileBuyLostReason(Empire(e.winner), e.rule)}. ${TILE_BUY_LOST_NEXT}`, lore: '', details: [], deltas: [], loss: true }); break;
      }
      case 'TileClaimed': {
        // Only the viewer's own claims: a minor slip over the new tile names what it adds.
        const tile = claimedTile(after, e.tile, faction(e.owner));
        push(i, e.owner, { tier: 'minor', at: e.tile, title: `${cityName(e.city)} claimed ${tile ? `a ${tile.terrain} tile` : 'a tile'}`,
          effect: tile ? `${tile.terrain}${tile.yields ? ` ${tile.yields}` : ''}` : 'New tile', lore: '', details: [], deltas: [] }); break;
      }
      case 'TechResearched': {
        // Every technology you finish earns the unlock card. A partner's tech stays a small notable
        // card: its unlocks are theirs, and their private tech list is not in this view.
        const label = techName(e.tech, isIndustryMode(after));
        if (e.player === viewer) {
          push(i, e.player, { tier: 'major', at: capital(e.player), title: label, effect: 'Research complete', kicker: 'Technology discovered',
            lore: TECH_QUOTE[e.tech], details: [], deltas: [], unlock: unlockCardFor(after, e.tech) });
          break;
        }
        const work = after.research.unlocks.some((u) => u.tech === e.tech && u.item.kind === 'Building' && isGreatWork(u.item.building));
        push(i, e.player, { tier: work ? 'major' : 'notable', at: capital(e.player), title: label, effect: 'Research complete',
          lore: 'What the old kingdoms knew, its heirs may yet surpass.', details: [], deltas: [], emblem: 'tech' }); break;
      }
      case 'ResourcesRevealed': {
        // A tech reveal can produce one event per supplying city. Tell the discovery once,
        // using the viewer's fog-filtered map for the survey rather than hidden deposits.
        if (e.player !== viewer) break;
        const discovered = events.some((x) => x.type === 'TechResearched' && x.player === e.player && revealedByTech(x.tech, isIndustryMode(after)).includes(e.resource));
        if (!discovered || events.slice(0, i).some((x) => x.type === 'ResourcesRevealed' && x.player === e.player && x.resource === e.resource)) break;
        const ownCities = after.cities.filter((c) => c.owner === e.player);
        const deposits = after.tiles.flatMap((tile, index) => tile.explored && tile.resource === e.resource ? [{ tile, hex: hexAt(index, after.width) }] : []);
        const near = deposits.filter(({ hex }) => ownCities.some((c) => distance(c.pos, hex) <= 5)).length;
        const inside = deposits.filter(({ tile }) => tile.owner === e.player).length;
        push(i, e.player, { tier: 'notable', at: deposits.find(({ hex }) => ownCities.some((c) => distance(c.pos, hex) <= 5))?.hex ?? capital(e.player),
          title: `${e.resource} revealed`, effect: `${near} deposit${near === 1 ? '' : 's'} near you, ${inside} inside your borders`,
          kicker: 'The map reveals its resources', lore: '', details: [], deltas: [], resource: e.resource });
        break;
      }
      case 'EraEntered': {
        // 1-based era. Your own era-up is a held card; a teammate's is a notable card. Rivals' entries are the era notice and the report.
        const name = eraName(e.era - 1);
        if (e.player === viewer) {
          push(i, e.player, { tier: 'major', at: capital(e.player), title: `The ${eraWords(name)}`, effect: 'A new era begins', kicker: e.first ? 'First into the era' : 'A new era',
            lore: '', details: [], deltas: [], eraUp: eraUpCardFor(after, e.era - 1, e.first) });
        } else {
          push(i, e.player, { tier: e.first ? 'major' : 'notable', at: capital(e.player), title: `entered the ${eraWords(name)}`, effect: e.first ? 'The first empire into this era' : 'Their technologies advance',
            lore: 'The age turns for them as it will for you.', details: [], deltas: [], emblem: 'tech' });
        }
        break;
      }
      // The Age that opens a chapter shows its two missions, or the pair before while its own is locked and that one can begin.
      case 'AgeBegan': {
        const own = faction(viewer), tree = missionTree(own);
        const missions = tree?.missions.filter((m) => m.age === e.era) ?? [];
        // The pair is still shut while neither mission above it is done: the engine's words say which open it.
        const shut = missions[0] && viewOf(after, viewer, missions[0])?.blocker;
        const later = !!missions[0] && !!tree?.missions.some((m) => m.chapter > missions[0]!.chapter);
        const rule = shut ? `${shut}.` : `Do one or both, each in its own city.${later ? ' Either one opens the next Age’s missions when that Age begins.' : ''}`;
        const age = ageName(eraName(e.era - 1));
        // Two Ages in one turn: the first one's card already shows the pair before.
        const ready = missions[0] && viewOf(after, viewer, missions[0])?.status === 'locked' && !events.some((x) => x.type === 'AgeBegan' && x.era === e.era - 1)
          ? missionSummary(after).ready.filter((n) => n.chapter === missions[0]!.chapter - 1) : [];
        const first = ready[0], open = ready.length > 1 ? 'These two missions can begin' : 'One of these missions can begin';
        const pair = first ? tree!.missions.filter((m) => m.chapter === first.chapter) : missions;
        if (own && tree && missions[0]) push(i, viewer, { tier: 'major', at: null, title: first ? open : 'Two new missions', effect: first ? open : shut ? 'Two missions wait for you' : 'Two missions open to you', kicker: `The ${age} begins`,
          lore: '', details: [], deltas: [], chapter: { faction: own, tree: tree.title, ageName: age, age: e.era, missions: pair, rule: first ? `Finish either mission above to unlock this Age’s missions${later ? `, or wait for the ${ageName(eraName(e.era))}` : ''}.` : rule,
            ...(missions[0].chapter === 1 ? { win: winRule(after) } : {}),
            ...(first ? { earlier: { first: { chapter: first.chapter, route: first.route }, ...(ready.length > 1 ? {} : { stands: pair.map((m) => standWords(after, missionNode(after, viewer, m), true)) }) } } : {}) } });
        break;
      }
      case 'ProductionCompleted':
        if (e.item.kind === 'Wonder' && isGreatWork(e.item.building)) {
          push(i, e.owner, { wonder: e.owner === viewer ? e.item.building : undefined, tier: 'legendary', at: e.item.tile, kicker: 'World wonder built', place: cityName(e.city),
            title: itemName(e.item, faction(e.owner)), effect: wonderYieldLine(e.item.building, cityName(e.city), faction(e.owner)) ?? '',
            lore: 'Let those who follow know what these hands have made.', details: [], deltas: [], emblem: 'greatwork' });
        } else if (e.item.kind === 'Building' || e.item.kind === 'Wonder') push(i, e.owner, { tier: isGreatWork(e.item.building) ? 'legendary' : 'minor', at: e.item.kind === 'Wonder' ? e.item.tile : cities.get(e.city)?.pos ?? null,
          ...wallsTitle(e.item, cities.get(e.city), faction(e.owner), cityName(e.city)), lore: 'Let those who follow know what these hands have made.', details: [], deltas: [], emblem: 'greatwork' });
        // An aircraft never stands on the map, so its card is where the player learns what it does.
        else if (e.item.kind === 'Unit' && isAircraft(e.item.unit)) {
          const notice = readyNotice(e.item.unit, cityName(e.city));
          push(i, e.owner, { tier: 'notable', at: cities.get(e.city)?.pos ?? null, ...notice, details: [],
            deltas: [], unit: { kind: e.item.unit, faction: faction(e.owner) } });
        }
        break;
      case 'MissionCompleted': {
        const own = faction(e.player), text = missionText(own, e.chapter, e.route);
        if (!own || !text) break;
        const gave = prizeGiven(text, e.prize);
        // Only the event says whether the building arrived or the city got Gold instead.
        const scored = viewOf(after, e.player, e);
        const use = e.player === viewer && !e.again && scored?.city === e.city
          && e.prize?.kind === 'Building' && text.prize.kind === 'Building' && e.prize.building === text.prize.building
          ? scored.prize_use : undefined;
        push(i, e.player, { tier: 'major', at: cities.get(e.city)?.pos ?? null, kicker: e.again ? 'A mission scores again' : 'Mission completed', title: text.name, effect: `+${e.vp} VP${gave ? ` · ${gave}` : ''}`,
          lore: '', details: [], deltas: [{ counter: 'vp', amount: e.vp }], emblem: 'milestone',
          gain: { name: text.name, how: e.again ? `${You(e.player)} scored this mission again in ${e.name}.` : `${You(e.player)} completed this mission in ${e.name}.`,
            keep: text.held ? ownHeldWith(e.name, e.vp) : KEPT, mission: { faction: own, text, ...(gave && e.prize ? { prize: { ...e.prize, name: gave, rule: use ?? '' } } : {}) } } });
        break;
      }
      // A quiet card: what ended, and the way back.
      case 'MissionLost': {
        const own = faction(e.player), text = missionText(own, e.chapter, e.route);
        if (!own || !text) break;
        push(i, e.player, { tier: e.vp ? 'major' : 'notable', at: null, kicker: e.vp ? 'A mission is lost' : 'A mission has ended', title: text.name,
          effect: e.vp ? `−${e.vp} VP · ${e.name} is no longer yours` : `${e.name} is no longer yours`, lore: '',
          details: [e.vp ? `Retake ${e.name} to get the VP back, or do the mission in another city.` : 'You can begin it again in another city.'],
          deltas: e.vp ? [{ counter: 'vp', amount: -e.vp }] : [], loss: true, keepDetails: true, emblem: 'milestone' });
        break;
      }
      case 'MissionCancelled': {
        const own = faction(e.player), text = missionText(own, e.chapter, e.route);
        if (!own || !text) break;
        push(i, e.player, { tier: 'notable', at: null, kicker: 'A mission was cancelled', title: text.name,
          effect: e.payer ? upperFirst(payerWords(withThe(empireIfMet(after, e.payer[0])), e.payer[1])) : e.lost?.length ? upperFirst(e.lost.map(([name, why]) => droppedWords(name, why)).join(', ')) : 'It can’t be done any more', lore: '',
          details: ['The mission’s progress is lost. What you built stays.', e.payer ? 'You can begin it again once another empire can pay.' : 'You can begin it again once it has a city to name.'],
          deltas: [], loss: true, keepDetails: true, emblem: 'milestone' });
        break;
      }
      case 'VeteranRetired':
        // The last retirement completes the mission, which has its own takeover: only the ones before it get a card.
        if (e.retired < e.of) push(i, e.player, { tier: 'major', at: cities.get(e.city)?.pos ?? null, title: 'A veteran retires with honour', kicker: 'Honour the Veterans',
          effect: `${e.retired} of ${e.of} retired`, lore: 'He earned his rest. His service is recorded.', details: [`${e.of - e.retired} more to retire.`], deltas: [], emblem: 'milestone' });
        break;
      // Byzantium's Buy a city (core `buy_city`): a sale is never just a report line, for the buyer or the seller.
      case 'CityBought': {
        const paid = e.paid;
        const city = after.cities.find((c) => c.id === e.city) ?? cities.get(e.city);
        const d = city?.detail;
        if (team.has(e.buyer) && !team.has(e.seller)) {
          push(i, e.buyer, { tier: 'major', at: city?.pos ?? null, title: cityName(e.city), effect: `Bought from ${empire(e.seller)} for ${paid} Gold`, kicker: 'A city bought',
            lore: 'The banners changed. The city remains.', deltas: [], emblem: 'captured',
            details: [
              ...(d?.buildings.length ? [`Buildings kept: ${d.buildings.map((b) => itemName({ kind: 'Building', building: b }, faction(e.buyer))).join(', ')}.`] : []),
              'A bought city does not resist: it produces from the first turn.',
            ] });
        } else if (team.has(e.seller) && !team.has(e.buyer)) {
          push(i, e.seller, { tier: 'major', at: city?.pos ?? null, title: cityName(e.city), effect: `${Empire(e.buyer)} bought it: you got ${paid} Gold`, kicker: 'A city sold',
            lore: 'What was built there answers to another now.', details: ['Buying it back is up to you, and the price is theirs.'], deltas: [{ counter: 'gold', amount: paid }], loss: true, emblem: 'captured' });
        }
        break;
      }
      // The fall of Constantinople: the captor keeps the capital, and the empire's other cities are gone.
      case 'CapitalFell': {
        if (folded.has(i)) break;
        const extra = e.cities.length;
        const gain = team.has(e.captor) && !team.has(e.player);
        const loss = team.has(e.player) && !team.has(e.captor);
        if (!gain && !loss) break;
        const who = gain ? e.captor : e.player;
        push(i, who, { tier: 'major', at: cities.get(e.capital)?.pos ?? null, title: cityName(e.capital), kicker: gain ? 'The fall of Constantinople' : 'Constantinople has fallen',
          effect: (gain ? `Taken from ${empire(e.player)}` : `Taken by ${empire(e.captor)}`) + (extra ? ` · ${othersLost(extra, e.camps)}` : ''),
          lore: gain ? 'The empire ends with its capital.' : 'With the capital, the empire fell.',
          details: extra ? [scatteredNames(e.cities, e.camps)] : [], deltas: [], loss: !gain, emblem: 'captured' });
        break;
      }
      // Your team ended a rival's war: one scene, with the capture that did it told inside.
      case 'PlayerEliminated': {
        const fall = falls.get(i);
        const player = fall && after.players.find((p) => p.id === fall.actor);
        const fallen = faction(e.player);
        if (!fall || !player || !fallen) break;
        const { blow, capital: fell } = fall;
        const city = after.cities.find((c) => c.id === blow.city);
        const named = (id: number) => cities.get(id)?.name;
        const d = blow.type === 'CityCaptured' ? city?.detail : undefined;
        const verb = blow.type === 'CityCaptured' ? 'Captured' : blow.ordered ? 'Razed' : 'Sacked';
        const others = fell?.cities.length ?? 0;
        const rebels = e.rebels ?? 0;
        out.push({ id: `${after.turn}:${i}:${player.id}`, eventIndex: i, tier: 'legendary', owner: player.id, faction: player.faction, partner: player.id !== viewer,
          at: null, eliminated: fallen, frame: fallen, noReward: true, kicker: 'An empire falls', title: `${You(player.id)} defeated ${empire(e.player)}`,
          effect: [
            fell ? `${named(fell.capital) ?? 'The capital'} fell${others ? ` · ${othersLost(others, fell.camps)}` : ''}` : `${verb} ${named(blow.city) ? `${named(blow.city)}, ` : ''}the last city`,
            ...(d?.resistance ? [`${fell && named(blow.city) ? `${named(blow.city)} makes` : 'Makes'} nothing for ${turnsWord(d.resistance)}`.replaceAll(' ', '\u00a0')] : []),
            ...(rebels ? [`${rebels} ${rebels === 1 ? 'unit' : 'units'} turned barbarian`.replaceAll(' ', '\u00a0')] : []),
          ].join(' · '),
          lore: '', deltas: [], keepDetails: true,
          details: [
            ...(others ? [scatteredNames(fell!.cities, fell!.camps)] : []),
            ...(d?.buildings.length ? [`Buildings kept: ${d.buildings.map((b) => itemName({ kind: 'Building', building: b }, player.faction)).join(', ')}.`] : []),
            ...(blow.type === 'CityRazed' && blow.sack_gold !== undefined ? [`Gold taken: ${blow.sack_gold}.`] : []),
            ...(blow.type === 'CityRazed' && blow.camp ? ['A warband camp was raised among the ruins.'] : []),
          ] });
        break;
      }
      case 'CityLiberated':
      case 'CityCaptured': {
        if (!cityChangedHands(e, events, team.has(e.to) ? 'to' : 'from')) break;
        const returned = cityReturn(e, events);
        if (returned && (!team.has(e.from) || team.has(returned.to))) break;
        // The held capital point has its own Tier A card for every viewer.
        if (events.some((x) => x.type === 'CapitalTaken' && x.capital === e.city) && team.has(e.to)) break;
        // The fall of Constantinople is told once, by its own card.
        if (events.some((x) => x.type === 'CapitalFell' && x.capital === e.city)) break;
        // A capture is a major moment for the taker; a loss is a sober card of the same weight.
        const city = after.cities.find((c) => c.id === e.city) ?? cities.get(e.city);
        const nameOf = (id: number) => isBarbarian(id) ? 'Barbarians' : empire(id);
        // When a builder loses or regains their own world wonder city, one card names the wonder.
        const taken = events.flatMap((x) => x.type === 'GreatWorkCompleted' && x.again && x.player === e.to ? [x] : []);
        const lost = events.flatMap((x) => x.type === 'GreatWorkLost' && x.player === e.from ? [x] : []);
        const here = (w: { building: string; of: PlayerId }) => after.tiles.some((t) => t.landmark?.city === e.city && t.landmark.building === w.building && t.landmark.of === w.of);
        const works = (team.has(e.to) && !team.has(e.from) ? taken : team.has(e.from) && !team.has(e.to) ? lost : []).filter(here);
        if (works.length && !returned) {
          const gain = team.has(e.to);
          const names = works.map((w) => BUILDING_NAME[w.building]);
          push(i, gain ? e.to : e.from, { tier: gain ? 'legendary' : 'major', at: city?.pos ?? null, title: names.join(' and '), kicker: gain ? 'World wonder regained' : 'World wonder lost', place: cityName(e.city),
            effect: gain ? `regained from ${nameOf(e.from)}` : `taken by ${nameOf(e.to)}`,
            lore: gain ? 'The banners changed. The wonder returns to its builder.' : 'What was built there answers to another now.',
            details: [], deltas: [], loss: !gain, emblem: 'greatwork' });
          break;
        }
        if (folded.has(i)) break;
        if (team.has(e.to) && !team.has(e.from)) {
          const d = city?.detail;
          push(i, e.to, { tier: 'major', at: city?.pos ?? null, title: cityName(e.city), kicker: 'A city taken',
            // How long it makes nothing is in the effect: short windows hide the detail lines. The phrase stays on one line.
            effect: (city?.founder === e.to ? `Retaken from ${nameOf(e.from)}` : `Captured from ${nameOf(e.from)}`) + (city && isOccupied(city) ? ` · ${'Makes nothing until Peace'.replaceAll(' ', '\u00a0')}` : d?.resistance ? ` · ${`Makes nothing for ${turnsWord(d.resistance)}`.replaceAll(' ', '\u00a0')}` : ''),
            lore: 'The banners changed. The city remains.', deltas: [], emblem: 'captured',
            details: [
              ...(d?.buildings.length ? [`Buildings kept: ${d.buildings.map((b) => itemName({ kind: 'Building', building: b }, faction(e.to))).join(', ')}.`] : []),
            ] });
        } else if (team.has(e.from) && !team.has(e.to)) {
          // A rival capital you held takes its point with it: the loss is said on the card, never left to the report.
          const point = events.some((x) => x.type === 'CapitalLost' && x.capital === e.city && x.player === e.from);
          // A Byzantine capital can go home with its garrison alive.
          const relieved = !!returned && events.some((x) => x.type === 'UnitDestroyed' && x.owner === returned.from && x.at.q === returned.at.q && x.at.r === returned.at.r);
          push(i, e.from, { tier: 'major', at: city?.pos ?? null, title: cityName(e.city), effect: `${point ? '−1 VP · ' : ''}${returned ? 'Returned to' : 'Taken by'} ${nameOf(returned?.to ?? e.to)}`, kicker: point ? 'A loss' : 'A city is lost',
            lore: returned?.by != null ? `${upperFirst(nameOf(returned.by))} freed it.` : relieved ? 'The garrison died and no replacement arrived.' : returned ? 'The city is home again.' : 'What was built there answers to another now.', details: [point ? 'It was a rival capital you held. Retake it and the point returns.' : 'Retake it to win back its territory and yields.'],
            deltas: point ? [{ counter: 'vp', amount: -1 }] : [], loss: true, emblem: 'captured' });
        }
        break;
      }
      // A wonder lost or won with no capture beside it (a raze, a sack): its own card. A capture's card above already names it.
      case 'GreatWorkCompleted':
      case 'GreatWorkLost': {
        if (e.type === 'GreatWorkCompleted' && !e.again) break;
        const gain = e.type === 'GreatWorkCompleted';
        // A capture whose city holds this wonder's tile has already told it (above); otherwise the wonder tells itself.
        const sitedAt = after.tiles.find((t) => t.landmark?.building === e.building && t.landmark.of === e.of)?.landmark?.city;
        if (events.some((x) => x.type === 'CityCaptured' && x.city === sitedAt && (gain ? x.to === e.player : x.from === e.player))) break;
        const razed = events.find((x): x is Extract<Event, { type: 'CityRazed' }> => x.type === 'CityRazed' && x.from === e.player);
        // The city the wonder stands in, as the built card names it: its tile, else the city that changed hands with it.
        const moved = events.find((x): x is Extract<Event, { type: 'CityCaptured' }> => x.type === 'CityCaptured' && (gain ? x.to === e.player : x.from === e.player));
        const site = sitedAt !== undefined && cities.has(sitedAt) ? sitedAt : moved && cities.has(moved.city) ? moved.city : undefined;
        push(i, e.player, { tier: gain ? 'legendary' : 'major', at: razed ? cities.get(razed.city)?.pos ?? razed.at : capital(e.player), title: BUILDING_NAME[e.building],
          kicker: gain ? 'World wonder regained' : razed ? 'World wonder destroyed' : 'World wonder lost', place: razed ? cityName(razed.city) : site !== undefined ? cityName(site) : undefined,
          effect: razed && !gain ? 'destroyed with its city' : '',
          lore: gain ? 'The wonder is yours again.' : 'What was built there is gone from your hands.',
          details: [], deltas: [], loss: !gain, emblem: 'greatwork' });
        break;
      }
      case 'CityRazed': {
        if (events.some((x) => x.type === 'CapitalTaken' && x.capital === e.city) && team.has(e.by)) break;
        if (folded.has(i)) break;
        // A town lost with Constantinople is on that card.
        if (events.some((x) => x.type === 'CapitalFell' && (x.capital === e.city || x.cities.includes(e.city)))) break;
        const nameOf = (id: number) => isBarbarian(id) ? 'Barbarians' : empire(id);
        const at = cities.get(e.city)?.pos ?? e.at;
        if (team.has(e.by) && !team.has(e.from)) {
          push(i, e.by, { tier: 'major', at, title: cityName(e.city), kicker: e.ordered ? 'A city razed' : RAIDER_SACK_KICKER,
            effect: e.ordered ? 'Razed by order' : `Sacked from ${nameOf(e.from)}`, lore: e.ordered ? 'Its tiles are released.' : 'The walls fell, and the spoils passed to the victors.', emblem: 'captured', deltas: [],
            details: [
              ...(e.sack_gold === undefined ? [] : [e.ordered ? `Gold gained: ${e.sack_gold}.` : `Gold taken: ${e.sack_gold}.`]),
              ...(e.food === undefined ? [] : [`Food gained: ${e.food}.`]),
              ...(e.camp === undefined ? [] : ['A warband camp was raised among the ruins.']),
            ] });
        } else if (team.has(e.from) && !team.has(e.by)) {
          push(i, e.from, { tier: 'major', at, title: cityName(e.city), kicker: e.ordered && !e.occupied ? 'A former city razed' : 'A city is lost',
            effect: `${e.ordered ? 'Razed' : isBarbarian(e.by) ? 'Burned' : 'Sacked'} by ${nameOf(e.by)}`, lore: 'Nothing is left to retake.',
            details: ['The city is destroyed and cannot be retaken.'], deltas: [], loss: !e.ordered || !!e.occupied, emblem: 'captured' });
        }
        break;
      }
      // Barbarians broke into a capital and looted it: the city stands, poorer and smaller.
      case 'CityLooted': {
        // The losses are the card's effect line: details are clipped on small screens.
        const lost = [...(e.gold > 0 ? [`${e.gold} Gold`] : []), ...(e.population_lost > 0 ? [`${e.population_lost} population`] : [])];
        push(i, e.owner, { tier: 'major', at: cities.get(e.city)?.pos ?? e.at, title: cityName(e.city), kicker: 'Looted by Barbarians',
          effect: lost.length ? `Lost ${lost.join(' and ')}` : 'Nothing was taken', lore: 'The raiders took what they could carry.',
          details: [`Barbarians leave it alone for ${RULES.barbarians.lootRespite} turns.`],
          deltas: e.gold > 0 ? [{ counter: 'gold', amount: -e.gold }] : [], loss: true, emblem: 'captured' });
        break;
      }
      case 'CapitalTaken': {
        const ours = team.has(e.captor);
        const at = cities.get(e.capital)?.pos ?? null;
        const who = empire(e.captor), Who = Empire(e.captor);
        const victim = events.find((x): x is Extract<Event, { type: 'CityCaptured' }> => x.type === 'CityCaptured' && x.city === e.capital)?.from
          ?? events.find((x): x is Extract<Event, { type: 'CityRazed' }> => x.type === 'CityRazed' && x.city === e.capital)?.from
          ?? cities.get(e.capital)?.original_capital_of ?? null;
        const from = victim !== null ? empire(victim) : null;
        const card = { tier: ours ? 'legendary' as const : 'major' as const, at, title: e.name, kicker: from ? `Original capital taken from ${from}` : 'Original capital taken',
          effect: `${ours ? '+1 VP while you hold it' : `${Who} ${verbFor(who, 'score')} 1 VP while holding it`}`,
          lore: ours ? `${e.name}’s gates are yours.` : `${e.name} has fallen to ${who}.`,
          details: ['The point is lost if anyone takes the city.',
            ...(!ours && countOf(e.captor) ? [countOf(e.captor)!] : [])],
          deltas: ours ? [{ counter: 'vp' as const, amount: 1 }] : [], emblem: 'captured' as const,
          ...(victim !== null && faction(victim) && !unknown(victim) ? { frame: faction(victim)! } : {}), seal: 1, ...(ours ? {} : { loss: true }) };
        if (ours) push(i, e.captor, { ...card, gain: { name: e.name, how: `${You(e.captor)} took ${e.name}${from ? `, the original capital of ${from}` : ', a rival’s original capital'}.${idle(e.capital)}`, keep: ownHeldWith(e.name) } });
        else {
          const player = after.players.find((p) => p.id === e.captor);
          if (player) out.push({ ...card, id: `${after.turn}:${i}:${e.captor}`, eventIndex: i,
            owner: e.captor, faction: player.faction, partner: false, ...(unknown(e.captor) ? { unknown: true } : {}) });
        }
        break;
      }
      // A treaty took effect for your team (Peace, an Alliance, Open Borders), with any Gold its deal moved.
      case 'ProposalAccepted': {
        const card = treatyMoment(events, i, viewer, after, before);
        if (card) push(i, viewer, card);
        break;
      }
      // Victory already owns the Game Over takeover. No second ceremony over its controls.
    }
  });
  attachVpCards(out, points, events.length, viewer, before, after);
  // The first time barbarians loot or burn one of your own cities: the raid film plays just before that city's card
  // (one film for the turn, however many raids; `RaidFilm` decides whether it is still unseen in this game).
  // Not the towns the fall of Constantinople leaves behind: nobody raided them.
  const scattered = new Set(events.flatMap((e) => (e.type === 'CapitalFell' ? e.cities : [])));
  const raidOn = (e: Event): e is Extract<Event, { type: 'CityLooted' | 'CityRazed' }> => (e.type === 'CityLooted' && e.owner === viewer) || (e.type === 'CityRazed' && isBarbarian(e.by) && e.from === viewer && !scattered.has(e.city));
  const raided = events.find(raidOn), raid = raided ? events.indexOf(raided) : -1;
  const me = after.players.find((p) => p.id === viewer);
  if (raided && me) out.unshift({ id: `${after.turn}:${raid}:raid`, eventIndex: raid, owner: viewer, faction: me.faction, partner: false, tier: 'major',
    at: null, title: `Barbarians ${raided.type === 'CityLooted' ? 'looted' : 'burned'} ${cityName(raided.city)}`, kicker: 'Barbarian raid', effect: '', lore: '', details: [], deltas: [], loss: true, raid: true });
  out.push(...meetingsForTurn(before, after, events.length));
  attachNaturalWondersForTurn(out, before, after, viewer, events.length + 100);
  // Your units lost this turn: one Losses card names them and any city lost with them (#2097). A city's plain loss card
  // is folded into it; a card with a point, a wonder or a raid film behind it still tells its own story.
  const losses = lossesCard(events, viewer, before, after);
  if (losses && me) {
    const folded = (m: Moment) => m.owner === viewer && losses.cities.includes(m.eventIndex) && m.loss && m.emblem === 'captured' && !m.vpLost && !m.vp
      && !out.some((r) => r.raid && r.eventIndex === m.eventIndex);
    out.splice(0, out.length, ...out.filter((m) => !folded(m)));
    out.push({ id: `${after.turn}:losses:${viewer}`, eventIndex: losses.eventIndex, tier: LOSSES_TIER, owner: viewer, faction: me.faction, partner: false,
      at: losses.at, kicker: LOSSES_KICKER, title: losses.title, effect: '', lore: '', details: [], deltas: [], loss: true, losses: losses.entries });
  }
  return out.sort((a, b) => TIER_ORDER[b.tier] - TIER_ORDER[a.tier] || a.eventIndex - b.eventIndex);
}

/**
 * Turn every VP gain of the viewer's team into a takeover that says how it was earned and counts up to the team's
 * total. A rise in the team's VP that no event explains still gets a takeover: no point is ever gained in silence.
 */
function attachVpCards(out: Moment[], points: { moment: Moment; amount: number; gain?: VpGain }[], base: number, viewer: PlayerId, before: PlayerView | null, after: PlayerView): void {
  const teamVp = (v: PlayerView) => v.standings?.find((s) => s.team === v.team)?.vp ?? v.players.filter((p) => p.team === v.team).reduce((n, p) => n + p.vp, 0);
  const final = teamVp(after);
  const explained = points.reduce((n, p) => n + p.amount, 0);
  // Only across a real turn: a replayed card or a view compared with itself says nothing about the score.
  const unexplained = before && before.turn < after.turn && before.team === after.team ? final - teamVp(before) - explained : 0;
  const me = after.players.find((p) => p.id === viewer);
  if (unexplained > 0 && me) {
    const moment: Moment = { id: `${after.turn}:vp:${viewer}`, eventIndex: base, tier: 'major', owner: viewer, faction: me.faction, partner: false, at: null,
      title: 'VP scored', effect: `+${unexplained} VP`, lore: '', details: [], deltas: [{ counter: 'vp', amount: unexplained }] };
    points.push({ moment, amount: unexplained, gain: { name: 'VP scored', how: 'Your score rose this turn. The Victory race lists every point you have.', keep: '' } });
    out.push(moment);
  }
  let total = final;
  for (const p of [...points].sort((a, b) => b.moment.eventIndex - a.moment.eventIndex)) {
    if (p.amount > 0) {
      const mate = p.moment.owner === viewer ? null : after.players.find((x) => x.id === p.moment.owner)?.name ?? 'Your teammate';
      p.moment.vp = vpCardFor(after, p.gain ?? { name: p.moment.title, how: `${p.moment.effect}.`, keep: '' }, p.amount, total, mate);
    }
    total -= p.amount;
  }
}

/**
 * The cards a turn plays, in order. Every victory point your team gained leads, one takeover each in the order they
 * were scored, and is never folded into "+N more"; then your era-up and the Age's new missions; every first meeting follows
 * them (it happens once per empire); then up to three of the rest, a lost point always among them.
 */
export function planMoments(all: readonly Moment[]): { shown: Moment[]; collapsed: Moment[] } {
  // The Losses card stands beside the story (`LossesCard`), never in its queue or its "+N more".
  const moments = all.filter((m) => !m.losses);
  const gained = moments.filter((m) => m.vp).sort((a, b) => a.eventIndex - b.eventIndex);
  const meets = moments.filter((m) => (m.meeting || m.unitIntro || m.naming || m.naturalWonder || m.eliminated) && !m.vp).sort((a, b) => a.eventIndex - b.eventIndex);
  const rest = planOthers(moments.filter((m) => !m.meeting && !m.unitIntro && !m.naming && !m.naturalWonder && !m.eliminated && !m.vp));
  const at = rest.shown.findIndex((m) => !m.eraUp && !m.chapter);
  const k = at < 0 ? rest.shown.length : at;
  return { shown: [...gained, ...rest.shown.slice(0, k), ...meets, ...rest.shown.slice(k)], collapsed: rest.collapsed };
}

/**
 * A turn's story as it plays: what an alarm tells is left out, and an empire you meet this turn introduces itself before
 * the alarms that name it (#4450). `greetings` counts those first cards; the rest follow the alarms.
 */
export function planStory(moments: readonly Moment[], alarms: readonly Alarm[]): { shown: Moment[]; collapsed: Moment[]; greetings: number } {
  const told = new Set(alarms.flatMap((a) => a.events));
  const named = new Set(alarms.flatMap((a) => [a.team, a.enemy, ...(a.coalition ?? []).map((c) => c.team)]));
  const { shown, collapsed } = planMoments(moments.filter((m) => !told.has(m.eventIndex)));
  const greets = (m: Moment) => !!m.meeting && named.has(m.meeting.team);
  const first = shown.filter(greets);
  return { shown: [...first, ...shown.filter((m) => !greets(m))], collapsed, greetings: first.length };
}

function planOthers(moments: readonly Moment[]): { shown: Moment[]; collapsed: Moment[] } {
  // An Age's new missions are never collapsed: they play right after your era-up, else first.
  const checks = moments.filter((m) => m.chapter);
  const raid = moments.find((m) => m.raid);
  const loss = raid && moments.find((m) => !m.raid && m.loss && m.owner === raid.owner && m.eventIndex === raid.eventIndex);
  // Reserve one recap slot for the raid pair, after the era-up if there is one.
  const priority = (m: Moment) => loss ? (m.eraUp ? 2 : m === loss ? 1 : 0) : 0;
  const ordered = moments.filter((m) => !m.chapter && !(loss && m === raid))
    .sort((a, b) => priority(b) - priority(a) || TIER_ORDER[b.tier] - TIER_ORDER[a.tier] || a.eventIndex - b.eventIndex);
  // A lost point always shows: it takes one of the turn's places rather than waiting in the report.
  const lost = ordered.filter((m) => m.vpLost);
  const others = ordered.filter((m) => !m.vpLost).slice(0, Math.max(0, (checks.length ? 2 : 3) - lost.length));
  const shown = ordered.filter((m) => lost.includes(m) || others.includes(m));
  const collapsed = ordered.filter((m) => !shown.includes(m) && m.tier !== 'minor');
  // Several Ages can open together. Keep each check after its own era-up, or in event order for rivals.
  let next = 0;
  for (const check of checks) {
    const up = shown.findIndex((m) => m.eraUp);
    next = Math.max(next, up + 1);
    shown.splice(next, 0, check);
    next++;
  }
  if (raid && loss && shown.includes(loss)) shown.splice(shown.indexOf(loss), 0, raid);
  return { shown, collapsed };
}
