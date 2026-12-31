//! Client-side scout automation. Only PlayerView is accepted: no hidden state or RNG.
use crate::analysis::{Ctx, UNREACHABLE};
use legatum_core::view::UnitView;
use legatum_core::{Automation, ExploreStopReason, Hex, Order, PlayerView, UnitId, UnitKind};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const EXPLORE_MIN_HP: i32 = 60;
/// Auto-explore keeps at least this many tiles from a known barbarian camp: its roamers wander
/// up to `ROAM_RADIUS` from it, then move or shoot as far as the longest-reaching barbarian
/// unit that may be out (the camp's Scout ranges wider but is not a roamer). Barbarians advance with the world's technology, which a player can't
/// see, so the reach counts the units this empire has seen barbarians field and every unit of
/// the barbarian lines that this empire's own technology unlocks (Spearman and Archer at
/// least). Reach matches the live-army threat test below: `range.max(moves).max(1)`.
pub fn camp_safe_distance(view: &PlayerView) -> i32 {
    use legatum_core::rules::barbarians::{MELEE_LINE, RANGED_LINE, ROAM_RADIUS};
    let known = |k: UnitKind| {
        legatum_core::data::unit_requires(view.rule_experiments, k)
            .is_some_and(|t| view.research.known.contains(&t))
    };
    let reach = MELEE_LINE
        .iter()
        .chain(RANGED_LINE)
        .copied()
        .filter(|k| known(*k))
        .chain([UnitKind::Spearman, UnitKind::Archer])
        .chain(
            view.units
                .iter()
                .filter(|u| u.owner.is_barbarian() && u.military && u.kind != UnitKind::Scout)
                .map(|u| u.kind),
        )
        .chain(
            view.observed_threats
                .iter()
                .filter(|o| o.owner.is_barbarian() && o.kind != UnitKind::Scout)
                .map(|o| o.kind),
        )
        .map(|k| {
            let s = legatum_core::data::unit_stats(k);
            s.range.max(s.moves).max(1)
        })
        .max()
        .unwrap_or(1);
    ROAM_RADIUS + reach + 1
}

/// Shared with the empire AI's civilian/scout planner. Lower is better.
pub(crate) fn frontier_score(ctx: &Ctx<'_>, h: Hex, distance: i32, bonus: i32) -> i32 {
    distance * 10
        - ctx.unexplored_near(h) * 3
        - if ctx.view.tile(h).is_some_and(|t| t.ruin) {
            bonus
        } else {
            0
        }
}

