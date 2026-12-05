//! World Age cards as the scripted AI reads them outside the Pay order (`age_cards.rs`).
//!
//! Two cards are captures (Breach, Humble the mighty): a city whose capture would score one is
//! worth its VP as a campaign target. Entering an era first begins its Age and reveals its card.
//! A rival strained by decadence is a softer target.

use crate::DecisionParams;
use crate::scripted::Planner;
use legatum_core::PlayerView;
use legatum_core::objectives::Objective;
use legatum_core::view::CityView;

/// How heavy a rival's lead penalty is: its decadence (the cut from every yield)
/// weighted by `decadence_weight`.
pub(crate) fn burden(
    view: &PlayerView,
    rival: legatum_core::PlayerId,
    genes: &DecisionParams,
) -> i32 {
    if view.rule_experiments.decadence_slope() == 0 {
        return 0;
    }
    view.players
        .iter()
        .find(|p| p.id == rival)
        .map_or(0, |p| p.decadence_percent * genes.decadence_weight / 100)
}

/// Whether taking a city of `owner` would count for Humble the mighty now: the core's own test
/// (`objectives::humbles`) on the public team VP, summed from every member as `scoring::team_vp`
/// does, for each team with a living member (as the turn-start `CaptureVpSnapshot` takes it).
pub(crate) fn humbles(view: &PlayerView, owner: legatum_core::PlayerId) -> bool {
    let Some(victim) = view.players.iter().find(|p| p.id == owner).map(|p| p.team) else {
        return false;
    };
    let mut vp: std::collections::BTreeMap<legatum_core::TeamId, (u32, bool)> =
        std::collections::BTreeMap::new();
    for p in view.players.iter() {
        let e = vp.entry(p.team).or_default();
        e.0 += p.vp;
        e.1 |= p.alive;
    }
    let vp = vp
        .into_iter()
        .filter(|(_, (_, alive))| *alive)
        .map(|(t, (n, _))| (t, n))
        .collect();
    legatum_core::objectives::humbles(&vp, victim, view.team)
}

/// Whether an opted-in decadence rule cuts a rival's yields enough to meet the strain threshold.
pub(crate) fn strained(
    view: &PlayerView,
    rival: legatum_core::PlayerId,
    genes: &DecisionParams,
) -> bool {
    genes.strain_percent > 0
        && view
            .players
            .iter()
            .any(|p| p.id == rival && p.team != view.team && p.alive)
        && burden(view, rival, genes) >= genes.strain_percent
}

/// How hard a rival's strain pulls a campaign towards its cities: its burden percent times
/// `strain_priority` per hundred.
pub(crate) fn strain_value(
    view: &PlayerView,
    rival: legatum_core::PlayerId,
    genes: &DecisionParams,
) -> i32 {
    if !strained(view, rival, genes) {
        return 0;
    }
    burden(view, rival, genes) * genes.strain_priority / 100
}

