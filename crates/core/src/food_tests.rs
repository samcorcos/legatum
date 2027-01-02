use super::*;
use crate::diplomacy::ActiveFoodDeal;
use crate::game::blank_game;
use crate::hex::Hex;
use crate::rules::test_support::bare_city;
use crate::state::{GameSetup, Map};
use crate::types::{Faction, Terrain};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);

fn fixture(owners: &[PlayerId], net: &[i32]) -> (GameState, Harvest) {
    let mut setup = GameSetup::all_ai(12);
    setup.players.truncate(3);
    setup.players[0].faction = Faction::Rome;
    setup.deals = true;
    let mut state = blank_game(&setup, Map::new(40, 12, Terrain::Grassland));
    let mut yields = Harvest::new();
    let mut positions = vec![];
    for (idx, &owner) in owners.iter().enumerate() {
        let id = CityId(idx as u32 + 1);
        let pos = Hex::from_offset(3 + idx as i32 * 5, 5);
        let mut city = bare_city(id, owner, pos, idx == 0);
        city.population = 6;
        state.cities.insert(id, city);
        positions.push(pos);
        yields.insert(id, Yields::new(12 + net[idx], 0, 0, 0));
    }
    roads::connect(&mut state.map, positions[0], &positions[1..]);
    (state, yields)
}

#[test]
fn deficit_then_growth_with_replacement_tech_rates() {
    let (mut s, y) = fixture(&[A, A], &[20, -10]);
    for (tech, extra) in [
        (None, 1),
        (Some(TechId::Railways), 2),
        (Some(TechId::Refrigeration), 3),
    ] {
        if let Some(t) = tech {
            s.player_mut(A).techs.insert(t);
        }
        let changes = adjustments(&s, &y, None);
        assert_eq!(changes.values().sum::<i32>(), extra);
        assert!(changes[&CityId(2)] >= 10);
        assert!(changes[&CityId(1)] >= -10);
    }
    s.cities.get_mut(&CityId(2)).unwrap().resistance = 1;
    assert!(adjustments(&s, &y, None).is_empty());
}

#[test]
fn rotating_remainders_preserve_small_network_bonus() {
    let (mut s, y) = fixture(&[A, A], &[2, 0]);
    let mut growth = [0, 0];
    for turn in 1..=10 {
        s.turn = turn;
        let d = adjustments(&s, &y, None);
        for (idx, v) in growth.iter_mut().enumerate() {
            *v += d.get(&CityId(idx as u32 + 1)).copied().unwrap_or(0);
        }
    }
    assert_eq!(growth.iter().sum::<i32>(), 1);
    assert!((5..=6).contains(&growth[1]));
}

fn contract(s: &mut GameState, from: PlayerId, to: PlayerId, rate: i32) {
    s.diplomacy
        .as_mut()
        .unwrap()
        .food_deals
        .push(ActiveFoodDeal {
            from,
            to,
            food_per_turn: rate,
            turns_left: 30,
        });
}

#[test]
fn sales_draw_on_current_harvest_only_and_imports_cannot_be_resold() {
    let (mut s, y) = fixture(&[A, B, C], &[10, 0, 0]);
    s.cities.get_mut(&CityId(2)).unwrap().food_stored = 500;
    contract(&mut s, A, B, 11);
    contract(&mut s, B, C, 8);
    contract(&mut s, A, C, 1);
    let plan = Plan::new(&s, &y, None);
    assert_eq!(plan.transfers, vec![(A, B, 10)]);
    let d = adjustments(&s, &y, None);
    assert_eq!(d[&CityId(1)], -10);
    assert_eq!(d[&CityId(2)], 10);
    assert!(!d.contains_key(&CityId(3)));
}

#[test]
fn sales_protect_domestic_shortfalls_and_cannot_teleport_from_a_disconnected_city() {
    let (mut s, y) = fixture(&[A, A, B], &[20, -7, 0]);
    contract(&mut s, A, B, 30);
    let plan = Plan::new(&s, &y, None);
    assert_eq!(plan.transfers, vec![(A, B, 14)]);
    let d = adjustments(&s, &y, None);
    assert_eq!(d[&CityId(1)], -20);
    assert_eq!(d[&CityId(2)], 7);
    assert_eq!(d[&CityId(3)], 14);
    s.cities.get_mut(&CityId(1)).unwrap().pos = Hex::from_offset(35, 5);
    assert!(Plan::new(&s, &y, None).transfers.is_empty());
    assert!(adjustments(&s, &y, None).is_empty());
}

#[test]
fn a_tombs_builder_sends_no_food() {
    let (mut s, y) = fixture(&[A, A, B], &[20, -3, 0]);
    contract(&mut s, A, B, 4);
    s.player_mut(A).tomb_work = true;
    assert!(adjustments(&s, &y, None).is_empty());
}

#[test]
fn interrupted_sale_reserves_only_on_its_physical_network() {
    let (mut s, _) = fixture(&[A, B, C], &[0, 0, 0]);
    s.cities.get_mut(&CityId(1)).unwrap().population = 1;
    s.cities
        .get_mut(&CityId(1))
        .unwrap()
        .buildings
        .insert(crate::types::BuildingKind::Granary);
    let far = s.cities[&CityId(3)].pos;
    s.cities.get_mut(&CityId(3)).unwrap().pos = Hex::from_offset(35, 5);
    let available = exportable(&s, A, B);
    assert!(available > 0);
    contract(&mut s, A, C, 1);
    assert_eq!(exportable(&s, A, B), available);
    s.cities.get_mut(&CityId(3)).unwrap().pos = far;
    transit_war(&mut s, B, C);
    s.map.get_mut(Hex::from_offset(10, 5)).unwrap().owner = Some(B);
    assert_eq!(exportable(&s, A, B), available - 1);
    s.diplomacy.as_mut().unwrap().food_deals.clear();
    assert_eq!(exportable(&s, A, B), available);
}