/// One turn's route. The unit stays on auto-explore and sorts out trouble itself: it steps
/// back from armies and camps, rests to heal, routes around blocks, and when only land near
/// camps is left it explores that too. It is handed back (stop reason `Complete`) only when
/// no unexplored land is reachable at all.
/// None means this is not an owned unit that can auto-explore (a Scout or a land military
/// unit) or the game has finished.
/// Routes use known land and avoid known armies. Retreats can cross out of a threat
/// radius, but only while reducing danger.
pub fn explore_step(view: &PlayerView, unit: UnitId) -> Option<Order> {
    let scout = view.units.iter().find(|u| {
        u.id == unit && u.owner == view.me && legatum_core::data::can_auto_explore(u.kind)
    })?;
    if view.finished {
        return None;
    }
    let ctx = Ctx::new(view);
    let danger_at = |h: Hex| {
        ctx.threat_units
            .iter()
            .filter(|e| e.military)
            .map(|e| (e.range.max(e.max_moves).max(1) + 1 - h.distance(e.pos)).max(0))
            .chain(
                ctx.enemy_cities
                    .iter()
                    .filter(|c| legatum_core::city_fires(c))
                    .map(|c| (3 - h.distance(c.pos)).max(0)),
            )
            .max()
            .unwrap_or(0)
    };
    // The camp buffer is optional when no other route remains. A recent army
    // sighting still calls for retreat even after the army slips into fog.
    let spared = view.barbarians_spare_me();
    let camp_safe = camp_safe_distance(view);
    let camp_at = |h: Hex| {
        view.barbarian_camps
            .iter()
            .filter(|_| !spared)
            .map(|c| (camp_safe - h.distance(c.pos)).max(0))
            .max()
            .unwrap_or(0)
    };
    let remembered_at = |h: Hex| {
        ctx.remembered_threats
            .iter()
            .map(|o| {
                let s = legatum_core::data::unit_stats(o.kind);
                (s.range.max(s.moves).max(1) + 1 - h.distance(o.pos)).max(0)
            })
            .max()
            .unwrap_or(0)
    };
    let lurking_at = |h: Hex| camp_at(h).max(remembered_at(h));
    let live_danger_at = danger_at;
    let danger_at = |h: Hex| live_danger_at(h).max(lurking_at(h));
    let unsafe_at = |h: Hex| danger_at(h) > 0;
    let walled = |h: Hex| ctx.enemy_cities.iter().any(|c| c.pos == h);
    let blocked = |h: Hex| {
        walled(h)
            || view.index(h).is_some_and(|i| ctx.neutral_at[i])
            || view.units.iter().any(|u| {
                u.id != unit
                    && u.pos == h
                    && (u.military || ctx.enemy_units.iter().any(|e| e.id == u.id))
            })
    };
    // Match core's `check_automation` step cost and border rule exactly so emitted routes never
    // fail validation on unbridged rivers, Chariot/Warak'aq terrain, or newly closed borders.
    let step_cost = |from: Hex, to: Hex| -> Option<i32> {
        let t = view.tile(to)?;
        if !t.explored || !view.can_step_borders(scout.owner, scout.kind, from, to) {
            return None;
        }
        view.unit_step_cost_from(scout, from, to)
    };
    let army_risk = |h| (live_danger_at(h), remembered_at(h));
    let threatened = |h| army_risk(h) != (0, 0);
    // A fully fortified military unit (normally two turns standing still) is not
    // about to move: waiting for it is capped there, and it then counts like terrain.
    let settled = |h: Hex| {
        view.units.iter().any(|u| {
            u.id != unit && u.pos == h && u.military && u.fortify >= legatum_core::data::FORTIFY_MAX
        })
    };
    // Dijkstra over known land. Inside an unsafe area a step must lower the danger, judged
    // live armies first and camps second, so a unit may step nearer a camp to get out of an
    // army's reach (never the reverse). With
    // `through_units` set, units are ignored (they move away) except a fully fortified military
    // unit, which has stood still for two turns; terrain, borders and cities do
    // not.
    let field = |danger_at: &dyn Fn(Hex) -> (i32, i32),
                 through_units: bool|
     -> Option<(Vec<i32>, Vec<Option<Hex>>)> {
        let mut dist = vec![UNREACHABLE; view.tiles.len()];
        let mut prev = vec![None; view.tiles.len()];
        dist[view.index(scout.pos)?] = 0;
        let mut queue = BinaryHeap::from([Reverse((0, scout.pos))]);
        while let Some(Reverse((cost, from))) = queue.pop() {
            if dist[view.index(from)?] != cost {
                continue;
            }
            for to in from.neighbors() {
                let Some(i) = view.index(to) else { continue };
                let Some(step) = step_cost(from, to) else {
                    continue;
                };
                if (danger_at(to) != (0, 0) && danger_at(to) >= danger_at(from))
                    || if through_units {
                        walled(to) || settled(to)
                    } else {
                        blocked(to)
                    }
                {
                    continue;
                }
                if cost + step < dist[i] {
                    dist[i] = cost + step;
                    prev[i] = Some(from);
                    queue.push(Reverse((cost + step, to)));
                }
            }
        }
        Some((dist, prev))
    };
    // This turn's part of the route to `goal`.
    let route = |prev: &[Option<Hex>], goal: Hex| -> Vec<Hex> {
        let mut at = goal;
        let mut path = Vec::new();
        while at != scout.pos {
            path.push(at);
            let Some(from) = view.index(at).and_then(|i| prev[i]) else {
                return Vec::new();
            };
            at = from;
        }
        path.reverse();
        let mut from = scout.pos;
        let mut moves = scout.max_moves;
        path.into_iter()
            .take_while(|&to| {
                let cost = step_cost(from, to).expect("known route");
                let can = legatum_core::rules::movement::can_step(moves, scout.max_moves, cost);
                moves = (moves - cost).max(0);
                from = to;
                can
            })
            .collect()
    };
    let risk = |h: Hex| (live_danger_at(h), lurking_at(h));
    let (dist, prev) = field(&risk, false)?;
    let faction = view.players.iter().find(|p| p.id == view.me)?.faction;
    let ruin_bonus = crate::DecisionParams::builtin_for(faction).ruin_bonus;
    // Reachable frontier tiles that are not unsafe, best first.
    let targets = |dist: &[i32], unsafe_at: &dyn Fn(Hex) -> bool| -> Vec<Hex> {
        let mut t: Vec<_> = ctx
            .frontier
            .iter()
            .copied()
            .filter(|h| *h != scout.pos && !unsafe_at(*h))
            .filter_map(|h| {
                let d = dist[view.index(h)?];
                (d != UNREACHABLE).then(|| (frontier_score(&ctx, h, d, ruin_bonus), h))
            })
            .collect();
        t.sort();
        t.into_iter().map(|(_, h)| h).collect()
    };
    let explore = |path: Vec<Hex>| automation_order(scout, path, None);
    if scout.hp < 100 || threatened(scout.pos) {
        let hurt = scout.hp < 100;
        // A healthy unit keeps exploring if this turn ends out of reach.
        if !hurt
            && let Some(path) = targets(&dist, &unsafe_at)
                .into_iter()
                .map(|h| route(&prev, h))
                .find(|p| p.last().is_some_and(|e| !unsafe_at(*e)))
        {
            return Some(explore(path));
        }
        // Otherwise end this turn on the safest tile it can reach (or stay): out of reach of
        // armies first, then clear of camps. A hurt unit then heals there: its own territory
        // if it can reach it this turn (it heals faster), never foreign land (it may not heal
        // at all), otherwise where it stands. A healthy one takes the shortest step and
        // explores again next turn.
        let heal_rank = |h: Hex| match view.tile(h).and_then(|t| t.owner) {
            Some(o) if o == view.me => 0,
            None => 1,
            Some(_) => 2,
        };
        let reachable = || {
            dist.iter()
                .enumerate()
                .filter(|(_, d)| **d != UNREACHABLE)
                .map(|(i, d)| (ctx.hex_at(i), *d))
        };
        let best = reachable()
            .filter(|(h, _)| *h == scout.pos || route(&prev, *h).last() == Some(h))
            .min_by_key(|(h, d)| {
                let rest = if hurt { heal_rank(*h) } else { 0 };
                (risk(*h), rest, *d, *h)
            })
            .map_or(scout.pos, |(h, _)| h);
        // Foreign land may not heal at all: a hurt unit that cannot leave it this turn walks
        // toward the nearest safe land that heals, over as many turns as it takes, as long
        // as this turn ends no less safe.
        if hurt && heal_rank(best) == 2 {
            let out = reachable()
                .filter(|(h, _)| heal_rank(*h) < 2 && risk(*h) == (0, 0))
                .min_by_key(|(h, d)| (*d, *h))
                .map(|(h, _)| route(&prev, h))
                .filter(|p| risk(p.last().copied().unwrap_or(scout.pos)) <= risk(best));
            if let Some(path) = out {
                return Some(explore(path));
            }
        }
        return Some(explore(route(&prev, best)));
    }
    if let Some(&h) = targets(&dist, &unsafe_at).first() {
        return Some(explore(route(&prev, h)));
    }
    // Camps can persist forever. Relax only their buffer. A retreat can put an army
    // back in fog, so keep its route blocked until the sighting clears or expires.
    let (near_dist, near_prev) = field(&army_risk, false)?;
    if let Some(&h) = targets(&near_dist, &threatened).first() {
        return Some(explore(route(&near_prev, h)));
    }
    // Land is left but an army or a unit is in the way this turn: wait for it to move, unless
    // it has stood still for two turns (fully fortified).
    let (open, _) = field(&|_| (0, 0), true)?;
    if !targets(&open, &|_| false).is_empty() {
        return Some(explore(Vec::new()));
    }
    Some(automation_order(
        scout,
        Vec::new(),
        Some(ExploreStopReason::Complete),
    ))
}

