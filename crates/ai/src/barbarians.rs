//! Barbarian camps: an early army's job in Civ 6. Barbarian units are already enemies
//! everywhere else (analysis marks every non-empire owner hostile), so garrisons, escorts,
//! retreats and attacks treat them like any army at war. This pass adds only what no enemy
//! empire has: camps to clear. It reads `PlayerView::barbarian_camps` (seen or remembered
//! camps only), never the camps' true state.

use crate::analysis::{defense_power, offense_power};
use crate::goal_sparta_wild::DENIAL_CAMP_RANGE;
use crate::scripted::Planner;
use legatum_core::view::UnitView;
use legatum_core::{Faction, Hex, UnitKind};

/// Known camps this close to one of our cities are worth clearing.
const CAMP_RANGE: i32 = 8;
/// Units this close to a camp may be sent to it.
const CLEAR_SEARCH: i32 = 10;
/// Healthy enough to walk out to a camp.
const CLEAR_MIN_HP: i32 = 60;

impl Planner<'_> {
    /// Normal Rome (#2228): Camp-to-City expansion is active and Rome still wants cities.
    pub(crate) fn rome_camp_cities_on(&self) -> bool {
        self.faction == Faction::Rome
            && self.normal_defense()
            && self.decisions.rome_camp_cities > 0
            && self.rule_on(legatum_core::experiments::FactionRule::RomeBarbarianBonus)
            && self.rome_wants_more_cities()
    }

    /// True when clearing the camp at `pos` with a Roman non-Scout combat unit will found a city.
    pub(crate) fn rome_legal_camp_site(&self, pos: Hex) -> bool {
        self.rome_camp_cities_on() && legatum_core::settlement::known_legal_site(self.view(), pos)
    }

    /// Send a free, healthy unit into an empty camp (or to look at a remembered one) along a
    /// safe route. Against a guarded camp, a ranged unit shoots the guard; otherwise two units
    /// close in when their strength beats the guard's, so the usual attack pass can take it.
    pub(crate) fn clear_barbarian_camps(&mut self, army: &[&UnitView]) {
        let keep_own = self.keeps_own_camps();
        let mut own_left: std::collections::BTreeMap<legatum_core::CityId, usize> =
            std::collections::BTreeMap::new();
        if keep_own {
            for c in &self.view().barbarian_camps {
                if let Some(city) = self.territory_city(c.pos) {
                    *own_left.entry(city).or_default() += 1;
                }
            }
        }
        let rome_barb_hunter = self.faction == Faction::Rome && self.rome_wants_more_cities();
        let rome_camp_cities = self.rome_camp_cities_on();
        let mut camps: Vec<(bool, bool, i32, Hex, bool)> = self
            .view()
            .barbarian_camps
            .iter()
            .filter_map(|c| {
                let home = self.ctx.nearest_own_city(c.pos)?.pos.distance(c.pos);
                let denial = self.wild_camp_denial(c.pos);
                let legal_city = rome_camp_cities && self.rome_legal_camp_site(c.pos);
                let rome_extra = if legal_city {
                    4
                } else if rome_barb_hunter {
                    2
                } else {
                    0
                };
                let range = CAMP_RANGE + rome_extra + if denial { DENIAL_CAMP_RANGE } else { 0 };
                (home <= range).then_some((!denial, !legal_city, home * 10, c.pos, c.visible))
            })
            .collect();
        camps.sort();
        for (not_denial, not_legal_city, _, pos, visible) in camps {
            if self.hires_at(pos) {
                continue;
            }
            let denial = !not_denial;
            let legal_city = !not_legal_city;
            if keep_own && let Some(city) = self.territory_city(pos) {
                match own_left.get_mut(&city) {
                    Some(n) if *n > 1 => *n -= 1,
                    _ => continue,
                }
            }
            if self.mil_dest.contains(&pos) {
                continue;
            }
            let guard = self
                .ctx
                .enemy_units
                .iter()
                .find(|e| e.pos == pos && e.military)
                .copied();
            let min_hp = if legal_city && guard.is_none() {
                40
            } else {
                CLEAR_MIN_HP
            };
            let mut ready: Vec<&UnitView> = self
                .free(army)
                .into_iter()
                .filter(|u| {
                    u.hp >= min_hp
                        && u.pos.distance(pos) <= CLEAR_SEARCH
                        && (!legal_city || u.kind != UnitKind::Scout)
                })
                .filter(|u| self.ctx.reachable(u.pos, pos))
                .collect();
            if legal_city {
                // Camp-to-City: any non-Scout combat unit converts the camp into a pop-1 city
                // without being consumed; send the closest combat unit first.
                ready.sort_by_key(|u| (u.pos.distance(pos), u.id));
            } else if rome_barb_hunter {
                // Prioritize level-0 melee recruits (highest XP first) so Roman soldiers
                // convert Barbarian camps into level-1 founders via Rome's +50% Barbarian bonus.
                ready.sort_by_key(|u| {
                    let recruit = crate::composition::is_melee_line(u.kind) && u.level == 0;
                    (
                        !recruit,
                        std::cmp::Reverse(if recruit { u.xp.unwrap_or(0) } else { 0 }),
                        u.pos.distance(pos),
                        u.id,
                    )
                });
            } else {
                ready.sort_by_key(|u| (u.pos.distance(pos), u.id));
            }
            match guard {
                Some(g) if visible => {
                    // Normal Rome (+50% combat strength vs. Barbarians, Rules 117): a single
                    // healthy melee unit that beats the guard with the +50% bonus can solo-clear
                    // the camp and earn instant promotion XP, provided it has an executable
                    // attack or staging move; otherwise fall through to ranged/pair logic.
                    if rome_barb_hunter
                        && let Some((solo, staging)) = ready.iter().copied().find_map(|u| {
                            if !crate::composition::is_melee_line(u.kind)
                                || offense_power(self.view(), u) * 150
                                    / defense_power(self.view(), g).max(1)
                                    < self.attack_threshold()
                            {
                                return None;
                            }
                            if u.pos.distance(pos) <= 1 {
                                self.reaches_this_turn(u, pos).then_some((u, None))
                            } else {
                                self.campaign_staging_spot(u, pos, 1)
                                    .map(|to| (u, Some(to)))
                            }
                        })
                    {
                        if let Some(to) = staging {
                            self.go_to(solo, to);
                            self.mil_dest.insert(pos);
                        } else {
                            self.unit_order(
                                solo.id,
                                legatum_core::Order::MoveUnit {
                                    unit: solo.id,
                                    to: pos,
                                },
                            );
                        }
                        continue;
                    }
                    // Guards never leave, and a unit damaged this turn doesn't heal: a ranged
                    // unit can wear the guard down without retaliation.
                    if let Some(r) = ready
                        .iter()
                        .copied()
                        .find(|u| crate::composition::shooter_only(u.kind, u.ranged))
                    {
                        self.strike(r, pos, false);
                        continue;
                    }
                    let pair: Vec<&UnitView> = ready.into_iter().take(2).collect();
                    let bonus = if rome_barb_hunter { 150 } else { 100 };
                    let mine: i32 = pair
                        .iter()
                        .map(|u| offense_power(self.view(), u) * bonus / 100)
                        .sum();
                    if pair.len() < 2
                        || mine * 100 / defense_power(self.view(), g).max(1)
                            < self.attack_threshold()
                    {
                        continue;
                    }
                    for u in pair {
                        if u.pos.distance(pos) <= 2 {
                            continue;
                        }
                        // The goal's denial walk is short and bounded; ordinary camp targeting
                        // keeps its broader approach rules.
                        let to = if denial {
                            self.wild_camp_approach(u, pos)
                        } else {
                            self.campaign_staging_spot(u, pos, 2)
                        };
                        if let Some(to) = to {
                            self.go_to(u, to);
                        }
                    }
                }
                _ => {
                    // Empty when seen, or remembered: walk in (clearing it) or go and look.
                    if let Some(u) = ready.first().copied()
                        && let Some(step) = if denial {
                            self.wild_camp_approach(u, pos)
                        } else {
                            self.campaign_approach(u, pos)
                        }
                    {
                        self.go_to(u, step);
                        self.mil_dest.insert(pos);
                    }
                }
            }
        }
    }

    /// A Celts that wants its Wild keeps one camp in every city (`wild_wanted`) and clears only
    /// the doubles; rivals go farther, and first, for the camps of a Celts that scores them.
    /// Gene `celts_playbook` part 2: Easy Celts keep camps in their land all game; Normal Celts
    /// pay `Feed the warbands` (6 Gold/turn per camp within 3 tiles, rules 101) so they only
    /// keep own camps once the Wild window is open or the goal is actively held.
    fn keeps_own_camps(&self) -> bool {
        let goal_held = self.view().faction_goal.as_ref().is_some_and(|g| g.done);
        self.wild_wanted()
            || (self.celts_playbook(crate::celts_playbook::WILD)
                && (!self.normal_defense() || goal_held))
    }

    /// Send one spare unit for each visible captive Settler near our cities that stands
    /// unguarded and out of enemy reach, on a camp or not. Runs before the campaign gathers
    /// loose soldiers, or the rescuer is called away halfway. Committed troops and units
    /// standing in a city stay where they are.
    pub(crate) fn fetch_captives(&mut self, army: &[&UnitView]) {
        let mut captives: Vec<(i32, Hex)> = self
            .ctx
            .enemy_units
            .iter()
            .filter(|e| e.owner.is_barbarian() && !e.military)
            .filter_map(|e| Some((self.ctx.nearest_own_city(e.pos)?.pos.distance(e.pos), e.pos)))
            .filter(|&(home, _)| home <= CAMP_RANGE)
            .collect();
        captives.sort();
        captives.dedup();
        for (_, pos) in captives {
            let kept_camp = self.hires_at(pos)
                || self.keeps_own_camps()
                    && self.view().barbarian_camps.iter().any(|c| c.pos == pos)
                    && self.territory_city(pos).is_some();
            let guarded = self
                .ctx
                .enemy_units
                .iter()
                .any(|e| e.pos == pos && e.military);
            if kept_camp || guarded || !self.safe_campaign_tile(pos) {
                continue;
            }
            let mut spare: Vec<&UnitView> = self
                .free(army)
                .into_iter()
                .filter(|u| {
                    u.hp >= CLEAR_MIN_HP
                        && u.pos.distance(pos) <= CLEAR_SEARCH
                        && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                        && self.ctx.reachable(u.pos, pos)
                        && !self.in_strike(u)
                })
                .collect();
            spare.sort_by_key(|u| (u.pos.distance(pos), u.id));
            // The captive holds its tile, so no route may end there (`free_tile_for`):
            // step in when in reach, else close up beside it.
            if let Some((u, to)) = spare.into_iter().find_map(|u| {
                if self.reaches_this_turn(u, pos) {
                    Some((u, pos))
                } else {
                    self.campaign_staging_spot(u, pos, 1).map(|to| (u, to))
                }
            }) {
                self.go_to(u, to);
                self.mil_dest.insert(pos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Knobs,
        fixture::{ME, ViewBuilder, off},
        scripted::Planner,
    };
    use legatum_core::{AiDifficulty, Faction};

    #[test]
    fn rome_sends_a_pair_at_a_guarded_camp_on_every_difficulty() {
        use legatum_core::view::BarbarianCampView;
        use legatum_core::{Order, PlayerId, UnitId, UnitKind};

        let camp = off(9, 6);
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(5, 6))
            .unit(2, ME, UnitKind::Spearman, off(5, 7))
            .unit(3, PlayerId::BARBARIAN, UnitKind::Infantry, camp)
            .build();
        // Give the camp guard `max_moves = 1` so `ring(2)` is safe to stage on, and tune its
        // HP so `defense_power` sits strictly in the pair-threshold band (too strong for a solo
        // clear or a raw 100% pair, clearable with Rome's +50% Barbarian pair bonus).
        let guard = v.units.iter_mut().find(|u| u.id == UnitId(3)).unwrap();
        guard.max_moves = 1;
        guard.hp = 80;
        v.barbarian_camps.push(BarbarianCampView {
            pos: camp,
            visible: true,
        });

        let march = |p: &mut Planner<'_>| {
            let army: Vec<_> = p.ctx.own_units.clone();
            p.clear_barbarian_camps(&army);
        };

        for difficulty in [
            AiDifficulty::VeryEasy,
            AiDifficulty::Easy,
            AiDifficulty::Normal,
        ] {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = difficulty;
            march(&mut p);
            assert_eq!(
                p.orders
                    .iter()
                    .filter(|o| matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. }))
                    .count(),
                2,
                "{difficulty:?} Rome should send the pair at the guarded camp (off={}, def={}, thresh={}, orders={:?})",
                super::offense_power(&v, &v.units[0]),
                super::defense_power(&v, &v.units[2]),
                p.attack_threshold(),
                p.orders,
            );
        }
    }

    /// Seed 7102, turns 110 to 154: an unguarded Settler stood on a camp four tiles from
    /// Munich. A Composite Archer one to three tiles away walked at the camp while fog hid the
    /// captive and turned back as soon as it saw it. Seed 7232: with no camp left, a captive
    /// stood beside a German city for 69 turns.
    #[test]
    fn a_nearby_unit_fetches_a_visible_unguarded_captive() {
        use legatum_core::view::BarbarianCampView;
        use legatum_core::{Order, PlayerId, UnitId, UnitKind};

        let at = off(9, 6);
        for on_camp in [true, false] {
            let sent = |faction, from, extra: &[(UnitKind, legatum_core::Hex)]| {
                let mut b = ViewBuilder::new(20, 14)
                    .faction(faction)
                    .city(1, ME, off(5, 6), 3)
                    .unit(1, ME, UnitKind::CompositeArcher, from)
                    .unit(2, PlayerId::BARBARIAN, UnitKind::Settler, at);
                for (id, (kind, pos)) in (3..).zip(extra) {
                    b = b.unit(id, PlayerId::BARBARIAN, *kind, *pos);
                }
                let mut v = b.build();
                if on_camp {
                    v.barbarian_camps.push(BarbarianCampView {
                        pos: at,
                        visible: true,
                    });
                }
                let knobs = Knobs::for_faction(faction);
                let mut p = Planner::new(&v, knobs, faction, 1);
                p.difficulty = AiDifficulty::Normal;
                let army: Vec<_> = p.ctx.own_units.clone();
                p.fetch_captives(&army);
                p.orders.iter().find_map(|o| match o {
                    Order::MoveUnit { unit, to } if *unit == UnitId(1) => Some(*to),
                    _ => None,
                })
            };
            assert_eq!(
                sent(Faction::Germany, off(8, 6), &[]),
                Some(at),
                "beside it: steps in"
            );
            let closer = sent(Faction::Germany, off(5, 7), &[]).expect("four tiles away: sets out");
            assert_eq!(closer.distance(at), 1, "closes up beside it");
            let guard = [(UnitKind::Spearman, at)];
            assert_eq!(sent(Faction::Germany, off(8, 6), &guard), None, "guarded");
            if !on_camp {
                // Barbarians never attack the Celts, so a guard is no danger to them.
                assert_eq!(sent(Faction::Celts, off(8, 6), &[]), Some(at));
                assert_eq!(sent(Faction::Celts, off(8, 6), &guard), None, "guarded");
            }
            let raider = [(UnitKind::Spearman, off(11, 6))];
            assert_eq!(
                sent(Faction::Germany, off(8, 6), &raider),
                None,
                "a raider in reach: not safe"
            );
        }
    }

    /// The campaign has not ordered its troops yet when captives are fetched, so its committed
    /// soldiers are left to it. A unit standing in a city stays there.
    #[test]
    fn a_captive_never_takes_a_committed_soldier_or_a_garrison() {
        use legatum_core::{CityId, PlayerId, UnitId, UnitKind};

        let at = off(9, 6);
        let fetchers = |v: &legatum_core::view::PlayerView, committed: Vec<UnitId>| {
            let knobs = Knobs::for_faction(Faction::Germany);
            let mut p = Planner::new(v, knobs, Faction::Germany, 1);
            p.difficulty = AiDifficulty::Normal;
            p.campaigns.active = Some(crate::campaign::Campaign {
                target: CityId(9),
                start_turn: v.turn,
                committed,
                deadline: None,
                expected_value: 100,
                target_was_unwalled: true,
                target_owner: None,
            });
            let army: Vec<_> = p.ctx.own_units.clone();
            p.fetch_captives(&army);
            [UnitId(1), UnitId(2)].map(|u| p.has_acted(u))
        };
        let field = |one, two| {
            ViewBuilder::new(20, 14)
                .faction(Faction::Germany)
                .city(1, ME, off(5, 6), 3)
                .unit(1, ME, UnitKind::Spearman, one)
                .unit(2, ME, UnitKind::Spearman, two)
                .unit(3, PlayerId::BARBARIAN, UnitKind::Settler, at)
        };
        let v = field(off(8, 6), off(5, 8)).build();
        assert_eq!(fetchers(&v, vec![]), [true, false], "the nearest unit goes");
        assert_eq!(
            fetchers(&v, vec![UnitId(1)]),
            [false, true],
            "the committed soldier stays with his campaign; the spare one goes"
        );

        let v = field(off(5, 6), off(5, 8)).build();
        assert_eq!(
            fetchers(&v, vec![UnitId(2)]),
            [false, false],
            "unit 1 holds the city"
        );
    }

    #[test]
    fn blocked_normal_rome_solo_recruit_falls_through_to_ranged_shooter() {
        use legatum_core::view::BarbarianCampView;
        use legatum_core::{Order, PlayerId, UnitId, UnitKind};

        let camp = off(9, 6);
        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 6), 3)
            .unit(1, ME, UnitKind::Spearman, off(8, 6))
            .unit(2, ME, UnitKind::Archer, off(7, 6))
            .unit(3, PlayerId::BARBARIAN, UnitKind::Spearman, camp)
            .build();
        // Adjacent Spearman cannot enter the camp this turn (`reaches_this_turn` is false).
        v.units
            .iter_mut()
            .find(|u| u.id == UnitId(1))
            .unwrap()
            .max_moves = 0;
        v.barbarian_camps.push(BarbarianCampView {
            pos: camp,
            visible: true,
        });

        let mut normal = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        normal.difficulty = AiDifficulty::Normal;
        let army: Vec<_> = normal.ctx.own_units.clone();
        normal.clear_barbarian_camps(&army);
        assert!(
            normal.orders.iter().any(|o| matches!(
                o,
                Order::RangedAttack {
                    unit: UnitId(2),
                    target
                } if *target == camp
            )),
            "blocked solo Spearman must fall through so the Archer fires: {:?}",
            normal.orders
        );
    }

    #[test]
    fn normal_rome_keeps_scout_off_legal_camp_and_sends_combat_unit() {
        use legatum_core::view::BarbarianCampView;
        use legatum_core::{Order, UnitId, UnitKind};
        let camp = off(9, 6);
        let mut v = ViewBuilder::new(14, 10)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 6), 1)
            .unit(1, ME, UnitKind::Scout, off(8, 6))
            .build();
        v.barbarian_camps.push(BarbarianCampView {
            pos: camp,
            visible: true,
        });
        let mut scout_only = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        scout_only.difficulty = AiDifficulty::Normal;
        scout_only.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Rome, AiDifficulty::Normal);
        let army: Vec<_> = scout_only.ctx.own_units.clone();
        scout_only.clear_barbarian_camps(&army);
        assert!(
            scout_only.orders.is_empty(),
            "Normal Rome should not waste a legal city camp on a Scout: {:?}",
            scout_only.orders
        );

        let mut v2 = ViewBuilder::new(14, 10)
            .faction(Faction::Rome)
            .city(1, ME, off(3, 6), 1)
            .unit(1, ME, UnitKind::Scout, off(8, 6))
            .unit(2, ME, UnitKind::Spearman, off(7, 6))
            .build();
        v2.units[1].level = 1;
        v2.barbarian_camps.push(BarbarianCampView {
            pos: camp,
            visible: true,
        });
        let mut with_spear = Planner::new(&v2, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
        with_spear.difficulty = AiDifficulty::Normal;
        with_spear.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Rome, AiDifficulty::Normal);
        let army2: Vec<_> = with_spear.ctx.own_units.clone();
        with_spear.clear_barbarian_camps(&army2);
        assert!(
            with_spear.orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit {
                    unit: UnitId(2),
                    ..
                }
            )),
            "Normal Rome should send its level-1 Spearman to claim the legal camp: {:?}",
            with_spear.orders
        );
    }
}