fn transit_war(s: &mut GameState, a: PlayerId, b: PlayerId) {
    let (x, y) = (s.team_of(a), s.team_of(b));
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        if (r.a, r.b) == (x, y) || (r.a, r.b) == (y, x) {
            r.state = crate::diplomacy::RelationState::War;
        }
    }
}

#[test]
fn a_sale_cannot_expand_domestic_sharing_or_multiply_reciprocal_transfers() {
    let (mut s, y) = fixture(&[A, A, B], &[20, -18, 10]);
    let base = adjustments(&s, &y, None);
    contract(&mut s, A, B, 1);
    let after = adjustments(&s, &y, None);
    assert_eq!(after[&CityId(2)], base[&CityId(2)]);
    assert_eq!(after[&CityId(1)], base[&CityId(1)] - 1);
    contract(&mut s, B, A, 1);
    assert_eq!(
        adjustments(&s, &y, None).values().sum::<i32>(),
        base.values().sum::<i32>()
    );
    let (mut s, y) = fixture(&[A, B], &[20, 20]);
    contract(&mut s, A, B, 20);
    contract(&mut s, B, A, 20);
    assert!(adjustments(&s, &y, None).is_empty());
}

#[test]
fn buyers_enemy_cuts_off_only_the_unsafe_source() {
    let (mut s, y) = fixture(&[A, A, B], &[20, 2, 0]);
    transit_war(&mut s, B, C);
    s.map.get_mut(Hex::from_offset(5, 5)).unwrap().owner = Some(C);
    contract(&mut s, A, B, 10);
    assert_eq!(Plan::new(&s, &y, None).transfers, vec![(A, B, 2)]);
    let mut y = y;
    y.get_mut(&CityId(2)).unwrap().food = 12;
    assert!(Plan::new(&s, &y, None).transfers.is_empty());
}

#[test]
fn forecast_ignores_foreign_orders_harvest_and_third_party_deals() {
    let (mut s, mut y) = fixture(&[A, B, C], &[20, 0, 0]);
    for i in 0..s.map.len() {
        s.player_mut(B).explored.set(i);
    }
    contract(&mut s, A, C, 19);
    contract(&mut s, A, B, 8);
    assert_eq!(effective_food_transfers_visible(&s, B), vec![(A, B, 8)]);
    let before = adjustments(&s, &y, Some(B));
    assert_eq!(before[&CityId(2)], 8);
    y.get_mut(&CityId(1)).unwrap().food = 0;
    s.player_mut(A).tomb_work = true;
    s.diplomacy.as_mut().unwrap().food_deals.remove(0);
    assert_eq!(adjustments(&s, &y, Some(B)), before);
    assert_eq!(effective_food_transfers_visible(&s, B), vec![(A, B, 8)]);
    assert!(adjustments(&s, &y, None).is_empty());
}

#[test]
fn only_an_unblocked_egyptian_build_diverts_the_surplus() {
    use crate::types::{BuildingKind, ProductionItem};
    let (mut s, y) = fixture(&[A, A], &[20, -8]);
    s.player_mut(A).faction = Faction::Egypt;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::EgyptNile);
    s.cities.get_mut(&CityId(1)).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Granary,
    });
    assert!(adjustments(&s, &y, None).is_empty());
    s.cities.get_mut(&CityId(1)).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Forge,
    });
    assert!(adjustments(&s, &y, None)[&CityId(2)] >= 8);
}

#[test]
fn voluntary_sales_rotate_across_eligible_donors() {
    let (mut s, y) = fixture(&[A, A, B], &[10, 10, 0]);
    contract(&mut s, A, B, 1);
    for turn in [2, 3] {
        s.turn = turn;
        let plan = Plan::new(&s, &y, None);
        let net = plan
            .networks
            .values()
            .find(|n| n.cities.len() == 2)
            .unwrap();
        assert_eq!(net.cities[(turn % 2) as usize].retained_sale, 1);
        assert_eq!(net.cities[1 - (turn % 2) as usize].retained_sale, 0);
    }
}

#[test]
fn buyers_private_orders_never_change_export_or_contract_capacity() {
    use crate::types::{BuildingKind, ProductionItem};
    let (mut s, y) = fixture(&[A, B, C], &[10, 0, 0]);
    let seller = s.cities.get_mut(&CityId(1)).unwrap();
    seller.population = 1;
    seller.buildings.insert(BuildingKind::Granary);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
    }
    let capacity = exportable(&s, A, B);
    assert!(capacity > 0);
    let assert_capacity = |state: &GameState| {
        assert_eq!(exportable(state, A, B), capacity);
        assert_eq!(exportable_visible(state, A, B, A), capacity);
        let mut active = state.clone();
        contract(&mut active, A, B, 1);
        assert_eq!(exportable(&active, A, C), capacity - 1);
        assert_eq!(exportable_visible(&active, A, C, A), capacity - 1);
        assert_eq!(Plan::new(&active, &y, None).transfers, vec![(A, B, 1)]);
        assert_eq!(
            adjustments(&active, &y, None),
            BTreeMap::from([(CityId(1), -1)])
        );
    };
    s.player_mut(B).tomb_work = true;
    assert_capacity(&s);
    s.player_mut(B).tomb_work = false;
    s.player_mut(B).faction = Faction::Egypt;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::EgyptNile);
    s.cities.get_mut(&CityId(2)).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Granary,
    });
    assert_capacity(&s);
}

