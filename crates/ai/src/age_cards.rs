//! Paying World Age cards (`Action::PayAgeCard`) from the fogged `PlayerView` alone.

use crate::scripted::Planner;
use legatum_core::objectives::{Objective, Price};
use legatum_core::orders::Action;
use legatum_core::view::{ObjectiveProgress, ObjectiveView};
use legatum_core::{Order, PlayerId, UnitId};

const NEIGHBOUR_REACH: i32 = crate::opponents::NEIGHBOR_RADIUS;
const MASSING_REACH: i32 = 6;
const MASSING_UNITS: usize = 2;
/// Rough Gold weights to rank ready cards against each other.
const VETERAN_GOLD: i32 = 400;
const UNSUPPLIED_UNIT_GOLD: i32 = 150;
const PERSON_GOLD: i32 = 120;
/// Max enemy threat (% of our military power) for `war_pay_ok`.
const WAR_PAY_THREAT_PERCENT: i64 = 25;
/// Hard-only: max turns for a winning multi-turn `Treatise` / `Food` Tribute to bypass `!safe`
/// via the bounded `near_win` urgency tier (ranked strictly below instant wins).
const NEAR_WIN_MAX_TURNS: i32 = 6;
/// Hard-only: max turns to save Gold for an unpaid winning Tribute in `closing_tribute_reserve`
/// (forwarded to `turn_gold_floor` for `win_plan` / `extend_air`). Kept bounded (`<= 6t`,
/// matching `NEAR_WIN_MAX_TURNS`) so we protect the final sprint to victory without starving
/// military/air upgrades for 10–15 turns.
const CLOSING_TRIBUTE_MAX_TURNS: i32 = 6;

/// The card the AI pays this turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgePayment {
    pub era: u8,
    pub units: Vec<UnitId>,
    pub gold: i32,
    pub vp: u32,
    /// Guaranteed to score on action resolution alone (instant card or already-banked Treatise).
    pub certain_win: bool,
    pub wins: bool,
    pub scores_this_turn: bool,
    pub closing: bool,
    pub near_win: bool,
    pub closing_rank: u8,
    pub closing_reserve_gold: i32,
    pub cost: i32,
}

/// Canonical conflict-free payment order within a multi-card closing sequence.
fn closing_rank(kind: Objective) -> u8 {
    match kind {
        Objective::Treatise => 0,
        Objective::Tribute => 1,
        Objective::Levy => 2,
        Objective::Emigration => 3,
        Objective::Triumph => 4,
        _ => 5,
    }
}

/// Per-card victory/closing context passed into `card_payment`.
#[derive(Clone, Copy)]
struct CardUrgency {
    certain_win: bool,
    wins: bool,
    scores_this_turn: bool,
    closing: bool,
    near_win: bool,
    closing_reserve_gold: i32,
    short: Option<u32>,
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

    /// Rival within `NEIGHBOUR_REACH` by land route or visible military.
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

    /// A visible hostile aircraft (at War with us) is based within strike range of an own city.
    fn city_air_threatened(&self) -> bool {
        let v = self.view();
        v.air_sightings.iter().any(|s| {
            !s.owner.is_barbarian()
                && v.at_war(v.me, s.owner)
                && v.cities
                    .iter()
                    .find(|c| c.id == s.city)
                    .is_some_and(|base| {
                        let range =
                            legatum_core::data::unit_stats_for(v.faction_of(s.owner), s.kind).range;
                        self.ctx
                            .own_cities
                            .iter()
                            .any(|own| own.pos.distance(base.pos) <= range)
                    })
        })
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

    /// True when no neighbour is at war, threatening a city, or massing at peace.
    fn age_card_peace(&self) -> bool {
        !self.war_with_neighbour() && !self.city_threatened() && !self.neighbour_massing()
    }

    /// Hard-only: public army beats strongest reachable neighbour by `age_card_war_margin`%.
    fn army_dominates(&self) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Hard {
            return false;
        }
        let margin = self.decisions.age_card_war_margin;
        if margin == 0 {
            return false;
        }
        let v = self.view();
        let mine = i64::from(
            v.players
                .iter()
                .find(|p| p.id == v.me)
                .map_or(0, |p| p.army),
        );
        if mine <= 0 {
            return false;
        }
        let rival = self.strongest_neighbour_army();
        rival == 0 || mine * 100 >= i64::from(rival) * i64::from(margin)
    }

    /// Safe enough for non-winning Age card payments: strict peace, or a dominant army with no
    /// city under siege threat.
    fn age_card_safe(&self) -> bool {
        self.age_card_peace() || (!self.city_threatened() && self.army_dominates())
    }