fn automation_order(
    unit: &UnitView,
    path: Vec<Hex>,
    stop_reason: Option<ExploreStopReason>,
) -> Order {
    Order::SetAutomation {
        unit: unit.id,
        automation: stop_reason.is_none().then_some(Automation::Explore),
        path,
        stop_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, MATE, ME, ViewBuilder, off};
    use legatum_core::{Terrain, UnitKind};

    fn plan(v: &PlayerView) -> (Vec<Hex>, Option<ExploreStopReason>) {
        match explore_step(v, UnitId(1)).unwrap() {
            Order::SetAutomation {
                path, stop_reason, ..
            } => (path, stop_reason),
            _ => panic!("automation order expected"),
        }
    }

    #[test]
    fn explore_prefers_visible_and_remembered_ruins_and_is_deterministic() {
        let mut v = ViewBuilder::new(16, 10)
            .unexplored_from_col(11)
            .unit(1, ME, UnitKind::Scout, off(7, 5))
            .ruin(off(6, 5))
            .build();
        for visible in [true, false] {
            let i = v.index(off(6, 5)).unwrap();
            v.tiles[i].visible = visible;
            assert_eq!(plan(&v).0.last(), Some(&off(6, 5)));
            for _ in 0..10 {
                assert_eq!(explore_step(&v, UnitId(1)), explore_step(&v, UnitId(1)));
            }
        }
    }

    #[test]
    fn military_units_explore_like_scouts_and_civilians_do_not() {
        let build = |kind| {
            ViewBuilder::new(20, 10)
                .unexplored_from_col(14)
                .unit(1, ME, kind, off(6, 5))
                .build()
        };
        for kind in [UnitKind::Spearman, UnitKind::Horseman, UnitKind::Archer] {
            let v = build(kind);
            let (path, stop) = plan(&v);
            assert!(stop.is_none(), "{kind:?}");
            assert_eq!(path.len(), v.units[0].max_moves as usize, "{kind:?}");
        }
        assert_eq!(
            explore_step(&build(UnitKind::Settler), UnitId(1)),
            None,
            "Settler"
        );
        // A badly damaged soldier rests instead of walking, as a Scout does, and stays on
        // auto-explore.
        let hurt = ViewBuilder::new(16, 10)
            .unexplored_from_col(13)
            .unit_hp(1, ME, UnitKind::Spearman, off(6, 5), 59)
            .build();
        assert_eq!(plan(&hurt), (vec![], None));
    }

    #[test]
    fn explore_heads_for_frontier_and_spends_full_movement_budget() {
        let v = ViewBuilder::new(20, 10)
            .unexplored_from_col(14)
            .unit(1, ME, UnitKind::Scout, off(6, 5))
            .build();
        let (path, stop) = plan(&v);
        assert!(stop.is_none());
        assert_eq!(path.len(), v.units[0].max_moves as usize);
        assert!(path.last().unwrap().to_offset().0 > 6);
    }

    #[test]
    fn explore_avoids_enemy_range_along_the_whole_route() {
        let mut v = ViewBuilder::new(20, 12)
            .unexplored_from_col(15)
            .unit(1, ME, UnitKind::Scout, off(5, 5))
            .unit(2, ENEMY, UnitKind::Archer, off(10, 5))
            .ruin(off(9, 5))
            .build();
        v.units[1].range = 3;
        let (path, stop) = plan(&v);
        assert!(stop.is_none());
        assert!(!path.is_empty());
        assert!(path.iter().all(|h| h.distance(off(10, 5)) > 3));
    }

    #[test]
    fn threatened_or_badly_damaged_scouts_retreat_and_keep_exploring() {
        for hp in [100, 59] {
            let v = ViewBuilder::new(16, 10)
                .unexplored_from_col(13)
                .unit_hp(1, ME, UnitKind::Scout, off(6, 5), hp)
                .unit(2, ENEMY, UnitKind::Spearman, off(8, 5))
                .build();
            let (path, reason) = plan(&v);
            assert_eq!(reason, None, "still on auto-explore");
            assert!(!path.is_empty());
            assert!(
                path.iter()
                    .all(|h| h.distance(off(8, 5)) > v.units[1].max_moves)
            );
        }
    }

    /// The camp buffer grows with the barbarian lines: early camps field Spearmen and Archers
    /// (reach 2), and once this empire knows the techs behind Mechanised Infantry and Rocket
    /// Artillery (reach 3) a roamer three tiles out can strike seven tiles from its camp.
    /// Barbarian units seen in the field count too, even before this empire has their tech.
    #[test]
    fn camp_buffer_covers_the_reach_of_late_barbarian_roamers() {
        use legatum_core::rules::barbarians::ROAM_RADIUS;
        let mut v = ViewBuilder::new(12, 8)
            .unit(1, ME, UnitKind::Scout, off(2, 2))
            .build();
        assert_eq!(camp_safe_distance(&v), ROAM_RADIUS + 2 + 1);

        let mut late = v.clone();
        for k in [UnitKind::MechanisedInfantry, UnitKind::RocketArtillery] {
            let tech = legatum_core::data::design_stats(k)
                .requires
                .expect("a late unit");
            late.research.known.push(tech);
        }
        assert_eq!(camp_safe_distance(&late), ROAM_RADIUS + 3 + 1);

        v.observed_threats
            .push(legatum_core::state::ThreatObservation {
                unit: UnitId(9),
                owner: legatum_core::PlayerId::BARBARIAN,
                kind: UnitKind::MechanisedInfantry,
                pos: off(9, 6),
                seen_turn: 1,
            });
        assert_eq!(camp_safe_distance(&v), ROAM_RADIUS + 3 + 1);
    }

    /// A known barbarian camp (even one now out of sight with no guard visible) and a recent
    /// sighting of an army are kept at a distance: the route and target stay clear, and a
    /// scout already too close walks away without switching auto-explore off.
    #[test]
    fn explore_keeps_away_from_known_camps_and_remembered_armies() {
        let camp = off(9, 5);
        let mut v = ViewBuilder::new(20, 12)
            .unexplored_from_col(13)
            .unit(1, ME, UnitKind::Scout, off(4, 5))
            .build();
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp,
                visible: false,
            });
        let (path, stop) = plan(&v);
        assert!(stop.is_none());
        assert!(!path.is_empty());
        assert!(
            path.iter()
                .all(|h| h.distance(camp) >= camp_safe_distance(&v))
        );

        // Already beside the camp: retreat, still exploring.
        v.units[0].pos = off(8, 5);
        let (path, stop) = plan(&v);
        assert!(stop.is_none());
        let end = *path.last().expect("walks away");
        assert!(end.distance(camp) > off(8, 5).distance(camp));

        // The Celts are spared by barbarians, so their scouts ignore camps.
        let mut celts = v.clone();
        celts.players.iter_mut().for_each(|p| {
            if p.id == ME {
                p.faction = legatum_core::Faction::Celts
            }
        });
        celts.units[0].pos = off(5, 5);
        let mut no_camp = celts.clone();
        no_camp.barbarian_camps.clear();
        assert!(celts.barbarians_spare_me());
        assert_eq!(plan(&celts), plan(&no_camp));

        // An enemy army seen last turn, now out of sight, is avoided too.
        let foe = off(10, 5);
        let mut w = ViewBuilder::new(20, 12)
            .unexplored_from_col(15)
            .unit(1, ME, UnitKind::Scout, off(5, 5))
            .build();
        let i = w.index(foe).unwrap();
        w.tiles[i].visible = false;
        w.observed_threats
            .push(legatum_core::state::ThreatObservation {
                unit: UnitId(9),
                owner: ENEMY,
                kind: UnitKind::Archer,
                pos: foe,
                seen_turn: w.turn,
            });
        let (path, stop) = plan(&w);
        assert!(stop.is_none());
        assert!(!path.is_empty());
        assert!(path.iter().all(|h| h.distance(foe) > 3));
    }

    /// Barbarians never attack the Celts: a Celtic scout is not "threatened" by one and walks
    /// straight past it; every other empire's scout keeps out of its reach.
    #[test]
    fn a_celtic_scout_is_not_threatened_by_barbarians() {
        for (faction, retreats) in [
            (legatum_core::Faction::Celts, false),
            (legatum_core::Faction::Switzerland, true),
        ] {
            let v = ViewBuilder::new(16, 10)
                .faction(faction)
                .unexplored_from_col(13)
                .unit(1, ME, UnitKind::Scout, off(6, 5))
                .unit(
                    2,
                    legatum_core::PlayerId::BARBARIAN,
                    UnitKind::Spearman,
                    off(8, 5),
                )
                .build();
            let (path, reason) = plan(&v);
            assert_eq!(reason, None, "{faction:?}");
            // A Spearman reaches 2 tiles: only the threatened scout ends the turn beyond that.
            let end = path.last().expect("moves").distance(off(8, 5));
            assert_eq!(end > 2, retreats, "{faction:?}");
        }
    }

    #[test]
    fn damaged_scout_rests_safely_without_chasing_ruins() {
        let v = ViewBuilder::new(16, 10)
            .unexplored_from_col(13)
            .unit_hp(1, ME, UnitKind::Scout, off(6, 5), 80)
            .ruin(off(7, 5))
            .build();
        assert_eq!(plan(&v), (vec![], None));
    }

    /// A hurt unit far from home heals where it stands instead of walking home: resting in the
    /// field heals every turn, walking heals nothing. Own land it can reach this turn is better.
    #[test]
    fn hurt_scout_heals_in_the_field_unless_home_is_one_turn_away() {
        let far = ViewBuilder::new(24, 10)
            .unexplored_from_col(20)
            .city(1, ME, off(1, 5), 1)
            .unit_hp(1, ME, UnitKind::Scout, off(12, 5), 70)
            .build();
        assert_eq!(plan(&far), (vec![], None));
        let mut near = far.clone();
        let i = near.index(off(10, 5)).unwrap();
        near.tiles[i].owner = Some(ME);
        assert_eq!(plan(&near).0.last(), Some(&off(10, 5)));
    }

    /// Closed foreign land heals nothing: a hurt unit too deep inside to leave this turn walks
    /// toward the nearest land that heals over several turns, then rests there, and explores
    /// again once healed.
    #[test]
    fn hurt_unit_in_closed_foreign_land_walks_out_to_heal_then_explores() {
        let mut b = ViewBuilder::new(24, 12).unexplored_from_col(20).unit_hp(
            1,
            ME,
            UnitKind::Spearman,
            off(11, 5),
            60,
        );
        for col in 8..=14 {
            for row in 1..=9 {
                b = b.owner(off(col, row), ENEMY);
            }
        }
        let mut v = b.build();
        let outside = |v: &PlayerView, h: Hex| v.tile(h).is_some_and(|t| t.owner.is_none());
        let exit_steps = |v: &PlayerView, from: Hex| {
            v.tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.owner.is_none() && t.explored)
                .map(|(i, _)| from.distance(off(i as i32 % v.width, i as i32 / v.width)))
                .min()
                .unwrap()
        };
        assert!(exit_steps(&v, off(11, 5)) > v.units[0].max_moves);
        let mut turns = 0;
        while !outside(&v, v.units[0].pos) {
            let before = exit_steps(&v, v.units[0].pos);
            let (path, reason) = plan(&v);
            assert_eq!(reason, None, "still on auto-explore");
            let end = *path.last().expect("walks out, never rests in closed land");
            assert!(exit_steps(&v, end) < before);
            v.units[0].pos = end;
            turns += 1;
            assert!(turns <= 3);
        }
        assert!(turns >= 2, "needed more than one turn");
        // Out of the closed land it rests where it stands, and explores once healed.
        assert_eq!(plan(&v), (vec![], None));
        v.units[0].hp = 100;
        let (path, reason) = plan(&v);
        assert_eq!(reason, None);
        assert!(!path.is_empty());
    }

    /// Out of an army's reach comes first: in a corridor with the army behind it, an explorer
    /// steps away even though that takes it closer to a known camp.
    #[test]
    fn retreat_from_an_army_may_step_nearer_a_camp() {
        let camp = off(10, 5);
        let mut b = ViewBuilder::new(20, 12)
            .faction(legatum_core::Faction::Rome)
            .unexplored_from_col(17)
            .unit(1, ME, UnitKind::Scout, off(6, 5))
            .unit(2, ENEMY, UnitKind::Spearman, off(4, 5));
        for col in 2..=15 {
            for row in (0..12).filter(|r| *r != 5) {
                b = b.terrain(off(col, row), Terrain::Mountains);
            }
        }
        let mut v = b.build();
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp,
                visible: false,
            });
        assert!(off(6, 5).distance(camp) < camp_safe_distance(&v));
        let (path, reason) = plan(&v);
        assert_eq!(reason, None);
        let end = *path.last().expect("steps out of reach");
        assert!(end.distance(off(4, 5)) > 2, "out of the Spearman's reach");
        assert!(end.distance(camp) < off(6, 5).distance(camp));
    }

    #[test]
    fn retreat_can_leave_adjacent_threats_and_gets_as_far_away_as_it_can() {
        for hp in [100, 59] {
            let mut v = ViewBuilder::new(16, 10)
                .unit_hp(1, ME, UnitKind::Scout, off(6, 5), hp)
                .unit(2, ENEMY, UnitKind::Spearman, off(7, 5))
                .build();
            let (path, reason) = plan(&v);
            assert_eq!(reason, None);
            assert!(path.len() >= 2);
            assert!(path.last().unwrap().distance(off(7, 5)) > v.units[1].max_moves);
            let mut distance = v.units[0].pos.distance(off(7, 5));
            for h in path {
                assert!(h.distance(off(7, 5)) > distance);
                distance = h.distance(off(7, 5));
            }
            // One move cannot reach safety: it still steps as far away as it can.
            v.units[0].max_moves = 1;
            assert_eq!(plan(&v), (vec![off(5, 5)], None));
        }
    }

    #[test]
    fn explore_stops_on_fully_explored_or_unreachable_frontier() {
        let v = ViewBuilder::new(16, 10)
            .unit(1, ME, UnitKind::Scout, off(5, 5))
            .build();
        assert_eq!(plan(&v), (vec![], Some(ExploreStopReason::Complete)));
        let mut b = ViewBuilder::new(16, 10)
            .faction(legatum_core::Faction::Rome)
            .unexplored_from_col(13)
            .unit(1, ME, UnitKind::Scout, off(5, 5));
        for row in 0..10 {
            b = b.terrain(off(8, row), Terrain::Mountains);
        }
        assert_eq!(
            plan(&b.build()),
            (vec![], Some(ExploreStopReason::Complete))
        );
    }

    /// A unit standing in the only gap stops nobody: the explorer waits on auto-explore for the
    /// gap to clear instead of asking for orders.
    #[test]
    fn explore_waits_when_a_unit_blocks_the_only_way_on() {
        let mut b = ViewBuilder::new(16, 10)
            .faction(legatum_core::Faction::Rome)
            .unexplored_from_col(13)
            .unit(1, ME, UnitKind::Scout, off(5, 5))
            .unit(2, ME, UnitKind::Spearman, off(8, 5));
        for row in (0..10).filter(|r| *r != 5) {
            b = b.terrain(off(8, row), Terrain::Mountains);
        }
        let mut v = b.build();
        let (path, reason) = plan(&v);
        assert_eq!(reason, None);
        assert!(path.iter().all(|h| *h != off(8, 5)));
        // A unit that has stood there two turns (fully fortified) is not moving: stop waiting.
        v.units[1].fortify = legatum_core::data::FORTIFY_MAX;
        assert_eq!(plan(&v), (vec![], Some(ExploreStopReason::Complete)));
    }

    // With unchanged terrain and frontier, moving along a shortest path reduces the
    // chosen goal's cost by the full step cost. No competing goal can gain more.
    #[test]
    fn explore_continues_to_the_same_safe_ruin_until_collected() {
        let goal = off(11, 5);
        let mut v = ViewBuilder::new(18, 10)
            .unit(1, ME, UnitKind::Scout, off(6, 5))
            .ruin(goal)
            .ruin(off(0, 5))
            .build();
        let first = plan(&v).0;
        v.units[0].pos = *first.last().unwrap();
        assert_eq!(plan(&v).0.last(), Some(&goal));
        v.units[0].pos = goal;
        let i = v.index(goal).unwrap();
        v.tiles[i].ruin = false;
        assert!(!plan(&v).0.is_empty());
    }

    // Rome-2 recorded a threatened retreat followed by a fresh Explore order.
    // Reproduce that reversal when the only route crosses the last sighting.
    #[test]
    fn explore_does_not_walk_straight_back_into_a_remembered_army() {
        let foe = off(9, 5);
        let mut b = ViewBuilder::new(16, 10)
            .faction(legatum_core::Faction::Rome)
            .unexplored_from_col(12)
            .unit(1, ME, UnitKind::Scout, off(8, 5))
            .unit(2, ENEMY, UnitKind::Horseman, foe);
        for row in [4, 6] {
            for col in 0..12 {
                b = b.terrain(off(col, row), Terrain::Mountains);
            }
        }
        let mut v = b.build();
        let (retreat, stop) = plan(&v);
        assert_eq!(stop, None);
        assert_eq!(retreat.last(), Some(&off(5, 5)));
        v.units[0].pos = off(5, 5);
        v.units.pop();
        let i = v.index(foe).unwrap();
        v.tiles[i].visible = false;
        v.observed_threats
            .push(legatum_core::state::ThreatObservation {
                unit: UnitId(2),
                owner: ENEMY,
                kind: UnitKind::Horseman,
                pos: foe,
                seen_turn: v.turn,
            });
        let seen = v.turn;
        v.turn += 1;
        let (escape, stop) = plan(&v);
        assert_eq!(stop, None);
        assert_eq!(escape, [off(4, 5)]);
        v.units[0].pos = escape[0];
        assert!(
            v.units[0].pos.distance(foe) > legatum_core::data::unit_stats(UnitKind::Horseman).moves
        );
        v.turn = seen + legatum_core::visibility::THREAT_MEMORY_TURNS - 1;
        assert_eq!(plan(&v), (vec![], None));
        v.turn += 1;
        assert_eq!(plan(&v).0.last(), Some(&off(7, 5)));
    }

    /// When the only unexplored land lies near a known barbarian camp, the explorer goes there
    /// rather than calling the map explored.
    #[test]
    fn explore_heads_into_camp_land_when_nothing_else_is_left() {
        let camp = off(12, 5);
        let mut v = ViewBuilder::new(16, 10)
            .unexplored_from_col(13)
            .unit(1, ME, UnitKind::Scout, off(4, 5))
            .build();
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp,
                visible: false,
            });
        let (path, reason) = plan(&v);
        assert_eq!(reason, None);
        assert!(path.last().unwrap().to_offset().0 > 4);
    }

    #[test]
    fn explore_never_commands_a_teammate() {
        let v = ViewBuilder::new(16, 10)
            .unexplored_from_col(13)
            .unit(1, MATE, UnitKind::Scout, off(5, 5))
            .build();
        assert_eq!(explore_step(&v, UnitId(1)), None);
    }

    #[test]
    fn explore_step_accounts_for_unbridged_river_crossing_cost() {
        let mut b = ViewBuilder::new(16, 10)
            .faction(legatum_core::Faction::Rome)
            .unexplored_from_col(10)
            .unit(1, ME, UnitKind::Spearman, off(5, 5));
        // Wall off rows above and below so the Spearman (2 moves) must cross the river at col 5->6.
        for col in 0..16 {
            b = b
                .terrain(off(col, 4), Terrain::Mountains)
                .terrain(off(col, 6), Terrain::Mountains);
        }
        let mut v = b.build();
        let dir = off(5, 5).direction_to(off(6, 5)).expect("adjacent hexes");
        let idx = v.index(off(5, 5)).expect("tile in bounds");
        v.tiles[idx].river |= 1 << dir;
        assert!(v.has_unbridged_river(off(5, 5), off(6, 5)));

        let (path, stop) = plan(&v);
        assert_eq!(stop, None);
        // Crossing the unbridged river costs 1 (Plains) + 1 (river) = 2 moves, exhausting the
        // Spearman's 2-move budget on the first tile instead of emitting an illegal 2-tile route.
        assert_eq!(path, vec![off(6, 5)]);
    }
}