#[test]
fn pending_and_queued_peace_food_compete_with_trade() {
    use crate::{
        Order,
        diplomacy::{self, PeaceProposal, ProposalId, TreatyKind},
    };
    let (mut s, _) = fixture(&[A, B, C], &[0, 0, 0]);
    let seller = s.cities.get_mut(&CityId(1)).unwrap();
    seller.population = 1;
    seller.buildings.insert(crate::types::BuildingKind::Granary);
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
    }
    transit_war(&mut s, A, C);
    let cap = exportable(&s, A, B);
    assert!(cap > 0);
    let sale = |to, kind, food_per_turn| Order::ProposeTreaty {
        to,
        kind,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn,
        resources: vec![],
    };
    let peace = sale(s.team_of(C), TreatyKind::Peace, cap);
    let trade = sale(s.team_of(B), TreatyKind::Trade, 1);
    assert!(diplomacy::check_order(&s, A, &peace).is_ok());
    assert!(diplomacy::check_order(&s, A, &trade).is_ok());
    let errors = diplomacy::validate_orders(&s, A, &[peace, trade.clone()]);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("Food"), "{errors:?}");
    let from = s.team_of(A);
    let to = s.team_of(C);
    s.diplomacy.as_mut().unwrap().proposals.push(PeaceProposal {
        settlement: None,
        explanation: None,
        id: ProposalId(1),
        kind: TreatyKind::Peace,
        from,
        to,
        proposer: A,
        created_turn: 1,
        respond_by: 2,
        relation_version: 0,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: cap,
        resources: vec![],
        consents: vec![from],
        needs: vec![],
        required_teams: vec![],
    });
    assert!(
        diplomacy::check_order(&s, A, &trade)
            .unwrap_err()
            .contains("Food")
    );
}

#[test]
fn an_occupied_city_does_not_draw_from_the_shared_harvest() {
    let (mut s, y) = fixture(&[A, A], &[20, -10]);
    assert!(adjustments(&s, &y, None)[&CityId(2)] >= 10);
    s.cities.get_mut(&CityId(2)).unwrap().occupied_from = Some(B);
    assert!(adjustments(&s, &y, None).is_empty());
}

/// #3695: the buyer's forecast shows the Food that really arrives, partial deliveries included,
/// and trying orders out never looks at the true map again.
#[test]
fn a_buyers_view_shows_the_food_that_arrives_not_the_promise() {
    let (mut s, _) = fixture(&[B, A, A], &[0, 0, 0]);
    let rich = s.cities.get_mut(&CityId(3)).unwrap();
    rich.population = 1;
    rich.buildings.insert(crate::types::BuildingKind::Granary);
    transit_war(&mut s, A, C);
    s.cities.get_mut(&CityId(2)).unwrap().population = 1;
    contract(&mut s, A, B, 30);
    for i in 0..s.map.len() {
        s.player_mut(B).explored.set(i);
    }
    let arrives = |s: &GameState| -> (i32, i32, i32) {
        let v = crate::player_view(s, B);
        assert!(v.diplomacy.blocked_partners.is_empty());
        let settled: i32 = effective_food_transfers(s).iter().map(|t| t.2).sum();
        let told = v.diplomacy.effective_food_transfers.iter();
        let city = v.cities.iter().find(|c| c.id == CityId(1)).unwrap();
        let shared = city.detail.as_ref().unwrap().shared_food;
        (settled, told.map(|t| t.1).sum(), shared)
    };
    let (whole, told, shared) = arrives(&s);
    assert!(whole > 0 && whole < 30, "{whole}");
    assert_eq!((told, shared), (whole, whole));
    // Hostile to the seller only, and out of the buyer's sight, between the seller's two cities.
    let at = Hex::from_offset(11, 5);
    assert!(s.map.is_road(at));
    crate::game::spawn_unit(&mut s, C, crate::types::UnitKind::Spearman, at);
    let (part, told, shared) = arrives(&s);
    assert!(part < whole, "{part} {whole}");
    assert_eq!((told, shared), (part, part));
}

/// The deal runs by a road the buyer has never seen: the Food still shows.
#[test]
fn food_by_an_unseen_road_is_counted() {
    let (mut s, _) = fixture(&[B, A], &[0, 0]);
    let seller = s.cities.get_mut(&CityId(2)).unwrap();
    seller.population = 1;
    seller.buildings.insert(crate::types::BuildingKind::Granary);
    contract(&mut s, A, B, 1);
    let v = crate::player_view(&s, B);
    assert!(v.diplomacy.commercial_partners.is_empty());
    assert_eq!(v.diplomacy.effective_food_transfers, vec![(A, 1)]);
    let shared = |c: &crate::view::CityView| c.detail.as_ref().map(|d| d.shared_food);
    assert_eq!(v.cities.iter().find_map(shared), Some(1));
}