    /// Hard at war with a neighbour while local threat stays under `WAR_PAY_THREAT_PERCENT`%.
    fn war_pay_ok(&self, share: i32) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Hard
            || share <= 0
            || !self.war_with_neighbour()
            || self.neighbour_massing()
        {
            return false;
        }
        let threat: i64 = self
            .ctx
            .threat
            .iter()
            .zip(&self.ctx.barbarian_threat)
            .map(|(all, barbarian)| i64::from((all - barbarian).max(0)))
            .sum();
        threat * 100 <= self.military_power() * WAR_PAY_THREAT_PERCENT
    }

    /// Our military power (the planner's own unit power, not the public army number).
    fn military_power(&self) -> i64 {
        self.ctx
            .own_units
            .iter()
            .filter(|u| u.military)
            .map(|u| i64::from(crate::supply::power(u)))
            .sum()
    }

    /// Hard-only: final-era research is complete, so Treatise has no research opportunity cost.
    fn research_complete(&self) -> bool {
        if self.difficulty != legatum_core::AiDifficulty::Hard
            || self.decisions.age_card_war_margin == 0
        {
            return false;
        }
        let r = &self.view().research;
        r.era >= legatum_core::eras::LAST_ERA && r.era_total > 0 && r.era_known >= r.era_total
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
            .filter(|u| candidates.contains(&u.id) && !self.unit_protected_by_allocation(u.id))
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

    /// Multi-card closing sequence of distinct ready open Age cards reaching `short` VP.
    fn closing_plan(
        &self,
        open: &[(&ObjectiveProgress, &ObjectiveView, &Price)],
        short: u32,
    ) -> Vec<u8> {
        if self.difficulty != legatum_core::AiDifficulty::Hard {
            return Vec::new();
        }
        let window = self.decisions.age_card_close_turns.max(1) as usize;
        if short == 0 || window <= 1 {
            return Vec::new();
        }
        let v = self.view();
        let have_gold = self.gold_left.min(v.economy.gold);
        let next_turn_deficit = (-self.planned_net_gold(0)).max(0);

        struct Candidate {
            era: u8,
            kind: Objective,
            vp: u32,
            cost: i32,
            gold_need: i32,
        }

        let mut candidates: Vec<Candidate> = Vec::new();
        for &(p, card, price) in open {
            if p.ready != Some(true) || p.blocker.is_some() {
                continue;
            }
            let (cost, gold_need) = match (card.objective, price) {
                (Objective::Tribute, Price::Gold { amount }) => {
                    let amount = *amount as i32;
                    if have_gold < amount {
                        continue;
                    }
                    (amount, amount)
                }
                (Objective::Treatise, Price::Science { amount }) => {
                    let same_turn = if !self.city_threatened() {
                        p.current
                            .saturating_add(v.economy.science_per_turn.total.max(0) as u32)
                    } else {
                        p.current
                    };
                    if same_turn < *amount {
                        continue;
                    }
                    (*amount as i32, 0)
                }
                (Objective::Triumph, Price::Veterans { units, .. }) => {
                    let need = usize::from(*units);
                    if self.spare_veterans(&p.veterans).len() < need {
                        continue;
                    }
                    (need as i32 * VETERAN_GOLD, 0)
                }
                (Objective::Levy, Price::Supply { .. }) => {
                    (p.units_hit as i32 * UNSUPPLIED_UNIT_GOLD, 0)
                }
                (Objective::Emigration, Price::People { .. }) => (
                    p.cities.iter().map(|(_, people)| *people).sum::<i32>() * PERSON_GOLD,
                    0,
                ),
                _ => continue,
            };
            candidates.push(Candidate {
                era: p.era,
                kind: card.objective,
                vp: card.vp,
                cost,
                gold_need,
            });
        }

        candidates.sort_by_key(|c| (std::cmp::Reverse(c.vp), c.cost, c.era));

        // When a banked Treatise is included, it pays on turn 1 before Tribute (turn 2), so a
        // downstream Tribute must still be covered after turn 1's predictable net Gold deficit.
        let select = |allow_treatise: bool| -> Option<Vec<u8>> {
            let mut eras = Vec::new();
            let mut used_kinds: Vec<Objective> = Vec::new();
            let mut vp_sum = 0u32;
            for c in &candidates {
                if eras.len() >= window {
                    break;
                }
                if !allow_treatise && c.kind == Objective::Treatise {
                    continue;
                }
                if allow_treatise
                    && c.kind == Objective::Tribute
                    && have_gold < c.gold_need + next_turn_deficit
                {
                    continue;
                }
                if used_kinds.contains(&c.kind) {
                    continue;
                }
                used_kinds.push(c.kind);
                eras.push(c.era);
                vp_sum += c.vp;
                if vp_sum >= short {
                    return Some(eras);
                }
            }
            None
        };

        select(true).or_else(|| select(false)).unwrap_or_default()
    }

    /// One card's payment if its rule lets it be paid now, safe or not (`wins` or `closing`
    /// overrides safety); `None` when the order would be refused or the rule says wait.
    fn card_payment(
        &self,
        p: &ObjectiveProgress,
        card: &ObjectiveView,
        price: &Price,
        urgency: CardUrgency,
    ) -> Option<AgePayment> {
        let v = self.view();
        let ready = p.ready == Some(true) && p.blocker.is_none();
        let peace = self.age_card_peace();
        let safe = self.age_card_safe();
        let urgent = urgency.wins || urgency.closing;
        let mut pay = AgePayment {
            era: p.era,
            units: Vec::new(),
            gold: 0,
            vp: card.vp,
            certain_win: urgency.certain_win,
            wins: urgency.wins,
            scores_this_turn: urgency.scores_this_turn,
            closing: urgency.closing,
            near_win: urgency.near_win,
            closing_rank: closing_rank(card.objective),
            closing_reserve_gold: if card.objective == Objective::Tribute {
                0
            } else {
                urgency.closing_reserve_gold
            },
            cost: 0,
        };
        match (card.objective, price) {
            (Objective::Tribute, Price::Gold { amount }) => {
                let amount = *amount as i32;
                // The whole treasury (`view.economy.gold`) is what core checks; `gold_left`
                // is what this turn has not already promised elsewhere.
                let have = self.gold_left.min(v.economy.gold);
                let reserve = self.ordinary_gold_reserve();
                let spare = (!self.city_threatened() && have - amount >= reserve)
                    || (self.army_dominates() && have - amount >= reserve * 2);
                (ready && have >= amount && (urgent || spare)).then(|| {
                    pay.gold = amount;
                    pay.cost = amount;
                    pay
                })
            }
            (Objective::Tribute, Price::Food { amount }) => {
                // The Inca pay a Tribute in Food: their cities' surplus goes to it and they do
                // not grow until it is paid, so it starts only when the surplus pays it soon.
                let income = self.food_tribute_income();
                let turns = if income > 0 {
                    (*amount as i32 + income - 1) / income
                } else {
                    i32::MAX
                };
                let urgent_same_turn = urgency.wins && income > 0 && turns <= 1;
                let near_win_ok = urgency.near_win
                    && turns <= self.decisions.treatise_max_turns.min(NEAR_WIN_MAX_TURNS);
                let fast =
                    self.difficulty == legatum_core::AiDifficulty::Hard && !self.city_threatened();
                (ready
                    && (urgent_same_turn
                        || near_win_ok
                        || (turns <= self.decisions.treatise_max_turns && (safe || fast))))
                    .then(|| {
                        pay.cost = *amount as i32;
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
                // Research pauses until paid, so skip unless safe or all techs are known.
                let income = v.economy.science_per_turn.total;
                let turns = if income > 0 {
                    (left + income - 1) / income
                } else {
                    i32::MAX
                };
                let urgent_same_turn =
                    (urgency.wins || urgency.closing) && income > 0 && turns <= 1;
                let near_win_ok = urgency.near_win
                    && turns <= self.decisions.treatise_max_turns.min(NEAR_WIN_MAX_TURNS);
                let fast_treatise = self.difficulty == legatum_core::AiDifficulty::Hard
                    && matches!(
                        self.faction,
                        legatum_core::Faction::Athens | legatum_core::Faction::Inca
                    )
                    && !self.city_threatened()
                    && turns <= 2;
                let free_research = self.research_complete() && income > 0;
                (ready
                    && (urgent_same_turn
                        || near_win_ok
                        || free_research
                        || (turns <= self.decisions.treatise_max_turns && (safe || fast_treatise))))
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
                let ok_peace = peace && !self.war_planned();
                let ok_dominant =
                    !self.war_with_neighbour() && !self.city_threatened() && self.army_dominates();
                let share = self.decisions.age_card_war_share;
                let retired: i64 = self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| pay.units.contains(&u.id))
                    .map(|u| i64::from(crate::supply::power(u)))
                    .sum();
                let ok_war = self.war_pay_ok(share)
                    && retired * 100 <= self.military_power() * i64::from(share);
                (urgent || ok_war || ((ok_peace || ok_dominant) && self.army_spares(&pay.units)))
                    .then_some(pay)
            }
            (Objective::Levy, Price::Supply { .. }) => {
                pay.cost = p.units_hit as i32 * UNSUPPLIED_UNIT_GOLD;
                let share = self.decisions.levy_war_share;
                let soldiers = self.ctx.own_units.iter().filter(|u| u.military).count() as i64;
                let ok_war = self.war_pay_ok(share)
                    && i64::from(p.units_hit) * 100 <= soldiers * i64::from(share);
                (ready && (urgent || ok_war || (peace && !self.war_planned()))).then_some(pay)
            }
            (Objective::Emigration, Price::People { .. }) => {
                pay.cost = p.cities.iter().map(|(_, people)| *people).sum::<i32>() * PERSON_GOLD;
                // Emigration halves population without weakening combat power; Inca regrow fast.
                let near_win = self.difficulty == legatum_core::AiDifficulty::Hard
                    && self.decisions.age_card_war_margin > 0
                    && !self.city_threatened()
                    && urgency.short.is_some_and(|s| s > 0 && s <= 4);
                let inca_emigration = self.no_gold()
                    && self.difficulty == legatum_core::AiDifficulty::Hard
                    && !self.city_threatened()
                    && (safe || near_win);
                let war_ok = self.war_pay_ok(self.decisions.age_card_war_share);
                (ready
                    && (urgent
                        || inca_emigration
                        || (self.next_age_near() && (safe || near_win || war_ok))))
                    .then_some(pay)
            }
            _ => None,
        }
    }

    /// VP still needed to reach the team's victory target (crediting instant ready Athens
    /// Broadcast or Celts Call the Wild on Hard when a hold fits the turn limit).
    fn vp_short(&self) -> Option<u32> {
        let v = self.view();
        let time_to_hold = crate::goal_actions::hold_fits_limit(v);
        let goal_vp = if self.difficulty == legatum_core::AiDifficulty::Hard && time_to_hold {
            if self.faction == legatum_core::Faction::Athens
                && v.actions
                    .broadcast
                    .as_ref()
                    .is_some_and(|b| b.blocker.is_none())
            {
                legatum_core::goals::spec(legatum_core::Faction::Athens).vp
            } else if self.faction == legatum_core::Faction::Celts
                && !v.faction_goal.as_ref().is_some_and(|g| g.done)
                && v.actions.wild.as_ref().is_some_and(|w| {
                    w.blocker.is_none()
                        && w.with_camp < w.cities
                        && w.with_camp + w.sites.len() as i32 >= w.cities
                })
            {
                legatum_core::goals::spec(legatum_core::Faction::Celts).vp
            } else {
                0
            }
        } else {
            0
        };
        v.standings
            .iter()
            .find(|s| s.team == v.team)
            .map(|s| s.target.saturating_sub(s.vp).saturating_sub(goal_vp))
    }

    /// Card to pay this turn: winning card, closing sequence, bounded near-win Treatise/Food
    /// Tribute, then cheapest safe card.
    pub(crate) fn age_payment(&self) -> Option<AgePayment> {
        if self.decisions.objective_seek == 0 {
            return None;
        }
        let v = self.view();
        let hard = self.difficulty == legatum_core::AiDifficulty::Hard;
        let short = self.vp_short();
        let open = self.open_paid_cards();
        let closing_eras = short
            .map(|s| self.closing_plan(&open, s))
            .unwrap_or_default();
        // If a Tribute is part of the closing sequence, protect its Gold (plus any predictable
        // turn-1 net Gold deficit) if an earlier card (banked/same-turn Treatise) is paid first.
        let next_turn_deficit = (-self.planned_net_gold(0)).max(0);
        let closing_tribute_gold: i32 = open
            .iter()
            .filter(|(p, _, _)| closing_eras.contains(&p.era))
            .filter_map(|(_, card, price)| match (card.objective, price) {
                (Objective::Tribute, Price::Gold { amount }) => {
                    Some(*amount as i32 + next_turn_deficit)
                }
                _ => None,
            })
            .sum();
        let same_turn_science = v.economy.science_per_turn.total.max(0) as u32;
        let same_turn_food = self.food_tribute_income().max(0) as u32;
        let threatened = self.city_threatened();
        let near_win_safe = hard && !threatened && !self.endangered();
        let near_win_cap = self.decisions.treatise_max_turns.min(NEAR_WIN_MAX_TURNS);
        open.into_iter()
            .filter_map(|(p, card, price)| {
                let reaches_target = short.is_some_and(|short| short > 0 && card.vp >= short);
                // Already-covered certain wins (instant cards + banked Treatise) outrank
                // projected same-turn Science/Food completions; drop projected same-turn
                // Science/Food credit when an own city is under siege threat.
                let certain_this_turn = match price {
                    Price::Science { amount } => p.current >= *amount,
                    Price::Food { .. } => false,
                    _ => true,
                };
                let projected_this_turn = hard
                    && !threatened
                    && match price {
                        Price::Science { amount } => {
                            p.current.saturating_add(same_turn_science) >= *amount
                        }
                        Price::Food { amount } => same_turn_food >= *amount,
                        _ => false,
                    };
                let scores_this_turn = certain_this_turn || projected_this_turn;
                let certain_win = reaches_target && certain_this_turn;
                let wins = reaches_target && scores_this_turn;
                let closing = closing_eras.contains(&p.era);
                // Bounded `<= 6t` winning Treatise / Food Tribute: bypasses routine `!safe`
                // wartime block when unthreatened, ranked strictly below instant/same-turn wins.
                let near_win = !wins
                    && near_win_safe
                    && reaches_target
                    && near_win_cap > 0
                    && match (card.objective, price) {
                        (Objective::Treatise, Price::Science { amount }) => {
                            let left = (*amount as i32 - p.current as i32).max(0);
                            let income = v.economy.science_per_turn.total;
                            income > 0 && (left + income - 1) / income <= near_win_cap
                        }
                        (Objective::Tribute, Price::Food { amount }) => {
                            let income = self.food_tribute_income();
                            income > 0 && (*amount as i32 + income - 1) / income <= near_win_cap
                        }
                        _ => false,
                    };
                self.card_payment(
                    p,
                    card,
                    price,
                    CardUrgency {
                        certain_win,
                        wins,
                        scores_this_turn,
                        closing,
                        near_win,
                        closing_reserve_gold: if closing { closing_tribute_gold } else { 0 },
                        short,
                    },
                )
            })
            .min_by_key(|pay| {
                (
                    !pay.certain_win,
                    !pay.wins,
                    !pay.closing,
                    !pay.near_win,
                    if pay.closing { pay.closing_rank } else { 0 },
                    pay.cost,
                    pay.era,
                )
            })
    }

    /// Food a turn an Inca Tribute would take: every city's surplus above its people's upkeep.
    /// On Hard, uses local non-razing annexed city surplus (subtracting `#3378` road
    /// `shared_food` because Tribute suspends food sharing); Easy and Normal preserve the legacy
    /// calculation.
    fn food_tribute_income(&self) -> i32 {
        let hard = self.difficulty == legatum_core::AiDifficulty::Hard;
        self.ctx
            .own_cities
            .iter()
            .filter(|c| !hard || !c.razing)
            .filter_map(|c| {
                c.detail
                    .as_ref()
                    .filter(|d| {
                        d.resistance == 0
                            && (!hard
                                || d.disposition
                                    == legatum_core::provinces::CityDisposition::Annexed)
                    })
                    .map(|d| {
                        let food = if hard {
                            d.yields.total.food - d.shared_food
                        } else {
                            d.yields.total.food
                        };
                        (food - legatum_core::data::FOOD_PER_POP * c.population).max(0)
                    })
            })
            .sum()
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

    /// Hard-only: cheapest unpaid Gold Tribute reaching `short` VP within
    /// `tribute_save_turns.min(CLOSING_TRIBUTE_MAX_TURNS)`.
    fn closing_tribute_savings(
        &self,
        short: Option<u32>,
        exclude_era: Option<u8>,
    ) -> Option<(u8, i32)> {
        let short = short.filter(|&s| s > 0)?;
        let turns = self
            .decisions
            .tribute_save_turns
            .min(CLOSING_TRIBUTE_MAX_TURNS);
        if turns == 0 {
            return None;
        }
        let income = self.planned_net_gold(0);
        let have = self.gold_left.min(self.view().economy.gold);
        self.open_paid_cards()
            .into_iter()
            .filter(|(p, card, _)| Some(p.era) != exclude_era && card.vp >= short)
            .filter_map(|(p, _, price)| match price {
                Price::Gold { amount } => Some((p.era, *amount as i32)),
                _ => None,
            })
            .filter(|&(_, goal)| goal <= have || (income > 0 && goal - have <= income * turns))
            .min_by_key(|&(era, goal)| (goal, era))
    }

    /// Closing-only Gold floor forwarded to `turn_gold_floor` (`win_plan` / `extend_air`).
    /// Always zero when any own city is threatened, endangered, or within range of visible
    /// hostile aircraft, or if the reserved Tribute era is already ordered in `orders` (so
    /// `planned_gold_spent` is never double-reserved).
    pub(crate) fn closing_tribute_reserve_for(&self, orders: &[Order]) -> i32 {
        if self.closing_tribute_reserve <= 0
            || self.city_threatened()
            || self.endangered()
            || self.city_air_threatened()
        {
            return 0;
        }
        if let Some(reserved_era) = self.closing_tribute_era
            && orders.iter().any(|o| {
                matches!(
                    o,
                    Order::Action {
                        action: Action::PayAgeCard { era, .. }
                    } if *era == reserved_era
                )
            })
        {
            return 0;
        }
        self.closing_tribute_reserve
    }

    /// Pay one Age card, or hold Gold toward a Tribute within reach.
    pub(crate) fn plan_age_cards(&mut self) {
        self.age_card_savings = 0;
        self.closing_tribute_reserve = 0;
        self.closing_tribute_era = None;
        if self.decisions.objective_seek == 0 {
            return;
        }
        let short = self.vp_short();
        let closing_safe = self.difficulty == legatum_core::AiDifficulty::Hard
            && !self.no_gold()
            && !self.city_threatened()
            && !self.endangered()
            && !self.city_air_threatened();
        match self.age_payment() {
            Some(pay) => {
                self.gold_left -= pay.gold;
                if pay.closing_reserve_gold > 0 {
                    // Hold back a downstream closing Tribute's Gold (and any turn-1 deficit)
                    // once in `gold_left` without also adding it to `age_card_savings`, so
                    // later passes can still spend genuine surplus above `gold_reserve()`.
                    self.gold_left = (self.gold_left - pay.closing_reserve_gold).max(0);
                    if closing_safe {
                        self.closing_tribute_reserve = pay.closing_reserve_gold;
                    }
                } else if !pay.wins && closing_safe {
                    // Credit `pay.vp` against `short` only when the card actually scores this
                    // turn; starting a multi-turn Treatise/Food Tribute must not drop the
                    // closing reserve for an imminent Gold Tribute.
                    let remaining = if pay.scores_this_turn {
                        short.map(|s| s.saturating_sub(pay.vp))
                    } else {
                        short
                    };
                    if let Some((era, goal)) =
                        self.closing_tribute_savings(remaining, Some(pay.era))
                    {
                        self.closing_tribute_reserve = goal;
                        self.closing_tribute_era = Some(era);
                        self.age_card_savings = self.age_card_savings.max(goal);
                    }
                }
                self.orders.push(Order::Action {
                    action: Action::PayAgeCard {
                        era: pay.era,
                        units: pay.units,
                    },
                });
            }
            None => {
                if closing_safe && let Some((era, goal)) = self.closing_tribute_savings(short, None)
                {
                    self.closing_tribute_reserve = goal;
                    self.closing_tribute_era = Some(era);
                }
                self.age_card_savings = self.tribute_savings().max(self.closing_tribute_reserve);
            }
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

        // Hard with the war shares on: a massing army at peace is no war, so a Levy that idles
        // one of four soldiers still waits.
        let mut massing_hard = at_peace(
            neighbours()
                .unit(10, ME, UnitKind::Spearman, off(4, 8))
                .unit(11, ME, UnitKind::Spearman, off(5, 8))
                .unit(12, ME, UnitKind::Archer, off(4, 9))
                .unit(13, ME, UnitKind::Archer, off(3, 8))
                .unit(50, ENEMY, UnitKind::Spearman, off(7, 8))
                .unit(51, ENEMY, UnitKind::Spearman, off(8, 8))
                .build(),
        );
        levy(&mut massing_hard);
        massing_hard.objective_progress[0].units_hit = 1;
        let p = hard_planner(&massing_hard, 7);
        assert!(p.neighbour_massing() && p.decisions.levy_war_share > 0);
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
                setup.players[0].faction = legatum_core::Faction::Rome;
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
    fn hard_celts_same_turn_age_card_calls_wild_and_preserves_existing_camp() {
        use legatum_core::rules::actions::{WildSiteView, WildView};
        use legatum_core::view::BarbarianCampView;
        use legatum_core::{CityId, Faction, PlayerId, UnitKind};

        let camp = off(5, 5);
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Celts)
            .city(1, ME, off(4, 5), 4)
            .city(2, ME, off(14, 5), 4)
            .city(3, ENEMY, off(21, 5), 4)
            .owner(camp, ME)
            .unit(50, ME, UnitKind::Spearman, off(6, 5))
            .unit(51, ME, UnitKind::Spearman, off(14, 5))
            .unit(52, PlayerId::BARBARIAN, UnitKind::Spearman, camp)
            .gold(200)
            .build();
        v.turn = 60;
        v.turn_limit = Some(300);
        levy(&mut v);
        standing(&mut v, 7);
        v.barbarian_camps = vec![BarbarianCampView {
            pos: camp,
            visible: true,
        }];
        v.actions.wild = Some(WildView {
            blocker: None,
            sites: vec![WildSiteView {
                city: CityId(2),
                at: off(15, 5),
            }],
            with_camp: 1,
            cities: 2,
            called_turn: None,
        });
        let mut brain =
            crate::ScriptedBrain::with_difficulty(Faction::Celts, 7, ME, AiDifficulty::Hard);
        let orders = brain.orders(&v);
        assert!(
            orders.contains(&Order::Action {
                action: Action::CallTheWild
            }),
            "{orders:?}"
        );
        assert!(
            !orders.iter().any(|o| matches!(
                o,
                Order::MoveUnit { to, .. } | Order::RangedAttack { target: to, .. } if *to == camp
            )),
            "must preserve existing camp: {orders:?}"
        );
    }

    fn hard_planner(v: &PlayerView, seed: u64) -> Planner<'_> {
        let mut p = planner(v, seed);
        p.difficulty = AiDifficulty::Hard;
        p
    }

    #[test]
    fn multi_card_closing_window_pays_at_war_when_seven_of_ten_vp() {
        // Byzantium-style scenario: 7/10 VP (short 3), at war with a neighbour, with Industrial
        // Emigration (+1) and Modern Tribute (+2) open and ready. Neither single card reaches
        // 10 VP, but paying both distinct-kind cards over 2 turns does.
        let mut v = neighbours().gold(5000).build();
        assert!(v.at_war(ME, ENEMY));
        standing(&mut v, 7);
        age_card(&mut v, 5, Objective::Emigration, 2, 2);
        age_card(&mut v, 8, Objective::Tribute, 5000, 1);
        v.objective_progress[0].cities = vec![(CityId(1), 3)];
        let pay = hard_planner(&v, 7)
            .age_payment()
            .expect("multi-card closing window overrides war on Hard");
        assert!(pay.closing && !pay.wins);
        assert_eq!(pay.era, 8, "pays the 2-VP Modern card first");

        // Legacy control arm (`age_card_close_turns = 1`, `age_card_war_margin = 0`) and Normal
        // difficulty both refuse while at war with no spare Tribute.
        let mut v_tight = neighbours().gold(2500).build();
        v_tight.cities[0].pos = off(4, 8);
        assert!(v_tight.at_war(ME, ENEMY));
        standing(&mut v_tight, 7);
        age_card(&mut v_tight, 5, Objective::Emigration, 2, 2);
        age_card(&mut v_tight, 8, Objective::Levy, 2, 2);
        v_tight.objective_progress[0].cities = vec![(CityId(1), 3)];
        v_tight.objective_progress[1].units_hit = 2;
        let pay2 = hard_planner(&v_tight, 7)
            .age_payment()
            .expect("distinct-kind Emigration + Levy closes 3 VP on Hard");
        assert!(pay2.closing && !pay2.wins);
        assert_eq!(
            planner(&v_tight, 7).age_payment(),
            None,
            "Normal difficulty keeps legacy wartime safeguard"
        );
        let mut p = hard_planner(&v_tight, 7);
        p.decisions.age_card_close_turns = 1;
        p.decisions.age_card_war_margin = 0;
        p.decisions.age_card_war_share = 0;
        p.decisions.levy_war_share = 0;
        assert_eq!(p.age_payment(), None);
    }

    #[test]
    fn duplicate_kind_or_unbanked_treatise_keeps_wartime_safeguard() {
        // Two Levies cannot both score (the first locks Levy for 30 turns): wartime safeguard holds.
        let mut two_levies = neighbours().build();
        assert!(two_levies.at_war(ME, ENEMY));
        standing(&mut two_levies, 8);
        age_card(&mut two_levies, 2, Objective::Levy, 2, 2);
        age_card(&mut two_levies, 3, Objective::Levy, 2, 2);
        two_levies.objective_progress[0].units_hit = 2;
        two_levies.objective_progress[1].units_hit = 2;
        assert_eq!(planner(&two_levies, 7).age_payment(), None);

        // Two Emigrations can halve the same cities below the minimum pop: wartime safeguard holds
        // when `next_age_near()` is false.
        let mut two_emigrations = neighbours().build();
        assert!(two_emigrations.at_war(ME, ENEMY));
        standing(&mut two_emigrations, 8);
        age_card(&mut two_emigrations, 2, Objective::Emigration, 2, 2);
        age_card(&mut two_emigrations, 3, Objective::Emigration, 2, 2);
        two_emigrations.objective_progress[0].entered_turn = Some(15);
        two_emigrations.objective_progress[1].entered_turn = Some(15);
        assert_eq!(planner(&two_emigrations, 7).age_payment(), None);

        // Unbanked Treatise is excluded from the closing window: wartime safeguard holds.
        let mut delayed = neighbours().build();
        assert!(delayed.at_war(ME, ENEMY));
        standing(&mut delayed, 7);
        age_card(&mut delayed, 5, Objective::Levy, 2, 2);
        age_card(&mut delayed, 8, Objective::Treatise, 0, 1);
        delayed.objective_progress[0].units_hit = 2;
        delayed.objective_progress[1].ready = Some(true);
        delayed.objective_progress[1].blocker = None;
        delayed.economy.science_per_turn.total = 5000;
        assert_eq!(planner(&delayed, 7).age_payment(), None);
    }

    #[test]
    fn multi_card_closing_sequence_scores_both_cards_in_resolver() {
        use legatum_core::state::GameSetup;
        use legatum_core::{Event, PlayerId, TeamId, TechId, new_game, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let setup = (1u64..2000)
            .map(|seed| {
                let mut setup = GameSetup::all_ai(seed);
                setup.width = 14;
                setup.height = 10;
                setup.players.truncate(2);
                setup.players[0].faction = legatum_core::Faction::Rome;
                setup.players[0].team = TeamId(0);
                setup.players[1].team = TeamId(1);
                setup
            })
            .find(|setup| {
                legatum_core::objectives::card_of(setup, 2) == Some(Objective::Tribute)
                    && legatum_core::objectives::card_of(setup, 3) == Some(Objective::Emigration)
            })
            .expect("a seed with Classical Tribute and Medieval Emigration");
        let me = PlayerId(0);
        let foe = PlayerId(1);
        let mut state = new_game(&setup);
        // Unlock Classical + Medieval eras so both cards are open, and put both seats at war.
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech) < 2 {
                state.player_mut(me).techs.insert(tech);
            }
        }
        state.diplomacy = None;
        // Raise our capital population so Emigration is ready, and add a second pop-8 city so
        // Emigration remains ready even if the world enters Era 4 (2-city price) during Turn 1.
        let cap = state.capital_of(me).expect("capital").clone();
        state.cities.get_mut(&cap.id).unwrap().population = 8;
        let second_pos = state
            .map
            .hexes()
            .find(|&h| {
                h.distance(cap.pos) >= 4
                    && state.map.get(h).is_some_and(|t| t.terrain.is_land())
                    && !state.cities.values().any(|c| c.pos == h)
            })
            .expect("second city site");
        let second_id = CityId(98);
        let mut second = cap;
        second.id = second_id;
        second.name = "Second".into();
        second.pos = second_pos;
        second.population = 8;
        second.original_capital = false;
        state.cities.insert(second_id, second);
        if let Some(t) = state.map.get_mut(second_pos) {
            t.owner = Some(me);
            t.city = Some(second_id);
        }
        // Resolve one turn so eras 2 and 3 open.
        let (mut state, _) = resolve_turn(&state, &BTreeMap::new());
        state.player_mut(me).gold = 5000;
        // Set VP target to current VP + 2 so neither 1-VP card wins alone, but both together do.
        let vp_before = legatum_core::scoring::team_vp(&state, state.player(me).team);
        state.setup.rule_experiments.vp_target = Some((vp_before + 2) as u8);

        let faction = state.player(me).faction;
        let mut brain =
            crate::ScriptedBrain::with_difficulty(faction, setup.seed, me, AiDifficulty::Hard);

        let mut scored_eras = Vec::new();
        for turn_idx in 0..2 {
            let view = player_view(&state, me);
            assert!(view.at_war(me, foe));
            let orders = brain.orders(&view);
            let pay = pay_order(&orders).unwrap_or_else(|| {
                panic!(
                    "turn {turn_idx}: expected closing Age card at war; standings={:?} progress={:?}",
                    view.standings, view.objective_progress
                )
            });
            let refused = legatum_core::rules::validate_orders(&state, me, &orders);
            assert!(refused.is_empty(), "{refused:?}");
            let (after, events) = resolve_turn(&state, &BTreeMap::from([(me, orders)]));
            assert!(
                events.iter().any(|e| matches!(
                    e,
                    Event::EraObjectiveScored { player, era, .. }
                        if *player == me && *era == pay.0
                )),
                "expected EraObjectiveScored for era {}, got {events:?}",
                pay.0
            );
            scored_eras.push(pay.0);
            state = after;
        }
        scored_eras.sort();
        assert_eq!(scored_eras, vec![2, 3]);
        assert!(
            legatum_core::scoring::team_vp(&state, state.player(me).team) >= vp_before + 2,
            "both cards scored and reached the VP target"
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
    fn closing_treatise_reserves_downstream_tribute_gold_once() {
        // Banked Treatise (+1) + Tribute (+1) close 2 VP at war: Treatise pays first (before
        // end-of-turn research can spend Science) and reserves Tribute's Gold ONCE in `gold_left`
        // (leaving `age_card_savings == 0` so `gold_reserve()` does not double-count it).
        // With 500 Gold, 320 Tribute, and 100 ordinary reserve: 80 Gold is genuine surplus
        // (`gold_left = 180`, `gold_reserve() = 100`), so a 50 Gold purchase is allowed while a
        // 100 Gold purchase that would eat into the reserve/Tribute is rejected.
        let mut v = neighbours().gold(500).build();
        assert!(v.at_war(ME, ENEMY));
        standing(&mut v, 8);
        age_card(&mut v, 2, Objective::Tribute, 500, 320);
        age_card(&mut v, 3, Objective::Treatise, 10_000, 1);
        let mut p = hard_planner(&v, 7);
        let ordinary_reserve = p.ordinary_gold_reserve();
        assert_eq!(ordinary_reserve, 100);
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), Some((3, Vec::new())));
        assert_eq!(
            p.gold_left, 180,
            "downstream 320 Tribute Gold is held out of gold_left once"
        );
        assert_eq!(
            p.age_card_savings, 0,
            "age_card_savings does not double-count the already-deducted Tribute"
        );
        assert_eq!(p.gold_reserve(), ordinary_reserve);
        // Spending-path check: 50 Gold purchase fits inside surplus (180 - 50 >= 100), while a
        // 100 Gold purchase is rejected (180 - 100 < 100).
        assert!(p.gold_left - 50 >= p.gold_reserve());
        assert!(p.gold_left - 100 < p.gold_reserve());
    }

    #[test]
    fn closing_treatise_then_tribute_checks_deficit_and_scores_both_in_resolver() {
        use legatum_core::state::GameSetup;
        use legatum_core::{Event, PlayerId, TeamId, TechId, new_game, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let setup = (1u64..4000)
            .map(|seed| {
                let mut setup = GameSetup::all_ai(seed);
                setup.width = 14;
                setup.height = 10;
                setup.players.truncate(2);
                setup.players[0].faction = legatum_core::Faction::Rome;
                setup.players[0].team = TeamId(0);
                setup.players[1].team = TeamId(1);
                setup
            })
            .find(|setup| {
                legatum_core::objectives::card_of(setup, 2) == Some(Objective::Tribute)
                    && legatum_core::objectives::card_of(setup, 3) == Some(Objective::Treatise)
            })
            .expect("a seed with Classical Tribute and Medieval Treatise");
        let me = PlayerId(0);
        let foe = PlayerId(1);
        let mut state = new_game(&setup);
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech) < 2 {
                state.player_mut(me).techs.insert(tech);
            }
        }
        state.diplomacy = None;
        // Spawn enough units to guarantee a predictable negative net Gold per turn.
        let cap_pos = state.capital_of(me).expect("capital").pos;
        for _ in 0..10 {
            legatum_core::game::spawn_unit(&mut state, me, UnitKind::Pikeman, cap_pos);
        }
        let (mut state, _) = resolve_turn(&state, &BTreeMap::new());
        // Bank enough Science to pay Medieval Treatise immediately.
        state.player_mut(me).science_stored = 10_000;
        let vp_before = legatum_core::scoring::team_vp(&state, state.player(me).team);
        state.setup.rule_experiments.vp_target = Some((vp_before + 2) as u8);

        let v0 = player_view(&state, me);
        let tribute_cost = v0
            .eras
            .iter()
            .find(|e| e.era == 2)
            .and_then(|e| e.objectives.first())
            .and_then(|o| match o.price {
                Some(Price::Gold { amount }) => Some(amount as i32),
                _ => None,
            })
            .expect("Classical Tribute price");
        let net_gold = v0.economy.gold_per_turn.total;
        assert!(net_gold < 0, "expected deficit turn, got net={net_gold}");
        let deficit = -net_gold;

        // 1. Treasury that barely covers Tribute today cannot cover it after turn 1's deficit:
        //    closing_plan excludes the Tribute so the wartime safeguard stays intact (only banked
        //    Treatise is still paid because banked Science is free at any time, NOT via closing).
        state.player_mut(me).gold = tribute_cost;
        let v_short = player_view(&state, me);
        let p_short = planner(&v_short, 7);
        assert!(
            p_short
                .closing_plan(&p_short.open_paid_cards(), 2)
                .is_empty(),
            "short bank under deficit must not form a closing sequence"
        );

        // 2. Treasury covering Tribute + deficit + buffer closes cleanly across both turns.
        state.player_mut(me).gold = tribute_cost + deficit + 50;
        let faction = state.player(me).faction;
        let mut brain =
            crate::ScriptedBrain::with_difficulty(faction, setup.seed, me, AiDifficulty::Hard);

        // Turn 1: pays banked Treatise (era 3) first and preserves Tribute Gold across deficit.
        let v1 = player_view(&state, me);
        assert!(v1.at_war(me, foe));
        let o1 = brain.orders(&v1);
        assert_eq!(pay_order(&o1), Some((3, Vec::new())));
        assert!(legatum_core::rules::validate_orders(&state, me, &o1).is_empty());
        let (state, e1) = resolve_turn(&state, &BTreeMap::from([(me, o1)]));
        assert!(e1.iter().any(|e| matches!(
            e,
            Event::EraObjectiveScored { player, era: 3, .. } if *player == me
        )));

        // Turn 2: Tribute (era 2) is still affordable and scores to reach the VP target.
        let v2 = player_view(&state, me);
        let o2 = brain.orders(&v2);
        assert_eq!(pay_order(&o2), Some((2, Vec::new())));
        assert!(legatum_core::rules::validate_orders(&state, me, &o2).is_empty());
        let (state, e2) = resolve_turn(&state, &BTreeMap::from([(me, o2)]));
        assert!(e2.iter().any(|e| matches!(
            e,
            Event::EraObjectiveScored { player, era: 2, .. } if *player == me
        )));
        assert!(
            legatum_core::scoring::team_vp(&state, state.player(me).team) >= vp_before + 2,
            "Treatise-then-Tribute close scored both cards under deficit"
        );
    }

    #[test]
    fn closing_sequence_pays_levy_before_emigration_even_when_emigration_releases_deposit() {
        use legatum_core::state::GameSetup;
        use legatum_core::{
            Event, PlayerId, Resource, TeamId, TechId, new_game, player_view, resolve_turn,
        };
        use std::collections::BTreeMap;

        let setup = (1u64..4000)
            .map(|seed| {
                let mut setup = GameSetup::all_ai(seed);
                setup.width = 16;
                setup.height = 12;
                setup.players.truncate(2);
                setup.players[0].faction = legatum_core::Faction::Rome;
                setup.players[0].team = TeamId(0);
                setup.players[1].team = TeamId(1);
                setup
            })
            .find(|setup| {
                legatum_core::objectives::card_of(setup, 2) == Some(Objective::Levy)
                    && legatum_core::objectives::card_of(setup, 8) == Some(Objective::Emigration)
            })
            .expect("a seed with Classical Levy (+1) and Modern Emigration (+2)");
        let me = PlayerId(0);
        let foe = PlayerId(1);
        let mut state = new_game(&setup);
        // Unlock all techs through era 7 so Modern (era 8) opens alongside Classical (era 2).
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech) < 7 {
                state.player_mut(me).techs.insert(tech);
            }
        }
        state.diplomacy = None;
        let (mut state, _) = resolve_turn(&state, &BTreeMap::new());

        let cap = state.capital_of(me).expect("capital").clone();
        let cap_id = cap.id;
        let cap_pos = cap.pos;
        state.cities.get_mut(&cap_id).unwrap().population = 4;

        // Give the capital 3 grown land tiles (`city = Some(cap_id)`, `owner = Some(me)`,
        // recorded in `city.grown_tiles` so `settle_territory` releases them on Emigration).
        let mut grown: Vec<legatum_core::Hex> = Vec::new();
        for h in cap_pos.neighbors() {
            if grown.len() == 3 {
                break;
            }
            if state.map.get(h).is_some_and(|t| t.terrain.is_land()) {
                if let Some(t) = state.map.get_mut(h) {
                    t.owner = Some(me);
                    t.city = Some(cap_id);
                    t.resource = None;
                }
                grown.push(h);
            }
        }
        state.cities.get_mut(&cap_id).unwrap().grown_tiles = grown.clone();
        state.cities.get_mut(&cap_id).unwrap().tiles_claimed = grown.len() as i32;

        // Add 3 more pop-4 cities so Modern Emigration's 4-city requirement (`share_count(8, 8)`)
        // is met.
        let mut extra_positions = Vec::new();
        for idx in 0..3u32 {
            let pos = state
                .map
                .hexes()
                .find(|&h| {
                    h.distance(cap_pos) >= 3
                        && extra_positions
                            .iter()
                            .all(|&p: &legatum_core::Hex| h.distance(p) >= 2)
                        && state.map.get(h).is_some_and(|t| t.terrain.is_land())
                        && !state.cities.values().any(|c| c.pos == h)
                })
                .expect("extra city site");
            let cid = CityId(99 + idx);
            let mut extra = cap.clone();
            extra.id = cid;
            extra.name = format!("Extra{idx}");
            extra.pos = pos;
            extra.population = 4;
            extra.original_capital = false;
            state.cities.insert(cid, extra);
            if let Some(t) = state.map.get_mut(pos) {
                t.owner = Some(me);
                t.city = Some(cid);
                t.resource = None;
            }
            extra_positions.push(pos);
        }
        let second_pos = extra_positions[0];

        // Clear all deposits of the Levy's resource on our land so only the released tile supplies it.
        let levy_res = legatum_core::resources::era_resource(7).unwrap_or(Resource::Oil);
        for h in state.map.hexes().collect::<Vec<_>>() {
            if state.map.get(h).is_some_and(|t| t.owner == Some(me))
                && let Some(t) = state.map.get_mut(h)
                && t.resource == Some(levy_res)
            {
                t.resource = None;
            }
        }

        // Probe which grown tile Emigration releases on the capital, and place the sole deposit there.
        let probe_order = Order::Action {
            action: Action::PayAgeCard {
                era: 8,
                units: Vec::new(),
            },
        };
        let (after_emig, _) = resolve_turn(&state, &BTreeMap::from([(me, vec![probe_order])]));
        let released = grown
            .iter()
            .copied()
            .find(|&h| after_emig.map.get(h).is_some_and(|t| t.owner != Some(me)))
            .expect("Emigration releases at least one grown tile from a pop-4 capital");
        state.map.get_mut(released).unwrap().resource = Some(levy_res);

        // Spawn 2 units that consume `levy_res` so Levy is ready.
        let unit_kind = UnitKind::ALL
            .into_iter()
            .find(|k| legatum_core::resources::unit_need(*k) == Some(levy_res))
            .expect("unit using levy resource");
        legatum_core::game::spawn_unit(&mut state, me, unit_kind, cap_pos);
        legatum_core::game::spawn_unit(&mut state, me, unit_kind, second_pos);

        // Confirm paying Emigration first would indeed break Levy on the next turn.
        let (after_emig_first, _) = resolve_turn(
            &state,
            &BTreeMap::from([(
                me,
                vec![Order::Action {
                    action: Action::PayAgeCard {
                        era: 8,
                        units: Vec::new(),
                    },
                }],
            )]),
        );
        let levy_after_emig = player_view(&after_emig_first, me)
            .objective_progress
            .into_iter()
            .find(|p| p.era == 2)
            .expect("era 2 progress");
        assert_ne!(
            levy_after_emig.ready,
            Some(true),
            "paying Emigration first must invalidate Levy when the sole deposit is released"
        );

        // Set VP target to current + 3 so Era 2 Levy (+1) + Era 8 Emigration (+2) close the game.
        let vp_before = legatum_core::scoring::team_vp(&state, state.player(me).team);
        state.setup.rule_experiments.vp_target = Some((vp_before + 3) as u8);

        let faction = state.player(me).faction;
        let mut brain =
            crate::ScriptedBrain::with_difficulty(faction, setup.seed, me, AiDifficulty::Hard);

        // Turn 1: canonical closing order pays Levy (era 2) BEFORE Emigration (era 8).
        let v1 = player_view(&state, me);
        assert!(v1.at_war(me, foe));
        let o1 = brain.orders(&v1);
        assert_eq!(pay_order(&o1), Some((2, Vec::new())));
        assert!(legatum_core::rules::validate_orders(&state, me, &o1).is_empty());
        let (state, e1) = resolve_turn(&state, &BTreeMap::from([(me, o1)]));
        assert!(e1.iter().any(|e| matches!(
            e,
            Event::EraObjectiveScored { player, era: 2, .. } if *player == me
        )));

        // Turn 2: Emigration (era 8) now wins on its own and reaches vp_before + 3.
        let v2 = player_view(&state, me);
        let o2 = brain.orders(&v2);
        assert_eq!(pay_order(&o2), Some((8, Vec::new())));
        assert!(legatum_core::rules::validate_orders(&state, me, &o2).is_empty());
        let (state, e2) = resolve_turn(&state, &BTreeMap::from([(me, o2)]));
        assert!(e2.iter().any(|e| matches!(
            e,
            Event::EraObjectiveScored { player, era: 8, .. } if *player == me
        )));
        assert!(
            legatum_core::scoring::team_vp(&state, state.player(me).team) >= vp_before + 3,
            "Levy-then-Emigration close scored both cards and reached the VP target"
        );
    }

    #[test]
    fn dominant_army_pays_emigration_during_war_or_massing() {
        let mut v = neighbours().build();
        assert!(v.at_war(ME, ENEMY));
        set_armies(&mut v, &[(ME, 1000), (ENEMY, 250)]);
        age_card(&mut v, 5, Objective::Emigration, 2, 2);
        v.objective_progress[0].entered_turn = Some(1);
        v.turn = 30;
        let pay = hard_planner(&v, 7)
            .age_payment()
            .expect("dominant army pays Emigration despite distant/weak war");
        assert_eq!(pay.era, 5);

        // Even army does not dominate: refused at war unless the war rule pays it.
        set_armies(&mut v, &[(ME, 300), (ENEMY, 250)]);
        let mut strict = hard_planner(&v, 7);
        strict.decisions.age_card_war_share = 0;
        assert_eq!(strict.age_payment(), None);
    }

    #[test]
    fn war_triumph_retires_veterans_only_within_the_war_share() {
        // At war with a neighbour, no enemy near: a Triumph retiring one of N equal Spearmen is
        // paid only when that veteran is at most `age_card_war_share` (10) percent of our power.
        let army = |n: u32| {
            let mut b = neighbours();
            for i in 0..n {
                b = b.unit(
                    10 + i,
                    ME,
                    UnitKind::Spearman,
                    off(3 + (i % 3) as i32, 8 + (i / 3) as i32),
                );
            }
            let mut v = b.build();
            assert!(v.at_war(ME, ENEMY));
            set_armies(&mut v, &[(ME, 300), (ENEMY, 300)]);
            age_card(&mut v, 3, Objective::Triumph, 1, 1);
            v.objective_progress[0].veterans = vec![UnitId(10)];
            v
        };
        // One of four is 25%: refused (and the peacetime army test fails too).
        let four = army(4);
        assert_eq!(hard_planner(&four, 7).age_payment(), None);
        // One of eleven is about 9%: paid.
        let eleven = army(11);
        let pay = hard_planner(&eleven, 7)
            .age_payment()
            .expect("a small Triumph is paid at war");
        assert_eq!((pay.era, pay.units), (3, vec![UnitId(10)]));
        let mut strict = hard_planner(&eleven, 7);
        strict.decisions.age_card_war_share = 0;
        assert_eq!(strict.age_payment(), None);
    }

    #[test]
    fn war_pays_emigration_and_levy_only_while_no_enemy_army_is_near() {
        // Always at war with a neighbour, no enemy army near our cities: Hard pays a ready
        // Emigration (its price leaves the army whole) and a Levy that idles few soldiers.
        let quiet = || {
            neighbours()
                .unit(10, ME, UnitKind::Spearman, off(4, 8))
                .unit(11, ME, UnitKind::Spearman, off(5, 8))
                .unit(12, ME, UnitKind::Archer, off(4, 9))
                .unit(13, ME, UnitKind::Archer, off(3, 8))
        };
        let mut v = quiet().build();
        assert!(v.at_war(ME, ENEMY));
        set_armies(&mut v, &[(ME, 300), (ENEMY, 300)]);
        age_card(&mut v, 5, Objective::Emigration, 2, 2);
        v.objective_progress[0].entered_turn = Some(1);
        v.turn = 30;
        assert_eq!(hard_planner(&v, 7).age_payment().map(|p| p.era), Some(5));
        assert_eq!(
            planner(&v, 7).age_payment(),
            None,
            "Normal keeps strict peace"
        );

        let mut levy_view = quiet().build();
        set_armies(&mut levy_view, &[(ME, 300), (ENEMY, 300)]);
        levy(&mut levy_view);
        levy_view.objective_progress[0].units_hit = 1;
        assert_eq!(
            hard_planner(&levy_view, 7).age_payment().map(|p| p.era),
            Some(2)
        );
        // A Levy that idles most of the army waits for peace.
        levy_view.objective_progress[0].units_hit = 3;
        assert_eq!(hard_planner(&levy_view, 7).age_payment(), None);

        // An enemy army beside our city: nothing is paid at war.
        let mut threatened = quiet()
            .unit(20, ENEMY, UnitKind::Horseman, off(5, 7))
            .unit(21, ENEMY, UnitKind::Horseman, off(5, 9))
            .unit(22, ENEMY, UnitKind::Horseman, off(3, 7))
            .build();
        set_armies(&mut threatened, &[(ME, 300), (ENEMY, 300)]);
        age_card(&mut threatened, 5, Objective::Emigration, 2, 2);
        threatened.objective_progress[0].entered_turn = Some(1);
        threatened.turn = 30;
        assert_eq!(hard_planner(&threatened, 7).age_payment(), None);
    }

    #[test]
    fn completed_research_tree_pays_treatise_even_at_war() {
        let mut v = neighbours().build();
        assert!(v.at_war(ME, ENEMY));
        v.economy.science_per_turn.total = 100;
        v.research.era = legatum_core::eras::LAST_ERA;
        v.research.era_total = 4;
        v.research.era_known = 4;
        age_card(&mut v, 8, Objective::Treatise, 0, 800);
        v.objective_progress[0].ready = Some(true);
        v.objective_progress[0].blocker = None;
        let pay = hard_planner(&v, 7)
            .age_payment()
            .expect("no tech left to pause");
        assert_eq!(pay.era, 8);
        let mut legacy = hard_planner(&v, 7);
        legacy.decisions.age_card_war_margin = 0;
        assert_eq!(
            legacy.age_payment(),
            None,
            "age_card_war_margin = 0 restores legacy Treatise gate even when research is complete"
        );
    }

    #[test]
    fn closing_tribute_reserve_protects_gold_from_win_plan_and_releases_when_threatened_or_paid() {
        use crate::search::SearchConfig;
        use legatum_core::Faction;

        // Classical (era 2) Tribute costs 320 Gold.
        let tribute_cost = 320;
        let build_view = |gold: i32, vp: u32, threatened: bool| {
            let mut b = neighbours().faction(Faction::India).gold(gold).unit(
                10,
                ME,
                UnitKind::Spearman,
                off(4, 8),
            );
            if threatened {
                b = b.unit(50, ENEMY, UnitKind::Spearman, off(5, 8));
            }
            let mut v = if threatened {
                b.build()
            } else {
                at_peace(b.build())
            };
            v.turn = 60;
            v.economy.gold_per_turn.total = 60;
            if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(10)) {
                u.upgrade_cost = Some(150);
                u.upgrade_to = Some(UnitKind::Pikeman);
            }
            age_card(
                &mut v,
                2,
                Objective::Tribute,
                gold.max(0) as u32,
                tribute_cost as u32,
            );
            if gold < tribute_cost {
                v.objective_progress[0].ready = Some(false);
                v.objective_progress[0].blocker = Some("need more Gold".into());
            }
            standing(&mut v, vp);
            v
        };

        // 1. 1-VP-short saving for winning Tribute at peace (280g < 320g; 280 - 150 = 130 >= 80
        //    default floor, so win_plan WOULD upgrade without closing_tribute_reserve):
        //    closing_tribute_reserve stops win_plan::refine_gold_spending from draining treasury.
        let saving = build_view(280, 9, false);
        let mut p = hard_planner(&saving, 7);
        p.plan_age_cards();
        assert_eq!(p.closing_tribute_reserve, tribute_cost);
        assert_eq!(p.closing_tribute_reserve_for(&p.orders), tribute_cost);

        let mut brain =
            crate::ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard)
                .with_search(SearchConfig::experimental_full());
        let orders = brain.orders(&saving);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "closing_tribute_reserve must stop win_plan from spending saved winning-Tribute Gold: {orders:?}"
        );
        assert_eq!(crate::air::planned_gold_spent(&saving, &orders), 0);

        // 2. Non-closing Tribute (5 VP short): ordinary 15-turn age_card_savings MUST NOT leak
        //    into turn_gold_floor, so win_plan can still upgrade.
        let ordinary = build_view(280, 5, false);
        let mut p_ord = hard_planner(&ordinary, 7);
        p_ord.plan_age_cards();
        assert_eq!(p_ord.closing_tribute_reserve, 0);
        assert!(p_ord.age_card_savings >= tribute_cost);
        let mut brain_ord =
            crate::ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard)
                .with_search(SearchConfig::experimental_full());
        let orders_ord = brain_ord.orders(&ordinary);
        assert!(
            orders_ord
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "ordinary non-closing age_card_savings must not freeze win_plan upgrades: {orders_ord:?}"
        );

        // 3. Threatened own city: closing_tribute_reserve MUST release to 0 so defense spending
        //    always overrides Tribute savings.
        let threatened = build_view(280, 9, true);
        let mut p_thr = hard_planner(&threatened, 7);
        p_thr.plan_age_cards();
        assert_eq!(p_thr.closing_tribute_reserve, 0);
        assert_eq!(p_thr.closing_tribute_reserve_for(&p_thr.orders), 0);

        // 4. Winning Tribute IS paid this turn (600g >= 320g): closing_tribute_reserve stays 0
        //    so planned_gold_spent (320g) is not double-reserved and genuine surplus (150g upgrade
        //    leaving 130g >= 80g default floor) remains spendable.
        let paying = build_view(600, 9, false);
        let mut p_pay = hard_planner(&paying, 7);
        p_pay.plan_age_cards();
        assert_eq!(pay_order(&p_pay.orders), Some((2, Vec::new())));
        assert_eq!(p_pay.closing_tribute_reserve, 0);
        let mut brain_pay =
            crate::ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard)
                .with_search(SearchConfig::experimental_full());
        let orders_pay = brain_pay.orders(&paying);
        assert_eq!(pay_order(&orders_pay), Some((2, Vec::new())));
        assert!(
            orders_pay
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "paid winning Tribute must not double-reserve surplus above the 320g Tribute: {orders_pay:?}"
        );

        // 5. Multi-card closing_plan (banked Treatise + downstream 320g Tribute at 8/10 VP):
        //    Treatise pays turn 1 while closing_tribute_reserve protects the 320g Tribute from
        //    win_plan when treasury is 400g (150g upgrade would drop to 250g < 320g).
        let mut multi = build_view(400, 8, false);
        age_card(&mut multi, 3, Objective::Treatise, 10_000, 1);
        let mut p_multi = hard_planner(&multi, 7);
        p_multi.plan_age_cards();
        assert_eq!(pay_order(&p_multi.orders), Some((3, Vec::new())));
        assert_eq!(p_multi.age_card_savings, 0);
        assert_eq!(p_multi.closing_tribute_reserve, tribute_cost);
        let mut brain_multi =
            crate::ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard)
                .with_search(SearchConfig::experimental_full());
        let orders_multi = brain_multi.orders(&multi);
        assert_eq!(pay_order(&orders_multi), Some((3, Vec::new())));
        assert!(
            !orders_multi
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "downstream closing Tribute reserve must stop win_plan from dropping below 320g: {orders_multi:?}"
        );

        // 6. Distant winning Tribute (> CLOSING_TRIBUTE_MAX_TURNS = 6 turns away) must NOT
        //    freeze turn_gold_floor (prevents starving military/air upgrades for 10-15 turns).
        let mut distant = build_view(200, 9, false);
        distant.economy.gold_per_turn.total = 10; // (320 - 200) / 10 = 12 turns > 6
        let mut p_dist = hard_planner(&distant, 7);
        p_dist.plan_age_cards();
        assert_eq!(
            p_dist.closing_tribute_reserve, 0,
            "12-turn-away Tribute must not lock closing_tribute_reserve beyond <= 6t bound"
        );
    }

    #[test]
    fn same_resolution_treatise_finishes_in_core_resolver_and_marks_wins() {
        use legatum_core::state::GameSetup;
        use legatum_core::{Event, PlayerId, TeamId, TechId, new_game, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let setup = (1u64..1000)
            .map(|seed| {
                let mut setup = GameSetup::all_ai(seed);
                setup.width = 14;
                setup.height = 10;
                setup.players.truncate(2);
                setup.players[0].faction = legatum_core::Faction::Rome;
                setup.players[0].team = TeamId(0);
                setup.players[1].team = TeamId(1);
                setup
            })
            .find(|setup| legatum_core::objectives::card_of(setup, 2) == Some(Objective::Treatise))
            .expect("a seed whose Classical card is Treatise");
        let me = PlayerId(0);
        let mut state = new_game(&setup);
        for tech in TechId::ALL {
            if legatum_core::eras::era_of_tech(tech) < 1 {
                state.player_mut(me).techs.insert(tech);
            }
        }
        // Keep at war with rival so `!safe` blocks ordinary Treatise payments.
        state.diplomacy = None;
        let (mut state, _) = resolve_turn(&state, &BTreeMap::new());
        let (_, price) =
            legatum_core::objectives::price_for(&state, me, 2).expect("Classical Treatise price");
        let legatum_core::objectives::Price::Science { amount } = price else {
            panic!("expected Science price");
        };
        let probe_view = player_view(&state, me);
        let same_turn_sci = probe_view.economy.science_per_turn.total.max(1) as u32;
        assert!(
            same_turn_sci < amount,
            "same-turn Science alone < full price"
        );
        // Strictly less than `amount` banked, but `banked + same_turn_sci == amount`.
        state.player_mut(me).science_stored = (amount - same_turn_sci) as i32;
        let vp_before = legatum_core::scoring::team_vp(&state, state.player(me).team);
        state.setup.rule_experiments.vp_target = Some((vp_before + 1) as u8);

        let view = player_view(&state, me);
        let p = hard_planner(&view, setup.seed);
        let pay = p
            .age_payment()
            .expect("Hard pays same-resolution winning Treatise even at war");
        assert_eq!(pay.era, 2);
        assert!(
            pay.wins,
            "banked + same-turn Science Treatise must mark wins=true"
        );

        let mut brain = crate::ScriptedBrain::with_difficulty(
            state.player(me).faction,
            setup.seed,
            me,
            AiDifficulty::Hard,
        );
        let orders = brain.orders(&view);
        assert_eq!(pay_order(&orders), Some((2, Vec::new())));
        let refused = legatum_core::rules::validate_orders(&state, me, &orders);
        assert!(refused.is_empty(), "{refused:?}");
        let (after, events) = resolve_turn(&state, &BTreeMap::from([(me, orders)]));
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::EraObjectiveScored { player, era: 2, .. } if *player == me
            )),
            "same-resolution Treatise must score in core on that exact turn: {events:?}"
        );
        assert!(
            legatum_core::scoring::team_vp(&after, after.player(me).team) > vp_before,
            "team must reach vp_target on the exact same resolution"
        );
    }

    #[test]
    fn bounded_near_win_treatise_bypasses_wartime_block_below_instant_wins() {
        // Classical (era 2) Treatise costs 130 Science:
        // - income 22 -> ceil(130/22) = 6 turns (fires via `near_win` on Hard at war)
        // - income 21 -> ceil(130/21) = 7 turns (exceeds <=6t bound -> blocked at war)
        // - income 35 -> ceil(130/35) = 4 turns (blocked when threatened; loses to instant win)
        let make = |science_income: i32, threatened: bool| {
            let mut b = neighbours();
            if threatened {
                b = b.unit(50, ENEMY, UnitKind::Spearman, off(5, 8));
            }
            let mut v = b.build();
            v.economy.science_per_turn.total = science_income;
            age_card(&mut v, 2, Objective::Treatise, 0, 130);
            v.objective_progress[0].ready = Some(true);
            v.objective_progress[0].blocker = None;
            standing(&mut v, 9);
            v
        };

        let six_t = make(22, false);
        let p_six = hard_planner(&six_t, 7);
        assert!(
            !p_six.age_card_safe(),
            "position must be !safe so routine wartime Treatise path would reject it"
        );
        let pay = p_six
            .age_payment()
            .expect("Hard unthreatened 1-VP-short <=6t Treatise fires via near_win at war");
        assert_eq!((pay.era, pay.wins, pay.near_win), (2, false, true));
        assert_eq!(
            planner(&six_t, 7).age_payment(),
            None,
            "Normal must keep existing wartime Treatise block"
        );

        let seven_t = make(21, false);
        assert_eq!(
            hard_planner(&seven_t, 7).age_payment(),
            None,
            "7-turn Treatise exceeds the <=6t near_win bound"
        );

        let threatened = make(35, true);
        assert_eq!(
            hard_planner(&threatened, 7).age_payment(),
            None,
            "threatened city must still block multi-turn near_win Treatise"
        );

        // Projected same-turn Science Treatise must drop wins=true when city is threatened.
        let proj_threatened = make(150, true);
        assert_eq!(
            hard_planner(&proj_threatened, 7).age_payment(),
            None,
            "threatened city must drop projected same-turn Science wins credit"
        );

        // Certain instant win (320g Tribute) strictly outranks cheaper projected same-turn win
        // (130 Science Treatise with banked=0, income=150).
        let mut certain_vs_proj = make(150, false);
        certain_vs_proj.economy.gold = 500;
        age_card(&mut certain_vs_proj, 3, Objective::Tribute, 500, 320);
        let pick_certain = hard_planner(&certain_vs_proj, 7)
            .age_payment()
            .expect("certain Gold Tribute must outrank projected same-turn Science Treatise");
        assert_eq!(
            (
                pick_certain.era,
                pick_certain.certain_win,
                pick_certain.wins
            ),
            (3, true, true)
        );

        // Instant-win card strictly outranks multi-turn near_win Treatise.
        let mut both = make(35, false);
        age_card(&mut both, 3, Objective::Levy, 2, 2);
        both.objective_progress[1].units_hit = 2;
        let pick = hard_planner(&both, 7)
            .age_payment()
            .expect("should pick instant-win Levy over 4t Treatise");
        assert_eq!((pick.era, pick.wins, pick.near_win), (3, true, false));

        // Near-win card outranks an ordinary non-closing safe card at peace (short = 2: 2-VP
        // Era 8 Treatise finishing in 4t vs 1-VP Era 2 Tribute).
        let mut peace = at_peace(neighbours().gold(1000).build());
        age_card(&mut peace, 2, Objective::Tribute, 1000, 320);
        age_card(&mut peace, 8, Objective::Treatise, 0, 1);
        let era8_cost = match peace.eras[1].objectives[0].price {
            Some(Price::Science { amount }) => amount as i32,
            _ => panic!("expected Era 8 Treatise Science price"),
        };
        // Set science income so Era 8 Treatise completes in exactly 4 turns (<= 6t, > 1t).
        peace.economy.science_per_turn.total = (era8_cost + 3) / 4;
        peace.objective_progress[1].ready = Some(true);
        peace.objective_progress[1].blocker = None;
        standing(&mut peace, 8);
        let pick_peace = hard_planner(&peace, 7)
            .age_payment()
            .expect("near_win 2-VP Treatise outranks ordinary 1-VP card");
        assert_eq!(
            (pick_peace.era, pick_peace.wins, pick_peace.near_win),
            (8, false, true)
        );
    }

    #[test]
    fn near_win_treatise_preserves_closing_tribute_reserve_for_imminent_tribute() {
        use crate::search::SearchConfig;
        use legatum_core::Faction;

        // 1 VP short, unthreatened at war (!safe): BOTH an imminent 1-turn Gold Tribute (280g of
        // 320g at +60 gpt) AND a ready 6-turn near_win Treatise (130 Science at 22/t) are open.
        // Starting the 6-turn Treatise does NOT score this turn, so `plan_age_cards` must keep
        // `closing_tribute_reserve` and `age_card_savings` intact for next turn's Gold Tribute.
        let mut v = neighbours()
            .faction(Faction::India)
            .gold(280)
            .unit(10, ME, UnitKind::Spearman, off(4, 8))
            .build();
        v.turn = 60;
        v.economy.gold_per_turn.total = 60;
        v.economy.science_per_turn.total = 22;
        if let Some(u) = v.units.iter_mut().find(|u| u.id == UnitId(10)) {
            u.upgrade_cost = Some(150);
            u.upgrade_to = Some(UnitKind::Pikeman);
        }
        age_card(&mut v, 2, Objective::Tribute, 280, 320);
        v.objective_progress[0].ready = Some(false);
        v.objective_progress[0].blocker = Some("need more Gold".into());
        age_card(&mut v, 3, Objective::Treatise, 0, 130);
        // Set Era 3 Treatise price to 130 so 22/t finishes in 6 turns (near_win).
        v.eras[1].objectives[0].price = Some(Price::Science { amount: 130 });
        v.objective_progress[1].ready = Some(true);
        v.objective_progress[1].blocker = None;
        standing(&mut v, 9);

        let mut p = hard_planner(&v, 7);
        assert!(!p.age_card_safe());
        let pay = p
            .age_payment()
            .expect("6-turn near_win Treatise starts at war");
        assert_eq!(
            (pay.era, pay.wins, pay.near_win, pay.scores_this_turn),
            (3, false, true, false)
        );
        p.plan_age_cards();
        assert_eq!(pay_order(&p.orders), Some((3, Vec::new())));
        assert_eq!(
            p.closing_tribute_reserve, 320,
            "starting a multi-turn Treatise must not drop closing_tribute_reserve for a 1t Tribute"
        );
        assert_eq!(p.closing_tribute_reserve_for(&p.orders), 320);
        assert!(
            p.age_card_savings >= 320,
            "age_card_savings must stay in step with closing_tribute_reserve"
        );

        let mut brain =
            crate::ScriptedBrain::with_difficulty(Faction::India, 7, ME, AiDifficulty::Hard)
                .with_search(SearchConfig::experimental_full());
        let orders = brain.orders(&v);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::UpgradeUnit { unit } if *unit == UnitId(10))),
            "win_plan must not spend the 1-turn Tribute Gold while near_win Treatise runs: {orders:?}"
        );
    }

    #[test]
    fn closing_tribute_reserve_releases_on_endangered_alone_and_visible_air_threat() {
        use legatum_core::Faction;
        use legatum_core::view::AirSighting;

        // Case A: `endangered()` is true even when `city_threatened()` is false (damaged capital
        // hp <= 100 with an enemy military unit 5 hexes away — outside threat[] radius or with
        // threat cleared — verifies the `!self.endangered()` guard independently).
        let mut endang = neighbours()
            .faction(Faction::India)
            .gold(280)
            .unit(50, ENEMY, UnitKind::Spearman, off(9, 8))
            .build();
        endang.economy.gold_per_turn.total = 60;
        endang.cities[0].hp = 80;
        endang.standings = vec![
            TeamStanding {
                team: endang.team,
                members: vec![ME],
                vp: 9,
                target: 10,
                victory_hold: None,
            },
            TeamStanding {
                team: endang.team_of(ENEMY),
                members: vec![ENEMY],
                vp: 5,
                target: 10,
                victory_hold: None,
            },
        ]
        .into();
        age_card(&mut endang, 2, Objective::Tribute, 280, 320);
        endang.objective_progress[0].ready = Some(false);
        endang.objective_progress[0].blocker = Some("need more Gold".into());
        let mut p_end = hard_planner(&endang, 7);
        assert!(
            !p_end.city_threatened() && p_end.endangered(),
            "fixture must isolate endangered() without city_threatened()"
        );
        p_end.plan_age_cards();
        assert_eq!(p_end.closing_tribute_reserve, 0);
        assert_eq!(p_end.closing_tribute_reserve_for(&p_end.orders), 0);

        // Case B: Visible hostile Bomber based within strike range of our capital (distance 8 <=
        // Bomber range) with `!city_threatened() && !endangered()` must release the reserve.
        let mut air_v = neighbours().faction(Faction::India).gold(280).build();
        air_v.economy.gold_per_turn.total = 60;
        air_v.air_sightings.push(AirSighting {
            owner: ENEMY,
            kind: UnitKind::Bomber,
            city: CityId(2),
        });
        age_card(&mut air_v, 2, Objective::Tribute, 280, 320);
        air_v.objective_progress[0].ready = Some(false);
        air_v.objective_progress[0].blocker = Some("need more Gold".into());
        standing(&mut air_v, 9);
        let mut p_air = hard_planner(&air_v, 7);
        assert!(
            !p_air.city_threatened() && !p_air.endangered() && p_air.city_air_threatened(),
            "fixture must isolate visible hostile air threat"
        );
        p_air.plan_age_cards();
        assert_eq!(p_air.closing_tribute_reserve, 0);
        assert_eq!(p_air.closing_tribute_reserve_for(&p_air.orders), 0);
    }

    #[test]
    fn food_tribute_same_turn_wins_near_win_and_excludes_razing_and_shared_food() {
        use legatum_core::Faction;

        let make_inca =
            |local_food: i32, shared_food: i32, amount: u32, razing: bool, threatened: bool| {
                let mut b = neighbours().faction(Faction::Inca);
                if threatened {
                    b = b.unit(50, ENEMY, UnitKind::Spearman, off(5, 8));
                }
                let mut v = b.build();
                v.cities[0].population = 5; // upkeep = 10
                v.cities[0].razing = razing;
                let d = v.cities[0].detail.as_mut().unwrap();
                d.shared_food = shared_food;
                // `yields.total.food` in PlayerView includes `shared_food` (#3378).
                d.yields.total.food = local_food + shared_food;
                age_card(&mut v, 2, Objective::Tribute, 0, amount);
                v.eras[0].objectives[0].price = Some(Price::Food { amount });
                v.objective_progress[0].ready = Some(true);
                v.objective_progress[0].blocker = None;
                standing(&mut v, 9);
                v
            };

        // 1. Same-turn Food Tribute (local surplus = 60 - 10 = 50 >= 50) marks wins=true
        //    (projected, certain_win=false, scores_this_turn=true) when unthreatened, and drops
        //    wins when threatened.
        let same_t = make_inca(60, 0, 50, false, false);
        let p_same = hard_planner(&same_t, 7);
        assert_eq!(p_same.food_tribute_income(), 50);
        let pay_same = p_same
            .age_payment()
            .expect("same-turn Food Tribute pays on Hard");
        assert_eq!(
            (
                pay_same.era,
                pay_same.certain_win,
                pay_same.wins,
                pay_same.scores_this_turn
            ),
            (2, false, true, true)
        );
        let same_thr = make_inca(60, 0, 50, false, true);
        assert_eq!(
            hard_planner(&same_thr, 7).age_payment(),
            None,
            "threatened city must drop projected same-turn Food Tribute wins"
        );

        // 2. Bounded <= 6t near_win Food Tribute at war (!safe): 6 turns fires, 7 turns does not
        //    get near_win (note Hard Food Tribute has `fast` up to treatise_max_turns, so test
        //    `near_win` explicitly with `treatise_max_turns = 20`).
        let six_t = make_inca(20, 0, 60, false, false); // surplus = 10, 60/10 = 6 turns
        let p_six = hard_planner(&six_t, 7);
        assert!(!p_six.age_card_safe());
        let pay_six = p_six.age_payment().expect("6t Food Tribute fires");
        assert_eq!((pay_six.wins, pay_six.near_win), (false, true));

        let seven_t = make_inca(20, 0, 70, false, false); // surplus = 10, 70/10 = 7 turns
        let pay_seven = hard_planner(&seven_t, 7)
            .age_payment()
            .expect("7t Food Tribute still eligible via ordinary fast path");
        assert_eq!((pay_seven.wins, pay_seven.near_win), (false, false));

        // 3. Razing city contributes 0 to food_tribute_income().
        let razing = make_inca(60, 0, 50, true, false);
        assert_eq!(hard_planner(&razing, 7).food_tribute_income(), 0);
        assert_eq!(hard_planner(&razing, 7).age_payment(), None);

        // 4. Shared road Food (#3378) is excluded because Food Tribute suspends food sharing:
        //    local_food = 20 (surplus 10) + shared_food = +50 (total displayed 70) -> income is 10,
        //    NOT 60, so a 50-Food Tribute is 5 turns (near_win), NOT same-turn `wins=true`.
        let shared = make_inca(20, 50, 50, false, false);
        let p_shared = hard_planner(&shared, 7);
        assert_eq!(p_shared.food_tribute_income(), 10);
        let pay_shared = p_shared.age_payment().expect("5t local Food Tribute fires");
        assert_eq!((pay_shared.wins, pay_shared.near_win), (false, true));
    }

    #[test]
    fn food_tribute_income_keeps_easy_normal_legacy_behavior() {
        use legatum_core::Faction;

        // Peaceful Inca with one ready 50-Food Tribute: pop-5 city (upkeep 10) has 20 local Food
        // and exports 10 by road (`shared_food = -10`, displayed total = 10), no surplus elsewhere.
        // Normal keeps the legacy displayed-total calculation (income = 0 -> skips PayAgeCard),
        // while Hard restores local surplus (income = 10, 5t <= 20t -> emits PayAgeCard).
        let mut v = at_peace(neighbours().faction(Faction::Inca).build());
        v.cities[0].population = 5; // upkeep = 10
        let d = v.cities[0].detail.as_mut().unwrap();
        d.shared_food = -10;
        d.yields.total.food = 10; // 20 local + (-10) road export
        age_card(&mut v, 2, Objective::Tribute, 0, 50);
        v.eras[0].objectives[0].price = Some(Price::Food { amount: 50 });
        v.objective_progress[0].ready = Some(true);
        v.objective_progress[0].blocker = None;
        standing(&mut v, 4);

        let mut normal = planner(&v, 7);
        assert_eq!(normal.difficulty, AiDifficulty::Normal);
        assert!(normal.age_card_safe());
        assert_eq!(normal.food_tribute_income(), 0);
        normal.plan_age_cards();
        assert_eq!(
            pay_order(&normal.orders),
            None,
            "Normal Inca must keep legacy food_tribute_income (0) and skip PayAgeCard"
        );

        let mut hard = hard_planner(&v, 7);
        assert!(hard.age_card_safe());
        assert_eq!(hard.food_tribute_income(), 10);
        hard.plan_age_cards();
        assert_eq!(
            pay_order(&hard.orders),
            Some((2, Vec::new())),
            "Hard Inca must use local surplus (10, 5t <= 20t) and emit PayAgeCard"
        );
    }
}
