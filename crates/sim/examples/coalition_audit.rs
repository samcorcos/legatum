//! Compact coalition & shared-war alliance audit harness for #3937 / #4081.
//!
//! Records:
//! - Alliance voluntary breaks during an active shared war, all voluntary breaks, repeat signings
//!   (and re-signings within 15 / 5 turns of exit), and alliance durations.
//! - Threat recognition episodes (first runaway and Limited Wars 3-conquest settlement): freezes
//!   living, met, non-allied teams in pact reach and their truce status at recognition, then
//!   measures initiated attacks (separated from retaliation and bombardment population) over the
//!   next 20 combat turns using the alliance state in force BEFORE that turn's diplomacy boundary,
//!   split into existing allies vs. newly allied pairs.
//! - #4081 item 4: Limited Wars settlements raising a team to >=3 conquest points with >=2
//!   reachable non-allied peaceful neighbours, counting new incoming `WarDeclared` within 5 turns.
//!
//! Usage:
//!   cargo run --release -p legatum-sim --example coalition_audit -- \
//!     --seed 4158001 --games 120 [--limited-wars] [--out out.jsonl]

use legatum_core::diplomacy::{PEACE_TRUCE_TURNS, RelationState, coalition, pact};
use legatum_core::events::{Defender, Event};
use legatum_core::rng::{Rng, purpose};
use legatum_core::{AiDifficulty, Faction, GameSetup, GameState, TeamId, limited_wars};
use legatum_wasm::session::{BrainKind, Session};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufWriter, Write};

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

type Pair = (TeamId, TeamId);

fn canon(a: TeamId, b: TeamId) -> Pair {
    if a <= b { (a, b) } else { (b, a) }
}

fn setup_6p(seed: u64, limited: bool) -> GameSetup {
    let mut setup = GameSetup::all_ai(seed);
    setup.players.truncate(6);
    let mut pool = Faction::ALL;
    let mut rng = Rng::derive(seed, &[purpose::SETUP, 9]);
    for i in (1..pool.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        pool.swap(i, j);
    }
    for (p, f) in setup.players.iter_mut().zip(pool) {
        p.faction = f;
        p.difficulty = AiDifficulty::Hard;
    }
    setup.deals = true;
    setup.industry = true;
    setup.rule_experiments.industry = true;
    setup.rule_experiments.limited_wars = limited;
    setup
}

fn alive_teams(state: &GameState) -> BTreeSet<TeamId> {
    state
        .players
        .iter()
        .filter(|p| p.alive)
        .map(|p| p.team)
        .collect()
}

fn active_alliances(state: &GameState) -> BTreeMap<Pair, u32> {
    let mut out = BTreeMap::new();
    if let Some(d) = state.diplomacy.as_ref() {
        for r in &d.relations {
            if r.state == RelationState::Alliance {
                out.insert(canon(r.a, r.b), r.effective_turn);
            }
        }
    }
    out
}

fn shared_war_pairs(state: &GameState, alliances: &BTreeMap<Pair, u32>) -> BTreeSet<Pair> {
    let alive = alive_teams(state);
    let Some(d) = state.diplomacy.as_ref() else {
        return BTreeSet::new();
    };
    let at_war = |x: TeamId, y: TeamId| {
        d.relations
            .iter()
            .any(|r| r.between(x, y) && r.state == RelationState::War)
    };
    alliances
        .keys()
        .copied()
        .filter(|&(a, b)| {
            alive
                .iter()
                .any(|&e| e != a && e != b && at_war(a, e) && at_war(b, e))
        })
        .collect()
}

fn truce_free(state: &GameState, a: TeamId, b: TeamId) -> bool {
    let Some(d) = state.diplomacy.as_ref() else {
        return true;
    };
    match d.relation(a, b) {
        Some(r) if r.state == RelationState::Peace => {
            state.turn >= r.effective_turn.saturating_add(PEACE_TRUCE_TURNS)
        }
        Some(r) if r.state == RelationState::War || r.state == RelationState::Alliance => false,
        _ => true,
    }
}

#[derive(Serialize)]
struct EligibleInfo {
    team: u8,
    truce_free: bool,
    at_war_at_t0: bool,
    pre_allied: bool,
}