/// Both sides of one shipment read the same total, whoever the hidden unit is hostile to.
#[test]
fn a_sellers_view_shows_the_food_that_leaves_not_the_promise() {
    let (mut s, _) = fixture(&[B, A, A], &[0, 0, 0]);
    let far = s.cities.get_mut(&CityId(3)).unwrap();
    far.population = 1;
    far.pos = Hex::from_offset(20, 5);
    far.buildings.insert(crate::types::BuildingKind::Granary);
    let far = far.pos;
    s.cities.get_mut(&CityId(2)).unwrap().population = 3;
    roads::connect(&mut s.map, Hex::from_offset(3, 5), &[far]);
    for h in far.neighbors() {
        let t = s.map.get_mut(h).unwrap();
        (t.owner, t.city) = (Some(A), Some(CityId(3)));
        t.terrain_improvement = Some(crate::types::ImprovementKind::Farm);
    }
    transit_war(&mut s, B, C);
    contract(&mut s, A, B, 3);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
        s.player_mut(B).explored.set(i);
    }
    let told = |s: &GameState, p| -> i32 {
        let v = crate::player_view(s, p);
        assert!(v.diplomacy.blocked_partners.is_empty());
        let moved = v.diplomacy.effective_food_transfers.iter();
        moved.map(|t| t.1).sum()
    };
    let actual = |s: &GameState| effective_food_transfers(s).iter().map(|t| t.2).sum::<i32>();
    let open = actual(&s);
    assert!(open > 0);
    assert_eq!((told(&s, A), told(&s, B)), (-open, open));
    let at = Hex::from_offset(14, 5);
    assert!(s.map.is_road(at));
    crate::game::spawn_unit(&mut s, C, crate::types::UnitKind::Spearman, at);
    let left = actual(&s);
    assert!(left < open);
    assert_eq!((told(&s, A), told(&s, B)), (-left, left));
    let v = crate::player_view(&s, A);
    assert_eq!(v.diplomacy.food_sent_fixed, vec![B]);
    let own = v.cities.iter().filter(|c| c.owner == A);
    let shared: i32 = own.map(|c| c.detail.as_ref().unwrap().shared_food).sum();
    let kept: i32 = {
        let mut free = s.clone();
        free.diplomacy.as_mut().unwrap().food_deals.clear();
        let v = crate::player_view(&free, A);
        let own = v.cities.iter().filter(|c| c.owner == A);
        own.map(|c| c.detail.as_ref().unwrap().shared_food).sum()
    };
    assert_eq!(shared, kept - left);
}

/// Two cities that share Food by a road that is cut out of sight: the near one, freed from feeding
/// the far one, sells what the seller thinks it needs at home (review of #3705).
#[test]
fn a_hidden_split_at_home_does_not_hide_a_sale() {
    let (mut s, _) = fixture(&[B, A, A], &[0, 0, 0]);
    let far = Hex::from_offset(20, 5);
    s.cities.get_mut(&CityId(3)).unwrap().pos = far;
    s.cities.get_mut(&CityId(3)).unwrap().population = 10;
    let near = s.cities.get_mut(&CityId(2)).unwrap();
    near.population = 1;
    near.buildings.insert(crate::types::BuildingKind::Granary);
    roads::connect(&mut s.map, Hex::from_offset(3, 5), &[far]);
    transit_war(&mut s, A, C);
    for p in [A, B] {
        for i in 0..s.map.len() {
            s.player_mut(p).explored.set(i);
        }
    }
    let shared = |s: &GameState| -> i32 {
        let v = crate::player_view(s, A);
        let own = v.cities.iter().filter(|c| c.owner == A);
        own.map(|c| c.detail.as_ref().unwrap().shared_food).sum()
    };
    let free = shared(&s);
    contract(&mut s, A, B, 1);
    assert!(effective_food_transfers(&s).is_empty());
    assert_eq!(shared(&s), free);
    let at = Hex::from_offset(14, 5);
    assert!(s.map.is_road(at));
    crate::game::spawn_unit(&mut s, C, crate::types::UnitKind::Spearman, at);
    assert_eq!(effective_food_transfers(&s), vec![(A, B, 1)]);
    let (seller, buyer) = (crate::player_view(&s, A), crate::player_view(&s, B));
    assert!(seller.units.iter().all(|u| u.owner != C));
    assert_eq!(seller.diplomacy.effective_food_transfers, vec![(B, -1)]);
    assert_eq!(buyer.diplomacy.effective_food_transfers, vec![(A, 1)]);
    assert_eq!(seller.diplomacy.food_sent_fixed, vec![B]);
    assert!(seller.diplomacy.blocked_partners.is_empty());
    assert_eq!(shared(&s), free - 1);
    let carried = seller.caravans.iter().filter(|c| {
        c.path.last()
            == s.map
                .index(Hex::from_offset(3, 5))
                .map(|i| i as u32)
                .as_ref()
    });
    assert_eq!(carried.map(|c| c.load).sum::<i32>(), 1);
}

/// The ends and loads of the viewer's caravans, by the forecast's own plan.
fn drawn(s: &GameState, y: &Harvest) -> Vec<(u32, u32, i32)> {
    use crate::caravans::{Caravan, caravans, trades};
    let (flows, legs) = flows_and_legs(s, y, Some(A));
    let own = (flows.into_iter())
        .filter(|f| s.cities[&f.0].owner == A)
        .collect();
    let sight = roads::CommercialSight::new(s, Some(A));
    let known = s.cities.keys().copied().collect();
    let city = |i: u32| {
        let at = s.map.hex_at(i as usize);
        s.cities.values().find(|c| c.pos == at).unwrap().id.0
    };
    let ends = |r: &Caravan| (city(r.path[0]), city(*r.path.last().unwrap()), r.load);
    let trades = trades(A, legs);
    let mut rows: Vec<_> = (caravans(s, A, &sight, &own, &trades, &BTreeMap::new(), &[], &known)
        .iter())
    .map(|s| ends(&s.caravan))
    .collect();
    rows.sort_unstable();
    rows
}

