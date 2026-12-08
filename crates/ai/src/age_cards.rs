//! Paying World Age cards (`Action::PayAgeCard`).
//!
//! A card is a price: Gold, Science, veterans, supply or people for permanent VP. Every
//! payment is public and most leave the payer weaker for a while, so the AI pays when the VP
//! wins the game, and otherwise only when the weakness cannot be used against it this turn.
//! It reads its own `PlayerView` and nothing else: the open cards (`view.eras`), what a payment
//! would take (`view.objective_progress`) and the same war and threat reads the rest of the
//! planner uses. At most one card is paid a turn (a core rule); the cheapest ready one first,
//! because every price rises with the next Age.

use crate::scripted::Planner;
use legatum_core::objectives::{Objective, Price};
use legatum_core::orders::Action;
use legatum_core::view::{ObjectiveProgress, ObjectiveView};
use legatum_core::{Order, PlayerId, UnitId};

/// A rival is a neighbour when a city of its we know, or an army of its we see, stands within
/// this many hexes of one of our cities: the opponent assessment's own radius.
const NEIGHBOUR_REACH: i32 = crate::opponents::NEIGHBOR_RADIUS;
/// Armed units of one rival at peace within this many hexes of a city are an army massing.
const MASSING_REACH: i32 = 6;
const MASSING_UNITS: usize = 2;
/// Rough Gold worth of what a card takes, only to rank ready cards against each other: a
/// retired veteran, a unit left unsupplied for the Levy, a person (as `deals.rs` prices
/// population).
const VETERAN_GOLD: i32 = 400;
const UNSUPPLIED_UNIT_GOLD: i32 = 150;
const PERSON_GOLD: i32 = 120;

/// The card the AI pays this turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgePayment {
    pub era: u8,
    /// The veterans a Triumph retires; empty for every other card.
    pub units: Vec<UnitId>,
    /// Gold the payment takes at once (a Tribute's price).
    pub gold: i32,
    /// The card's VP reaches the team's target: paid whatever it exposes.
    pub wins: bool,
    /// Rough Gold worth of the price (`VETERAN_GOLD` and the like).
    pub cost: i32,
}

