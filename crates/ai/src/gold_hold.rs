//! Gene `buy_hold`: a purchase competes with keeping the Gold (decision audit 2026-10-31: in
//! the designer's seat Normal made 80 to 396 purchases a game, he made 0 to 7 and banked, and his
//! production and buys beat Normal's by +0.13 cities and +0.15 VP per 10-turn window).
//!
//! A purchase is a full-price copy at 200% of Production (175% Swiss), so Gold spent today and
//! Gold spent later convert at the same rate; what differs is the moment. Gold kept pays most at
//! the next era's unit spike (upgrades) and in an emergency (a defender for a city about to
//! fall). So the routine passes spend only the Gold above those two uses: the upgrade bill for
//! units whose newest form is researched or due within `SPIKE_TURNS`, and, while at war or under
//! threat, the cheapest defender for each threatened city (one at war with nothing in sight,
//! two at most). The upgrade, rescue, door, threat, victory, faction goal and hoard passes don't
//! see the hold, so the kept Gold is spent where it pays; the hold is bounded by `INCOME_TURNS`
//! of income, so a treasury never piles up past what those uses take. At 2 the readiness and
//! frontline defender purchases also leave the hold unless an attack can reach the city this
//! turn (`defense_risk`). At 3 the hold also banks the army spike: the dearest unit we can buy
//! now for each of up to four cities, which the war's purchases or the cap release.
use crate::composition;
use crate::scripted::Planner;
use legatum_core::{AiDifficulty, ProductionItem, TechId, data};

/// Research turns ahead an upgrade's technology may be and still count toward the spike.
const SPIKE_TURNS: i32 = 10;
/// The hold never exceeds this many turns of income.
const INCOME_TURNS: i32 = 25;
/// Defenders the emergency part keeps Gold for.
const MAX_DEFENDERS: i32 = 2;
/// Cities whose era unit the level-3 army spike banks for.
const SPIKE_CITIES: i32 = 4;

impl Planner<'_> {
    /// The Gold routine purchases leave for the spike and emergencies (0 with the gene off).
    pub(crate) fn held_gold(&self) -> i32 {
        if self.decisions.buy_hold == 0 {
            return 0;
        }
        if let Some(held) = self.held_gold.get() {
            return held;
        }
        let v = self.view();
        let known = |t: TechId| v.research.known.contains(&t);
        let due = |t: TechId| {
            known(t)
                || v.research.current == Some(t)
                    && v.research.turns_left.is_some_and(|n| n <= SPIKE_TURNS)
        };
        let halve = known(data::upgrade_discount_tech(v.rule_experiments));
        let spike: i32 = self
            .ctx
            .own_units
            .iter()
            .filter(|u| composition::is_combat(u.kind))
            .filter_map(|u| {
                let mut kind = u.kind;
                let mut total = 0;
                while let Some(to) = data::unit_stats(kind).upgrades_to {
                    if !data::unit_requires(v.rule_experiments, to).is_none_or(due) {
                        break;
                    }
                    let cost = legatum_core::rules::units::upgrade_cost_for(self.faction, kind)?;
                    total += if halve { cost / 2 } else { cost };
                    kind = to;
                }
                (total > 0).then_some(total)
            })
            .sum();
        // Emergencies: threatened cities, or one defender while at war with nothing in sight.
        let threatened = (0..self.ctx.own_cities.len())
            .filter(|i| self.ctx.threat[*i] - self.ctx.barbarian_threat[*i] > 0)
            .count() as i32;
        let at_war = v
            .players
            .iter()
            .any(|p| p.alive && p.id != v.me && v.at_war(v.me, p.id));
        let defenders = if threatened > 0 {
            threatened.min(MAX_DEFENDERS)
        } else {
            i32::from(at_war)
        };
        let quotes: Vec<(u8, i32, i32)> = self
            .ctx
            .own_cities
            .iter()
            .filter_map(|c| c.detail.as_ref())
            .flat_map(|d| d.options.iter())
            .filter(|o| {
                matches!(o.item, ProductionItem::Unit { .. })
                    && crate::production::is_military_unit(o.item)
            })
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                let cost = o.buy_cost.filter(|c| *c > 0)?;
                let strength = v
                    .rule_experiments
                    .unit_stats_for(self.faction, unit)
                    .strength;
                Some((data::unit_era_tier(unit), strength, cost))
            })
            .collect();
        let quote = if self.difficulty == AiDifficulty::Normal {
            quotes
                .iter()
                .max_by_key(|q| (q.0, q.1, -q.2))
                .map_or(0, |q| q.2)
        } else {
            quotes.iter().map(|q| q.2).min().unwrap_or(0)
        };
        // Level 3 banks for the army spike too: the dearest unit we can buy now (the era's
        // best) for each city, up to `SPIKE_CITIES`, bought when the war or the era comes.
        let army = if self.decisions.buy_hold >= 3 {
            let cities = (self.ctx.own_cities.len() as i32).min(SPIKE_CITIES);
            cities * quotes.iter().map(|q| q.2).max().unwrap_or(0)
        } else {
            0
        };
        // Negative/zero net GPT during wartime upkeep must not collapse the hold to zero for
        // an empire with a real treasury; cap by gross income turns (and treasury when net <= 0).
        let gross_income = (v.economy.gold_per_turn.total + v.economy.upkeep).max(0);
        let cap = if v.economy.gold_per_turn.total < 0 {
            gross_income
                .saturating_mul(INCOME_TURNS)
                .max(v.economy.gold.max(0) / 2)
        } else {
            gross_income.saturating_mul(INCOME_TURNS)
        };
        let held = (spike + defenders * quote + army).min(cap);
        self.held_gold.set(Some(held));
        held
    }
}