/// A city that spends its surplus on an Egyptian build shares in no network, so the Food bought there goes no farther.
#[test]
fn food_bought_for_a_city_that_shares_none_ends_there() {
    use crate::types::{BuildingKind, ProductionItem};
    let (mut s, y) = fixture(&[B, A, A, A], &[10, 0, 20, -11]);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
    }
    // The partner's enemy holds the road past city 2, which stays open to A.
    transit_war(&mut s, B, C);
    s.map.get_mut(Hex::from_offset(10, 5)).unwrap().owner = Some(C);
    contract(&mut s, B, A, 10);
    // While city 2 shares, what comes in there goes on.
    let pooled = drawn(&s, &y);
    assert!(pooled.contains(&(1, 2, 10)), "{pooled:?}");
    assert!(pooled.iter().any(|r| r.0 == 2), "{pooled:?}");
    s.player_mut(A).faction = Faction::Egypt;
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::EgyptNile);
    s.cities.get_mut(&CityId(2)).unwrap().producing = Some(ProductionItem::Building {
        building: BuildingKind::Granary,
    });
    assert_eq!(drawn(&s, &y), [(1, 2, 10), (3, 4, 11)]);
}

/// Two road networks that never meet, each to a city of the partner. The caravans take the one that the Food takes.
#[test]
fn caravans_take_the_network_that_supplies_or_gets_the_food() {
    let (mut s, _) = fixture(&[A, B, A, B], &[0; 4]);
    s.map = Map::new(40, 12, Terrain::Grassland);
    // The north road is the longer one.
    let places = [(3, 2), (15, 2), (3, 9), (8, 9)].map(|(x, y)| Hex::from_offset(x, y));
    for (city, pos) in s.cities.values_mut().zip(places) {
        city.pos = pos;
    }
    roads::connect(&mut s.map, places[0], &places[1..2]);
    roads::connect(&mut s.map, places[2], &places[3..]);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
    }
    let yields = |north: i32| -> Harvest {
        let food = [12 + north, 12, 12, 12];
        (1..)
            .map(CityId)
            .zip(food.map(|f| Yields::new(f, 0, 0, 0)))
            .collect()
    };
    contract(&mut s, A, B, 10);
    assert_eq!(drawn(&s, &yields(10)), [(1, 2, 10)]);
    assert!(drawn(&s, &yields(0)).is_empty(), "nothing to sell");
    s.diplomacy.as_mut().unwrap().food_deals.clear();
    contract(&mut s, B, A, 10);
    let d = adjustments(&s, &yields(0), Some(A));
    assert_eq!(d.get(&CityId(1)), Some(&10), "the forecast's own choice");
    assert_eq!(drawn(&s, &yields(0)), [(2, 1, 10)]);
}

/// The seller has not seen the road that joins its own cities, so it can't explain the bonus that
/// sharing earns there. The total is still what settlement sends (review of #3705).
#[test]
fn a_bonus_earned_out_of_sight_counts_in_the_sale() {
    let (mut s, _) = fixture(&[A, B, A], &[0, 0, 0]);
    let places = [(3, 6), (15, 6), (3, 16)].map(|(x, y)| Hex::from_offset(x, y));
    s.map = Map::new(40, 20, Terrain::Grassland);
    for (city, pos) in s.cities.values_mut().zip(places) {
        city.pos = pos;
        city.population = 3;
        city.buildings.insert(crate::types::BuildingKind::Granary);
    }
    for id in [CityId(1), CityId(3)] {
        for h in s.cities[&id].pos.neighbors() {
            let t = s.map.get_mut(h).unwrap();
            (t.owner, t.city) = (Some(A), Some(id));
            t.terrain_improvement = Some(crate::types::ImprovementKind::Farm);
        }
    }
    roads::connect(&mut s.map, places[0], &places[1..]);
    s.player_mut(A).techs.extend(TechId::ALL);
    for p in [A, B] {
        let all = crate::bitset::BitSet::new(s.map.len());
        s.player_mut(p).explored = all;
        s.player_mut(p).tile_memory = vec![None; s.map.len()];
        for i in 0..s.map.len() {
            // Between the two cities' sight.
            if p == B || s.map.hex_at(i).to_offset().1 != 11 {
                s.player_mut(p).explored.set(i);
            }
        }
    }
    let rate = exportable(&s, A, B);
    assert!(rate > exportable_visible(&s, A, B, A), "no hidden bonus");
    contract(&mut s, A, B, rate);
    assert_eq!(effective_food_transfers(&s), vec![(A, B, rate)]);
    let seller = crate::player_view(&s, A);
    let buyer = crate::player_view(&s, B);
    assert_eq!(seller.diplomacy.effective_food_transfers, vec![(B, -rate)]);
    assert_eq!(buyer.diplomacy.effective_food_transfers, vec![(A, rate)]);
    // The cities give what they have, and the client's projection says the same.
    let shared: BTreeMap<_, _> = (seller.cities.iter().filter(|c| c.owner == A))
        .map(|c| (c.id, c.detail.as_ref().unwrap().shared_food))
        .collect();
    let yields = harvest(&s, &BTreeSet::from([A]), Some(A), None);
    let at = |id: &CityId| s.map.index(s.cities[id].pos).unwrap();
    let sources: Vec<_> = (yields.iter())
        .map(|(id, y)| (*id, at(id), y.food - s.cities[id].population * FOOD_PER_POP))
        .collect();
    let ends: Vec<_> = sources.iter().map(|c| c.1).collect();
    let roads: Vec<_> = (s.map.tiles.iter())
        .map(|t| t.is_road().then_some(0))
        .collect();
    let sight = roads::CommercialSight::new(&s, Some(A));
    let client = viewer_adjustments_from(
        s.turn,
        bonus_percent(&s, A),
        None,
        &sources,
        &sight.components(&s, A, A),
        &ends,
        &[ViewerFoodDeal {
            outgoing: true,
            amount: rate,
            both: roads,
            partner_endpoints: ends.clone(),
            fixed: true,
        }],
    );
    assert_eq!(client, shared);
    assert!(sources.iter().all(|c| c.2 + shared[&c.0] >= 0));
}

