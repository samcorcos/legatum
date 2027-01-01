//! What a city founded on a site would gain and lose on its first turn, from the player's own view.
//! `economy::city_totals_from_tiles` runs with and without each effect, so no formula is repeated here.
use crate::plan::{self, SimMapEdits};
use legatum_core::data::{self, INDIA_CAPITAL_RADIUS, INDIA_NETWORK_RADIUS};
use legatum_core::economy::{self, CityYieldInputs};
use legatum_core::experiments::FactionRule;
use legatum_core::kind_set::KindSet;
use legatum_core::provinces::{self, Joins};
use legatum_core::settlement::{FoundingChange, SiteFounding};
use legatum_core::view::PlayerView;
use legatum_core::wonders::Wonder;
use legatum_core::{Faction, Hex, TechId, UnitKind};
use std::collections::BTreeSet;

/// A new city's population. Rome's veterans and overseas colonies start larger and get no numbers.
const POPULATION: i32 = 1;

/// None when nothing here is worth a number, or when a number could be wrong: a tile that decides
/// it is unexplored, or an enemy stands on one.
pub fn site_founding(view: &PlayerView, founder: UnitKind, pos: Hex) -> Option<SiteFounding> {
    let faction = view.faction_of(view.me);
    let known: &KindSet<TechId> = &view.research.known.iter().copied().collect();
    let claims_second_ring = known.contains(&TechId::CodeOfLaws);
    let reach = if claims_second_ring { 2 } else { 1 };
    let wonder_near = pos
        .within(reach)
        .into_iter()
        .any(|h| view.tile(h).is_some_and(|t| t.wonder.is_some()));
    if founder != UnitKind::Settler
        || view.overseas(pos)
        || !(faction == Faction::India || wonder_near)
        // Whether roads join the city to the Silk Road is only known once it stands.
        || faction == Faction::Mongols
    {
        return None;
    }
    // The second-ring claim looks at deposits one ring farther out.
    let looks_at = if claims_second_ring { 3 } else { 1 };
    if (pos.within(looks_at).into_iter()).any(|h| view.tile(h).is_some_and(|t| !t.explored)) {
        return None;
    }

    let edits = SimMapEdits::default();
    let mut territory: Vec<Hex> = pos
        .within(1)
        .into_iter()
        .filter(|&h| h == pos || view.tile(h).is_some_and(|t| t.owner.is_none()))
        .collect();
    if claims_second_ring {
        // The first ring is taken before the second is chosen, so a deposit in it no longer pulls.
        let taken: BTreeSet<Hex> = territory.iter().copied().collect();
        territory.extend(plan::next_claim_in_ring(
            view,
            pos,
            &territory,
            POPULATION,
            None,
            faction,
            known,
            &taken,
            &edits,
            Some(2),
        ));
    }
    if (territory.iter()).any(|&h| plan::tile_occupied_by_enemy_view(view, &edits, h)) {
        return None;
    }

    let own = || (view.cities.iter()).filter(|c| c.owner == view.me);
    let capital = own().find(|c| c.is_capital).map(|c| c.pos.distance(pos));
    let linked = own()
        .filter(|c| c.occupied_from.is_none() && c.pos.distance(pos) <= INDIA_NETWORK_RADIUS)
        .count() as i32;
    let wonders: Vec<Wonder> = (territory.iter())
        .filter_map(|&h| view.tile(h).and_then(|t| t.wonder))
        .collect();
    let tiles = plan::city_tile_totals(view, pos, &territory, faction, known, &edits);
    let again = view.research.again.as_ref();
    let recursive_ai_percent = again.map_or_else(
        || {
            let researched = known.contains(&TechId::RecursiveAi);
            legatum_core::recursive_ai::percent(view.rule_experiments, researched, 0)
        },
        |again| again.percent,
    );
    // A city that joins a province starts on its governor's pick, which is made with the boost.
    let governor = provinces::joins(view, pos).is_some_and(|j| j != Joins::HandRun);
    let totals = |india_neighbors: i32, capital_distance: Option<i32>, wonders: &[Wonder]| {
        let inputs = CityYieldInputs {
            rules: &view.rule_experiments,
            faction,
            population: POPULATION,
            is_capital: capital.is_none(),
            resisting: false,
            occupied: false,
            buildings: &[],
            wonders,
            india_neighbors,
            capital_distance,
            silk_road: false,
            handicap_percent: legatum_core::handicap::in_view(view, view.me).yields,
            converts_science: !again.is_some_and(|a| a.under_way)
                && legatum_core::eras::all_researched(known),
            recursive_ai_percent,
            science_conversion: view.research.science_conversion,
            tomb_work: false,
            inca_food_upkeep: 0,
            corridor_export: 0,
            fertilized_farms: 0,
            item: None,
            governor,
        };
        economy::city_totals_from_tiles(&inputs, tiles, |t| known.contains(&t))
    };

    let now = totals(linked, capital, &wonders);
    let mut founding = SiteFounding::default();
    if faction == Faction::India {
        let on = |rule| !view.rule_experiments.rule_off(rule);
        if linked > 0 && on(FactionRule::IndiaNetwork) {
            founding.network = Some(FoundingChange {
                count: linked,
                percent: linked * data::INDIA_NETWORK_PERCENT_PER_CITY,
                yields: now - totals(0, capital, &wonders),
            });
        }
        let far = capital.filter(|d| *d > INDIA_CAPITAL_RADIUS);
        if let Some(distance) = far.filter(|_| on(FactionRule::IndiaCorruption)) {
            founding.corruption = Some(FoundingChange {
                count: distance,
                percent: data::india_distance_loss_percent(distance - INDIA_CAPITAL_RADIUS),
                yields: totals(linked, None, &wonders) - now,
            });
        }
    }
    for &wonder in &wonders {
        let rest: Vec<Wonder> = wonders.iter().copied().filter(|w| *w != wonder).collect();
        (founding.wonders).push((wonder, now - totals(linked, capital, &rest)));
    }
    (founding != SiteFounding::default()).then_some(founding)
}