#[derive(Serialize)]
struct EpisodeOut {
    kind: &'static str,
    target: u8,
    t0: u32,
    complete_window: bool,
    eligible_count: usize,
    truce_free_count: usize,
    attackers: usize,
    attack_dmg: i64,
    retal_dmg: i64,
    bombard_pop: i64,
    existing_ally_attackers: usize,
    existing_ally_dmg: i64,
    existing_pair_both_attacked: bool,
    new_ally_attackers: usize,
    new_ally_dmg: i64,
    new_pair_both_attacked: bool,
    eligible: Vec<EligibleInfo>,
}

#[derive(Serialize)]
struct Settlement4081 {
    target: u8,
    t0: u32,
    peaceful_neighbours: usize,
    drew_war_declared_5t: bool,
}

#[derive(Serialize)]
struct GameOut {
    seed: u64,
    turns: u32,
    eliminations: usize,
    alliances_signed: usize,
    unique_alliance_pairs: usize,
    voluntary_breaks: usize,
    breaks_during_shared_war: usize,
    repeat_signings: usize,
    resigns_le15: usize,
    resigns_le5: usize,
    alliance_durations: Vec<u32>,
    episodes: Vec<EpisodeOut>,
    settlements_4081: Vec<Settlement4081>,
}

struct FrozenEpisode {
    kind: &'static str,
    target: TeamId,
    t0: u32,
    eligible: Vec<(TeamId, bool, bool, BTreeSet<TeamId>)>,
}

struct Pending4081 {
    target: TeamId,
    t0: u32,
    peaceful_neighbours: usize,
    at_war_at_t0: BTreeSet<TeamId>,
    drew_war_declared_5t: bool,
}