/// Sends each partner the most that `v` lets its player offer. Returns how many offers that made.
fn what_the_view_offers_is_valid(s: &GameState, v: &crate::PlayerView, case: i32) -> u32 {
    use crate::diplomacy::{RelationState, ResourceTerm, TreatyKind};
    use crate::industry::SupplyKind::Iron;
    let d = &v.diplomacy;
    let spare = |p: PlayerId| d.spare_supply.get(&p).and_then(|s| s.get(&Iron)).copied();
    // As `free_gpt` in the client.
    let owed = d.gpt_deals.iter();
    let owed = owed.filter(|g| g.from == v.me && d.blocked_partners.contains(&g.to));
    let gpt = v.economy.gold_per_turn.total - owed.map(|g| g.gold_per_turn).sum::<i32>();
    let gpt = gpt.min(d.offer_gpt_cap.unwrap_or(i32::MAX));
    let mut made = 0;
    for &q in &d.commercial_partners {
        let (us, them) = (s.team_of(v.me), s.team_of(q));
        let all = s.diplomacy.as_ref().unwrap();
        if all.relation(us, them).unwrap().state != RelationState::Peace {
            continue;
        }
        let food = d
            .exportable_food
            .iter()
            .find(|o| o.0 == q)
            .map_or(0, |o| o.1);
        let (sell, buy) = (spare(v.me).unwrap_or(0), spare(q).unwrap_or(0));
        for (food, gpt, iron) in [(food, 0, 0), (0, gpt, 0), (0, 0, sell), (0, 0, -buy)] {
            if food <= 0 && gpt <= 0 && iron == 0 {
                continue;
            }
            let order = crate::Order::ProposeTreaty {
                to: them,
                kind: TreatyKind::Trade,
                gold: 0,
                gold_per_turn: gpt,
                food_per_turn: food,
                resources: (iron != 0)
                    .then_some(ResourceTerm {
                        resource: Iron,
                        amount: iron,
                    })
                    .into_iter()
                    .collect(),
            };
            let told = crate::rules::validate_orders(s, v.me, std::slice::from_ref(&order));
            assert!(
                told.is_empty(),
                "case {case}, {:?}: {order:?} {told:?}",
                v.me
            );
            made += 1;
        }
    }
    made
}

