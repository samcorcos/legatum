//! Gene `raze_value`: keep or raze a captured city by what it is worth (decision audit
//! 2026-10-31: Hard razed captured cities in four of the designer's five wins; he kept every
//! one, worth +0.11 cities per 10-turn window). From public information and our own cities only.
//!
//! Keeping is worth the city's output over a horizon (estimated from our settled cities' yield
//! per population, since a captured city yields nothing during resistance), its growth and the
//! live "gain cities" objectives it counts for, less the extra Decadence its output adds to our
//! lead. The keep arm then either pays to defend it (Gold for the defenders the visible pressure
//! asks for) or risks the forecast loss, in which case its former owner regains it. Razing pays
//! population x 10 Gold and denies that recapture. Celtic sacks are a capture rule, not this
//! order, and stay as they are.
use crate::analysis::defense_power;
use crate::purchase_defense::purchased_defender;
use crate::scripted::Planner;
use legatum_core::diplomacy::TreatyKind;
use legatum_core::view::{CityView, UnitView};
use legatum_core::{AiDifficulty, BuildingKind, Order, ProductionItem, UnitKind};

/// Turns of a kept city's output the decision counts.
const HORIZON: i32 = 40;
/// Turns per population a growing city adds.
const GROWTH_TURNS: i32 = 15;
/// Gold-equivalent of one VP (an objective the city counts for).
pub(crate) const VP_GOLD: i32 = 300;
/// A rival's regained city counts at this percent of its value to us (one rival among several).
const RIVAL_WEIGHT: i32 = 50;
/// Chance of losing a city the visible attack is forecast to take this turn, in percent.
const FALL_FORECAST: i32 = 90;
/// Loss chance, in percent, of a city facing only visible pressure it cannot match, scaled by
/// the unmatched share: an attack can reach it this turn, or not yet (troops can still come).
const REACH_NOW: i32 = 75;
const REACH_LATER: i32 = 40;
/// Minimum forecast fall chance (percent) before `raze_save_veteran` credits an occupying
/// garrison's value to razing.
const GARRISON_FALL_MIN: i32 = 50;
/// Fallback per-level veteran premium (percent) used by `raze_save_veteran` when
/// `veteran_value_percent` is 0, so promoted veterans are still weighted above recruits.
const GARRISON_VET_FALLBACK_PCT: i32 = 35;

/// VP that would be restored to a former holder if this captured city were retaken.
pub(crate) fn held_vp_at_city(city: &CityView) -> i32 {
    let goals = city.detail.as_ref().map_or(0, |detail| {
        i32::from(detail.buildings.contains(&BuildingKind::YamRelayStation))
    });
    city.great_works.len() as i32 * legatum_core::scoring::GREAT_WORK_VP as i32 + goals * 2
}

