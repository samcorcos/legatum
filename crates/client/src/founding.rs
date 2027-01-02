//! What a city founded on a site would gain and lose on its first turn, from the player's own view.
//! `economy::city_totals_from_tiles` runs with and without each effect, so no formula is repeated here.
//! Like every amount shown before a choice (#4879), these are the city's own yields with nothing being
//! built, before roads share or carry anything: no project, no governor's boost, no Science conversion.
use crate::plan::{self, SimMapEdits};
use legatum_core::data::{self, INDIA_CAPITAL_RADIUS, INDIA_NETWORK_RADIUS};
use legatum_core::economy::{self, CityYieldInputs};
use legatum_core::experiments::FactionRule;
use legatum_core::kind_set::KindSet;
use legatum_core::settlement::{FoundingChange, SiteFounding};
use legatum_core::types::ScienceConversion;
use legatum_core::view::PlayerView;
use legatum_core::wonders::Wonder;
use legatum_core::{Faction, Hex, TechId, UnitKind, Yields};
use std::collections::BTreeSet;

/// A new city's population. Rome's veterans and overseas colonies start larger and get no amounts.
const POPULATION: i32 = 1;

/// The yields and the natural wonders of the land a new city would own. None when they could turn
/// out otherwise: a tile that decides them is unexplored, an enemy stands on one, or a city
/// founded the same turn (`founding`) may claim one.
fn land(
    view: &PlayerView,
    founder: UnitKind,
    pos: Hex,
    founding: &[Hex],
    known: &KindSet<TechId>,
) -> Option<(Yields, Vec<Wonder>)> {
    let faction = view.faction_of(view.me);
    let claims_second_ring = known.contains(&TechId::CodeOfLaws);
    let reach = if claims_second_ring { 2 } else { 1 };
    // The second-ring claim looks at deposits one ring farther out.
    let looks_at = if claims_second_ring { 3 } else { 1 };
    if founder != UnitKind::Settler
        || view.overseas(pos)
        // Whether roads join the city to the Silk Road is only known once it stands.
        || faction == Faction::Mongols
        || founding.iter().any(|h| h.distance(pos) <= 2 * reach)
        || (pos.within(looks_at).into_iter()).any(|h| view.tile(h).is_some_and(|t| !t.explored))
    {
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
            legatum_core::data::CITY_WORK_RADIUS,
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

    let wonders = (territory.iter())
        .filter_map(|&h| view.tile(h).and_then(|t| t.wonder))
        .collect();
    let tiles = plan::city_tile_totals(
        view,
        pos,
        legatum_core::data::CITY_WORK_RADIUS,
        &territory,
        faction,
        known,
        &edits,
    );
    Some((tiles, wonders))
}

/// `founding`: where the player's other founders are ordered to found a city this turn. India keeps
/// its percentages where an amount isn't certain. None when there is nothing to say here.
pub fn site_founding(
    view: &PlayerView,
    founder: UnitKind,
    pos: Hex,
    founding: &[Hex],
) -> Option<SiteFounding> {
    let faction = view.faction_of(view.me);
    let near = || pos.within(2).into_iter();
    if faction != Faction::India
        && !near().any(|h| view.tile(h).is_some_and(|t| t.wonder.is_some()))
    {
        return None;
    }
    let known: &KindSet<TechId> = &view.research.known.iter().copied().collect();
    let own = || (view.cities.iter()).filter(|c| c.owner == view.me);
    let capital = own().find(|c| c.is_capital).map(|c| c.pos.distance(pos));
    let linked = own()
        .filter(|c| c.occupied_from.is_none() && c.pos.distance(pos) <= INDIA_NETWORK_RADIUS)
        .count() as i32;
    let joining = (founding.iter())
        .filter(|h| h.distance(pos) <= INDIA_NETWORK_RADIUS)
        .count() as i32;
    let recursive_ai_percent = view.research.again.as_ref().map_or_else(
        || {
            let researched = known.contains(&TechId::RecursiveAi);
            legatum_core::recursive_ai::percent(view.rule_experiments, researched, 0)
        },
        |again| again.percent,
    );
    let totals = |tiles, india_neighbors, capital_distance, wonders: &[Wonder]| {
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
            converts_science: false,
            recursive_ai_percent,
            science_conversion: ScienceConversion::Gold,
            tomb_work: false,
            inca_food_upkeep: 0,
            corridor_export: 0,
            fertilized_farms: 0,
            sankore_deposits: 0,
            item: None,
            governor: false,
        };
        economy::city_totals_from_tiles(&inputs, tiles, |t| known.contains(&t))
    };
    let land = land(view, founder, pos, founding, known);
    // `effect`: what something changes in the city, by its number of linked cities. A city founded this
    // turn may join them or fail, so there is an amount only when that makes no difference.
    let amount = |effect: &dyn Fn(Yields, &[Wonder], i32) -> Yields| {
        let (tiles, wonders) = land.as_ref()?;
        let now = effect(*tiles, wonders, linked);
        (1..=joining)
            .all(|more| effect(*tiles, wonders, linked + more) == now)
            .then_some(now)
    };

    let mut found = SiteFounding::default();
    if faction == Faction::India {
        let on = |rule| !view.rule_experiments.rule_off(rule);
        if linked > 0 && on(FactionRule::IndiaNetwork) {
            found.network = Some(FoundingChange {
                count: linked,
                percent: linked * data::INDIA_NETWORK_PERCENT_PER_CITY,
                yields: amount(&|tiles, wonders, n| {
                    totals(tiles, n, capital, wonders) - totals(tiles, 0, capital, wonders)
                }),
            });
        }
        let far = capital.filter(|d| *d > INDIA_CAPITAL_RADIUS);
        if let Some(distance) = far.filter(|_| on(FactionRule::IndiaCorruption)) {
            found.corruption = Some(FoundingChange {
                count: distance,
                percent: data::india_distance_loss_percent(distance - INDIA_CAPITAL_RADIUS),
                yields: amount(&|tiles, wonders, n| {
                    totals(tiles, n, None, wonders) - totals(tiles, n, capital, wonders)
                }),
            });
        }
    }
    // The Royal Tomb takes the Food an Egyptian city doesn't eat.
    let tomb = (view.players.iter()).any(|p| p.id == view.me && p.tomb_work);
    for &wonder in land.iter().flat_map(|(_, wonders)| wonders) {
        let adds = amount(&|tiles, wonders, n| {
            let rest: Vec<Wonder> = wonders.iter().copied().filter(|w| *w != wonder).collect();
            totals(tiles, n, capital, wonders) - totals(tiles, n, capital, &rest)
        });
        if let Some(adds) = adds.filter(|adds| !tomb || adds.food == 0) {
            found.wonders.push((wonder, adds));
        }
    }
    (found != SiteFounding::default()).then_some(found)
}