impl Planner<'_> {
    /// Open, unscored cards that are paid with an order, with the viewer's progress.
    fn open_paid_cards(&self) -> Vec<(&ObjectiveProgress, &ObjectiveView, &Price)> {
        let v = self.view();
        v.objective_progress
            .iter()
            .filter(|p| p.entered && !p.era_scored)
            .filter_map(|p| {
                let card = v
                    .eras
                    .iter()
                    .find(|e| e.era == p.era)?
                    .objectives
                    .iter()
                    .find(|o| o.slot == p.slot)?;
                let price = card.price.as_ref()?;
                (!matches!(price, Price::Captures { .. })).then_some((p, card, price))
            })
            .collect()
    }

    /// Living empires outside our team.
    fn rival_empires(&self) -> impl Iterator<Item = PlayerId> + '_ {
        let v = self.view();
        v.players
            .iter()
            .filter(move |p| p.alive && !p.id.is_barbarian() && p.team != v.team)
            .map(|p| p.id)
    }

    /// A rival that can reach us: the opponent assessment knows a land route of at most
    /// `NEIGHBOUR_REACH` steps from our cities to one of its (counted as if at war, so closed
    /// borders at peace do not hide it), or an army of its stands that near one of our cities.
    /// Before any assessment exists, a known city of its that near counts.
    fn age_neighbour(&self, rival: PlayerId) -> bool {
        let v = self.view();
        let near = |h: legatum_core::Hex| {
            self.ctx
                .own_cities
                .iter()
                .any(|c| c.pos.distance(h) <= NEIGHBOUR_REACH)
        };
        let by_land = match self.opponents.and_then(|o| o.rivals.get(&rival)) {
            Some(known) => known.nearest_distance.is_some_and(|d| d <= NEIGHBOUR_REACH),
            None => v.cities.iter().any(|e| e.owner == rival && near(e.pos)),
        };
        by_land
            || v.units
                .iter()
                .any(|u| u.owner == rival && u.military && near(u.pos))
    }

    /// At war with an empire that can reach us.
    fn war_with_neighbour(&self) -> bool {
        let v = self.view();
        self.rival_empires()
            .any(|p| v.at_war(v.me, p) && self.age_neighbour(p))
    }

    /// An enemy army (not barbarians, who never assault cities) stands near one of our cities.
    fn city_threatened(&self) -> bool {
        self.ctx
            .threat
            .iter()
            .zip(&self.ctx.barbarian_threat)
            .any(|(all, barbarian)| all > barbarian)
    }

    /// A rival at peace has an army gathered next to one of our cities.
    fn neighbour_massing(&self) -> bool {
        let v = self.view();
        self.rival_empires().any(|p| {
            !v.allied(v.me, p)
                && self.ctx.own_cities.iter().any(|c| {
                    self.ctx
                        .peace_armies
                        .iter()
                        .filter(|u| u.owner == p && c.pos.distance(u.pos) <= MASSING_REACH)
                        .count()
                        >= MASSING_UNITS
                })
        })
    }

    /// Nothing can use a public weakness against us this turn: no war with a neighbour, no
    /// enemy army at a city, no neighbour massing at the border.
    fn age_card_peace(&self) -> bool {
        !self.war_with_neighbour() && !self.city_threatened() && !self.neighbour_massing()
    }

    /// The plan fights a war (ours to start or already running): the army and its supply are
    /// about to be needed.
    fn war_planned(&self) -> bool {
        self.routed_plan()
            .is_some_and(|p| p.kind.war_target().is_some())
    }

    /// The largest public army among the rivals that can reach us.
    fn strongest_neighbour_army(&self) -> i32 {
        let v = self.view();
        self.rival_empires()
            .filter(|p| self.age_neighbour(*p))
            .filter_map(|p| v.players.iter().find(|x| x.id == p))
            .map(|p| p.army)
            .max()
            .unwrap_or(0)
    }

    /// The veterans a Triumph would retire, least needed first: units in the field before
    /// city garrisons, garrisons of threatened cities last, then the weakest.
    fn spare_veterans(&self, candidates: &[UnitId]) -> Vec<UnitId> {
        let mut units: Vec<(u8, i32, UnitId)> = self
            .ctx
            .own_units
            .iter()
            .filter(|u| candidates.contains(&u.id))
            .map(|u| {
                let city = self.ctx.own_cities.iter().position(|c| c.pos == u.pos);
                let need = match city {
                    Some(ci) if self.ctx.threat[ci] > self.ctx.barbarian_threat[ci] => 2,
                    Some(_) => 1,
                    None => 0,
                };
                (need, crate::supply::power(u), u.id)
            })
            .collect();
        units.sort();
        units.into_iter().map(|(_, _, id)| id).collect()
    }

    /// Whether the public army left after retiring `units` still holds `triumph_army_margin`
    /// percent of the strongest neighbour's.
    fn army_spares(&self, units: &[UnitId]) -> bool {
        let margin = self.decisions.triumph_army_margin;
        let rival = self.strongest_neighbour_army();
        if margin == 0 || rival == 0 {
            return true;
        }
        let v = self.view();
        let power = |keep: &dyn Fn(UnitId) -> bool| -> i64 {
            self.ctx
                .own_units
                .iter()
                .filter(|u| u.military && keep(u.id))
                .map(|u| i64::from(crate::supply::power(u)))
                .sum()
        };
        let all = power(&|_| true).max(1);
        let left = power(&|id| !units.contains(&id));
        let mine = i64::from(
            v.players
                .iter()
                .find(|p| p.id == v.me)
                .map_or(0, |p| p.army),
        );
        mine * left / all * 100 >= i64::from(rival) * i64::from(margin)
    }

    /// Whether the next Age is near: the newest Age has run `age_card_patience` turns, or we
    /// lead on eras and are within two technologies of opening the next one ourselves.
    fn next_age_near(&self) -> bool {
        let v = self.view();
        let begun = v
            .objective_progress
            .iter()
            .filter_map(|p| p.entered_turn)
            .max()
            .unwrap_or(0);
        if v.turn.saturating_sub(begun) >= self.decisions.age_card_patience as u32 {
            return true;
        }
        let era = |id: PlayerId| v.players.iter().find(|p| p.id == id).map_or(0, |p| p.era);
        self.rival_empires().all(|p| era(p) <= era(v.me))
            && v.research.era_total > 0
            && v.research.era_known + 2 >= v.research.era_total
    }

    /// One card's payment if its rule lets it be paid now, safe or not (`wins` overrides
    /// safety); `None` when the order would be refused or the rule says wait.
    fn card_payment(
        &self,
        p: &ObjectiveProgress,
        card: &ObjectiveView,
        price: &Price,
        wins: bool,
    ) -> Option<AgePayment> {
        let v = self.view();
        let ready = p.ready == Some(true) && p.blocker.is_none();
        let peace = self.age_card_peace();
        let mut pay = AgePayment {
            era: p.era,
            units: Vec::new(),
            gold: 0,
            wins,
            cost: 0,
        };
        match (card.objective, price) {
            (Objective::Tribute, Price::Gold { amount }) => {
                let amount = *amount as i32;
                // The whole treasury (`view.economy.gold`) is what core checks; `gold_left`
                // is what this turn has not already promised elsewhere.
                let have = self.gold_left.min(v.economy.gold);
                let spare =
                    !self.city_threatened() && have - amount >= self.ordinary_gold_reserve();
                (ready && have >= amount && (wins || spare)).then(|| {
                    pay.gold = amount;
                    pay.cost = amount;
                    pay
                })
            }
            (Objective::Treatise, Price::Science { amount }) => {
                let left = (*amount as i32 - p.current as i32).max(0);
                // Banked Science pays it at once: research loses nothing it had not saved.
                if left == 0 {
                    pay.cost = *amount as i32;
                    return ready.then_some(pay);
                }
                // Research waits until it is paid, so it never starts on the winning turn's
                // account (it would not score now) nor while research answers a war.
                let income = v.economy.science_per_turn.total;
                let turns = if income > 0 {
                    (left + income - 1) / income
                } else {
                    i32::MAX
                };
                let fast_treatise = matches!(
                    self.faction,
                    legatum_core::Faction::Athens | legatum_core::Faction::India
                ) && self.difficulty == legatum_core::AiDifficulty::Hard
                    && !self.city_threatened()
                    && turns <= 2;
                (ready && turns <= self.decisions.treatise_max_turns && (peace || fast_treatise))
                    .then(|| {
                        pay.cost = *amount as i32;
                        pay
                    })
            }
            (Objective::Triumph, Price::Veterans { units, .. }) => {
                let need = usize::from(*units);
                let spare = self.spare_veterans(&p.veterans);
                if !ready || spare.len() < need {
                    return None;
                }
                pay.units = spare[..need].to_vec();
                pay.cost = need as i32 * VETERAN_GOLD;
                (wins || (peace && !self.war_planned() && self.army_spares(&pay.units)))
                    .then_some(pay)
            }
            (Objective::Levy, Price::Supply { .. }) => {
                pay.cost = p.units_hit as i32 * UNSUPPLIED_UNIT_GOLD;
                (ready && (wins || (peace && !self.war_planned()))).then_some(pay)
            }
            (Objective::Emigration, Price::People { .. }) => {
                let people: i32 = p.cities.iter().map(|(_, people)| *people).sum();
                pay.cost = people * PERSON_GOLD;
                let total_pop: i32 = self.ctx.own_cities.iter().map(|c| c.population).sum();
                // Hard India's +1 Food/city and +7%/neighbor Food network produces abundant
                // population: pay Emigration when unthreatened and the loss is a small share.
                let india_pop_surplus = self.faction == legatum_core::Faction::India
                    && self.difficulty == legatum_core::AiDifficulty::Hard
                    && !self.city_threatened()
                    && total_pop >= 45
                    && people * 5 <= total_pop;
                (ready && (wins || (peace && self.next_age_near()) || india_pop_surplus))
                    .then_some(pay)
            }
            _ => None,
        }
    }

    /// The card to pay this turn: one whose VP reaches the team's target first, then the
    /// cheapest that is ready and safe, the older Age on a tie.
    pub(crate) fn age_payment(&self) -> Option<AgePayment> {
        if self.decisions.objective_seek == 0 {
            return None;
        }
        let v = self.view();
        let open_end = self.decisions.goal_open_end > 0;
        let time_to_hold = crate::goal_actions::hold_fits_limit(v, open_end);
        let broadcast_vp = if self.faction == legatum_core::Faction::Athens
            && self.difficulty == legatum_core::AiDifficulty::Hard
            && time_to_hold
            && v.actions
                .broadcast
                .as_ref()
                .is_some_and(|b| b.blocker.is_none())
        {
            legatum_core::goals::spec(legatum_core::Faction::Athens).vp
        } else {
            0
        };
        let short = v
            .standings
            .iter()
            .find(|s| s.team == v.team)
            .map(|s| s.target.saturating_sub(s.vp).saturating_sub(broadcast_vp));
        self.open_paid_cards()
            .into_iter()
            .filter_map(|(p, card, price)| {
                let wins = short.is_some_and(|short| short > 0 && card.vp >= short)
                    // A Treatise scores this turn only when banked Science covers it.
                    && !matches!(price, Price::Science { amount } if p.current < *amount);
                self.card_payment(p, card, price, wins)
            })
            .min_by_key(|pay| (!pay.wins, pay.cost, pay.era))
    }

    /// Gold to keep for an open Tribute card that net income pays for within
    /// `tribute_save_turns`: the price on top of the ordinary reserve. Like every saving in
    /// `gold_reserve` it holds back routine spending only; emergency defence buys spend it.
    fn tribute_savings(&self) -> i32 {
        let turns = self.decisions.tribute_save_turns;
        if turns == 0 {
            return 0;
        }
        let income = self.planned_net_gold(0);
        let keep = self.ordinary_gold_reserve();
        self.open_paid_cards()
            .into_iter()
            .filter_map(|(_, _, price)| match price {
                Price::Gold { amount } => Some(*amount as i32 + keep),
                _ => None,
            })
            .filter(|goal| {
                *goal <= self.gold_left || (income > 0 && goal - self.gold_left <= income * turns)
            })
            .min()
            .unwrap_or(0)
    }

    /// Pay one Age card, or hold Gold toward a Tribute within reach.
    pub(crate) fn plan_age_cards(&mut self) {
        self.age_card_savings = 0;
        if self.decisions.objective_seek == 0 {
            return;
        }
        match self.age_payment() {
            Some(pay) => {
                self.gold_left -= pay.gold;
                self.orders.push(Order::Action {
                    action: Action::PayAgeCard {
                        era: pay.era,
                        units: pay.units,
                    },
                });
            }
            None => self.age_card_savings = self.tribute_savings(),
        }
    }

    /// A unit retiring in this turn's Triumph takes no other order.
    pub(crate) fn release_retiring_units(&mut self) {
        let retiring: Vec<UnitId> = self
            .orders
            .iter()
            .filter_map(|o| match o {
                Order::Action {
                    action: Action::PayAgeCard { units, .. },
                } => Some(units.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        if retiring.is_empty() {
            return;
        }
        self.orders.retain(|o| {
            legatum_core::rules::units::order_unit(o).is_none_or(|u| !retiring.contains(&u))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Brain;
    use crate::fixture::{
        ENEMY, ME, ViewBuilder, age_card, assert_valid, off, planner, set_armies,
    };
    use legatum_core::view::TeamStanding;
    use legatum_core::{AiDifficulty, CityId, PlayerView, UnitKind};

    /// Our walled capital and a rival city eight hexes away: a neighbour, at peace.
    fn neighbours() -> ViewBuilder {
        ViewBuilder::new(30, 16)
            .city(1, ME, off(4, 8), 6)
            .walled(1)
            .city(2, ENEMY, off(12, 8), 5)
    }

    fn at_peace(mut v: PlayerView) -> PlayerView {
        v.diplomacy.legacy = false;
        v
    }

    fn standing(v: &mut PlayerView, vp: u32) {
        v.standings = vec![TeamStanding {
            team: v.team,
            members: vec![ME],
            vp,
            target: 10,
            victory_hold: None,
        }]
        .into();
    }

    fn pay_order(orders: &[Order]) -> Option<(u8, Vec<UnitId>)> {
        orders.iter().find_map(|o| match o {
            Order::Action {
                action: Action::PayAgeCard { era, units },
            } => Some((*era, units.clone())),
            _ => None,
        })
    }

    /// A Levy that would leave two units unsupplied.
    fn levy(v: &mut PlayerView) {
        age_card(v, 2, Objective::Levy, 2, 2);
        v.objective_progress[0].units_hit = 2;
    }

    #[test]
    fn a_levy_is_refused_at_war_with_a_neighbour_and_paid_at_peace() {
        let mut war = neighbours().build();
        levy(&mut war);
        assert!(war.at_war(ME, ENEMY));
        assert_eq!(planner(&war, 7).age_payment(), None);

        let mut peace = at_peace(neighbours().build());
        levy(&mut peace);
        let pay = planner(&peace, 7)
            .age_payment()
            .expect("a safe card is paid");
        assert_eq!((pay.era, pay.wins), (2, false));
    }

    #[test]
    fn a_card_whose_vp_reaches_the_target_is_paid_even_at_war() {
        let mut v = neighbours().build();
        levy(&mut v);
        standing(&mut v, 8);
        assert_eq!(
            planner(&v, 7).age_payment(),
            None,
            "8 + 1 VP is short of 10"
        );
        standing(&mut v, 9);
        let pay = planner(&v, 7).age_payment().expect("the winning card");
        assert!(pay.wins);
        let mut p = planner(&v, 7);
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), Some((pay.era, Vec::new())));
        assert_valid(&v, &p.orders);
    }

    #[test]
    fn a_massing_neighbour_or_an_enemy_at_a_city_blocks_the_exposing_cards() {
        let mut massing = at_peace(
            neighbours()
                .unit(50, ENEMY, UnitKind::Spearman, off(7, 8))
                .unit(51, ENEMY, UnitKind::Spearman, off(8, 8))
                .build(),
        );
        levy(&mut massing);
        let p = planner(&massing, 7);
        assert!(p.neighbour_massing() && !p.city_threatened());
        assert_eq!(p.age_payment(), None);

        let mut siege = neighbours()
            .unit(50, ENEMY, UnitKind::Spearman, off(5, 8))
            .build();
        levy(&mut siege);
        assert!(planner(&siege, 7).city_threatened());
        assert_eq!(planner(&siege, 7).age_payment(), None);
    }

    #[test]
    fn a_tribute_is_paid_from_spare_gold_and_saved_for_when_income_reaches_it() {
        // 320 Gold in the Classical Age.
        let tribute = |gold: i32| {
            let mut v = at_peace(neighbours().gold(gold).build());
            age_card(&mut v, 2, Objective::Tribute, gold.max(0) as u32, 320);
            v
        };
        // The fixture's ordinary reserve is 100 Gold: 400 would leave 80, 500 leaves 180.
        let tight = tribute(400);
        let mut p = planner(&tight, 7);
        p.plan_age_cards();
        assert_eq!(
            pay_order(&p.orders),
            None,
            "the reserve is not spent on a card"
        );
        let rich = tribute(500);
        let mut p = planner(&rich, 7);
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), Some((2, Vec::new())));
        assert_eq!((p.gold_left, p.age_card_savings), (180, 0));
        assert_valid(&rich, &p.orders);

        // 100 Gold and +5 a turn is 44 turns away: out of reach, nothing is held.
        let poor = tribute(100);
        let mut p = planner(&poor, 7);
        p.plan_age_cards();
        assert_eq!((pay_order(&p.orders), p.age_card_savings), (None, 0));

        // 360 Gold and +5 a turn has the price and the reserve (420) in 12 turns: routine
        // spending keeps them.
        let near = tribute(360);
        let mut p = planner(&near, 7);
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), None);
        assert_eq!(p.age_card_savings, 320 + p.ordinary_gold_reserve());
        assert!(p.gold_reserve() >= 320);
        p.decisions.tribute_save_turns = 0;
        p.plan_age_cards();
        assert_eq!(p.age_card_savings, 0);

        // An enemy army at the capital: the Tribute waits, however full the treasury.
        let mut pressed = neighbours()
            .gold(900)
            .unit(50, ENEMY, UnitKind::Spearman, off(5, 8))
            .build();
        age_card(&mut pressed, 2, Objective::Tribute, 900, 320);
        let mut p = planner(&pressed, 7);
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), None);
    }

    #[test]
    fn a_treatise_starts_only_when_science_income_pays_it_in_time() {
        let treatise = |income: i32, banked: u32| {
            let mut v = at_peace(neighbours().build());
            v.economy.science_per_turn.total = income;
            // 130 Science in the Classical Age.
            age_card(&mut v, 2, Objective::Treatise, banked, 130);
            // A Treatise is ready until one is being paid, whatever is banked.
            v.objective_progress[0].ready = Some(true);
            v.objective_progress[0].blocker = None;
            v
        };
        // 130 Science at 3 a turn is 44 turns of no research.
        assert_eq!(planner(&treatise(3, 0), 7).age_payment(), None);
        // At 7 a turn it is 19 turns, inside the gene's 20.
        assert!(planner(&treatise(7, 0), 7).age_payment().is_some());
        let slow = treatise(7, 0);
        let mut p = planner(&slow, 7);
        p.decisions.treatise_max_turns = 18;
        assert_eq!(p.age_payment(), None);
        // Banked Science pays it at once, at any income.
        assert!(planner(&treatise(0, 130), 7).age_payment().is_some());
        // Never while at war with a neighbour: research is what answers it.
        let mut war = treatise(7, 0);
        war.diplomacy.legacy = true;
        assert_eq!(planner(&war, 7).age_payment(), None);
    }

    /// Three veterans: a Pikeman garrisoning the capital and, in the field, a Pikeman and
    /// a weaker Spearman.
    fn triumph() -> PlayerView {
        let mut v = at_peace(
            neighbours()
                .unit(10, ME, UnitKind::Pikeman, off(4, 8))
                .unit(11, ME, UnitKind::Pikeman, off(5, 9))
                .unit(12, ME, UnitKind::Spearman, off(3, 9))
                .unit(13, ME, UnitKind::Pikeman, off(3, 7))
                .build(),
        );
        age_card(&mut v, 2, Objective::Triumph, 3, 1);
        v.objective_progress[0].veterans = vec![UnitId(10), UnitId(11), UnitId(12)];
        set_armies(&mut v, &[(ME, 400), (ENEMY, 200)]);
        v
    }

    #[test]
    fn a_triumph_retires_the_veterans_least_needed() {
        let v = triumph();
        let p = planner(&v, 7);
        assert_eq!(
            p.spare_veterans(&v.objective_progress[0].veterans),
            vec![UnitId(12), UnitId(11), UnitId(10)],
            "field units before the garrison, the weakest first"
        );
        let pay = p.age_payment().expect("a spare veteran retires");
        assert_eq!(pay.units, vec![UnitId(12)]);
    }

    #[test]
    fn a_triumph_waits_while_a_neighbour_would_outmatch_the_army_left() {
        let mut v = triumph();
        set_armies(&mut v, &[(ME, 400), (ENEMY, 320)]);
        // The Spearman is under a quarter of the army: 300+ of 400 is left, short of 120% of 320.
        assert_eq!(planner(&v, 7).age_payment(), None);
        let mut p = planner(&v, 7);
        p.decisions.triumph_army_margin = 0;
        assert!(p.age_payment().is_some());
    }

    #[test]
    fn a_retiring_veteran_takes_no_other_order() {
        let v = triumph();
        let mut p = planner(&v, 7);
        p.plan_age_cards();
        p.orders.push(Order::SkipUnit { unit: UnitId(12) });
        p.orders.push(Order::SkipUnit { unit: UnitId(11) });
        p.release_retiring_units();
        assert_eq!(pay_order(&p.orders), Some((2, vec![UnitId(12)])));
        assert!(!p.orders.contains(&Order::SkipUnit { unit: UnitId(12) }));
        assert!(p.orders.contains(&Order::SkipUnit { unit: UnitId(11) }));
    }

    #[test]
    fn emigration_waits_for_the_age_to_run_on() {
        let mut v = at_peace(neighbours().build());
        age_card(&mut v, 2, Objective::Emigration, 1, 1);
        v.objective_progress[0].cities = vec![(CityId(1), 3)];
        v.objective_progress[0].entered_turn = Some(15);
        assert_eq!(v.turn, 20);
        assert_eq!(
            planner(&v, 7).age_payment(),
            None,
            "five turns into the Age"
        );
        v.turn = 27;
        assert!(planner(&v, 7).age_payment().is_some(), "twelve turns in");
    }

    #[test]
    fn a_card_that_cannot_be_paid_is_never_ordered() {
        let cards = [
            Objective::Tribute,
            Objective::Treatise,
            Objective::Triumph,
            Objective::Levy,
            Objective::Emigration,
            Objective::Breach,
            Objective::HumbleTheMighty,
        ];
        for (i, card) in cards.into_iter().enumerate() {
            // Not ready, with a blocker, one VP from the target: winning is no excuse.
            let mut blocked = at_peace(neighbours().gold(5000).build());
            age_card(&mut blocked, 2 + i as u8, card, 0, 1);
            blocked.objective_progress[0].blocker = Some("not yet".into());
            blocked.objective_progress[0].ready = Some(false);
            standing(&mut blocked, 9);
            assert_eq!(planner(&blocked, 7).age_payment(), None, "{card:?}");
            // The whole brain, at every difficulty, with the card ready.
            let mut ready = at_peace(neighbours().gold(5000).build());
            age_card(&mut ready, 2 + i as u8, card, 1, 1);
            ready.turn = 60;
            standing(&mut ready, 9);
            for difficulty in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
                let orders = crate::fixture::brain(&ready, 7, difficulty).orders(&ready);
                assert_valid(&ready, &orders);
                if card.family() == legatum_core::objectives::Family::Fight {
                    assert_eq!(pay_order(&orders), None, "{card:?} is never paid");
                }
            }
        }
    }

    #[test]
    fn with_objective_seek_zero_nothing_is_paid_or_saved() {
        let mut v = at_peace(neighbours().gold(400).build());
        age_card(&mut v, 2, Objective::Tribute, 400, 320);
        let mut p = planner(&v, 7);
        p.decisions.objective_seek = 0;
        p.plan_age_cards();
        assert_eq!((pay_order(&p.orders), p.age_card_savings), (None, 0));
    }

    /// The whole path against the real engine: Hard pays a Tribute it can afford, core accepts
    /// the order and the Age scores.
    #[test]
    fn the_engine_accepts_the_tribute_hard_pays() {
        use legatum_core::state::GameSetup;
        use legatum_core::{Event, PlayerId, TeamId, TechId, new_game, player_view, resolve_turn};
        use std::collections::BTreeMap;
        let setup = (1u64..500)
            .map(|seed| {
                let mut setup = GameSetup::all_ai(seed);
                setup.width = 14;
                setup.height = 10;
                setup.players.truncate(2);
                setup.players[0].team = TeamId(0);
                setup.players[1].team = TeamId(1);
                setup
            })
            .find(|setup| legatum_core::objectives::card_of(setup, 2) == Some(Objective::Tribute))
            .expect("a seed whose Classical card is the Tribute");
        let me = PlayerId(0);
        let mut state = new_game(&setup);
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech) < 1 {
                state.player_mut(me).techs.insert(tech);
            }
        }
        // One turn for the Classical Age to begin, then a full treasury.
        let (mut state, _) = resolve_turn(&state, &BTreeMap::new());
        state.player_mut(me).gold = 2000;
        let view = player_view(&state, me);
        let faction = state.player(me).faction;
        let mut brain =
            crate::ScriptedBrain::with_difficulty(faction, setup.seed, me, AiDifficulty::Hard);
        let orders = brain.orders(&view);
        assert_eq!(pay_order(&orders), Some((2, Vec::new())), "{orders:?}");
        let refused = legatum_core::rules::validate_orders(&state, me, &orders);
        assert!(refused.is_empty(), "{refused:?}");
        let (after, events) = resolve_turn(&state, &BTreeMap::from([(me, orders)]));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::EraObjectiveScored { player, era: 2, .. } if *player == me
        )));
        assert!(after.player(me).eras[&2].scored.is_some());
    }

    #[test]
    fn hard_athens_coordinates_age_card_and_broadcast_to_start_hold_together() {
        use legatum_core::Faction;
        use legatum_core::rules::actions::BroadcastView;

        // Early turn (T60, well below the 85% late-game Broadcast window), at war with a
        // neighbour, at 7/10 VP with a ready 1-VP Levy and ready 2-VP Broadcast.
        let mut v = neighbours().faction(Faction::Athens).build();
        v.turn = 60;
        v.turn_limit = None;
        levy(&mut v);
        standing(&mut v, 7);
        v.actions.broadcast = Some(BroadcastView {
            techs_each: 3,
            receivers: vec![ENEMY],
            blocker: None,
        });

        let has_broadcast = |orders: &[Order]| {
            orders.contains(&Order::Action {
                action: Action::Broadcast,
            })
        };

        // Normal Athens keeps the existing threshold: refuses both Levy and Broadcast.
        let mut normal_brain =
            crate::ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Normal);
        let normal_orders = normal_brain.orders(&v);
        assert_eq!(
            pay_order(&normal_orders),
            None,
            "Normal Athens must keep existing Age-card threshold"
        );
        assert!(
            !has_broadcast(&normal_orders),
            "Normal Athens must not Broadcast at 7/10 VP before the late window"
        );

        // Hard Athens orders BOTH PayAgeCard and Broadcast on the same turn (7 + 1 + 2 = 10 VP).
        let mut hard_brain =
            crate::ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Hard);
        let hard_orders = hard_brain.orders(&v);
        assert_eq!(
            pay_order(&hard_orders),
            Some((2, Vec::new())),
            "Hard Athens pays the Levy that brings it within Broadcast range of target"
        );
        assert!(
            has_broadcast(&hard_orders),
            "Hard Athens fires Broadcast on the same turn so the projected 10 VP starts the hold"
        );
        assert_valid(&v, &hard_orders);

        // Boundary turn: a payment on T50 counts T50 as hold turn 1 and completes the 10-turn
        // hold on T59 before the turn-limit fallback (50/59 = 84.7% < 85% late window).
        let mut boundary = v.clone();
        boundary.turn = 50;
        boundary.turn_limit = Some(59);
        let mut boundary_brain =
            crate::ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Hard);
        let boundary_orders = boundary_brain.orders(&boundary);
        assert_eq!(
            pay_order(&boundary_orders),
            Some((2, Vec::new())),
            "Hard Athens pays the Levy on the last turn whose 10-turn hold finishes by the limit"
        );
        assert!(
            has_broadcast(&boundary_orders),
            "Hard Athens fires Broadcast on the same inclusive boundary turn"
        );
        assert_valid(&boundary, &boundary_orders);

        // Genuinely expired hold window: T45 with limit 53 only has 9 turn ends (45..=53),
        // and 45/53 = 84.9% < 85% late window, so Hard Athens must defer both.
        let mut expired = v.clone();
        expired.turn = 45;
        expired.turn_limit = Some(53);
        let mut expired_brain =
            crate::ScriptedBrain::with_difficulty(Faction::Athens, 7, ME, AiDifficulty::Hard);
        let expired_orders = expired_brain.orders(&expired);
        assert_eq!(
            pay_order(&expired_orders),
            None,
            "Hard Athens must not pay an exposing Age card when the hold window cannot finish"
        );
        assert!(
            !has_broadcast(&expired_orders),
            "Hard Athens must not Broadcast when neither hold nor late-game window applies"
        );
    }

    #[test]
    fn hard_athens_pays_two_turn_treatise_at_war_when_unthreatened_only() {
        use legatum_core::Faction;

        let mut v = neighbours().faction(Faction::Athens).build();
        v.economy.science_per_turn.total = 100;
        age_card(&mut v, 2, Objective::Treatise, 0, 200);
        v.objective_progress[0].ready = Some(true);
        v.objective_progress[0].blocker = None;
        standing(&mut v, 4);

        let mut normal = planner(&v, 7);
        normal.difficulty = AiDifficulty::Normal;
        normal.plan_age_cards();
        assert_eq!(
            pay_order(&normal.orders),
            None,
            "Normal Athens waits for peace to start a Treatise"
        );

        let mut hard = planner(&v, 7);
        hard.difficulty = AiDifficulty::Hard;
        hard.plan_age_cards();
        assert_eq!(
            pay_order(&hard.orders),
            Some((2, Vec::new())),
            "Unthreatened Hard Athens starts a 2-turn Treatise even while at war"
        );

        // Explicit treatise_max_turns limits must still be honored (0 = banked only, 1 < 2 turns).
        for limit in [0, 1] {
            let mut capped = planner(&v, 7);
            capped.difficulty = AiDifficulty::Hard;
            capped.decisions.treatise_max_turns = limit;
            capped.plan_age_cards();
            assert_eq!(
                pay_order(&capped.orders),
                None,
                "Hard Athens must respect explicit treatise_max_turns = {limit}"
            );
        }

        // With an enemy military unit threatening our city, Hard Athens must not start it.
        let mut threatened = neighbours()
            .faction(Faction::Athens)
            .unit(10, ENEMY, UnitKind::Spearman, off(5, 8))
            .build();
        threatened.economy.science_per_turn.total = 100;
        age_card(&mut threatened, 2, Objective::Treatise, 0, 200);
        threatened.objective_progress[0].ready = Some(true);
        threatened.objective_progress[0].blocker = None;
        standing(&mut threatened, 4);
        let mut hard_t = planner(&threatened, 7);
        hard_t.difficulty = AiDifficulty::Hard;
        hard_t.plan_age_cards();
        assert_eq!(
            pay_order(&hard_t.orders),
            None,
            "Threatened Hard Athens must still hold off on starting a Treatise"
        );
    }

    #[test]
    fn hard_india_pays_fast_treatise_and_surplus_emigration_when_unthreatened() {
        use legatum_core::Faction;

        let mut v = neighbours().faction(Faction::India).build();
        v.economy.science_per_turn.total = 100;
        age_card(&mut v, 2, Objective::Treatise, 0, 200);
        v.objective_progress[0].ready = Some(true);
        v.objective_progress[0].blocker = None;
        standing(&mut v, 4);

        let mut normal = planner(&v, 7);
        normal.difficulty = AiDifficulty::Normal;
        normal.plan_age_cards();
        assert_eq!(pay_order(&normal.orders), None);

        let mut hard = planner(&v, 7);
        hard.difficulty = AiDifficulty::Hard;
        hard.plan_age_cards();
        assert_eq!(pay_order(&hard.orders), Some((2, Vec::new())));

        // Emigration with abundant population (total_pop >= 45, loss <= 20% of total_pop).
        let mut em = neighbours()
            .faction(Faction::India)
            .city(2, ME, off(8, 8), 25)
            .build();
        em.cities[0].population = 25;
        age_card(&mut em, 2, Objective::Emigration, 0, 5);
        em.objective_progress[0].ready = Some(true);
        em.objective_progress[0].blocker = None;
        em.objective_progress[0].cities = vec![(legatum_core::CityId(1), 5)];
        standing(&mut em, 4);

        let mut normal_em = planner(&em, 7);
        normal_em.difficulty = AiDifficulty::Normal;
        normal_em.plan_age_cards();
        assert_eq!(
            pay_order(&normal_em.orders),
            None,
            "Normal India must wait for peace and age patience before Emigration"
        );

        let mut hard_em = planner(&em, 7);
        hard_em.difficulty = AiDifficulty::Hard;
        hard_em.plan_age_cards();
        assert_eq!(
            pay_order(&hard_em.orders),
            Some((2, Vec::new())),
            "Unthreatened Hard India with >=45 pop and <=20% loss pays Emigration"
        );
    }
}