impl Planner<'_> {
    /// The 1 VP an original capital we hold would give a rival that takes it from us: 1 while
    /// some other empire, neither us nor the capital's founder's team, could hold it (rules 50:
    /// the point is held, so whoever takes it next scores it). Razing the city removes it from
    /// the pool (designer ruling 2026-11-01: every city can be razed, original capitals included).
    pub(crate) fn rival_capital_vp(&self, city: &CityView) -> i32 {
        if !city.original_capital {
            return 0;
        }
        let me = self.ctx.me;
        let my_team = self
            .view()
            .players
            .iter()
            .find(|p| p.id == me)
            .map(|p| p.team);
        let founder_team = city.original_capital_of.and_then(|f| {
            self.view()
                .players
                .iter()
                .find(|p| p.id == f)
                .map(|p| p.team)
        });
        let open = self.view().players.iter().any(|p| {
            p.alive
                && p.id != me
                && Some(p.team) != my_team
                && Some(p.team) != founder_team
                && city.original_capital_of != Some(p.id)
        });
        i32::from(open)
    }

    /// The 1 VP we score while we hold `city`, a rival's original capital (rules 50: held, not
    /// kept for good; mirrors `legatum_core::scoring::capitals_held`).
    pub(crate) fn own_capital_vp(&self, city: &CityView) -> i32 {
        let v = self.view();
        let team_of = |p| v.players.iter().find(|q| q.id == p).map(|q| q.team);
        i32::from(
            city.original_capital
                && city.owner == self.ctx.me
                && city
                    .original_capital_of
                    .is_some_and(|f| team_of(f) != team_of(self.ctx.me)),
        )
    }

    /// Whether to raze captured city `i` (`ctx.own_cities[i]`) under `raze_value`.
    pub(crate) fn raze_by_value(&self, i: usize, city: &CityView) -> bool {
        let Some(detail) = &city.detail else {
            return false;
        };
        let v = self.view();
        let no_gold =
            legatum_core::data::no_gold_rules(v.rule_experiments.faction_rules_off, self.faction);
        let horizon = (self.turns_remaining().min(HORIZON) - detail.resistance.max(0)).max(0);
        // Yield per population in hundredths, from our cities past resistance.
        let (out, pop) = self
            .ctx
            .own_cities
            .iter()
            .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
            .filter(|(_, d)| d.resistance <= 0)
            .fold((0i64, 0i64), |(o, p), (c, d)| {
                let y = d.yields.total;
                (
                    o + i64::from(y.food + y.production + y.gold + y.science),
                    p + i64::from(c.population),
                )
            });
        let per_pop = if pop > 0 {
            (out * 100 / pop) as i32
        } else {
            300
        };
        let base = city.population * per_pop / 100;
        let output = base * horizon + per_pop * horizon * horizon / (2 * GROWTH_TURNS * 100);
        // Decadence: the city's output raises our Power, our lead over the mean and the rate
        // that cuts every yield.
        let alive: Vec<_> = v.players.iter().filter(|p| p.alive).collect();
        let decadence = match alive.iter().find(|p| p.id == v.me) {
            _ if v.rule_experiments.decadence_slope() == 0 => 0,
            // Core waits for a full Power window before decadence can begin. A captured city
            // early in the game cannot make its owner pay a rate on turns that have no history.
            _ if v.turn <= u32::from(legatum_core::experiments::POWER_WINDOW_TURNS) => 0,
            Some(me) if !alive.is_empty() => {
                let n = alive.len() as i64;
                let total: i64 = alive.iter().map(|p| i64::from(p.power)).sum();
                let lead = |mine: i64, total: i64| {
                    let mean = (total / n).max(1);
                    ((mine - mean) * 100 / mean) as i32
                };
                let power = i64::from(me.power);
                let before = v.rule_experiments.decadence_percent(lead(power, total));
                let after = v
                    .rule_experiments
                    .decadence_percent(lead(power + i64::from(base), total + i64::from(base)));
                (after - before).max(0) * (me.power + base) / 100 * horizon
            }
            _ => 0,
        };
        let site_vp = held_vp_at_city(city) * VP_GOLD;
        // Rules 50: a rival's original capital scores for us only while we hold it, so razing
        // it gives that point up.
        let worth = output - decadence + site_vp + self.own_capital_vp(city) * VP_GOLD;
        // A rival that takes an original capital from us scores its point; razing denies it.
        let rival_point = (self.rival_capital_vp(city) + self.capital_restore_vp(city)) * VP_GOLD;
        // Defence: the visible pressure on it against the troops standing by.
        let pressure = (self.ctx.threat[i] - self.ctx.barbarian_threat[i]).max(0);
        let defense = self.local_defense(city);
        let risk = self.defense_risk(city, None);
        let fall = if risk.falls {
            FALL_FORECAST
        } else if pressure > defense {
            let reach = if risk.threatened {
                REACH_NOW
            } else {
                REACH_LATER
            };
            (pressure - defense) * reach / pressure
        } else {
            0
        };
        // Gradual razing removes 1 pop/turn AFTER combat & ownership transfers, paying
        // RAZE_GOLD_PER_POP per pop removed (0 for no-Gold empires). A same-turn capture
        // (`risk.falls`) clears `razing` and cancels this turn's tick and Gold payout, so
        // razing gains nothing when recapture happens first.
        if risk.falls {
            return false;
        }
        let turns_to_raze = city.population.max(1);
        let destroys_now = city.population <= 1;
        let expected_ticks = if pressure > defense {
            if risk.threatened {
                turns_to_raze.min(2)
            } else {
                turns_to_raze.min(3)
            }
        } else {
            turns_to_raze
        };
        let loot = if no_gold {
            0
        } else {
            expected_ticks.saturating_mul(legatum_core::data::RAZE_GOLD_PER_POP)
        };
        let regain = if detail.former_owner.is_some() {
            (output + site_vp) * RIVAL_WEIGHT / 100
        } else {
            0
        };
        // Only a final-tick raze (pop <= 1) destroys the city this turn and denies the site
        // or frees an occupation-locked garrison; while the city survives, do not count
        // immediate site denial or escape-via-destruction.
        let denial = if destroys_now {
            (regain + rival_point) * fall / 100
        } else {
            0
        };
        let risked = worth * (100 - fall) / 100 - denial;
        // Defenders must be affordable within a few turns of income to count.
        let budget = self.gold_left + v.economy.gold_per_turn.total.max(0) * 5;
        let defended = self
            .defend_cost(city, pressure - defense)
            .filter(|cost| *cost <= budget)
            .map_or(i32::MIN, |cost| worth - cost);
        let save = self.garrison_save_value(city, fall, defended == i32::MIN);
        loot.saturating_add(save) > risked.max(defended)
    }

    /// Gold-equivalent value of an endangered occupation-locked military garrison at `city.pos`
    /// that razing frees when Hard cannot afford reinforcements, faces high fall risk, has no
    /// imminent Peace with the city's occupying owner, and the veteran is forecast to survive
    /// turn T on the bare hex with a safer reachable escape tile for turn T+1
    /// (`raze_save_veteran` gene, #1706). Uses only visible `PlayerView` state.
    fn garrison_save_value(&self, city: &CityView, fall: i32, cannot_reinforce: bool) -> i32 {
        let weight = self.decisions.raze_save_veteran;
        if self.difficulty != AiDifficulty::Hard
            || weight <= 0
            || !cannot_reinforce
            || city.population > 1
            || fall < GARRISON_FALL_MIN
            || city.occupation_lock.is_none()
            || self.imminent_peace_for_city(city)
        {
            return 0;
        }
        let Some(garrison) = self.ctx.own_units.iter().find(|u| {
            u.pos == city.pos
                && u.military
                && u.kind != UnitKind::Scout
                && u.occupation_lock.is_some()
        }) else {
            return 0;
        };
        if !self.survives_raze_turn(city, garrison) || !self.has_garrison_escape(city, garrison) {
            return 0;
        }
        let base_prod = self.effective_unit_cost(garrison);
        let prod = if self.decisions.veteran_value_percent == 0 && garrison.level > 0 {
            base_prod.saturating_mul(100 + i32::from(garrison.level) * GARRISON_VET_FALLBACK_PCT)
                / 100
        } else {
            base_prod
        };
        let gold = prod.saturating_mul(legatum_core::data::BUY_COST_PERCENT) / 100;
        gold.saturating_mul(fall) / 100 * weight / 100
    }

    /// Whether `garrison` is forecast to survive turn-T visible enemy attacks on the bare hex
    /// `city.pos` (conservative bound for `raze_save_veteran`, #1706: occupation lock forbids
    /// leaving on turn T, so the veteran must survive turn T before retreating on turn T+1).
    fn survives_raze_turn(&self, city: &CityView, garrison: &UnitView) -> bool {
        let Some(attacks) = self.city_attacks.borrow().get(&city.id).cloned() else {
            return true;
        };
        if attacks.is_empty() {
            return true;
        }
        let mut bare = self.view().clone();
        bare.cities.retain(|c| c.id != city.id);
        for h in city.pos.within(1) {
            if let Some(i) = bare.index(h)
                && bare.tiles[i].owner == Some(city.owner)
            {
                bare.tiles[i].owner = None;
            }
        }
        for &(_, attacker, mode) in attacks.iter() {
            let Some(unit) = bare.units.iter().find(|u| u.id == attacker) else {
                continue;
            };
            bare.me = unit.owner;
            bare.team = bare.team_of(unit.owner);
            let Some(forecast) =
                legatum_core::forecast_attack_mode(&bare, attacker, city.pos, mode)
            else {
                continue;
            };
            if forecast.win_chance >= 50 {
                return false;
            }
            let Some(g) = bare.units.iter_mut().find(|u| u.id == garrison.id) else {
                return false;
            };
            g.hp -= forecast.expected_damage_to_defender;
            if g.hp <= 0 {
                return false;
            }
        }
        true
    }

    /// Whether `garrison` has a tile reachable this turn with strictly lower visible enemy
    /// exposure than `city.pos` once the city is razed (trapped-unit control, #1706).
    fn has_garrison_escape(&self, city: &CityView, garrison: &UnitView) -> bool {
        let here = self.exposure_key(city.pos);
        garrison
            .pos
            .within(garrison.max_moves.max(1))
            .into_iter()
            .any(|h| {
                h != garrison.pos
                    && self.ctx.reachable(garrison.pos, h)
                    && !self.mil_dest.contains(&h)
                    && self.view().index(h).is_some_and(|i| {
                        !self.ctx.friendly_military_at[i] && !self.ctx.hostile_at[i]
                    })
                    && self.exposure_key(h) < here
                    && self.reaches_this_turn(garrison, h)
            })
    }

    /// Whether Peace with the city's occupying/former owner is already proposed or queued this
    /// turn (imminent-Peace control, #1706).
    fn imminent_peace_for_city(&self, city: &CityView) -> bool {
        let Some(counterparty) = city
            .occupation_lock
            .or_else(|| city.detail.as_ref().and_then(|d| d.former_owner))
        else {
            return false;
        };
        let v = self.view();
        let other = v.team_of(counterparty);
        let open_proposal = v.diplomacy.proposals.iter().any(|p| {
            p.kind == TreatyKind::Peace
                && ((p.from == v.team && p.to == other) || (p.to == v.team && p.from == other))
        });
        if open_proposal {
            return true;
        }
        self.orders
            .iter()
            .chain(v.diplomacy.queued.iter().map(|q| &q.order))
            .any(|o| {
                matches!(
                    o,
                    Order::ProposeTreaty {
                        to,
                        kind: TreatyKind::Peace,
                        ..
                    } if *to == other
                )
            })
    }

    /// Gold for enough of our cheapest buyable defender to cover `gap` power, or None
    /// when no settled city can buy one.
    fn defend_cost(&self, city: &CityView, gap: i32) -> Option<i32> {
        if gap <= 0 {
            return Some(0);
        }
        let v = self.view();
        self.ctx
            .own_cities
            .iter()
            .filter_map(|c| c.detail.as_ref().map(|d| (c, d)))
            .filter(|(_, d)| d.resistance <= 0)
            .flat_map(|(_, d)| d.options.iter())
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if !crate::production::is_military_unit(o.item) || o.buy_block.is_some() {
                    return None;
                }
                let cost = o.buy_cost.filter(|c| *c > 0)?;
                let power = defense_power(v, &purchased_defender(v, city, unit)).max(1);
                Some(cost.saturating_mul((gap + power - 1) / power))
            })
            .min()
    }
}

