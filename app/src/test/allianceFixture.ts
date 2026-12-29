import { hexAt } from '../hex';
import { makeStandardSetup, createState, meetAll, refreshVision, scoreMissions, spawnUnit } from './fixtureEngine';
import { coreFixture } from './coreFixture';

function createAllianceState(turn: number) {
  const setup = makeStandardSetup('9943', 'Switzerland', 'India', 'Switzerland', 'India');
  setup.players = setup.players.slice(0, 4).map((p, id) => ({ ...p, faction: (['Switzerland', 'India', 'Byzantium', 'Celts'] as const)[id], team: id, is_human: id === 0 }));
  const s = createState(setup);
  s.turn = turn;
  meetAll(s);
  s.players[0].name = 'Switzerland';
  s.players[1].name = 'India';
  s.players[2].name = 'Byzantium';
  s.players[3].name = 'Celts';
  return s;
}

/** Review fixture: public alliances formed against the human, the visible leader. */
export function allianceCoreSave() {
  const s = createAllianceState(50);
  s.world_age = 3;
  scoreMissions(s, 0, 4);
  for (const [a, b, id] of [
    [1, 2, 1],
    [2, 3, 2],
  ]) {
    const r = s.diplomacy.relations.find((r) => r.a === a && r.b === b)!;
    Object.assign(r, {
      state: 'Alliance',
      effective_turn: 40,
      guarantee_until: 43,
      version: 1,
      security: {
        id,
        started_turn: 40,
        protected_until: 50,
      },
    });
  }
  for (const [i, other] of [1, 2].entries())
    Object.assign(s.diplomacy.relations.find((r) => r.a === 0 && r.b === other)!, {
      state: 'War',
      war_id: i + 1,
      effective_turn: 48,
      version: 1,
      declarers: [other],
    });
  s.diplomacy.next_treaty_id = 2;
  s.diplomacy.next_war_id = 2;
  s.diplomacy.next_proposal_id = 1;
  refreshVision(s);
  return coreFixture(s);
}

/** Turn 16: team 3 leads and teams 0 (human, 0 Gold) and 1 are at War with it. */
export function leaderAllianceOfferCoreSave() {
  const setup = makeStandardSetup('9943', 'Switzerland', 'India', 'Switzerland', 'India');
  // Five missions are 5 VP: a low target makes that a lead big enough to threaten victory.
  setup.rule_experiments = { ...setup.rule_experiments, vp_target: 5 };
  setup.players = setup.players.slice(0, 4).map((p, id) => ({ ...p, team: id, is_human: id === 0 }));
  const s = createState(setup);
  s.turn = 16;
  meetAll(s);
  s.players[0].name = 'Switzerland';
  s.players[1].name = 'India';
  s.players[2].name = 'Byzantium';
  s.players[3].name = 'Celts';
  s.players[0].gold = 0;
  s.world_age = 4;
  s.players[3].faction = 'India';
  scoreMissions(s, 3, 5);
  for (const [i, other] of [0, 1].entries())
    Object.assign(s.diplomacy.relations.find((r) => r.a === other && r.b === 3)!, {
      state: 'War',
      war_id: i + 1,
      effective_turn: 14,
      version: 1,
      declarers: [3],
    });
  s.diplomacy.next_war_id = 2;
  s.diplomacy.next_proposal_id = 1;
  s.diplomacy.proposals = [{ id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 16, respond_by: 18, relation_version: 0 }];
  refreshVision(s);
  return coreFixture(s);
}

/** Turn 16: team 1 is our ally and went to war with team 2 (the Byzantium), so team 0 (human) is called to arms. `secondWar`: the
 * same ally calls against team 3 too; `secondAlly`: team 3 is also an ally, and calls against team 2; `inside`: our Spearman and
 * Settler stand in team 2's land with Open Borders, so neither Declare War nor Join is possible yet (rules 198). */
export function callToArmsCoreSave(secondWar = false, secondAlly = false, inside = false) {
  const s = createAllianceState(16);
  s.players[0].gold = 300;
  const d = s.diplomacy;
  Object.assign(d.relations.find((r) => r.a === 0 && r.b === 1)!, {
    state: 'Alliance', effective_turn: 12, version: 1, security: { id: 1, started_turn: 12, protected_until: 22 },
  });
  Object.assign(d.relations.find((r) => r.a === 1 && r.b === 2)!, {
    state: 'War', war_id: 1, effective_turn: 15, version: 1, declarers: [1],
  });
  d.next_treaty_id = 1;
  d.next_war_id = 1;
  d.next_proposal_id = 3;
  d.calls = [{ id: 3, team: 0, ally: 1, target: 2, created_turn: 16, respond_by: 17, alliance_version: 1, war_version: 1 }];
  if (secondWar) {
    Object.assign(d.relations.find((r) => r.a === 1 && r.b === 3)!, {
      state: 'War', war_id: 2, effective_turn: 15, version: 1, declarers: [1],
    });
    d.next_war_id = 2;
    d.next_proposal_id = 4;
    d.calls.push({ ...d.calls[0], id: 4, target: 3 });
  }
  if (secondAlly) {
    Object.assign(d.relations.find((r) => r.a === 0 && r.b === 3)!, {
      state: 'Alliance', effective_turn: 12, version: 1, security: { id: 2, started_turn: 12, protected_until: 22 },
    });
    Object.assign(d.relations.find((r) => r.a === 2 && r.b === 3)!, {
      state: 'War', war_id: 2, effective_turn: 15, version: 1, declarers: [3],
    });
    d.next_treaty_id = 2;
    d.next_war_id = 2;
    d.next_proposal_id = 4;
    d.calls.push({ ...d.calls[0], id: 4, ally: 3 });
  }
  if (inside) {
    const open: [number, number] = [0, 2];
    Object.assign(d, { open_borders: [open, [2, 0]] });
    const land = s.owner.flatMap((owner, i) => (owner === 2 && !s.cities.some((c) => c.pos.q === hexAt(i, s.width).q && c.pos.r === hexAt(i, s.width).r)
      && !s.units.some((u) => u.pos.q === hexAt(i, s.width).q && u.pos.r === hexAt(i, s.width).r) && ['Grassland', 'Plains'].includes(s.terrain[i]) ? [hexAt(i, s.width)] : []));
    spawnUnit(s, 0, 'Spearman', land[0], false);
    spawnUnit(s, 0, 'Settler', land[1], false);
  }
  refreshVision(s);
  return coreFixture(s);
}
