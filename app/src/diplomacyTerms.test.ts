import { describe, expect, it } from 'vitest';
import { actionLines, thirdPartyBetrayalExposed, thirdPartyBetrayalLine } from './diplomacyTerms';
import { arenaView } from './test/arenaView';
import { allianceTerms } from './treaties';
import type { DiplomaticAction, PlayerView } from './types';

function betrayAction(view: PlayerView, victim: number): DiplomaticAction {
  return {
    order: { type: 'DeclareWar', against: victim },
    effective_turn: view.turn,
    cost: 0,
    blocked_reason: null,
    betrayal: true,
    betrayed_teams: [victim],
  };
}

describe('third-party betrayal forecast gating', () => {
  it('shows the third-party cost when a living met witness is not at War with the victim', async () => {
    const view = await arenaView('Mongols');
    const teams = view.standings.map((s) => s.team).filter((t) => t !== view.team);
    const victim = teams[0]!;
    view.diplomacy = { ...view.diplomacy, met: teams, pact: undefined };
    for (const s of view.standings) {
      s.vp = 2;
      s.target = 10;
      s.victory_hold = null;
    }
    const { betrayalTurns } = allianceTerms();
    const expected = `Other AI empires will ask more for an Alliance and won't lend you Gold for ${betrayalTurns} turns.`;
    const action = betrayAction(view, victim);
    expect(thirdPartyBetrayalExposed(view, victim)).toBe(true);
    expect(thirdPartyBetrayalLine(action, view)).toBe(expected);
    expect(actionLines(action, view).map((l) => l.text)).toContain(expected);
    expect(actionLines(action, view).map((l) => l.text)).toContain('War starts now. Your units can attack this turn if they can reach the target. Active deals end.');
  });

  it('omits the third-party line in a 2-empire game, when witnesses are unmet or at War, or when the victim is near victory, on a hold, or pact.target', async () => {
    const base = await arenaView('Mongols');
    const teams = base.standings.map((s) => s.team).filter((t) => t !== base.team);
    const victim = teams[0]!;
    const witnesses = teams.slice(1);
    base.diplomacy = { ...base.diplomacy, met: teams, pact: undefined };
    for (const s of base.standings) {
      s.vp = 2;
      s.target = 10;
      s.victory_hold = null;
    }
    const action = betrayAction(base, victim);

    // 2-empire game (all third parties eliminated / absent).
    const duel = structuredClone(base);
    duel.players = duel.players.filter((p) => p.team === duel.team || p.team === victim);
    duel.standings = duel.standings.filter((s) => s.team === duel.team || s.team === victim);
    expect(thirdPartyBetrayalLine(action, duel)).toBeNull();
    expect(actionLines(action, duel).map((l) => l.text).join(' ')).not.toContain('Other AI empires');

    // Victim within 2 VP of target.
    const nearVp = structuredClone(base);
    nearVp.standings.find((s) => s.team === victim)!.vp = 8;
    expect(thirdPartyBetrayalLine(action, nearVp)).toBeNull();

    // Victim holding victory.
    const hold = structuredClone(base);
    hold.standings.find((s) => s.team === victim)!.victory_hold = { turns_held: 2, turns_needed: 10 };
    expect(thirdPartyBetrayalLine(action, hold)).toBeNull();

    // Victim is coalition pact target.
    const pactTarget = structuredClone(base);
    pactTarget.diplomacy.pact = {
      target: victim,
      members: [],
      strength: 0,
      target_strength: 100,
      launch_percent: 100,
      parts: [],
    };
    expect(thirdPartyBetrayalLine(action, pactTarget)).toBeNull();

    // Only unmet third parties.
    const unmet = structuredClone(base);
    unmet.diplomacy.met = [victim];
    expect(thirdPartyBetrayalLine(action, unmet)).toBeNull();

    // Every living met witness is already at War with the victim.
    const allAtWar = structuredClone(base);
    for (const w of witnesses) {
      const rel = allAtWar.diplomacy.relations.find((r) => (r.a === w && r.b === victim) || (r.a === victim && r.b === w));
      if (rel) rel.state = 'War';
      else allAtWar.diplomacy.relations.push({ a: Math.min(w, victim), b: Math.max(w, victim), state: 'War', effective_turn: 1, guarantee_until: 0, version: 1, security: null, war_id: 1, declarers: [w] });
    }
    expect(thirdPartyBetrayalLine(action, allAtWar)).toBeNull();
  });
});