#[cfg(test)]
mod tests {
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    use legatum_core::diplomacy::TreatyKind;
    use legatum_core::{AiDifficulty, Hex, Order, PlayerView, UnitKind};

    /// A captured population-3 city at (8,8) and a settled population-4 home city yielding 12.
    fn view(enemies: &[(u32, Hex)]) -> PlayerView {
        let mut b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(8, 8), 3)
            .city(2, ME, Hex::new(16, 8), 4);
        for (id, at) in enemies {
            b = b.unit(*id, ENEMY, UnitKind::Spearman, *at);
        }
        let mut view = b.build();
        view.cities[0].is_capital = false;
        let d = view.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        d.former_owner = Some(ENEMY);
        d.raze_blocker = None;
        let home = view.cities[1].detail.as_mut().unwrap();
        home.yields.total.food = 5;
        home.yields.total.production = 4;
        home.yields.total.gold = 2;
        home.yields.total.science = 1;
        view
    }

    fn razes(view: &PlayerView, gene: i32) -> bool {
        let mut p = crate::fixture::planner(view, 7);
        p.decisions.raze_value = gene;
        p.plan_raze();
        p.orders
            .iter()
            .any(|o| matches!(o, Order::Raze { razing: true, .. }))
    }

    #[test]
    fn safe_city_already_razing_turns_raze_off() {
        let mut v = view(&[]);
        v.cities[0].razing = true;
        let mut p = crate::fixture::planner(&v, 7);
        p.decisions.raze_value = 1;
        p.plan_raze();
        assert!(
            p.orders.contains(&Order::Raze {
                city: v.cities[0].id,
                razing: false,
            }),
            "safe city already razing should toggle razing off: {:?}",
            p.orders
        );
    }

    #[test]
    fn an_undefended_city_the_army_can_attack_this_turn_is_still_razed() {
        let mut v = view(&[
            (20, Hex::new(9, 8)),
            (21, Hex::new(9, 9)),
            (22, Hex::new(8, 9)),
        ]);
        v.cities[0].population = 1;
        assert!(razes(&v, 0));
        assert!(razes(&v, 1));
    }

    #[test]
    fn pressure_that_cannot_take_the_city_this_turn_no_longer_burns_it() {
        // Three Spearmen three hexes out: at pop 1, the old pressure gate razes, the value keeps it.
        let mut v = view(&[
            (20, Hex::new(11, 8)),
            (21, Hex::new(11, 7)),
            (22, Hex::new(10, 10)),
        ]);
        v.cities[0].population = 1;
        assert!(razes(&v, 0));
        assert!(!razes(&v, 1));
    }

    #[test]
    fn a_safe_city_is_kept_and_the_last_turns_take_the_loot() {
        let mut v = view(&[]);
        assert!(!razes(&v, 1));
        // Nothing left to earn from it: the Gold wins.
        v.turn_limit = Some(v.turn);
        assert!(razes(&v, 1));
    }

    #[test]
    fn raze_prices_the_vp_denied_by_destroying_a_work_site() {
        let mut v = view(&[]);
        v.cities[0]
            .great_works
            .push(legatum_core::BuildingKind::GreatLibrary);
        assert_eq!(super::held_vp_at_city(&v.cities[0]), 1);
        assert!(!razes(&v, 1), "a safe held Great Work is worth keeping");
        let mut threatened = view(&[
            (20, Hex::new(9, 8)),
            (21, Hex::new(9, 9)),
            (22, Hex::new(8, 9)),
        ]);
        threatened.cities[0].population = 1;
        threatened.cities[0].great_works = v.cities[0].great_works.clone();
        assert!(
            razes(&threatened, 1),
            "raze denies the imminent recapture its VP"
        );
        // At pop 2, the city survives this turn so razing does not deny the Great Work this turn.
        threatened.cities[0].population = 2;
        assert!(
            !razes(&threatened, 1),
            "pop-2 city survives turn T and must not count immediate site denial"
        );
    }

    #[test]
    fn an_original_capital_holds_a_point_for_whoever_holds_it_until_razed() {
        let mut v = view(&[]);
        fn planner(v: &PlayerView) -> crate::scripted::Planner<'_> {
            let mut p = crate::fixture::planner(v, 7);
            p.decisions.raze_value = 1;
            p
        }
        v.cities[0].original_capital = false;
        assert_eq!(
            planner(&v).rival_capital_vp(&v.cities[0]),
            0,
            "not a capital"
        );
        v.cities[0].original_capital = true;
        v.cities[0].original_capital_of = Some(ENEMY);
        let others = v
            .players
            .iter()
            .filter(|p| p.id != ME && p.id != ENEMY && p.team != v.players[0].team)
            .count();
        assert_eq!(
            planner(&v).rival_capital_vp(&v.cities[0]),
            i32::from(others > 0),
            "only an empire that is neither us nor the founder can still score it"
        );
        // While we hold it, the point is ours; held, not kept, so razing it gives it up.
        v.cities[0].owner = ME;
        assert_eq!(
            planner(&v).own_capital_vp(&v.cities[0]),
            1,
            "we hold a rival's capital"
        );
        v.cities[0].original_capital_of = Some(ME);
        assert_eq!(
            planner(&v).own_capital_vp(&v.cities[0]),
            0,
            "our own capital scores nothing"
        );
    }

    fn razes_with_save_at(view: &PlayerView, difficulty: AiDifficulty, save_gene: i32) -> bool {
        let mut p = crate::fixture::planner(view, 7);
        p.difficulty = difficulty;
        p.decisions.raze_value = 1;
        p.decisions.raze_save_veteran = save_gene;
        p.plan_raze();
        p.orders
            .iter()
            .any(|o| matches!(o, Order::Raze { razing: true, .. }))
    }

    fn doomed_veteran_view() -> PlayerView {
        // Two enemy Musketmen at distance 2 (can strike this turn, leaving a 90-HP veteran alive
        // on the bare hex) plus two follow-up Spearmen at distance 3 (pushing `fall >= 50%`
        // while keeping `risk.falls == false`), with open escape tiles to the west.
        let b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(8, 8), 1)
            .city(2, ME, Hex::new(16, 8), 4)
            .unit(10, ME, UnitKind::Musketman, Hex::new(8, 8))
            .unit(20, ENEMY, UnitKind::Musketman, Hex::new(10, 8))
            .unit(21, ENEMY, UnitKind::Musketman, Hex::new(10, 7))
            .unit(22, ENEMY, UnitKind::Spearman, Hex::new(11, 8))
            .unit(23, ENEMY, UnitKind::Spearman, Hex::new(11, 7));
        let mut v = b.build();
        v.cities[0].is_capital = false;
        v.cities[0].original_capital = false;
        v.cities[0].occupation_lock = Some(ENEMY);
        let d = v.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        d.former_owner = Some(ENEMY);
        d.raze_blocker = None;
        d.resistance = 2;
        let home = v.cities[1].detail.as_mut().unwrap();
        home.yields.total.food = 5;
        home.yields.total.production = 4;
        home.yields.total.gold = 2;
        home.yields.total.science = 1;
        let vet = v.units.iter_mut().find(|u| u.id.0 == 10).unwrap();
        vet.level = 2;
        vet.hp = 90;
        vet.occupation_lock = Some(ENEMY);
        v
    }

    #[test]
    fn doomed_frozen_city_holding_promoted_veteran_razes_earlier_on_hard_only() {
        let v_vet = doomed_veteran_view();

        // Compare promoted veteran vs level-0 recruit save valuation directly on Hard.
        let mut p_vet = crate::fixture::planner(&v_vet, 7);
        p_vet.difficulty = AiDifficulty::Hard;
        p_vet.decisions.raze_value = 1;
        p_vet.decisions.raze_save_veteran = 100;
        let risk = p_vet.defense_risk(&v_vet.cities[0], None);
        assert!(
            risk.threatened && !risk.falls,
            "fixture must test the pre-fall window (risk={risk:?})"
        );
        let vet_save = p_vet.garrison_save_value(&v_vet.cities[0], 60, true);

        let mut v_rec = v_vet.clone();
        v_rec.units.iter_mut().find(|u| u.id.0 == 10).unwrap().level = 0;
        let mut p_rec = crate::fixture::planner(&v_rec, 7);
        p_rec.difficulty = AiDifficulty::Hard;
        p_rec.decisions.raze_value = 1;
        p_rec.decisions.raze_save_veteran = 100;
        let rec_save = p_rec.garrison_save_value(&v_rec.cities[0], 60, true);
        assert!(
            vet_save > rec_save && rec_save > 0,
            "promoted veteran ({vet_save}) must be valued strictly above a level-0 recruit ({rec_save})"
        );

        // With gene off on Hard, the city is kept; with gene on Hard, crediting the pinned
        // veteran with a safer escape tile tips the decision to raze earlier.
        assert!(
            !razes_with_save_at(&v_vet, AiDifficulty::Hard, 0),
            "default-off gene preserves existing raze_value decision"
        );
        assert!(
            razes_with_save_at(&v_vet, AiDifficulty::Hard, 100),
            "Hard with raze_save_veteran=100 razes earlier to save the pinned promoted veteran"
        );

        // Difficulty gating: Normal and Easy must ignore `raze_save_veteran`.
        for diff in [AiDifficulty::Normal, AiDifficulty::Easy] {
            let mut p = crate::fixture::planner(&v_vet, 7);
            p.difficulty = diff;
            p.decisions.raze_value = 1;
            p.decisions.raze_save_veteran = 100;
            assert_eq!(
                p.garrison_save_value(&v_vet.cities[0], 60, true),
                0,
                "{diff:?} must not apply Hard-only raze_save_veteran"
            );
            assert!(
                !razes_with_save_at(&v_vet, diff, 100),
                "{diff:?} must not raze via raze_save_veteran"
            );
        }

        // Control: an empty city under the exact same threat does not get any garrison save.
        let mut v_empty = v_vet.clone();
        v_empty.units.retain(|u| u.id.0 != 10);
        let mut p_empty = crate::fixture::planner(&v_empty, 7);
        p_empty.difficulty = AiDifficulty::Hard;
        p_empty.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_empty.garrison_save_value(&v_empty.cities[0], 60, true),
            0,
            "empty city has no occupying garrison to save"
        );

        // Control: positive resistance WITHOUT occupation lock (e.g. team retake or Barbarian
        // capture): the veteran is already mobile and can leave without razing the city.
        let mut v_unlocked_res = v_vet.clone();
        v_unlocked_res.cities[0].occupation_lock = None;
        v_unlocked_res
            .units
            .iter_mut()
            .find(|u| u.id.0 == 10)
            .unwrap()
            .occupation_lock = None;
        assert_eq!(
            v_unlocked_res.cities[0].detail.as_ref().unwrap().resistance,
            2
        );
        let mut p_unlocked_res = crate::fixture::planner(&v_unlocked_res, 7);
        p_unlocked_res.difficulty = AiDifficulty::Hard;
        p_unlocked_res.decisions.raze_value = 1;
        p_unlocked_res.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_unlocked_res.garrison_save_value(&v_unlocked_res.cities[0], 60, true),
            0,
            "unlocked mobile veteran with positive resistance must receive zero garrison save"
        );
        assert!(
            !razes_with_save_at(&v_unlocked_res, AiDifficulty::Hard, 100),
            "unlocked mobile veteran with resistance=2 must not trigger early raze"
        );
    }

    #[test]
    fn trapped_garrison_and_imminent_peace_receive_no_garrison_save() {
        // Control 1: Trapped unit — surround (8,8) on all 6 neighbors with enemies so razing
        // leaves the veteran with no reachable escape tile.
        let mut b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(8, 8), 5)
            .city(2, ME, Hex::new(16, 8), 4)
            .unit(10, ME, UnitKind::Musketman, Hex::new(8, 8));
        for (idx, h) in Hex::new(8, 8).neighbors().into_iter().enumerate() {
            b = b.unit(20 + idx as u32, ENEMY, UnitKind::Spearman, h);
        }
        let mut v_trapped = b.build();
        v_trapped.cities[0].is_capital = false;
        v_trapped.cities[0].original_capital = false;
        v_trapped.cities[0].occupation_lock = Some(ENEMY);
        let d = v_trapped.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        d.former_owner = Some(ENEMY);
        d.raze_blocker = None;
        d.resistance = 2;
        let vet = v_trapped.units.iter_mut().find(|u| u.id.0 == 10).unwrap();
        vet.level = 2;
        vet.hp = 65;
        vet.occupation_lock = Some(ENEMY);

        let mut p_trapped = crate::fixture::planner(&v_trapped, 7);
        p_trapped.difficulty = AiDifficulty::Hard;
        p_trapped.decisions.raze_value = 1;
        p_trapped.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_trapped.garrison_save_value(&v_trapped.cities[0], 75, true),
            0,
            "trapped veteran with no escape tile must not receive garrison save credit"
        );

        // Control 2: Imminent Peace (open Peace proposal from/to the occupying owner).
        let mut v_peace = doomed_veteran_view();
        let enemy_team = v_peace.team_of(ENEMY);
        v_peace
            .diplomacy
            .proposals
            .push(legatum_core::diplomacy::PeaceProposal {
                explanation: None,
                id: legatum_core::diplomacy::ProposalId(1),
                kind: TreatyKind::Peace,
                from: enemy_team,
                to: v_peace.team,
                proposer: ENEMY,
                created_turn: v_peace.turn,
                respond_by: v_peace.turn + 2,
                relation_version: 1,
                gold: 0,
                gold_per_turn: 0,
                resources: Vec::new(),
                consents: vec![enemy_team],
                needs: vec![v_peace.team],
                required_teams: vec![enemy_team, v_peace.team],
            });
        let mut p_peace = crate::fixture::planner(&v_peace, 7);
        p_peace.difficulty = AiDifficulty::Hard;
        p_peace.decisions.raze_value = 1;
        p_peace.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_peace.garrison_save_value(&v_peace.cities[0], 60, true),
            0,
            "open Peace proposal must suppress garrison save credit"
        );
        assert!(
            !razes_with_save_at(&v_peace, AiDifficulty::Hard, 100),
            "imminent Peace must prevent early raze for the veteran"
        );

        // Control 3: Imminent Peace via queued ProposeTreaty order in planner.
        let v_queued = doomed_veteran_view();
        let mut p_queued = crate::fixture::planner(&v_queued, 7);
        p_queued.difficulty = AiDifficulty::Hard;
        p_queued.decisions.raze_value = 1;
        p_queued.decisions.raze_save_veteran = 100;
        p_queued.orders.push(Order::ProposeTreaty {
            to: v_queued.team_of(ENEMY),
            kind: TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            resources: Vec::new(),
        });
        assert_eq!(
            p_queued.garrison_save_value(&v_queued.cities[0], 60, true),
            0,
            "queued Peace proposal must suppress garrison save credit"
        );

        // Control 4: Critically wounded veteran (HP 21) cannot survive turn-T enemy attacks on
        // the bare hex once razing removes the city shield (Start-110 control from #1706).
        let mut v_doomed_hp = doomed_veteran_view();
        v_doomed_hp
            .units
            .iter_mut()
            .find(|u| u.id.0 == 10)
            .unwrap()
            .hp = 21;
        let mut p_doomed_hp = crate::fixture::planner(&v_doomed_hp, 7);
        p_doomed_hp.difficulty = AiDifficulty::Hard;
        p_doomed_hp.decisions.raze_value = 1;
        p_doomed_hp.decisions.raze_save_veteran = 100;
        // Populate `city_attacks` cache via `defense_risk`, matching `raze_by_value`.
        let _ = p_doomed_hp.defense_risk(&v_doomed_hp.cities[0], None);
        assert_eq!(
            p_doomed_hp.garrison_save_value(&v_doomed_hp.cities[0], 60, true),
            0,
            "veteran forecast to die on turn T after raze removes the city shield gets zero credit"
        );
    }

    #[test]
    fn threatened_great_work_city_vp_outweighs_garrison_save_and_is_kept() {
        // Threatened captured city holding two Great Works (+600 VP_GOLD in worth) and a
        // level-0 Spearman garrison under pre-fall threat (`fall >= 50%`): the VP calculation
        // runs inside `raze_by_value` and keeps the city despite `raze_save_veteran = 100`.
        let b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(8, 8), 1)
            .city(2, ME, Hex::new(16, 8), 4)
            .unit(10, ME, UnitKind::Spearman, Hex::new(8, 8))
            .unit(20, ENEMY, UnitKind::Spearman, Hex::new(10, 8))
            .unit(21, ENEMY, UnitKind::Spearman, Hex::new(10, 7))
            .unit(22, ENEMY, UnitKind::Spearman, Hex::new(11, 8))
            .unit(23, ENEMY, UnitKind::Spearman, Hex::new(11, 7));
        let mut v = b.build();
        v.cities[0].is_capital = false;
        v.cities[0].original_capital = false;
        v.cities[0].occupation_lock = Some(ENEMY);
        v.cities[0]
            .great_works
            .push(legatum_core::BuildingKind::GreatLibrary);
        v.cities[0]
            .great_works
            .push(legatum_core::BuildingKind::GreatLibrary);
        let d = v.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        // No former owner recapture bonus so held Great Work VP dominates `risked`.
        d.former_owner = None;
        d.raze_blocker = None;
        d.resistance = 2;
        let home = v.cities[1].detail.as_mut().unwrap();
        home.yields.total.food = 5;
        home.yields.total.production = 4;
        home.yields.total.gold = 2;
        home.yields.total.science = 1;
        let garrison = v.units.iter_mut().find(|u| u.id.0 == 10).unwrap();
        garrison.hp = 90;
        garrison.occupation_lock = Some(ENEMY);

        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        p.decisions.raze_value = 1;
        p.decisions.raze_save_veteran = 100;
        let risk = p.defense_risk(&v.cities[0], None);
        assert!(
            risk.threatened && !risk.falls,
            "threatened Great Work control must reach the threatened pre-fall VP calculation"
        );
        assert!(
            p.garrison_save_value(&v.cities[0], 55, true) > 0,
            "garrison save term must be active so the VP comparison is actually tested"
        );
        assert!(
            !razes_with_save_at(&v, AiDifficulty::Hard, 100),
            "threatened Great Work VP must outweigh the garrison save and keep the city"
        );
    }

    #[test]
    fn safe_or_reinforceable_or_unlocked_city_holding_veteran_is_not_razed() {
        let b = ViewBuilder::new(24, 18)
            .city(1, ME, Hex::new(8, 8), 3)
            .city(2, ME, Hex::new(16, 8), 4)
            .unit(10, ME, UnitKind::Musketman, Hex::new(8, 8));
        let mut v = b.build();
        v.cities[0].is_capital = false;
        v.cities[0].original_capital = false;
        v.cities[0].occupation_lock = Some(ENEMY);
        v.cities[0]
            .great_works
            .push(legatum_core::BuildingKind::GreatLibrary);
        let d = v.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        d.former_owner = Some(ENEMY);
        d.raze_blocker = None;
        d.resistance = 2;
        let home = v.cities[1].detail.as_mut().unwrap();
        home.yields.total.food = 5;
        home.yields.total.production = 4;
        home.yields.total.gold = 2;
        home.yields.total.science = 1;
        let vet = v.units.iter_mut().find(|u| u.id.0 == 10).unwrap();
        vet.level = 3;
        vet.hp = 60;
        vet.occupation_lock = Some(ENEMY);

        // Safe city holding a promoted veteran + Great Work must NOT be razed.
        assert!(
            !razes_with_save_at(&v, AiDifficulty::Hard, 100),
            "safe city holding a veteran must not be razed"
        );

        // Reinforceable city (`cannot_reinforce = false`) gets zero garrison save credit.
        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        p.decisions.raze_save_veteran = 100;
        assert_eq!(
            p.garrison_save_value(&v.cities[0], 75, false),
            0,
            "holdable/reinforceable city must not receive garrison save credit"
        );

        // Settled, unlocked city (`resistance == 0` and `occupation_lock == None`) gets zero
        // garrison save credit because the veteran can evacuate without razing.
        v.cities[0].occupation_lock = None;
        v.cities[0].detail.as_mut().unwrap().resistance = 0;
        let mut p_unlocked = crate::fixture::planner(&v, 7);
        p_unlocked.difficulty = AiDifficulty::Hard;
        p_unlocked.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_unlocked.garrison_save_value(&v.cities[0], 75, true),
            0,
            "unlocked settled city must not receive garrison save credit"
        );
    }

    #[test]
    fn gradual_raze_no_escape_at_pop_two_and_no_raze_on_same_turn_capture() {
        // Size-2 doomed city with a pinned veteran: razing does NOT destroy it this turn,
        // so it must receive zero garrison save credit and must not raze for escape.
        let mut v_pop2 = doomed_veteran_view();
        v_pop2.cities[0].population = 2;
        let mut p_pop2 = crate::fixture::planner(&v_pop2, 7);
        p_pop2.difficulty = AiDifficulty::Hard;
        p_pop2.decisions.raze_value = 1;
        p_pop2.decisions.raze_save_veteran = 100;
        assert_eq!(
            p_pop2.garrison_save_value(&v_pop2.cities[0], 60, true),
            0,
            "size-2 city survives turn T, so razing cannot free the pinned veteran this turn"
        );
        assert!(
            !razes_with_save_at(&v_pop2, AiDifficulty::Hard, 100),
            "size-2 city must not trigger escape-via-destruction raze"
        );

        // Same-turn capture (`risk.falls == true`): recapture resolves BEFORE `process_razing`,
        // clearing `razing` and cancelling this turn's tick & payout, so neither `raze_value`
        // nor the pressure fallback should raze.
        let mut v_falls = view(&[
            (20, Hex::new(9, 8)),
            (21, Hex::new(9, 9)),
            (22, Hex::new(8, 9)),
        ]);
        v_falls.cities[0].population = 1;
        v_falls.cities[0].hp = 1;
        let mut p_falls = crate::fixture::planner(&v_falls, 7);
        p_falls.difficulty = AiDifficulty::Hard;
        p_falls.decisions.raze_value = 1;
        p_falls.decisions.raze_save_veteran = 100;
        assert!(
            p_falls.defense_risk(&v_falls.cities[0], None).falls,
            "fixture must forecast same-turn capture"
        );
        assert!(
            !razes(&v_falls, 0) && !razes(&v_falls, 1),
            "city forecast to fall this turn must not be razed before recapture cancels the tick"
        );
    }
}
