//! Keep or raze a captured city by what it is worth (decision audit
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
//!
//! In limited wars a captured city is only occupied, and `raze_occupied` judges it instead: by
//! what the Peace the AI plans would leave it (`settlement.rs`), not by who holds it today.
use crate::analysis::defense_power;
use crate::purchase_defense::purchased_defender;
use crate::scripted::Planner;
use legatum_core::ProductionItem;
use legatum_core::limited_wars::{WEARY, WEARY_PER_TURN};
use legatum_core::view::CityView;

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

/// The chance, in percent, of losing a city facing `pressure` with `defense` standing by.
fn fall_chance(risk: &crate::purchase_defense::DefenseRisk, pressure: i32, defense: i32) -> i32 {
    if risk.falls {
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
    }
}

impl Planner<'_> {
    /// The 1 VP an original capital we hold would give a rival that takes it from us: 1 while
    /// some other empire, neither us nor the capital's founder's team, could hold it (rules 50:
    /// the point is held, so whoever takes it next scores it; original capitals cannot be razed
    /// since rules 160, #2044).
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

    /// Whether to raze captured city `i` (`ctx.own_cities[i]`) by value.
    pub(crate) fn raze_by_value(&self, i: usize, city: &CityView) -> bool {
        let Some(detail) = &city.detail else {
            return false;
        };
        let v = self.view();
        let no_gold =
            legatum_core::data::no_gold_rules(v.rule_experiments.faction_rules_off, self.faction);
        let horizon = (self.turns_remaining().min(HORIZON) - detail.resistance.max(0)).max(0);
        let (base, output) = self.captured_output(city, horizon);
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
        let site_vp = self.held_points(city) * VP_GOLD;
        // Rules 50: a rival's original capital scores for us only while we hold it, so razing
        // it gives that point up.
        let worth = output - decadence + site_vp + self.own_capital_vp(city) * VP_GOLD;
        // A rival that takes an original capital from us scores its point; razing denies it.
        let rival_point = (self.rival_capital_vp(city) + self.capital_restore_vp(city)) * VP_GOLD;
        // Defence: the visible pressure on it against the troops standing by.
        let pressure = (self.ctx.threat[i] - self.ctx.barbarian_threat[i]).max(0);
        let defense = self.local_defense(city);
        let risk = self.defense_risk(city, None);
        let fall = fall_chance(&risk, pressure, defense);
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
        // Only a final-tick raze (pop <= 1) destroys the city this turn and denies the site;
        // while the city survives, do not count immediate site denial.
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
        loot > risked.max(defended)
    }

    /// What `city` yields a turn at our cities' average per population, and in all over `horizon`
    /// turns as it grows.
    fn captured_output(&self, city: &CityView, horizon: i32) -> (i32, i32) {
        // Yield per population in hundredths, from our cities past resistance.
        let (out, pop) = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| c.occupied_from.is_none())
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
        (
            base,
            base * horizon + per_pop * horizon * horizon / (2 * GROWTH_TURNS * 100),
        )
    }

    /// Whether to burn city `i`, which we only occupy; `burning` others burn already. A city the
    /// Peace we plan would leave us is worth its output from then on. One that would go home, or
    /// that we lose first, is worth half as much to its owner. Burning it denies that, pays Gold
    /// and frees the garrison, and costs a conquest, dearly if that unites the neighbours. It is
    /// started only if there is time to finish it.
    pub(crate) fn raze_occupied(&self, i: usize, city: &CityView, burning: i32) -> bool {
        let v = self.view();
        let risk = self.defense_risk(city, None);
        let turns = city.population.max(1);
        let Some(plan) = city
            .occupied_from
            .filter(|_| !risk.falls)
            .and_then(|legal| self.peace_plan(v.team_of(legal), city.id, v.turn + turns as u32))
        else {
            return false;
        };
        if plan
            .last_turn
            .is_some_and(|end| turns > end - v.turn as i32 + 1)
        {
            return false;
        }
        let wait = plan
            .last_turn
            .map_or((WEARY - plan.weariness).max(0) / WEARY_PER_TURN, |end| {
                (end - v.turn as i32).max(0)
            });
        let value = |from: i32| {
            let horizon = (self.turns_remaining().min(HORIZON) - from).max(0);
            self.captured_output(city, horizon).1
        };
        let (ours, theirs) = (value(wait), value(0) * RIVAL_WEIGHT / 100);
        let pressure = (self.ctx.threat[i] - self.ctx.barbarian_threat[i]).max(0);
        let fall = fall_chance(&risk, pressure, self.local_defense(city));
        let hold = if plan.kept {
            (ours * (100 - fall) - theirs * fall) / 100
        } else {
            -theirs
        };
        // It can still be lost before the last tick.
        let done = if turns > 1 { 100 - fall } else { 100 };
        let no_gold =
            legatum_core::data::no_gold_rules(v.rule_experiments.faction_rules_off, self.faction);
        let loot = if no_gold {
            0
        } else {
            turns * legatum_core::data::RAZE_GOLD_PER_POP
        };
        let army: i32 = (self.ctx.own_units.iter())
            .filter(|u| u.pos == city.pos && u.occupation_lock.is_some())
            .map(|u| legatum_core::data::unit_stats(u.kind).cost)
            .sum();
        let freed = army * (wait - turns).clamp(0, HORIZON) / HORIZON;
        let backlash = value(0) * plan.conquest_cost(burning) / self.settled_value(city.id).max(1);
        let burn = ((loot + freed - backlash) * done - theirs * (100 - done)) / 100;
        burn > hold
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
    use legatum_core::{Hex, Order, PlayerView, UnitKind};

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

    fn razes(view: &PlayerView) -> bool {
        let mut p = crate::fixture::planner(view, 7);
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
        assert!(razes(&v));
    }

    #[test]
    fn pressure_that_cannot_take_the_city_this_turn_no_longer_burns_it() {
        // Three Spearmen three hexes out: cannot take the city this turn, so value keeps it.
        let mut v = view(&[
            (20, Hex::new(11, 8)),
            (21, Hex::new(11, 7)),
            (22, Hex::new(10, 10)),
        ]);
        v.cities[0].population = 1;
        assert!(!razes(&v));
    }

    #[test]
    fn a_safe_city_is_kept_and_the_last_turns_take_the_loot() {
        let mut v = view(&[]);
        assert!(!razes(&v));
        // Nothing left to earn from it: the Gold wins.
        v.turn_limit = Some(v.turn);
        assert!(razes(&v));
    }

    #[test]
    fn raze_prices_the_vp_denied_by_destroying_a_mission_city() {
        use legatum_core::missions::{HELD_FROM, MissionView, Status};
        let mut v = view(&[]);
        v.missions = vec![MissionView {
            targets: Vec::new(),
            travellers: Default::default(),
            player: ME,
            chapter: HELD_FROM,
            route: 1,
            status: Status::Scored,
            blocker: None,
            city: Some(v.cities[0].id),
            city_name: None,
            since: None,
            prize_given: false,
            muster: None,
            prize_use: None,
            deeds: vec![],
            stand_in: None,
            next: None,
            cities: vec![],
        }];
        assert_eq!(crate::missions::held_points(&v, &v.cities[0]), 1);
        assert!(!razes(&v), "a safe held mission is worth keeping");
        let mut threatened = view(&[
            (20, Hex::new(9, 8)),
            (21, Hex::new(9, 9)),
            (22, Hex::new(8, 9)),
        ]);
        threatened.cities[0].population = 1;
        threatened.missions = v.missions.clone();
        assert!(
            razes(&threatened),
            "raze denies the imminent recapture its VP"
        );
        // At pop 2, the city survives this turn so razing does not deny the mission this turn.
        threatened.cities[0].population = 2;
        assert!(
            !razes(&threatened),
            "pop-2 city survives turn T and must not count immediate site denial"
        );
    }

    #[test]
    fn an_original_capital_holds_a_point_for_whoever_holds_it_until_razed() {
        let mut v = view(&[]);
        fn planner(v: &PlayerView) -> crate::scripted::Planner<'_> {
            crate::fixture::planner(v, 7)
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

    #[test]
    fn same_turn_capture_is_not_razed() {
        // Same-turn capture (`risk.falls == true`): recapture resolves BEFORE `process_razing`,
        // clearing `razing` and cancelling this turn's tick & payout, so raze-by-value must not
        // raze.
        let mut v_falls = view(&[
            (20, Hex::new(9, 8)),
            (21, Hex::new(9, 9)),
            (22, Hex::new(8, 9)),
        ]);
        v_falls.cities[0].population = 1;
        v_falls.cities[0].hp = 1;
        let p_falls = crate::fixture::planner(&v_falls, 7);
        assert!(
            p_falls.defense_risk(&v_falls.cities[0], None).falls,
            "fixture must forecast same-turn capture"
        );
        assert!(
            !razes(&v_falls),
            "city forecast to fall this turn must not be razed before recapture cancels the tick"
        );
    }
}