fn run_game(seed: u64, limited: bool) -> GameOut {
    let setup = setup_6p(seed, limited);
    let cap = legatum_core::data::EXPECTED_GAME_TURNS * 4;
    let mut session = Session::new_with_hard_search(
        &setup,
        |_| BrainKind::Scripted,
        legatum_ai::search::SearchConfig::fast_hard(),
    );
    session.history = None;

    let mut alliances_signed = 0usize;
    let mut unique_pairs: BTreeSet<Pair> = BTreeSet::new();
    let mut voluntary_breaks = 0usize;
    let mut breaks_during_shared_war = 0usize;
    let mut repeat_signings = 0usize;
    let mut resigns_le15 = 0usize;
    let mut resigns_le5 = 0usize;
    let mut alliance_durations = Vec::new();
    let mut last_end: BTreeMap<Pair, u32> = BTreeMap::new();
    let mut spans: BTreeMap<Pair, Vec<(u32, Option<u32>)>> = BTreeMap::new();

    // Combat records stamped with `combat_turn` (before that turn's diplomacy boundary).
    let mut attacks: Vec<(u32, TeamId, TeamId, i32)> = Vec::new();
    let mut retals: Vec<(u32, TeamId, TeamId, i32)> = Vec::new();
    let mut bombards: Vec<(u32, TeamId, TeamId, i32)> = Vec::new();

    let mut seen_runaway: BTreeSet<TeamId> = BTreeSet::new();
    let mut episodes: Vec<FrozenEpisode> = Vec::new();
    let mut pending_4081: Vec<Pending4081> = Vec::new();

    while !session.state.finished && session.state.turn < cap {
        let combat_turn = session.state.turn;
        let allies_before = active_alliances(&session.state);
        let shared_before = shared_war_pairs(&session.state, &allies_before);
        let cp_before: BTreeMap<TeamId, i32> = alive_teams(&session.state)
            .into_iter()
            .map(|t| (t, limited_wars::conquest_points(&session.state, t)))
            .collect();

        let orders = session.ai_orders();
        let events = session.step(&orders);
        let s = &session.state;
        let team_of = |p| s.player(p).team;

        let mut had_ceded_settlement = false;
        for ev in &events {
            match ev {
                Event::Battle {
                    attacker_owner,
                    defender,
                    damage_to_attacker,
                    damage_to_defender,
                    ..
                } => {
                    let att = team_of(*attacker_owner);
                    let def_owner = match defender {
                        Defender::Unit { owner, .. } | Defender::City { owner, .. } => *owner,
                    };
                    let def = team_of(def_owner);
                    if att != def {
                        if *damage_to_defender > 0 {
                            attacks.push((combat_turn, att, def, *damage_to_defender));
                        }
                        if *damage_to_attacker > 0 {
                            retals.push((combat_turn, def, att, *damage_to_attacker));
                        }
                    }
                }
                Event::CityBombarded {
                    owner,
                    by,
                    population_lost,
                    ..
                } => {
                    let att = team_of(*by);
                    let def = team_of(*owner);
                    if att != def && *population_lost > 0 {
                        bombards.push((combat_turn, att, def, *population_lost));
                    }
                }
                Event::TreatyEnded {
                    a,
                    b,
                    effective_turn,
                    reason,
                    ..
                } => {
                    let pair = canon(*a, *b);
                    if let Some(&signed_turn) = allies_before.get(&pair) {
                        alliance_durations.push(effective_turn.saturating_sub(signed_turn));
                        if reason.ends_with("left the Alliance") {
                            voluntary_breaks += 1;
                            if shared_before.contains(&pair) {
                                breaks_during_shared_war += 1;
                            }
                        }
                        last_end.insert(pair, *effective_turn);
                        if let Some(last) = spans.entry(pair).or_default().last_mut()
                            && last.1.is_none()
                        {
                            last.1 = Some(*effective_turn);
                        }
                    }
                }
                Event::TreatyActivated { relation }
                    if relation.state == RelationState::Alliance =>
                {
                    let pair = canon(relation.a, relation.b);
                    alliances_signed += 1;
                    unique_pairs.insert(pair);
                    if let Some(&prev_end) = last_end.get(&pair) {
                        repeat_signings += 1;
                        let gap = relation.effective_turn.saturating_sub(prev_end);
                        if gap <= 15 {
                            resigns_le15 += 1;
                        }
                        if gap <= 5 {
                            resigns_le5 += 1;
                        }
                    }
                    spans
                        .entry(pair)
                        .or_default()
                        .push((relation.effective_turn, None));
                }
                Event::WarSettled { ceded, .. } if !ceded.is_empty() => {
                    had_ceded_settlement = true;
                }
                Event::WarDeclared { relation } => {
                    for p in &mut pending_4081 {
                        if !p.drew_war_declared_5t
                            && s.turn <= p.t0.saturating_add(5)
                            && (relation.a == p.target || relation.b == p.target)
                        {
                            let other = if relation.a == p.target {
                                relation.b
                            } else {
                                relation.a
                            };
                            if !p.at_war_at_t0.contains(&other)
                                && relation.declarers.contains(&other)
                            {
                                p.drew_war_declared_5t = true;
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        let alive = alive_teams(s);
        let allies_now = active_alliances(s);
        let freeze_eligible = |target: TeamId| -> Vec<(TeamId, bool, bool, BTreeSet<TeamId>)> {
            let Some(d) = s.diplomacy.as_ref() else {
                return Vec::new();
            };
            let members: Vec<TeamId> = alive
                .iter()
                .copied()
                .filter(|&u| {
                    u != target
                        && d.met(u, target)
                        && !allies_now.contains_key(&canon(u, target))
                        && pact::reach_percent(s, u, target) > 0
                })
                .collect();
            members
                .iter()
                .map(|&u| {
                    let tf = truce_free(s, u, target);
                    let at_war = d
                        .relation(u, target)
                        .is_some_and(|r| r.state == RelationState::War);
                    let pre_allies = members
                        .iter()
                        .copied()
                        .filter(|&v| v != u && allies_now.contains_key(&canon(u, v)))
                        .collect();
                    (u, tf, at_war, pre_allies)
                })
                .collect()
        };

        // Runaway recognition (first time per team).
        let mut runaway_now: BTreeSet<TeamId> = BTreeSet::new();
        if let Some(t) = coalition::target_state(s)
            && alive.contains(&t)
        {
            runaway_now.insert(t);
        }
        for &t in s.vp_holds.keys() {
            if alive.contains(&t) {
                runaway_now.insert(t);
            }
        }
        for t in runaway_now {
            if seen_runaway.insert(t) {
                episodes.push(FrozenEpisode {
                    kind: "runaway",
                    target: t,
                    t0: s.turn,
                    eligible: freeze_eligible(t),
                });
            }
        }

        // Limited Wars 3-conquest settlement recognition + #4081 item 4.
        if limited && had_ceded_settlement {
            for &t in &alive {
                let before = cp_before.get(&t).copied().unwrap_or(0);
                let after = limited_wars::conquest_points(s, t);
                if before < 3 && after >= 3 {
                    let elig = freeze_eligible(t);
                    let at_war_set: BTreeSet<TeamId> = elig
                        .iter()
                        .filter(|(_, _, aw, _)| *aw)
                        .map(|(u, _, _, _)| *u)
                        .collect();
                    let peaceful = elig.iter().filter(|(_, _, aw, _)| !*aw).count();
                    if peaceful >= 2 {
                        pending_4081.push(Pending4081 {
                            target: t,
                            t0: s.turn,
                            peaceful_neighbours: peaceful,
                            at_war_at_t0: at_war_set,
                            drew_war_declared_5t: false,
                        });
                    }
                    episodes.push(FrozenEpisode {
                        kind: "conquest3",
                        target: t,
                        t0: s.turn,
                        eligible: elig,
                    });
                }
            }
        }
    }

    let final_turn = session.state.turn;
    let allied_on = |a: TeamId, b: TeamId, turn: u32| -> Option<u32> {
        spans.get(&canon(a, b)).and_then(|list| {
            list.iter().find_map(|&(signed, ended)| {
                (signed <= turn && ended.is_none_or(|e| turn < e)).then_some(signed)
            })
        })
    };

    let ep_out: Vec<EpisodeOut> = episodes
        .into_iter()
        .map(|ep| {
            let t0 = ep.t0;
            let t1 = t0.saturating_add(20);
            let elig_set: BTreeSet<TeamId> = ep.eligible.iter().map(|(u, _, _, _)| *u).collect();
            let pre_map: BTreeMap<TeamId, BTreeSet<TeamId>> = ep
                .eligible
                .iter()
                .map(|(u, _, _, pa)| (*u, pa.clone()))
                .collect();

            let mut att_teams: BTreeSet<TeamId> = BTreeSet::new();
            let mut attack_dmg = 0i64;
            let mut existing_attackers: BTreeSet<TeamId> = BTreeSet::new();
            let mut existing_dmg = 0i64;
            let mut new_attackers: BTreeSet<TeamId> = BTreeSet::new();
            let mut new_dmg = 0i64;
            let mut existing_pair_hits: BTreeMap<Pair, BTreeSet<TeamId>> = BTreeMap::new();
            let mut new_pair_hits: BTreeMap<Pair, BTreeSet<TeamId>> = BTreeMap::new();

            for &(ct, u, def, dmg) in &attacks {
                if ct < t0 || ct >= t1 || def != ep.target || !elig_set.contains(&u) {
                    continue;
                }
                att_teams.insert(u);
                attack_dmg += i64::from(dmg);
                let mut hit_existing = false;
                let mut hit_new = false;
                for &v in &elig_set {
                    if v == u {
                        continue;
                    }
                    if let Some(signed) = allied_on(u, v, ct) {
                        if pre_map.get(&u).is_some_and(|s| s.contains(&v)) && signed <= t0 {
                            hit_existing = true;
                            existing_pair_hits.entry(canon(u, v)).or_default().insert(u);
                        } else if signed > t0 {
                            hit_new = true;
                            new_pair_hits.entry(canon(u, v)).or_default().insert(u);
                        }
                    }
                }
                if hit_existing {
                    existing_attackers.insert(u);
                    existing_dmg += i64::from(dmg);
                }
                if hit_new {
                    new_attackers.insert(u);
                    new_dmg += i64::from(dmg);
                }
            }

            let retal_dmg: i64 = retals
                .iter()
                .filter(|&&(ct, u, def, _)| {
                    ct >= t0 && ct < t1 && def == ep.target && elig_set.contains(&u)
                })
                .map(|&(_, _, _, d)| i64::from(d))
                .sum();
            let bombard_pop: i64 = bombards
                .iter()
                .filter(|&&(ct, u, def, _)| {
                    ct >= t0 && ct < t1 && def == ep.target && elig_set.contains(&u)
                })
                .map(|&(_, _, _, p)| i64::from(p))
                .sum();

            let truce_free_count = ep.eligible.iter().filter(|(_, tf, _, _)| *tf).count();
            EpisodeOut {
                kind: ep.kind,
                target: ep.target.0,
                t0,
                complete_window: final_turn >= t1,
                eligible_count: ep.eligible.len(),
                truce_free_count,
                attackers: att_teams.len(),
                attack_dmg,
                retal_dmg,
                bombard_pop,
                existing_ally_attackers: existing_attackers.len(),
                existing_ally_dmg: existing_dmg,
                existing_pair_both_attacked: existing_pair_hits.values().any(|s| s.len() >= 2),
                new_ally_attackers: new_attackers.len(),
                new_ally_dmg: new_dmg,
                new_pair_both_attacked: new_pair_hits.values().any(|s| s.len() >= 2),
                eligible: ep
                    .eligible
                    .into_iter()
                    .map(|(u, tf, aw, pa)| EligibleInfo {
                        team: u.0,
                        truce_free: tf,
                        at_war_at_t0: aw,
                        pre_allied: !pa.is_empty(),
                    })
                    .collect(),
            }
        })
        .collect();

    let eliminations = session.state.players.iter().filter(|p| !p.alive).count();
    GameOut {
        seed,
        turns: final_turn,
        eliminations,
        alliances_signed,
        unique_alliance_pairs: unique_pairs.len(),
        voluntary_breaks,
        breaks_during_shared_war,
        repeat_signings,
        resigns_le15,
        resigns_le5,
        alliance_durations,
        episodes: ep_out,
        settlements_4081: pending_4081
            .into_iter()
            .map(|p| Settlement4081 {
                target: p.target.0,
                t0: p.t0,
                peaceful_neighbours: p.peaceful_neighbours,
                drew_war_declared_5t: p.drew_war_declared_5t,
            })
            .collect(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut seed = 1u64;
    let mut games = 10u64;
    let mut limited = false;
    let mut out_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                seed = args[i + 1].parse().expect("valid --seed");
                i += 2;
            }
            "--games" => {
                games = args[i + 1].parse().expect("valid --games");
                i += 2;
            }
            "--limited-wars" => {
                limited = true;
                i += 1;
            }
            "--out" => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    let results: Vec<GameOut> = (seed..seed + games)
        .into_par_iter()
        .map(|s| run_game(s, limited))
        .collect();

    if let Some(path) = out_path {
        let mut w = BufWriter::new(File::create(&path).expect("create --out"));
        for r in &results {
            writeln!(w, "{}", serde_json::to_string(r).unwrap()).unwrap();
        }
    }

    let n = results.len().max(1) as f64;
    let shared_breaks: usize = results.iter().map(|r| r.breaks_during_shared_war).sum();
    let vol_breaks: usize = results.iter().map(|r| r.voluntary_breaks).sum();
    let resigns15: usize = results.iter().map(|r| r.resigns_le15).sum();
    let repeats: usize = results.iter().map(|r| r.repeat_signings).sum();
    let eps: Vec<&EpisodeOut> = results.iter().flat_map(|r| r.episodes.iter()).collect();
    let ge2 = eps.iter().filter(|e| e.attackers >= 2).count();
    let avg_dmg = if eps.is_empty() {
        0.0
    } else {
        eps.iter().map(|e| e.attack_dmg).sum::<i64>() as f64 / eps.len() as f64
    };
    println!(
        "games={} limited={} shared_war_breaks={} ({:.2}/g) vol_breaks={} resigns_le15={} ({:.2}/g) repeats={} eps={} ge2_attackers={}/{} avg_attack_dmg={:.1}",
        results.len(),
        limited,
        shared_breaks,
        shared_breaks as f64 / n,
        vol_breaks,
        resigns15,
        resigns15 as f64 / n,
        repeats,
        eps.len(),
        ge2,
        eps.len(),
        avg_dmg,
    );
}