/// Both sides of every running deal read what settlement does, whatever they have seen of the
/// roads, the cities and the units on them.
#[test]
fn every_partys_view_agrees_with_settlement() {
    use crate::resources::Resource;
    let mut seed = 1u32;
    let mut roll = move |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 12) % n
    };
    let (mut odd, mut cut, mut offered) = (0, 0, 0);
    for case in 0..800 {
        let owners: Vec<_> = (0..7)
            .map(|k| {
                if k < 3 {
                    PlayerId(k)
                } else {
                    PlayerId(roll(3) as u8)
                }
            })
            .collect();
        let (mut s, _) = fixture(&owners, &[0; 7]);
        // Two road nets, which can meet, over three rows of cities.
        let places: Vec<_> = (0..7)
            .map(|k| Hex::from_offset(3 + k * 5, [2, 6, 9][roll(3) as usize]))
            .collect();
        s.map = Map::new(40, 12, Terrain::Grassland);
        for (city, &pos) in s.cities.values_mut().zip(&places) {
            city.pos = pos;
        }
        for _ in 0..2 {
            let hub = places[roll(7) as usize];
            let ends: Vec<_> = (places.iter().copied())
                .filter(|&p| p != hub && roll(2) == 0)
                .collect();
            roads::connect(&mut s.map, hub, &ends);
        }
        let techs = crate::eras::TECHS
            .iter()
            .filter(|t| t.era <= 6)
            .map(|t| t.id);
        let techs: Vec<_> = techs.collect();
        let teams = s.teams();
        s.diplomacy.as_mut().unwrap().meet_all(&teams);
        for p in [A, B, C] {
            s.player_mut(p).gold = roll(30) as i32;
            s.player_mut(p).techs.extend(techs.iter().copied());
            let iron = roll(30) as i32;
            let kind = crate::industry::SupplyKind::Iron;
            crate::rules::test_support::stock(&mut s, p, &[(kind, iron)]);
            for i in 0..s.map.len() {
                if roll(12) > 0 {
                    s.player_mut(p).explored.set(i);
                }
            }
        }
        for id in s.cities.keys().copied().collect::<Vec<_>>() {
            let owner = s.cities[&id].owner;
            let c = s.cities.get_mut(&id).unwrap();
            c.population = 1 + roll(12) as i32;
            c.buildings.insert(crate::types::BuildingKind::Granary);
            c.resistance = u32::from(roll(12) == 0) as _;
            for h in s.cities[&id].pos.neighbors() {
                let farm = roll(2) == 0;
                let iron = roll(8) == 0;
                let t = s.map.get_mut(h).unwrap();
                (t.owner, t.city) = (Some(owner), Some(id));
                t.terrain_improvement = farm.then_some(crate::types::ImprovementKind::Farm);
                t.improved = farm || iron;
                t.resource = iron.then_some(Resource::Iron);
            }
        }
        // Cities seen razing, some of which have stopped since.
        for c in s.cities.values_mut() {
            c.razing = roll(8) == 0;
        }
        crate::visibility::update_explored(&mut s);
        for c in s.cities.values_mut() {
            c.razing &= roll(2) == 0;
        }
        if roll(2) == 0 {
            transit_war(&mut s, [A, B][roll(2) as usize], C);
        }
        let paved: Vec<_> = (0..s.map.len())
            .map(|i| s.map.hex_at(i))
            .filter(|&h| s.map.is_road(h))
            .collect();
        for _ in 0..roll(4).min(paved.len() as u32) {
            let at = paved[roll(paved.len() as u32) as usize];
            if s.city_at(at).is_none() && s.units.values().all(|u| u.pos != at) {
                crate::game::spawn_unit(&mut s, C, crate::types::UnitKind::Spearman, at);
            }
        }
        for _ in 0..3 {
            let from = roll(3) as u8;
            let to = (from + 1 + roll(2) as u8) % 3;
            let (from, to) = (PlayerId(from), PlayerId(to));
            contract(&mut s, from, to, 1 + roll(20) as i32);
            let d = s.diplomacy.as_mut().unwrap();
            d.gpt_deals.push(crate::diplomacy::ActiveGptDeal {
                from: to,
                to: from,
                gold_per_turn: 1 + roll(30) as i32,
                turns_left: 10,
            });
        }
        let sums = |food: Vec<Transfer>| {
            let mut sums: BTreeMap<_, i32> = BTreeMap::new();
            for (from, to, n) in food {
                *sums.entry((from, to)).or_default() += n;
            }
            sums.retain(|_, n| *n != 0);
            sums
        };
        let forecast = |s: &GameState, p| sums(effective_food_transfers_visible(s, p));
        let truth = sums(effective_food_transfers(&s));
        for p in [A, B, C] {
            let mut real = truth.clone();
            real.retain(|k, _| k.0 == p || k.1 == p);
            let mut told = forecast(&crate::deal_start::DealStart::carried(&s, p), p);
            told.retain(|k, _| k.0 == p || k.1 == p);
            assert_eq!(told, real, "case {case}, {p:?}");
            let mut known = forecast(&s, p);
            known.retain(|k, _| k.0 == p || k.1 == p);
            odd += u32::from(known != real);
            // The whole view is slow to build, so only some cases check that it says the same.
            if case % 16 == 0 {
                let v = crate::player_view(&s, p);
                offered += what_the_view_offers_is_valid(&s, &v, case);
                let v = v.diplomacy;
                for q in [A, B, C].into_iter().filter(|&q| q != p) {
                    let food = v.effective_food_transfers.iter().filter(|t| t.0 == q);
                    let n = |a, b| real.get(&(a, b)).copied().unwrap_or(0);
                    assert_eq!(food.map(|t| t.1).sum::<i32>(), n(q, p) - n(p, q));
                    cut += u32::from(v.blocked_partners.contains(&q));
                }
            }
        }
    }
    let tame = odd < 50 || cut < 20 || offered < 50;
    assert!(!tame, "{odd} {cut} {offered}");
}

/// A long, straight road with one productive city. A and B have explored the
/// whole road, C only sees it when a scout is present.
fn caravan_road(buyer: PlayerId) -> GameState {
    let (mut s, _) = fixture(&[A, buyer], &[0; 2]);
    let first = Hex::from_offset(3, 5);
    let last = Hex::from_offset(25, 5);
    s.cities.get_mut(&CityId(2)).unwrap().pos = last;
    let rich = s.cities.get_mut(&CityId(1)).unwrap();
    rich.population = 1;
    rich.buildings.insert(crate::types::BuildingKind::Granary);
    for h in first.neighbors() {
        let t = s.map.get_mut(h).unwrap();
        (t.owner, t.city) = (Some(A), Some(CityId(1)));
        t.terrain_improvement = Some(crate::types::ImprovementKind::Farm);
    }
    roads::connect(&mut s.map, first, &[last]);
    for i in 0..s.map.len() {
        s.player_mut(A).explored.set(i);
        s.player_mut(B).explored.set(i);
    }
    s
}

#[test]
fn caravans_show_a_trade_once_and_only_its_visible_stretches() {
    use crate::{UnitKind, game::spawn_unit, view};
    let mut s = caravan_road(B);
    s.player_mut(A).techs.extend(TechId::ALL);
    contract(&mut s, A, B, 3);
    let at = |x| Hex::from_offset(x, 5);
    let scout = spawn_unit(&mut s, C, UnitKind::Scout, at(9));
    let other = spawn_unit(&mut s, C, UnitKind::Scout, at(19));
    let public = view::public_view(&s);
    let watching = view::player_view_with(&s, C, &public);
    let routes = &watching.caravans;
    assert_eq!(routes.len(), 2, "{routes:?}");
    let payload = serde_json::to_value(&watching).unwrap();
    for (x, route) in [9, 19].into_iter().zip(routes) {
        let path: Vec<_> = (3..=25)
            .map(|x| s.map.index(at(x)).unwrap() as u32)
            .filter(|&i| {
                watching.tiles[i as usize].visible && s.map.hex_at(i as usize).distance(at(x)) < 5
            })
            .collect();
        assert!(path.len() >= 2);
        assert_eq!(route.path, path);
    }
    let era = s.era_of(A);
    assert_ne!(era, s.era_of(B));
    assert_eq!(
        payload["caravans"],
        serde_json::json!([
            {"path": routes[0].path, "load": 4, "era": era},
            {"path": routes[1].path, "load": 4, "era": era}
        ])
    );
    for party in [A, B] {
        let own = view::player_view_with(&s, party, &public).caravans;
        assert_eq!(own, crate::player_view(&s, party).caravans);
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].path.len(), own[0].load), (23, 3));
    }
    assert!(
        view::player_view_detail(&s, C, &public, view::ViewDetail::Decisions)
            .caravans
            .is_empty()
    );
    let mut blocked = s.clone();
    transit_war(&mut blocked, A, C);
    assert!(crate::player_view(&blocked, C).caravans.is_empty());
    s.units.remove(&scout);
    s.units.remove(&other);
    for i in 0..s.map.len() {
        s.player_mut(C).explored.set(i);
    }
    let fog = crate::player_view(&s, C);
    assert!(serde_json::to_value(fog).unwrap().get("caravans").is_none());
    assert_eq!(view::observer_view_for(&s, C).caravans[0].path.len(), 23);
}