impl Planner<'_> {
    /// The VP taking `city` would score at once through a live capture card (Breach, Humble the
    /// mighty): the AI weighs this in campaign targets next to the VP the capture denies. 0 when
    /// the `objective_seek` gene is 0.
    pub(crate) fn objective_capture_value(&self, city: &CityView) -> i32 {
        let v = self.view();
        if self.decisions.objective_seek == 0
            || city.owner.is_barbarian()
            || v.team_of(city.owner) == v.team
            || city.is_capital
        {
            return 0;
        }
        v.objective_progress
            .iter()
            .filter(|p| p.entered && !p.era_scored && p.current + 1 == p.target)
            .filter_map(|p| {
                let card = v
                    .eras
                    .iter()
                    .find(|e| e.era == p.era)?
                    .objectives
                    .iter()
                    .find(|o| o.slot == p.slot)?;
                let counts = match card.objective {
                    Objective::HumbleTheMighty => humbles(v, city.owner),
                    Objective::Breach => city.walls || city.walls_breached,
                    _ => false,
                };
                counts.then_some(card.vp as i32)
            })
            .max()
            .unwrap_or(0)
    }

    /// Completing the last missing technology opens the next era, and with it the next Age's card when
    /// no empire has reached that era yet.
    pub(crate) fn era_entry_bonus(&self, tech: legatum_core::TechId) -> i32 {
        let v = self.view();
        let mine = v.players.iter().find(|p| p.id == v.me).map_or(1, |p| p.era);
        let enters = if self.decisions.era_transition_scoring == 0 {
            legatum_core::data::era_index(tech) > mine
        } else {
            v.research.era < legatum_core::eras::LAST_ERA
                && legatum_core::eras::era_of_tech(tech) == v.research.era
                && !v.research.known.contains(&tech)
                && v.research.era_known + 1 == v.research.era_total
        };
        if enters {
            self.decisions.era_entry_percent
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};

    #[test]
    fn final_technology_of_each_era_receives_the_transition_bonus() {
        for era in 0..legatum_core::eras::LAST_ERA {
            let last = legatum_core::eras::era_techs(era).last().unwrap();
            let known: Vec<_> = legatum_core::TechId::ALL
                .into_iter()
                .filter(|t| {
                    legatum_core::eras::era_of_tech(*t) < era
                        || (legatum_core::eras::era_of_tech(*t) == era && *t != last)
                })
                .collect();
            let mut view = ViewBuilder::new(16, 16)
                .known_techs(&known)
                .city(1, ME, off(4, 4), 4)
                .build();
            // The fixture stores zero-based public eras; the resolver exposes one-based eras.
            view.players[0].era = era + 1;
            let mut planner = crate::fixture::planner(&view, 7);
            planner.decisions.era_entry_percent = 37;
            assert_eq!(planner.era_entry_bonus(last), 37, "era {era}");
            planner.decisions.era_entry_percent = 0;
            assert_eq!(planner.era_entry_bonus(last), 0, "era {era}");
        }
    }
    fn count_view(objective: Objective, current: u32, target: u32) -> PlayerView {
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 8), 6)
            .city(2, ENEMY, off(14, 8), 5)
            .build();
        crate::fixture::age_card(&mut v, 4, objective, current, target);
        v
    }

    /// Rules 53: a leading seat values the top rival's plain city for Humble the mighty, through
    /// the core's own test, and never a lower rival's; a trailing seat still needs a team ahead.
    #[test]
    fn humble_the_mighty_targets_the_top_rival_when_leading() {
        let third = legatum_core::PlayerId(3);
        let mut v = count_view(Objective::HumbleTheMighty, 0, 1);
        let mut extra = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 8), 6)
            .city(2, ENEMY, off(14, 8), 5)
            .city(3, ENEMY, off(18, 8), 3)
            .city(4, third, off(10, 12), 3)
            .city(5, third, off(12, 14), 3)
            .build();
        extra.eras = v.eras.clone();
        extra.objective_progress = v.objective_progress.clone();
        v = extra;
        let set_vp = |v: &mut PlayerView, me: u32, enemy: u32, low: u32| {
            for p in v.players.iter_mut() {
                p.vp = match p.id {
                    id if id == ME => me,
                    id if id == ENEMY => enemy,
                    id if id == third => low,
                    _ => 0,
                };
            }
        };
        let value = |v: &PlayerView, city: usize| {
            let faction = v.faction_of(ME);
            let p = Planner::new(v, crate::Knobs::for_faction(faction), faction, 7);
            p.objective_capture_value(&v.cities[city])
        };
        let (enemy_plain, low_plain) = (2, 4);
        assert!(!v.cities[enemy_plain].is_capital && !v.cities[low_plain].is_capital);
        set_vp(&mut v, 5, 3, 1);
        assert!(humbles(&v, ENEMY) && !humbles(&v, third));
        assert_eq!(
            value(&v, enemy_plain),
            1,
            "the leader takes from the top rival"
        );
        assert_eq!(value(&v, low_plain), 0, "not from a lower rival");
        set_vp(&mut v, 3, 3, 1);
        assert_eq!(value(&v, enemy_plain), 1, "tied for the lead");
        set_vp(&mut v, 2, 3, 1);
        assert_eq!(value(&v, enemy_plain), 1, "a rival ahead");
        assert_eq!(value(&v, low_plain), 0, "a rival behind never counts");
    }
    #[test]
    fn a_walled_city_is_worth_the_breach_card_and_nothing_with_objective_seek_zero() {
        let mut v = count_view(Objective::Breach, 0, 1);
        let mut extra = ViewBuilder::new(24, 16)
            .city(1, ME, off(4, 8), 6)
            .city(2, ENEMY, off(14, 8), 5)
            .city(3, ENEMY, off(18, 8), 3)
            .walled(3)
            .build();
        extra.eras = v.eras.clone();
        extra.objective_progress = v.objective_progress.clone();
        v = extra;
        let faction = v.faction_of(ME);
        let mut p = Planner::new(&v, crate::Knobs::for_faction(faction), faction, 7);
        let walled = v.cities.iter().find(|c| c.walls).unwrap();
        assert!(!walled.is_capital);
        assert_eq!(p.objective_capture_value(walled), 1);
        p.decisions.objective_seek = 0;
        assert_eq!(p.objective_capture_value(walled), 0);
    }

    #[test]
    fn a_rivals_public_work_city_has_denial_value() {
        use legatum_core::projects::GreatWorkView;
        let mut v = count_view(Objective::Tribute, 0, 320);
        v.great_works = vec![GreatWorkView {
            player: ENEMY,
            completed: None,
            building: Some(legatum_core::BuildingKind::GreatLibrary),
            city: Some(v.cities[1].id),
            progress: 50,
            cost: 100,
            production_per_turn: 10,
            turns: None,
            blocker: None,
        }];
        let faction = v.faction_of(ME);
        let mut p = Planner::new(&v, crate::Knobs::for_faction(faction), faction, 7);
        assert!(p.rival_objective_denial(&v.cities[1]) >= 200);
        p.decisions.vp_denial = 0;
        assert_eq!(p.rival_objective_denial(&v.cities[1]), 0);
    }

    #[test]
    fn a_rival_with_heavy_decadence_is_strained_too() {
        let genes = DecisionParams::default();
        let mut v = ViewBuilder::new(6, 6).view;
        v.rule_experiments.decadence_slope = Some(45);
        let mut players = v.players.to_vec();
        let enemy = players.iter().position(|p| p.id == ENEMY).unwrap();
        // Decadence is weighted: 9% reads as an 18% burden, 10% as 20%.
        players[enemy].decadence_percent = 9;
        v.players = players.clone().into();
        assert!(!strained(&v, ENEMY, &genes));
        v.rule_experiments.decadence_slope = None;
        assert_eq!(burden(&v, ENEMY, &genes), 0);
        v.rule_experiments.decadence_slope = Some(45);
        players[enemy].decadence_percent = 10;
        v.players = players.clone().into();
        assert!(strained(&v, ENEMY, &genes));
        assert_eq!(burden(&v, ENEMY, &genes), 20);
        assert_eq!(
            strain_value(&v, ENEMY, &genes),
            20 * genes.strain_priority / 100
        );
    }
}
