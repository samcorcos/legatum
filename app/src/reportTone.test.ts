// Turn report tone (playtest-5: "all the events here feel equivalent"): every line is good, bad or
// neutral from the viewer's side, and combat lines answer "from where?".
import { describe, expect, it } from 'vitest';
import type { Event, Hex } from './types';
import { formatEvents, lineSegments, toneCounts, type ReportContext, type Tone } from './format';
import { chipCounts } from './ui/TurnReport';

// The viewer is player 0 on team 0 with teammate 1; player 2 (team 2) is another empire.
const ctx: ReportContext = {
  me: 0,
  team: [0, 1],
  teamId: 0,
  turn: 12,
  teamPlayers: (t) => (t === 0 ? [0, 1] : [t]),
  teamName: (t) => (t === 0 ? 'you' : `Team ${t}`),
  empireName: (t) => `Team ${t}`,
  playerName: (id) => (id === null ? 'nobody' : `P${id}`),
  unitKind: (id) => (id === 7 ? 'Archer' : id === 9 ? 'Spearman' : null),
  cityName: (id) => (id === 1 ? 'Beacon' : 'Elsewhere'),
  cityPos: (id) => (id === 1 ? { q: 2, r: 2 } : null),
  place: () => 'Beacon',
};
const at: Hex = { q: 3, r: 1 };
const ev = (e: Record<string, unknown>) => e as unknown as Event;
const relation = (over: Record<string, unknown> = {}) => ({ a: 0, b: 2, state: 'War', effective_turn: 13, guarantee_until: 0, version: 1, security: null, war_id: 1, declarers: [2], ...over });
const proposal = { id: 4, from: 2, to: 0, proposer: 2, created_turn: 11, respond_by: 14, relation_version: 1, kind: 'Peace' };
const battle = (over: Record<string, unknown>) => ev({
  type: 'Battle', attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Spearman' }, at,
  attacker_at: { q: 5, r: 1 }, attacker_strength: { total: 15, parts: [] }, defender_strength: { total: 10, parts: [] },
  damage_to_attacker: 0, damage_to_defender: 35, attacker_roll: 100, defender_roll: 100, attacker_hp_after: 100,
  defender_hp_after: 65, ranged: true, meeting: false, ...over,
});
const enemyShot = battle({ attacker: 9, attacker_owner: 2, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } });

/** One or more events per event type, each with the tone the viewer should see. TS enforces every type is here. */
const CASES: Record<Event['type'], [string, Event, Tone][]> = {
  WarDeclared: [
    ['surprise war on you', ev({ type: 'WarDeclared', relation: relation({ effective_turn: 12 }) }), 'bad'],
    ['war on you next turn', ev({ type: 'WarDeclared', relation: relation() }), 'bad'],
    ['your declaration', ev({ type: 'WarDeclared', relation: relation({ declarers: [0] }) }), 'neutral'],
    ['others at war', ev({ type: 'WarDeclared', relation: relation({ a: 2, b: 3 }) }), 'neutral'],
  ],
  PeaceEstablished: [['peace', ev({ type: 'PeaceEstablished', relation: relation({ state: 'Peace' }) }), 'neutral']],
  WarJoined: [
    ['you joined an ally\'s war', ev({ type: 'WarJoined', team: 0, ally: 2, relation: relation({ a: 0, b: 3 }) }), 'neutral'],
    ['an ally joined your war', ev({ type: 'WarJoined', team: 2, ally: 0, relation: relation({ a: 2, b: 3 }) }), 'good'],
    ['a team joined a war on you', ev({ type: 'WarJoined', team: 3, ally: 2, relation: relation({ a: 0, b: 3 }) }), 'bad'],
  ],
  CallToArms: [
    ['your ally calls you', ev({ type: 'CallToArms', call: { id: 9, team: 0, ally: 2, target: 3, created_turn: 5, respond_by: 6, alliance_version: 1, war_version: 1 } }), 'neutral'],
  ],
  CallAnswered: [
    ['your ally joined your war', ev({ type: 'CallAnswered', joined: true, effective_turn: 6, call: { id: 9, team: 2, ally: 0, target: 3, created_turn: 5, respond_by: 6, alliance_version: 1, war_version: 1 } }), 'good'],
    ['your ally declined your call', ev({ type: 'CallAnswered', joined: false, effective_turn: 6, call: { id: 9, team: 2, ally: 0, target: 3, created_turn: 5, respond_by: 6, alliance_version: 1, war_version: 1 } }), 'bad'],
    ['you declined', ev({ type: 'CallAnswered', joined: false, effective_turn: 6, call: { id: 9, team: 0, ally: 2, target: 3, created_turn: 5, respond_by: 6, alliance_version: 1, war_version: 1 } }), 'neutral'],
  ],
  CallLapsed: [
    ['no answer', ev({ type: 'CallLapsed', effective_turn: 7, reason: 'No answer: the Alliance and the Peace stand', call: { id: 9, team: 0, ally: 2, target: 3, created_turn: 5, respond_by: 6, alliance_version: 1, war_version: 1 } }), 'neutral'],
  ],
  SoldierHired: [
    ['you hired', ev({ type: 'SoldierHired', player: 0, unit: 9, kind: 'Spearman', camp: { q: 2, r: 2 }, at: { q: 3, r: 2 }, gold: 40 }), 'good'],
    ['a rival hired', ev({ type: 'SoldierHired', player: 2, unit: 9, kind: 'Spearman', camp: { q: 2, r: 2 }, at: { q: 3, r: 2 }, gold: 40 }), 'neutral'],
  ],
  CityBought: [
    ['you bought', ev({ type: 'CityBought', city: 1, buyer: 0, seller: 2, paid: 400 }), 'good'],
    ['your city was bought', ev({ type: 'CityBought', city: 1, buyer: 2, seller: 0, paid: 400 }), 'bad'],
    ['others', ev({ type: 'CityBought', city: 1, buyer: 2, seller: 3, paid: 400 }), 'neutral'],
  ],
  CapitalFell: [
    ['you took it all', ev({ type: 'CapitalFell', player: 2, captor: 0, capital: 1, cities: [4, 5] }), 'good'],
    ['you lost it all', ev({ type: 'CapitalFell', player: 0, captor: 2, capital: 1, cities: [4] }), 'bad'],
  ],
  TreatyActivated: [['alliance', ev({ type: 'TreatyActivated', relation: relation({ state: 'Alliance', guarantee_until: 0, security: { id: 3, started_turn: 12, protected_until: 22 } }) }), 'neutral']],
  WarSettled: [
    ['you keep one', ev({ type: 'WarSettled', ceded: [{ city: 4, name: 'Lyon', legal: 2, holder: 0, to: 0 }], returned: [] }), 'good'],
    ['you lose one', ev({ type: 'WarSettled', ceded: [{ city: 4, name: 'Bern', legal: 0, holder: 2, to: 2 }], returned: [] }), 'bad'],
    ['both', ev({ type: 'WarSettled', ceded: [{ city: 4, name: 'Lyon', legal: 2, holder: 0, to: 0 }], returned: [{ city: 5, name: 'Nantes', legal: 2, holder: 0, to: 2 }] }), 'neutral'],
  ],
  WarWearied: [
    ['yours', ev({ type: 'WarWearied', team: 0, enemy: 2, total: 52 }), 'bad'],
    ['others, to an observer', ev({ type: 'WarWearied', team: 2, enemy: 3, total: 52 }), 'neutral'],
  ],
  ConcessionDelivered: [
    ['they pay you in full', ev({ type: 'ConcessionDelivered', proposal: 4, from: 2, to: 0, resource: 'Iron', due: 40, paid: 40, at_once: true }), 'good'],
    ['they fall short', ev({ type: 'ConcessionDelivered', proposal: 4, from: 2, to: 0, resource: 'Iron', due: 3, paid: 1 }), 'bad'],
    ['you fall short', ev({ type: 'ConcessionDelivered', proposal: 4, from: 0, to: 2, resource: 'Iron', due: 3, paid: 1 }), 'bad'],
    ['you pay in full', ev({ type: 'ConcessionDelivered', proposal: 4, from: 0, to: 2, resource: 'Iron', due: 3, paid: 3, first: true }), 'neutral'],
    ['Gold a turn falls short', ev({ type: 'ConcessionDelivered', proposal: 4, from: 2, to: 0, due: 5, paid: 1 }), 'bad'],
    ['a teammate falls short', ev({ type: 'ConcessionDelivered', proposal: 4, from: 1, to: 2, resource: 'Iron', due: 3, paid: 1 }), 'neutral'],
  ],
  ConcessionCancelled: [
    ['theirs to you end', ev({ type: 'ConcessionCancelled', proposal: 4, from: 2, to: 0, resource: 'Iron', left: 12 }), 'bad'],
    ['yours end', ev({ type: 'ConcessionCancelled', proposal: 4, from: 0, to: 2, resource: 'Iron', left: 12 }), 'neutral'],
  ],
  ConquestsCounted: [['your points', ev({ type: 'ConquestsCounted', team: 0, conquest: { team: 0, turn: 12, points: 560, cities: 400, weight: 140 }, position: { power: 100, army: 100, cities: 220, average: 140, weight: 140 }, total: 560 }), 'neutral']],
  BordersOpened: [['open borders', ev({ type: 'BordersOpened', a: 0, b: 2, effective_turn: 12 }), 'neutral']],
  BordersClosed: [['borders closed', ev({ type: 'BordersClosed', a: 0, b: 2, effective_turn: 12, reason: 'They went to War' }), 'neutral']],
  TreatyEnded: [
    ['your ally left you', ev({ type: 'TreatyEnded', treaty_id: 3, a: 0, b: 2, effective_turn: 12, reason: 'P2 left the Alliance' }), 'bad'],
    ['you left', ev({ type: 'TreatyEnded', treaty_id: 3, a: 0, b: 2, effective_turn: 12, reason: 'P0 & P1 left the Alliance' }), 'neutral'],
    ['eliminated', ev({ type: 'TreatyEnded', treaty_id: 3, a: 0, b: 2, effective_turn: 12, reason: 'Team eliminated' }), 'neutral'],
  ],
  TreatyBreached: [
    ['broken against you', ev({ type: 'TreatyBreached', treaty_id: 3, by: 2, with: 0, player: 2, cost: 60, effective_turn: 12 }), 'bad'],
    ['you broke it and paid', ev({ type: 'TreatyBreached', treaty_id: 3, by: 0, with: 2, player: 0, cost: 60, effective_turn: 12 }), 'bad'],
    ['others', ev({ type: 'TreatyBreached', treaty_id: 3, by: 2, with: 3, player: 2, cost: 60, effective_turn: 12 }), 'neutral'],
  ],
  TreatyPayment: [
    ['you paid to leave an Alliance', ev({ type: 'TreatyPayment', player: 0, gold: 30, cause: 'Alliance breach', treaty_id: 3, effective_turn: 12 }), 'bad'],
    ['you paid the breach cost', ev({ type: 'TreatyPayment', player: 0, gold: 30, cause: 'Alliance breach', treaty_id: 3, effective_turn: 12 }), 'bad'],
    ['your teammate paid', ev({ type: 'TreatyPayment', player: 1, gold: 60, cause: 'Alliance breach', treaty_id: 3, effective_turn: 12 }), 'bad'],
  ],
  Coalition: [
    ['a rival joined a coalition against you', ev({ type: 'Coalition', target: 0, team: 2, change: { kind: 'Joined' } }), 'bad'],
    ['the coalition against you went to War', ev({ type: 'Coalition', target: 0, change: { kind: 'Launched', reason: 'Strength' } }), 'bad'],
    ['you joined a coalition', ev({ type: 'Coalition', target: 2, team: 0, change: { kind: 'Joined' } }), 'neutral'],
    ['the coalition against you broke up', ev({ type: 'Coalition', target: 0, change: { kind: 'Dissolved' } }), 'neutral'],
  ],
  AllianceBetrayed: [
    ['a rival betrayed you', ev({ type: 'AllianceBetrayed', betrayal: { by: 2, against: 0, turn: 12, until: 32 } }), 'bad'],
    ['you betrayed them', ev({ type: 'AllianceBetrayed', betrayal: { by: 0, against: 2, turn: 12, until: 32 } }), 'bad'],
    ['others', ev({ type: 'AllianceBetrayed', betrayal: { by: 2, against: 3, turn: 12, until: 32 } }), 'neutral'],
  ],
  ProposalCreated: [['offer', ev({ type: 'ProposalCreated', proposal }), 'neutral']],
  ProposalAccepted: [['offer', ev({ type: 'ProposalAccepted', proposal, effective_turn: 12 }), 'neutral']],
  ProposalRejected: [['offer', ev({ type: 'ProposalRejected', proposal, effective_turn: 12 }), 'neutral']],
  ProposalWithdrawn: [['offer', ev({ type: 'ProposalWithdrawn', proposal, effective_turn: 12 }), 'neutral']],
  ProposalExpired: [['offer', ev({ type: 'ProposalExpired', proposal, effective_turn: 12 }), 'neutral']],
  ProposalInvalidated: [['offer', ev({ type: 'ProposalInvalidated', proposal, effective_turn: 12, reason: 'war' }), 'neutral']],
  OrderSuperseded: [['superseded', ev({ type: 'OrderSuperseded', decision: { team: 0, player: 1, order: { type: 'DeclareWar', against: 2 }, winner: 0, winner_order: { type: 'DeclareWar', against: 2 }, reported_turn: 12 } }), 'neutral']],
  UnitAwakened: [['yours', ev({ type: 'UnitAwakened', unit: 7, owner: 0, unit_kind: 'Archer', at }), 'neutral']],
  UnitHealed: [['yours', ev({ type: 'UnitHealed', unit: 7, owner: 0, unit_kind: 'Archer', at }), 'good']],
  HealStopped: [['yours', ev({ type: 'HealStopped', unit: 7, owner: 0, unit_kind: 'Archer', at }), 'neutral']],
  AutomationStopped: [['yours', ev({ type: 'AutomationStopped', unit: 7, owner: 0, at, reason: 'EnemySighted' }), 'neutral']],
  UnitMoved: [['moved', ev({ type: 'UnitMoved', unit: 9, owner: 2, from: at, to: { q: 4, r: 1 } }), 'neutral']],
  MoveBlocked: [
    ['your move stopped', ev({ type: 'MoveBlocked', unit: 7, owner: 0, at, toward: at, reason: 'move stopped after 2 blocked turns: blocked' }), 'neutral'],
    ['ordinary block', ev({ type: 'MoveBlocked', unit: 7, owner: 0, at, toward: at, reason: 'occupied' }), 'neutral'],
  ],
  CityReinforced: [
    ['your unit reached its city first', ev({ type: 'CityReinforced', unit: 9, owner: 0, unit_kind: 'Spearman', city: 1, at }), 'good'],
    ['their unit reached its city first', ev({ type: 'CityReinforced', unit: 9, owner: 2, unit_kind: 'Spearman', city: 5, at }), 'neutral'],
  ],
  Bounce: [['bounce', ev({ type: 'Bounce', units: [7, 8], tile: at }), 'neutral']],
  AttackPursuit: [
    ['your target slipped away', ev({ type: 'AttackPursuit', unit: 7, owner: 0, at, target: 9, target_owner: 2, target_kind: 'Spearman', target_at: at, outcome: 'Followed' }), 'neutral'],
    ['awaiting war', ev({ type: 'AttackPursuit', unit: 7, owner: 0, at, target: 9, target_owner: 2, target_kind: 'Spearman', target_at: at, outcome: 'AwaitingWar' }), 'neutral'],
  ],
  Battle: [
    ['your Ranger bombarded them', battle({}), 'good'],
    ['their shot hit your Ranger', enemyShot, 'bad'],
    ['your city fired on them', battle({ attacker: { city: 1 }, attacker_at: { q: 2, r: 2 } }), 'good'],
    ['their city fired on you', battle({ attacker: { city: 5 }, attacker_owner: 2, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } }), 'bad'],
    ['barbarians attacked you', battle({ attacker: 9, attacker_owner: 255, ranged: false, damage_to_attacker: 20, attacker_hp_after: 80, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } }), 'bad'],
    ['their attacker died on your defender', battle({ attacker: 9, attacker_owner: 2, ranged: false, damage_to_attacker: 100, attacker_hp_after: 0, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } }), 'good'],
    ['your attacker died', battle({ ranged: false, damage_to_attacker: 100, attacker_hp_after: 0 }), 'bad'],
    ['your city was hit', battle({ attacker: 9, attacker_owner: 2, defender: { kind: 'City', city: 1, owner: 0 } }), 'bad'],
    ['a meeting you lost more in', battle({ ranged: false, meeting: true, damage_to_attacker: 40, attacker_hp_after: 60, damage_to_defender: 20, defender_hp_after: 80 }), 'bad'],
    ['others fighting', battle({ attacker_owner: 3, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Spearman' } }), 'neutral'],
  ],
  UnitDestroyed: [
    ['yours', ev({ type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Archer', at }), 'bad'],
    ['theirs, no battle of yours', ev({ type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at }), 'neutral'],
  ],
  UnitDisbanded: [['yours', ev({ type: 'UnitDisbanded', unit: 7, owner: 0, reason: 'upkeep' }), 'bad']],
  SettlerCaptured: [
    ['yours taken', ev({ type: 'SettlerCaptured', unit: 4, from: 0, to: 2, at }), 'bad'],
    ['you took one', ev({ type: 'SettlerCaptured', unit: 4, from: 2, to: 0, at }), 'good'],
  ],
  CityFounded: [
    ['yours', ev({ type: 'CityFounded', city: 1, owner: 0, name: 'Beacon', at }), 'good'],
    ['theirs', ev({ type: 'CityFounded', city: 5, owner: 2, name: 'Far', at }), 'neutral'],
  ],
  ProvinceFormed: [
    ['yours', ev({ type: 'ProvinceFormed', owner: 0, city: 1, name: 'Beacon', at }), 'good'],
    ['theirs', ev({ type: 'ProvinceFormed', owner: 2, city: 5, name: 'Far', at }), 'neutral'],
  ],
  FlowerWars: [['yours', ev({ type: 'FlowerWars', city: 1, owner: 0, population: 3 }), 'good'], ['theirs', ev({ type: 'FlowerWars', city: 1, owner: 2, population: 3 }), 'neutral']],
  MandekaluLoot: [['yours', ev({ type: 'MandekaluLoot', player: 0, victim: 'Knight', at, materials: [['Steel', 10]] }), 'good'], ['theirs', ev({ type: 'MandekaluLoot', player: 2, victim: 'Knight', at, materials: [['Steel', 10]] }), 'neutral']],
  CityGrew: [['yours', ev({ type: 'CityGrew', city: 1, owner: 0, population: 3 }), 'good']],
  CityStarved: [['yours', ev({ type: 'CityStarved', city: 1, owner: 0, population: 2 }), 'bad']],
  CityLiberated: [
    ['lost', ev({ type: 'CityLiberated', city: 1, from: 0, to: 2, at: { q: 1, r: 1 } }), 'bad'],
    ['you freed', ev({ type: 'CityLiberated', city: 1, from: 2, to: 1, by: 0, at: { q: 1, r: 1 } }), 'good'],
    ['freed for you', ev({ type: 'CityLiberated', city: 1, from: 2, to: 0, by: 1, at: { q: 1, r: 1 } }), 'good'],
    ['returned', ev({ type: 'CityLiberated', city: 1, from: 2, to: 0, at: { q: 1, r: 1 } }), 'good'],
  ],
  GuardLeft: [
    ['your guard relieved', ev({ type: 'GuardLeft', unit: 7, owner: 0, unit_kind: 'Pikeman', city: 1, city_owner: 1, at: { q: 1, r: 1 }, lost: false, why: 'Relieved' }), 'neutral'],
    ['your guard lost', ev({ type: 'GuardLeft', unit: 7, owner: 0, unit_kind: 'Pikeman', city: 1, city_owner: 1, at: { q: 1, r: 1 }, lost: true, why: 'Attacked' }), 'bad'],
  ],
  CityCaptured: [
    ['yours lost', ev({ type: 'CityCaptured', city: 1, from: 0, to: 2 }), 'bad'],
    ['you took it', ev({ type: 'CityCaptured', city: 1, from: 2, to: 0 }), 'good'],
  ],
  AthensCityCaptured: [
    ['your city rewarded a rival', ev({ type: 'AthensCityCaptured', city: 1, from: 0, to: 2 }), 'bad'],
    ['you earned a free technology', ev({ type: 'AthensCityCaptured', city: 1, from: 2, to: 0 }), 'good'],
  ],
  WallsBreached: [
    ['your Walls fell', ev({ type: 'WallsBreached', city: 1, owner: 0, by: 2 }), 'bad'],
    ['you broke their Walls', ev({ type: 'WallsBreached', city: 1, owner: 2, by: 0 }), 'good'],
    ['rivals fought', ev({ type: 'WallsBreached', city: 1, owner: 2, by: 3 }), 'neutral'],
  ],
  CapitalTaken: [
    ['your held point', ev({ type: 'CapitalTaken', captor: 0, capital: 5, name: 'Rome' }), 'good'],
    ['rival held point', ev({ type: 'CapitalTaken', captor: 2, capital: 5, name: 'Rome' }), 'neutral'],
  ],
  GoldGiven: [
    ['you gave a teammate Gold', ev({ type: 'GoldGiven', from: 0, to: 1, amount: 40 }), 'neutral'],
    ['a teammate gave you Gold', ev({ type: 'GoldGiven', from: 1, to: 0, amount: 40 }), 'good'],
  ],
  CapitalLost: [
    ['your held point lost', ev({ type: 'CapitalLost', player: 0, capital: 5, name: 'Rome' }), 'bad'],
    ['rival held point lost', ev({ type: 'CapitalLost', player: 2, capital: 5, name: 'Rome' }), 'neutral'],
  ],
  SpartaConquest: [['your regiments healed', ev({ type: 'SpartaConquest', city: 1, player: 0, units_healed: 2 }), 'good']],
  CityRazed: [
    ['yours sacked', ev({ type: 'CityRazed', city: 1, from: 0, by: 2, at }), 'bad'],
    ['you sacked', ev({ type: 'CityRazed', city: 1, from: 2, by: 0, at }), 'good'],
  ],
  CityRazeTick: [
    ['you razing', ev({ type: 'CityRazeTick', city: 1, owner: 0, from: 2, at, population_left: 2, gold: 10 }), 'neutral'],
    ['rival razing', ev({ type: 'CityRazeTick', city: 1, owner: 2, from: 0, at, population_left: 2, gold: 10 }), 'bad'],
  ],
  BuildingDismantled: [['yours', ev({ type: 'BuildingDismantled', city: 1, owner: 0, building: 'Workshop', reason: 'experimental capture plunder' }), 'bad']],
  ItemBought: [['routine', ev({ type: 'ItemBought', city: 1, owner: 0, item: { kind: 'Unit', unit: 'Spearman' }, gold: 60 }), 'neutral']],
  ProductionCompleted: [['yours', ev({ type: 'ProductionCompleted', city: 1, owner: 0, item: { kind: 'Unit', unit: 'Spearman' } }), 'good']],
  MegaprojectStarted: [['theirs', ev({ type: 'MegaprojectStarted', city: 5, owner: 2, building: 'GreatLibrary' }), 'neutral']],
  MissionBegun: [['you begin one', ev({ type: 'MissionBegun', player: 0, chapter: 1, route: 1, city: 1, name: 'Tver' }), 'neutral']],
  MissionCompleted: [['yours', ev({ type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: 1, name: 'Tver', vp: 1 }), 'good'], ['a rival’s', ev({ type: 'MissionCompleted', player: 2, chapter: 1, route: 1, city: 4, name: 'Kiev', vp: 1 }), 'neutral']],
  MissionTarget: [
    ['your mission names a city', ev({ type: 'MissionTarget', player: 0, chapter: 1, route: 1, city: 4, name: 'Kiev', owner: 2, why: 'found' }), 'neutral'],
    ['a rival’s names yours', ev({ type: 'MissionTarget', player: 2, chapter: 1, route: 1, city: 1, name: 'Beacon', owner: 0, why: 'found' }), 'bad'],
  ],
  MissionCancelled: [['yours', ev({ type: 'MissionCancelled', player: 0, chapter: 1, route: 1, lost: [['Kiev', 'gone']] }), 'bad']],
  MissionCutOff: [['yours', ev({ type: 'MissionCutOff', player: 0, chapter: 1, route: 1 }), 'bad']],
  MissionLost: [['yours', ev({ type: 'MissionLost', player: 0, chapter: 4, route: 1, name: 'Tver', vp: 2 }), 'bad'], ['a rival’s', ev({ type: 'MissionLost', player: 2, chapter: 4, route: 1, name: 'Kiev', vp: 2 }), 'good']],
  EraEntered: [
    ['yours', ev({ type: 'EraEntered', player: 0, era: 2, first: true }), 'good'],
    ['theirs', ev({ type: 'EraEntered', player: 2, era: 2, first: false }), 'neutral'],
  ],
  TechResearched: [
    ['yours', ev({ type: 'TechResearched', player: 0, tech: 'BronzeWorking' }), 'good'],
    ['theirs', ev({ type: 'TechResearched', player: 2, tech: 'BronzeWorking' }), 'neutral'],
  ],
  RecursiveAiAgain: [
    ['yours', ev({ type: 'RecursiveAiAgain', player: 0, percent: 20 }), 'good'],
    ['theirs', ev({ type: 'RecursiveAiAgain', player: 2, percent: 20 }), 'neutral'],
  ],
  ResearchQueueAdvanced: [['routine', ev({ type: 'ResearchQueueAdvanced', player: 0, next: 'BronzeWorking' }), 'neutral']],
  AircraftRebased: [
    ['yours', ev({ type: 'AircraftRebased', plane: 40, owner: 0, kind: 'Bomber', from: 1, to: 2 }), 'neutral'],
    ['theirs', ev({ type: 'AircraftRebased', plane: 41, owner: 2, kind: 'Fighter', from: 5, to: 6 }), 'neutral'],
  ],
  TileBought: [
    ['yours', ev({ type: 'TileBought', city: 1, owner: 0, tile: at, gold: 40 }), 'neutral'],
    ['theirs', ev({ type: 'TileBought', city: 5, owner: 2, tile: at, gold: 40 }), 'neutral'],
  ],
  TileBuyLost: [
    ['yours', ev({ type: 'TileBuyLost', city: 1, owner: 0, tile: at, winner: 2, winner_city: 5, rule: 'Closer' }), 'bad'],
  ],
  CityBombarded: [
    ['your city bombarded', ev({ type: 'CityBombarded', city: 1, owner: 0, by: 2, at, population_lost: 1, population_left: 2 }), 'bad'],
    ['you bombarded theirs', ev({ type: 'CityBombarded', city: 5, owner: 2, by: 0, at, population_lost: 1, population_left: 1 }), 'good'],
    ['you shot at their last population', ev({ type: 'CityBombarded', city: 5, owner: 2, by: 0, at, population_lost: 0, population_left: 1 }), 'neutral'],
    ['your strikes outlasted their garrison', ev({ type: 'CityBombarded', city: 5, owner: 2, by: 0, at, population_lost: 2, population_left: 1, overkill: 2 }), 'good'],
  ],
  CityLooted: [
    ['your capital looted', ev({ type: 'CityLooted', city: 1, owner: 0, at, gold: 60, population_lost: 1 }), 'bad'],
    ['a rival capital looted', ev({ type: 'CityLooted', city: 5, owner: 2, at, gold: 0, population_lost: 0 }), 'neutral'],
  ],
  TilePillaged: [
    ['you pillaged', ev({ type: 'TilePillaged', raider: 0, unit: 1, unit_kind: 'Horseman', owner: 2, city: 5, at, improvement: 'Mine', gold: 50, healed: 0 }), 'good'],
    ['yours pillaged', ev({ type: 'TilePillaged', raider: 2, unit: 9, unit_kind: 'Horseman', owner: 0, city: 1, at, improvement: 'Farm', gold: 0, healed: 50 }), 'bad'],
    ['third party', ev({ type: 'TilePillaged', raider: 2, unit: 9, unit_kind: 'Horseman', owner: 3, city: 6, at, improvement: 'Mine', gold: 25, healed: 0 }), 'neutral'],
  ],
  TileClaimed: [
    ['yours', ev({ type: 'TileClaimed', city: 1, owner: 0, tile: at }), 'good'],
    ['theirs', ev({ type: 'TileClaimed', city: 1, owner: 2, tile: at }), 'neutral'],
  ],
  TileReleased: [
    ['yours', ev({ type: 'TileReleased', city: 1, owner: 0, tile: at }), 'bad'],
    ['theirs', ev({ type: 'TileReleased', city: 1, owner: 2, tile: at }), 'neutral'],
  ],
  TilesReassigned: [
    ['yours', ev({ type: 'TilesReassigned', from: 1, to: 2, owner: 0, tiles: [at] }), 'good'],
    ['theirs', ev({ type: 'TilesReassigned', from: 1, to: 2, owner: 2, tiles: [at] }), 'neutral'],
  ],
  RuinExplored: [['yours', ev({ type: 'RuinExplored', unit: 7, owner: 0, at, reward: { kind: 'Science', amount: 25, research: null } }), 'good']],
  WonderDiscovered: [['yours', ev({ type: 'WonderDiscovered', owner: 0, at, wonder: 'VictoriaFalls', gold: 40, science: 0 }), 'good']],
  GreatWorkCompleted: [['you hold it', ev({ type: 'GreatWorkCompleted', player: 0, of: 2, building: 'GreatLibrary', again: false }), 'good']],
  GreatWorkLost: [['you lost it', ev({ type: 'GreatWorkLost', player: 0, of: 0, building: 'GreatLibrary', vp: 2 }), 'bad']],
  AgeBegan: [
    ['yours', ev({ type: 'AgeBegan', era: 2, first: 0 }), 'good'],
    ['theirs', ev({ type: 'AgeBegan', era: 2, first: 2 }), 'neutral'],
  ],
  TombStarted: [
    ['yours', ev({ type: 'TombStarted', player: 0, turns: 0 }), 'neutral'],
    ['theirs', ev({ type: 'TombStarted', player: 2, turns: 4 }), 'neutral'],
  ],
  TombPaused: [
    ['yours', ev({ type: 'TombPaused', player: 0, turns: 6 }), 'neutral'],
    ['theirs', ev({ type: 'TombPaused', player: 2, turns: 6 }), 'neutral'],
  ],
  TombRaised: [
    ['yours', ev({ type: 'TombRaised', player: 0, city: 1, name: 'Thebes', at: { q: 3, r: 3 } }), 'good'],
    ['theirs', ev({ type: 'TombRaised', player: 2, city: 5, name: 'Memphis', at: { q: 3, r: 3 } }), 'neutral'],
  ],
  HajjStarted: [
    ['yours', ev({ type: 'HajjStarted', player: 0 }), 'neutral'],
    ['theirs', ev({ type: 'HajjStarted', player: 2 }), 'neutral'],
  ],
  HajjEnded: [
    ['yours completed', ev({ type: 'HajjEnded', player: 0, completed: true }), 'good'],
    ['yours interrupted', ev({ type: 'HajjEnded', player: 0, completed: false }), 'bad'],
    ['theirs completed', ev({ type: 'HajjEnded', player: 2, completed: true }), 'neutral'],
    ['theirs interrupted', ev({ type: 'HajjEnded', player: 2, completed: false }), 'neutral'],
  ],
  VeteranRetired: [['yours', ev({ type: 'VeteranRetired', player: 0, unit: 7, kind: 'Spearman', city: 1, retired: 2, of: 3 }), 'good']],
  WildCalled: [
    ['yours', ev({ type: 'WildCalled', player: 0, camps: 3 }), 'good'],
    ['theirs', ev({ type: 'WildCalled', player: 2, camps: 3 }), 'neutral'],
  ],
  SignalBroadcast: [
    ['yours', ev({ type: 'SignalBroadcast', from: 0, receivers: [2], techs_each: 3 }), 'good'],
    ['you receive', ev({ type: 'SignalBroadcast', from: 2, receivers: [0], techs_each: 3 }), 'good'],
    ['between others', ev({ type: 'SignalBroadcast', from: 2, receivers: [3], techs_each: 3 }), 'neutral'],
  ],
  RoadsLaid: [
    ['yours', ev({ type: 'RoadsLaid', owner: 0, city: 1, at: { q: 3, r: 3 }, linked: 5 }), 'good'],
    ['a rival’s', ev({ type: 'RoadsLaid', owner: 2, city: 1, at: { q: 3, r: 3 }, linked: 5 }), 'neutral'],
  ],
  FreeTechsChosen: [['yours', ev({ type: 'FreeTechsChosen', player: 0, from: 2, techs: ['BronzeWorking', 'Currency'] }), 'good']],
  SiegeBought: [['yours', ev({ type: 'SiegeBought', unit: 7, owner: 0, gold: 160 }), 'neutral']],
  SiegeRemoved: [['yours', ev({ type: 'SiegeRemoved', unit: 7, owner: 0 }), 'neutral']],
  UnitUpgraded: [['routine', ev({ type: 'UnitUpgraded', unit: 7, owner: 0, to: 'Crossbowman', gold: 80 }), 'neutral']],
  BarbarianCampSpawned: [['camp', ev({ type: 'BarbarianCampSpawned', camp: 1, at }), 'neutral']],
  BarbarianCampDiscovered: [['camp', ev({ type: 'BarbarianCampDiscovered', camp: 1, team: 0, at }), 'neutral']],
  BarbarianScoutSpotted: [['your city spotted', ev({ type: 'BarbarianScoutSpotted', unit: 9, city: 1, owner: 0, at }), 'bad']],
  BarbarianRaidLaunched: [['raid on you', ev({ type: 'BarbarianRaidLaunched', camp: 1, city: 1, owner: 0, direction: 'north' }), 'bad']],
  BarbarianCampCleared: [['you cleared it', ev({ type: 'BarbarianCampCleared', camp: 1, at, by: 0, unit: 7, gold: 50 }), 'good']],
  DepositLow: [['yours', ev({ type: 'DepositLow', player: 0, resource: 'Iron', city: 1, at: { q: 0, r: 0 }, left: 10, turns: 10 }), 'bad']],
  DepositEmpty: [['yours', ev({ type: 'DepositEmpty', player: 0, resource: 'Iron', city: 1, at: { q: 0, r: 0 } }), 'bad']],
  ResourcesRevealed: [['yours', ev({ type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: 1, sources: 1, supply: 2 }), 'good']],
  MarketBought: [
    ['yours', ev({ type: 'MarketBought', player: 0, kind: 'Iron', amount: 10, gold: 60 }), 'neutral'],
  ],
  MarketSold: [
    ['sold', ev({ type: 'MarketSold', player: 0, kind: 'Iron', amount: 10, gold: 30 }), 'neutral'],
    ['your standing sale', ev({ type: 'MarketSold', player: 0, kind: 'Iron', amount: 4, standing: 4, gold: 5 }), 'neutral'],
  ],
  UnitPromoted: [['yours', ev({ type: 'UnitPromoted', unit: 7, owner: 0, unit_kind: 'Archer', level: 2, healed: 0, at }), 'good']],
  UnitSpecialized: [['yours', ev({ type: 'UnitSpecialized', unit: 7, owner: 0, unit_kind: 'Spearman', perk: 'Shock', at }), 'good']],
  UnitNamed: [['yours', ev({ type: 'UnitNamed', unit: 7, owner: 0, unit_kind: 'Spearman', name: 'Ironsides of Amyclae', deed: 'HeldGround', place: 'Amyclae', at }), 'good']],
  OrderFailed: [['yours', ev({ type: 'OrderFailed', player: 0, reason: 'no' }), 'bad']],
  PlayerEliminated: [
    ['you', ev({ type: 'PlayerEliminated', player: 0 }), 'bad'],
    ['another empire', ev({ type: 'PlayerEliminated', player: 2 }), 'neutral'],
  ],
  VictoryHoldStarted: [
    ['your team reaches it', ev({ type: 'VictoryHoldStarted', team: 0, vp: 10, target: 10, turns_needed: 10 }), 'good'],
    ['a rival reaches it', ev({ type: 'VictoryHoldStarted', team: 2, vp: 10, target: 10, turns_needed: 10 }), 'bad'],
  ],
  VictoryHoldBroken: [
    ['your hold is broken', ev({ type: 'VictoryHoldBroken', team: 0, turns_held: 6, vp: 9, target: 10 }), 'bad'],
    ['a rival hold is broken', ev({ type: 'VictoryHoldBroken', team: 2, turns_held: 6, vp: 9, target: 10 }), 'good'],
  ],
  GameWon: [
    ['you win', ev({ type: 'GameWon', team: 0, reason: 'VP' }), 'good'],
    ['they win', ev({ type: 'GameWon', team: 2, reason: 'VP' }), 'bad'],
  ],
  GameDrawn: [
    ['an exact tie', ev({ type: 'GameDrawn', reason: 'Draw at the turn limit: tied on 2 VP' }), 'neutral'],
  ],
};

describe('turn report tone, from the viewer\'s side', () => {
  it.each(Object.entries(CASES).flatMap(([type, cases]) => cases.map(([label, event, tone]) => [type, label, event, tone] as const)))(
    '%s: %s is %s', (_type, _label, event, tone) => {
      expect(formatEvents([event], ctx)[0].tone).toBe(tone);
    },
  );

  it('the destroyed line of a unit you killed is good, and names who did it and from where', () => {
    const kill = battle({ defender_hp_after: 0, damage_to_defender: 100 });
    const lines = formatEvents([kill, ev({ type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at })], ctx);
    expect(lines[1]).toMatchObject({ tone: 'good', from: { q: 5, r: 1 } });
    const lost = formatEvents([enemyShot, ev({ ...enemyShot, defender_hp_after: 0 } as Record<string, unknown>),
      ev({ type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Archer', at })], ctx);
    // One line per loss (#2097): the shot that destroyed your Archer says so, under Losses; no second "destroyed" line.
    expect(lost).toHaveLength(2);
    expect(lost[1]).toMatchObject({ tone: 'bad', category: 'losses', from: { q: 5, r: 1 } });
    expect(lost[1].text).toBe("P2's Spearman destroyed your Archer at Beacon (from 2 tiles E).");
  });
});

describe('"from where?" on combat lines', () => {
  it('names the attacker, its position relative to the target, and a signed HP change', () => {
    const [mine] = formatEvents([battle({})], ctx);
    expect(mine.text).toBe("Your Archer bombarded P2's Spearman at Beacon, from 2 tiles E: −35 health (65 left)");
    expect(mine).toMatchObject({ at, from: { q: 5, r: 1 }, hp: [{ text: '−35 health', tone: 'good' }] });
    const [theirs] = formatEvents([enemyShot], ctx);
    expect(theirs.text).toBe("P2's Spearman bombarded your Archer at Beacon, from 2 tiles E: −35 health (65 left)");
    expect(theirs).toMatchObject({ tone: 'bad', hp: [{ text: '−35 health', tone: 'bad' }] });
  });

  it('respects fog: an attacker whose tile the viewer never saw is "out of sight", with no arrow origin', () => {
    const [hidden] = formatEvents([battle({ attacker: 9, attacker_owner: 2, attacker_at: undefined, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } })], ctx);
    expect(hidden.text).toContain('from out of sight');
    expect(hidden.from).toBeNull();
    expect(hidden.at).toEqual(at);
  });

  it('names a striking city, and its arrow starts at the city', () => {
    const [shot] = formatEvents([battle({ attacker: { city: 5 }, attacker_owner: 2, attacker_at: { q: 1, r: 1 }, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' } })], ctx);
    expect(shot.text).toBe("P2's city Elsewhere fired on your Archer at Beacon: −35 health (65 left)");
    expect(shot).toMatchObject({ from: { q: 1, r: 1 }, at, tone: 'bad' });
  });

  it('melee names both losses, each coloured for its side', () => {
    const [m] = formatEvents([battle({ ranged: false, attacker_at: { q: 4, r: 1 }, damage_to_attacker: 12, attacker_hp_after: 88 })], ctx);
    expect(m.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: the Spearman −35 health, your Archer −12 health (88 left). Needs orders.");
    expect(m.hp).toEqual([{ text: '−35 health', tone: 'good' }, { text: '−12 health', tone: 'bad' }]);
    expect(lineSegments(m).filter((s) => s.tone).map((s) => [s.text, s.tone])).toEqual([['−35 health', 'good'], ['−12 health', 'bad']]);
    expect(lineSegments(m).map((s) => s.text).join('')).toBe(m.text);
  });

  describe('simultaneous lethal hits (#4949)', () => {
    const wounded = { ...ctx, unitHpBefore: (id: number) => id === 7 ? 20 : 100 };
    const city = { kind: 'City', city: 1, owner: 2 };
    const assault = battle({ ranged: false, defender: city, damage_to_defender: 47, defender_hp_after: 0, damage_to_attacker: 10, attacker_hp_after: 0 });
    const ally = battle({ ranged: false, attacker: 8, defender: city, damage_to_defender: 30, defender_hp_after: 0, damage_to_attacker: 9, attacker_hp_after: 91 });
    const target = { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' };
    const flank = battle({ ranged: false, attacker: 9, attacker_owner: 2, defender: target, defender_hp_after: 0, damage_to_attacker: 26, attacker_hp_after: 74 });

    it.each([
      ['shared assault', [assault, ally, flank]],
      ['assault first', [assault, flank]],
      ['flank first', [flank, assault]],
    ] as const)('omits the dead unit’s share on both lines (%s)', (_, hits) => {
      const lines = formatEvents([...hits], wounded);
      const text = lines.map((l) => l.text).join(' ');
      expect(text).not.toMatch(/−0 health|your Archer −/i);
      expect(text).toContain('the Spearman −26 health. Your Archer was destroyed.');
      expect(lines.flatMap((l) => l.details)).toContain('Dealt 35, took 26.');
      if (hits.includes(ally)) expect(text).toContain('The attackers shared its counterattack: −10, −9');
    });

    it('omits the loss for a defender hit three times', () => {
      const shots = [10, 11].map((attacker) => battle({ attacker, attacker_owner: 2, defender: target, defender_hp_after: 0 }));
      const [first] = formatEvents([flank, ...shots], wounded);
      expect(first.text).toContain('the Spearman −26 health. Your Archer was destroyed.');
      expect(first.hp).toEqual([{ text: '−26 health', tone: 'good' }]);
    });

    it('keeps the single fatal loss when two Archers shoot each other in either order', () => {
      const archers = { ...ctx, unitKind: () => 'Archer' as const, unitHpBefore: (id: number) => id === 9 ? 20 : 100 };
      const fatal = battle({ defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Archer' }, defender_hp_after: 0 });
      const reply = battle({ attacker: 9, attacker_owner: 2, defender: target, attacker_hp_after: 0 });
      for (const events of [[fatal, reply], [reply, fatal]]) {
        const lines = formatEvents(events, archers);
        expect(lines.find((l) => l.text.includes('destroyed'))?.text).toContain('−20 health, destroyed');
      }
    });

    it('caps a lone lethal hit at the health left by any earlier stage', () => {
      const earlier = battle({ attacker: 10, attacker_owner: 2, defender: target, damage_to_defender: 8, defender_hp_after: 12 });
      expect(formatEvents([flank], wounded)[0].text).toContain('your Archer −20 health');
      expect(formatEvents([earlier, flank], wounded)[1].text).toContain('your Archer −12 health');
    });
  });

  it('clamps lethal melee health loss to prior health and omits it when prior health is unknown (#1921)', () => {
    const defKill = battle({
      ranged: false,
      attacker_at: { q: 4, r: 1 },
      damage_to_defender: 37,
      defender_hp_after: 0,
      damage_to_attacker: 25,
      attacker_hp_after: 75,
    });
    const [clampedDef] = formatEvents([defKill], { ...ctx, unitHpBefore: (id) => (id === 9 ? 33 : 100) });
    expect(clampedDef.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: the Spearman −33 health, your Archer −25 health. The Spearman was destroyed.");
    expect(clampedDef.hp).toEqual([{ text: '−33 health', tone: 'good' }, { text: '−25 health', tone: 'bad' }]);
    expect(clampedDef.details[1]).toBe('Dealt 37, took 25.');

    const [unknownDef] = formatEvents([defKill], ctx);
    expect(unknownDef.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: your Archer −25 health. The Spearman was destroyed.");
    expect(unknownDef.hp).toEqual([{ text: '−25 health', tone: 'bad' }]);
    expect(unknownDef.details[1]).toBe('Dealt 37, took 25.');

    const [noLossesShown] = formatEvents([battle({
      ranged: false,
      attacker_at: { q: 4, r: 1 },
      damage_to_defender: 37,
      defender_hp_after: 0,
      damage_to_attacker: 0,
      attacker_hp_after: 100,
    })], ctx);
    expect(noLossesShown.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E. The Spearman was destroyed.");
    expect(noLossesShown.hp).toBeUndefined();

    const atkKill = battle({
      ranged: false,
      attacker_at: { q: 4, r: 1 },
      damage_to_defender: 18,
      defender_hp_after: 82,
      damage_to_attacker: 45,
      attacker_hp_after: 0,
    });
    const [clampedAtk] = formatEvents([atkKill], { ...ctx, unitHpBefore: (id) => (id === 7 ? 20 : 100) });
    expect(clampedAtk.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: the Spearman −18 health, your Archer −20 health. Your Archer was destroyed.");
    expect(clampedAtk.hp).toEqual([{ text: '−18 health', tone: 'good' }, { text: '−20 health', tone: 'bad' }]);
    expect(clampedAtk.details[1]).toBe('Dealt 18, took 45.');

    const [unknownAtk] = formatEvents([atkKill], ctx);
    expect(unknownAtk.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: the Spearman −18 health. Your Archer was destroyed.");
    expect(unknownAtk.hp).toEqual([{ text: '−18 health', tone: 'good' }]);

    const [upgradedDef] = formatEvents([
      ev({ type: 'UnitUpgraded', unit: 9, owner: 2, to: 'Spearman', gold: 50 }),
      defKill,
    ], { ...ctx, unitHpBefore: (id) => (id === 9 ? 33 : 100) }).filter((l) => l.category === 'combat');
    expect(upgradedDef.text).toBe("Your Archer attacked P2's Spearman at Beacon, from 1 tile E: your Archer −25 health. The Spearman was destroyed.");
  });
});

describe('category chips', () => {
  it('count bad and good lines, never by colour alone', () => {
    const lines = formatEvents([enemyShot, battle({}), ev({ type: 'UnitMoved', unit: 9, owner: 2, from: at, to: at })], ctx);
    expect(toneCounts(lines)).toEqual({ good: 1, bad: 1, neutral: 1 });
    const combat = lines.filter((l) => l.category === 'combat');
    expect(chipCounts(combat).map((c) => c.text)).toEqual(['1 bad', '1 good']);
    expect(chipCounts(lines.filter((l) => l.category === 'movement')).map((c) => c.text)).toEqual(['1']);
  });
});

describe('victory hold lines', () => {
  const started = (team: number) => ev({ type: 'VictoryHoldStarted', team, vp: 10, target: 10, turns_needed: 10 });
  const broken = (team: number) => ev({ type: 'VictoryHoldBroken', team, turns_held: 6, vp: 9, target: 10 });
  const allied = { ...ctx, allied: (t: number) => t === 3 };

  it('reaching the target names the count to hold, from the viewer\'s side, and can be reopened', () => {
    const [mine] = formatEvents([started(0)], allied);
    expect(mine).toMatchObject({ category: 'victory', tone: 'good', text: 'Your team reached 10 VP and must hold it for 10 turns to win', icon: 'emblem-milestone' });
    const [rival] = formatEvents([started(2)], allied);
    expect(rival).toMatchObject({ tone: 'bad', text: 'Team 2 reached 10 VP and must hold it for 10 turns to win', reopenHold: { team: 2, vp: 10, target: 10, turnsNeeded: 10 } });
    expect(formatEvents([started(3)], allied)[0].tone).toBe('neutral');
    expect(rival.details.join(' ')).toContain('first turn held');
  });

  it('a broken hold is bad for the team and its allies and good for everyone else', () => {
    expect(formatEvents([broken(0)], allied)[0]).toMatchObject({ tone: 'bad', text: 'Your hold on 10 VP was broken after 6 of 10 turns', icon: 'ui-alert' });
    expect(formatEvents([broken(3)], allied)[0].tone).toBe('bad');
    expect(formatEvents([broken(2)], allied)[0]).toMatchObject({ tone: 'good', text: "Team 2's hold on 10 VP was broken after 6 of 10 turns" });
    const brokenEarly = ev({ type: 'VictoryHoldBroken', team: 2, turns_held: 3, vp: 9, target: 10 });
    expect(formatEvents([brokenEarly], allied)[0].text).toBe("Team 2's hold on 10 VP was broken after 3 of 10 turns");
    expect(formatEvents([brokenEarly], allied)[0].details).toEqual(['VP fell to 9, below the 10 needed, so the count is back to zero.']);
    // An eliminated team can still be at the target.
    expect(formatEvents([ev({ type: 'VictoryHoldBroken', team: 2, turns_held: 3, vp: 11, target: 10 })], allied)[0].details).toEqual(['Their last city fell, so the count is back to zero.']);
    const mine = ev({ type: 'VictoryHoldBroken', team: ctx.teamId!, turns_held: 3, vp: 11, target: 10 });
    expect(formatEvents([mine], ctx)[0].details).toEqual(['Your last city fell, so the count is back to zero.']);
  });
});

describe('wonder lines', () => {
  it('agree with the viewer: you hold it, a rival holds it', () => {
    const done = (player: number, again = false) => ev({ type: 'GreatWorkCompleted', player, of: player, building: 'GreatLibrary', again });
    const [mine] = formatEvents([done(0)], ctx);
    expect(mine.text).toMatch(/^You hold the [^(]+$/);
    const [rival] = formatEvents([done(2)], ctx);
    expect(rival.text).toMatch(/^P2 holds the [^(]+$/);
    expect(formatEvents([done(0, true)], ctx)[0].text).toMatch(/^You retook the /);
  });
});

describe('coalition lines', () => {
  it('name the viewer as you, whether it joins or is the target', () => {
    expect(formatEvents([ev({ type: 'Coalition', target: 0, team: 2, change: { kind: 'Joined' } })], ctx)[0].text).toBe('Team 2 joined the coalition against you');
    expect(formatEvents([ev({ type: 'Coalition', target: 2, team: 0, change: { kind: 'Joined' } })], ctx)[0].text).toBe('You joined the coalition against Team 2');
    const [mine] = formatEvents([ev({ type: 'Coalition', target: 0, change: { kind: 'Launched', reason: 'Strength' } })], ctx);
    expect(mine).toMatchObject({ text: 'The coalition against you declared War', details: ['The members had as many army points near you as you had.'] });
    const [theirs] = formatEvents([ev({ type: 'Coalition', target: 2, change: { kind: 'Launched', reason: 'Hold' } })], ctx);
    expect(theirs).toMatchObject({ text: 'The coalition against Team 2 declared War', details: ['Team 2 started counting down to victory.'] });
  });
});

it('says where the Celts hired a soldier: at a camp, or at their capital', () => {
  const hired = ev({ type: 'SoldierHired', player: 0, unit: 9, kind: 'Spearman', camp: { q: 2, r: 2 }, at: { q: 3, r: 2 }, gold: 40 });
  expect(formatEvents([hired], ctx)[0].text).toBe('You hired a Spearman at a barbarian camp for 40 Gold');
  expect(formatEvents([hired], { ...ctx, cityAt: () => true })[0].text).toBe('You hired a Spearman at a city for 40 Gold');
});