#[test]
fn caravans_show_teammates_sharing_food_and_leave_idle_roads_empty() {
    let mut s = caravan_road(A);
    s.player_mut(C).team = s.team_of(A);
    let own = crate::player_view(&s, A);
    assert_eq!(own.caravans.len(), 1);
    let ally = crate::player_view(&s, C);
    assert_eq!(ally.caravans.len(), 2);
    for route in &ally.caravans {
        assert!(route.path.iter().all(|&i| ally.tiles[i as usize].visible));
        assert!(
            own.caravans[0]
                .path
                .windows(route.path.len())
                .any(|part| part == route.path)
        );
    }
    s.cities.get_mut(&CityId(1)).unwrap().resistance = 1;
    assert!(crate::player_view(&s, C).caravans.is_empty());
}

/// Cities of A with no roads, all of A's land explored.
fn unlinked(net: &[i32]) -> (GameState, Harvest) {
    let (mut s, y) = fixture(&vec![A; net.len()], net);
    s.map.tiles.iter_mut().for_each(|t| t.road = 0);
    for i in 0..s.map.tiles.len() {
        s.player_mut(A).explored.set(i);
    }
    (s, y)
}

fn link(s: &mut GameState, from: u32, to: u32) {
    let at = |s: &GameState, id| s.cities[&CityId(id)].pos;
    let (from, to) = (at(s, from), at(s, to));
    roads::connect(&mut s.map, from, &[to]);
}

/// What Roadworks in `city` promise, and what they bring over ten turns at the same harvest.
fn promised_and_brought(s: &GameState, y: &Harvest, city: u32) -> (i32, i32) {
    let mut forecast = RoadForecast::new(s, A);
    forecast.yields = y.clone();
    forecast.tenths = forecast.pooled(None).1;
    let promised = forecast.with_roadworks(CityId(city), 0, |r| r.food);
    let ten_turns = |mut s: GameState| -> i32 {
        let of = |turn| {
            s.turn = turn;
            adjustments(&s, y, None).values().sum::<i32>()
        };
        (1..=10).map(of).sum()
    };
    let mut built = s.clone();
    roads::extend_from(&mut built, CityId(city), true);
    assert_ne!(built.map, s.map);
    (promised, ten_turns(built) - ten_turns(s.clone()))
}

#[test]
fn roadworks_promise_what_sharing_adds_on_average() {
    // Two networks that each share 5 Food already earn half a Food each, so joining them adds nothing.
    let (mut s, y) = unlinked(&[10, 0, 10, 0]);
    link(&mut s, 1, 2);
    link(&mut s, 3, 4);
    assert_eq!(promised_and_brought(&s, &y, 2), (0, 0));
    // Less than 1 Food a turn is no promise.
    let (s, y) = unlinked(&[10, 0]);
    assert_eq!(promised_and_brought(&s, &y, 2), (0, 5));
    // 22 Food shared, at +10%.
    let (s, y) = unlinked(&[24, 20, 0]);
    assert_eq!(promised_and_brought(&s, &y, 2), (2, 22));
}

/// Two worlds that differ only where the empire has not looked give the same forecast.
#[test]
fn a_road_forecast_never_shows_unexplored_land() {
    // The third city is beyond the gap, so its Food counts only where the gap can be crossed.
    let (s, y) = unlinked(&[24, 0, 20]);
    let gap = Hex::from_offset(10, 5);
    let blocked = |explored: bool| {
        let mut s = s.clone();
        if !explored {
            let mut seen = crate::bitset::BitSet::new(s.map.tiles.len());
            for (i, _) in s.map.tiles.iter().enumerate() {
                if i % s.map.width as usize != 10 {
                    seen.set(i);
                }
            }
            s.player_mut(A).explored = seen;
        }
        let food = |s: &GameState| {
            let mut f = RoadForecast::new(s, A);
            f.yields = y.clone();
            f.tenths = f.pooled(None).1;
            f.with_roadworks(CityId(2), 0, |r| (r.shares, r.food))
        };
        let open = food(&s);
        // A wall of sea down the whole column, a rival city on it, and a road.
        for row in 0..s.map.height {
            let i = s.map.index(Hex::from_offset(10, row)).unwrap();
            s.map.tiles[i].terrain = Terrain::Ocean;
        }
        let shut = food(&s);
        let i = s.map.index(gap).unwrap();
        s.map.tiles[i].terrain = Terrain::Grassland;
        s.map.tiles[i].road = 0x3f;
        s.cities
            .insert(CityId(9), bare_city(CityId(9), B, gap, true));
        [open, shut, food(&s)]
    };
    let [open, shut, rival] = blocked(false);
    assert_eq!((open, rival), (shut, shut));
    let [open, shut, _] = blocked(true);
    assert_ne!(open, shut);
}
