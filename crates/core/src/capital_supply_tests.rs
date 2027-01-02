//! Byzantium's capital supply (#5298, #5343): what moves to the capital, and that every forecast says the same.
use super::*;
use crate::diplomacy::{ActiveFoodDeal, RelationState};
use crate::game::blank_game;
use crate::hex::Hex;
use crate::rules::cities::{city_snapshot, process_cities};
use crate::rules::test_support::{bare_city, stock, unit};
use crate::state::{GameSetup, Map};
use crate::types::{BuildingKind, IndustryProject, ProductionItem, TeamId, TechId, Terrain};
use crate::view::CityDetail;
use crate::{economy, food, industry, roads};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const CAPITAL: CityId = CityId(1);
const TOWN: CityId = CityId(2);
const PORT: CityId = CityId(3);
const ROME: CityId = CityId(9);

fn project(project: IndustryProject) -> Option<ProductionItem> {
    Some(ProductionItem::Project { project })
}

fn building(building: BuildingKind) -> Option<ProductionItem> {
    Some(ProductionItem::Building { building })
}

/// Constantinople and two towns on open land with no roads, and Rome far to the east.
fn world() -> GameState {
    let mut setup = GameSetup::all_ai(7);
    setup.players.truncate(2);
    for (i, faction) in [Faction::Byzantium, Faction::Rome].into_iter().enumerate() {
        setup.players[i].faction = faction;
        setup.players[i].team = TeamId(i as u8);
    }
    setup.industry = true;
    setup.barbarians = false;
    setup.deals = true;
    let mut s = blank_game(
        &industry::apply(&setup),
        Map::new(40, 16, Terrain::Grassland),
    );
    for (id, owner, col) in [
        (CAPITAL, P0, 4),
        (TOWN, P0, 10),
        (PORT, P0, 16),
        (ROME, P1, 32),
    ] {
        let pos = Hex::from_offset(col, 8);
        let mut city = bare_city(id, owner, pos, id == CAPITAL || id == ROME);
        city.population = 4;
        s.cities.insert(id, city);
        for (i, h) in pos.within(1).into_iter().enumerate() {
            let t = s.map.get_mut(h).unwrap();
            t.owner = Some(owner);
            t.city = Some(id);
            if i % 2 == 1 {
                t.terrain = Terrain::Forest;
            }
        }
    }
    let mut all = crate::bitset::BitSet::new(s.map.len());
    (0..s.map.len()).for_each(|i| all.set(i));
    for p in &mut s.players {
        p.gold = 1000;
        p.explored = all.clone();
    }
    s
}

fn join(s: &mut GameState) {
    let at = |id| s.cities[&id].pos;
    let (capital, towns) = (at(CAPITAL), [at(TOWN), at(PORT)]);
    assert_eq!(roads::connect(&mut s.map, capital, &towns), 2);
}

fn detail(s: &GameState, id: CityId) -> CityDetail {
    let view = crate::player_view(s, P0);
    let city = view.cities.iter().find(|c| c.id == id).unwrap();
    (**city.detail.as_ref().unwrap()).clone()
}

/// What a city makes and has left to eat, before anything is sent.
fn made(s: &GameState, id: CityId) -> (i32, i32) {
    let c = &s.cities[&id];
    let y = economy::city_totals(s, c);
    (
        y.food - c.population * crate::data::FOOD_PER_POP,
        y.production,
    )
}

/// The view's Food and Production of every city are what the turn then adds.
fn forecast_is_the_result(s: &GameState) {
    let mut after = s.clone();
    let ids: Vec<CityId> = s.cities_of(P0).map(|c| c.id).collect();
    for &id in &ids {
        // Nothing grows or finishes, so the stores show the whole amount.
        let c = after.cities.get_mut(&id).unwrap();
        c.food_stored = 0;
        c.production_stored = 0;
    }
    let before = after.clone();
    let rates = before.cities_of(P0).map(|c| (c.id, build_rate(&before, c)));
    let rates: BTreeMap<_, _> = rates.collect();
    process_cities(&mut after, &mut Vec::new());
    for id in ids {
        let (was, now) = (&before.cities[&id], &after.cities[&id]);
        if was.resistance > 0 || crate::limited_wars::is_occupied(&before, was) {
            continue;
        }
        let d = detail(&before, id);
        let spare = d.yields.total.food - was.population * crate::data::FOOD_PER_POP;
        if !was.razing {
            assert_eq!(now.food_stored, spare.max(0), "Food of {id:?}");
        }
        let listed: i32 = d.yields.sources.iter().map(|l| l.yields.production).sum();
        assert_eq!(
            listed, d.yields.total.production,
            "the lines add up in {id:?}"
        );
        let listed: i32 = d.yields.sources.iter().map(|l| l.yields.food).sum();
        assert_eq!(listed, d.yields.total.food, "the lines add up in {id:?}");
        if matches!(
            was.producing,
            Some(ProductionItem::Building {
                building: BuildingKind::Library
            })
        ) {
            assert_eq!(
                now.production_stored, d.yields.total.production,
                "Production of {id:?}"
            );
            assert_eq!(rates[&id], d.yields.total.production);
        }
    }
    let gold = crate::player_view(&before, P0).economy.gold_per_turn.total;
    assert_eq!(after.player(P0).gold - before.player(P0).gold, gold);
}

fn build_libraries(s: &mut GameState) {
    s.player_mut(P0).techs.insert(TechId::Writing);
    for id in [CAPITAL, TOWN, PORT] {
        s.cities.get_mut(&id).unwrap().producing = building(BuildingKind::Library);
    }
}

#[test]
fn half_rounds_down_in_each_city() {
    assert_eq!([-3, 0, 1, 2, 3, 11].map(half), [0, 0, 0, 1, 1, 5]);
    let made = [(CAPITAL, 9), (TOWN, 3), (PORT, 5)];
    let sent = split(CAPITAL, made.into_iter());
    // 1 and 2, not half of 8.
    assert_eq!(sent, BTreeMap::from([(CAPITAL, -3), (TOWN, 1), (PORT, 2)]));
    let home = food(
        0,
        10,
        CAPITAL,
        &[(CAPITAL, None, -4), (TOWN, None, 7), (PORT, None, -2)],
    );
    // A city short of Food sends none and gets none back.
    assert_eq!(
        home.net,
        BTreeMap::from([(CAPITAL, -1), (TOWN, 4), (PORT, -2)])
    );
}

#[test]
fn cities_without_a_road_send_half_and_earn_no_bonus() {
    let mut s = world();
    build_libraries(&mut s);
    s.cities.get_mut(&TOWN).unwrap().population = 1;
    let (food, production) = made(&s, TOWN);
    let (port_food, port_production) = made(&s, PORT);
    assert!(food > 1 && production > 1);
    let town = detail(&s, TOWN).capital_supply.unwrap();
    let to = town.to.unwrap();
    assert_eq!(
        (to.city, to.food, to.production, to.road),
        (CAPITAL, food / 2, production / 2, false)
    );
    let capital = detail(&s, CAPITAL).capital_supply.unwrap();
    assert_eq!(capital.from.len(), 2);
    assert_eq!(capital.road_food, 0);
    assert_eq!(capital.production(), production / 2 + port_production / 2);
    let sent: i32 = capital.from.iter().map(|l| l.food).sum();
    assert_eq!(sent, half(food) + half(port_food));
    forecast_is_the_result(&s);
}

#[test]
fn a_road_to_the_capital_adds_the_bonus_and_cutting_it_loses_only_that() {
    let mut s = world();
    build_libraries(&mut s);
    for id in [TOWN, PORT] {
        s.cities.get_mut(&id).unwrap().population = 1;
    }
    join(&mut s);
    let sent = half(made(&s, TOWN).0) + half(made(&s, PORT).0);
    for (tech, percent) in [
        (None, 10),
        (Some(TechId::Railways), 20),
        (Some(TechId::Refrigeration), 30),
    ] {
        s.player_mut(P0).techs.extend(tech);
        let mut bonus = 0;
        for turn in 1..=10 {
            s.turn = turn;
            let supply = detail(&s, CAPITAL).capital_supply.unwrap();
            assert_eq!(supply.from.iter().map(|l| l.food).sum::<i32>(), sent);
            assert!(supply.from.iter().all(|l| l.road));
            bonus += supply.road_food;
            forecast_is_the_result(&s);
        }
        // Over ten turns no fraction is lost.
        assert_eq!(bonus, sent * percent / 10);
    }
    // No second pool: a town keeps its half whatever the others lack.
    let flows = food::forecast_flows(&s, P0, None);
    assert!(flows.values().all(|f| f.sent == 0 && f.received == 0));

    // An enemy on the road between the two towns cuts off the far one.
    let cut = Hex::from_offset(13, 8);
    assert!(s.map.is_road(cut));
    unit(&mut s, 1, crate::UnitKind::Spearman, cut);
    let d = s.diplomacy.as_mut().unwrap();
    for r in &mut d.relations {
        r.state = RelationState::War;
    }
    let supply = detail(&s, CAPITAL).capital_supply.unwrap();
    assert_eq!(
        supply.from.iter().map(|l| l.road).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(supply.from.iter().map(|l| l.food).sum::<i32>(), sent);
    forecast_is_the_result(&s);
}

#[test]
fn projects_earn_on_what_a_city_keeps_or_receives() {
    let mut s = world();
    s.player_mut(P0).techs.extend(TechId::ALL);
    s.player_mut(P0).techs.remove(&TechId::RecursiveAi);
    for kind in [
        IndustryProject::Gold,
        IndustryProject::Science,
        IndustryProject::Food,
    ] {
        for id in [CAPITAL, TOWN, PORT] {
            s.cities.get_mut(&id).unwrap().producing = project(kind);
        }
        let percent = s
            .setup
            .rule_experiments
            .project_percent(Faction::Byzantium, kind);
        let yields = city_snapshot(&s).yields;
        let earned = |id: CityId| {
            let plain = |item| {
                let mut c = s.cities[&id].clone();
                c.producing = item;
                economy::city_totals(&s, &c)
            };
            let extra = yields[&id] - plain(None);
            extra.food + extra.gold + extra.science
        };
        let (town, port) = (made(&s, TOWN).1, made(&s, PORT).1);
        let received = half(town) + half(port);
        assert_eq!(earned(TOWN), (town - half(town)) * percent / 100);
        assert_eq!(
            earned(CAPITAL),
            (made(&s, CAPITAL).1 + received) * percent / 100
        );
        forecast_is_the_result(&s);
    }
}

#[test]
fn a_factory_lends_only_what_its_city_keeps() {
    let mut s = world();
    s.player_mut(P0).techs.extend(TechId::ALL);
    join(&mut s);
    economy::install_building(s.cities.get_mut(&TOWN).unwrap(), BuildingKind::Factory);
    economy::install_building(s.cities.get_mut(&PORT).unwrap(), BuildingKind::Workshop);
    stock(
        &mut s,
        P0,
        &industry::SupplyKind::ALL.map(|kind| (kind, 500)),
    );
    s.cities.get_mut(&PORT).unwrap().producing = building(BuildingKind::Forge);
    let snapshot = city_snapshot(&s);
    let (town, port) = (made(&s, TOWN).1, made(&s, PORT).1);
    assert_eq!(snapshot.corridor_in[&PORT], town - half(town));
    // All of the town's Production leaves: half to the capital, half to the Forge.
    assert_eq!(snapshot.corridor_out[&TOWN], town);
    assert_eq!(snapshot.corridor_out[&CAPITAL], -(half(town) + half(port)));
    let total: i32 = snapshot.corridor_out.values().sum();
    assert_eq!(total, snapshot.corridor_in[&PORT], "nothing is lost");
    forecast_is_the_result(&s);
}

#[test]
fn food_is_sold_only_from_what_is_left() {
    let mut s = world();
    build_libraries(&mut s);
    join(&mut s);
    let (town, rome) = (s.cities[&PORT].pos, s.cities[&ROME].pos);
    roads::connect(&mut s.map, town, &[rome]);
    let offer = food::exportable(&s, P0, P1);
    assert!(offer > 0);
    let spare: i32 = city_snapshot(&s)
        .yields
        .iter()
        .filter(|(id, _)| **id != ROME)
        .map(|(id, y)| y.food - s.cities[id].population * crate::data::FOOD_PER_POP)
        .sum();
    assert!(offer <= spare + spare / 10);
    let deal = ActiveFoodDeal {
        from: P0,
        to: P1,
        food_per_turn: offer,
        turns_left: 30,
    };
    s.diplomacy.as_mut().unwrap().food_deals.push(deal);
    for turn in 1..=10 {
        s.turn = turn;
        assert_eq!(
            food::effective_food_transfers(&s),
            vec![(P0, P1, offer)],
            "the sale is the same every turn"
        );
        let sent: i32 = food::forecast_flows(&s, P0, None)
            .values()
            .map(|f| f.sent)
            .sum();
        assert_eq!(sent, offer);
        forecast_is_the_result(&s);
    }
    // Bought Food is shared on the road it comes in by and is never split again.
    let mut buys = s.clone();
    let deal = &mut buys.diplomacy.as_mut().unwrap().food_deals[0];
    (deal.from, deal.to, deal.food_per_turn) = (P1, P0, 2);
    let none = BTreeMap::new();
    let plain = {
        let mut without = buys.clone();
        without.diplomacy.as_mut().unwrap().food_deals.clear();
        food::forecast_flows(&without, P0, Some(&none))
    };
    let flows = food::forecast_flows(&buys, P0, Some(&none));
    for (id, flow) in &flows {
        assert_eq!(flow.home, plain[id].home);
    }
    assert_eq!(flows.values().map(|f| f.received).sum::<i32>(), 2);
}

#[test]
fn occupied_resisting_and_razing_cities_send_nothing() {
    let senders = |s: &GameState| -> Vec<CityId> {
        let supply = detail(s, CAPITAL).capital_supply;
        supply.map_or(Vec::new(), |v| v.from.iter().map(|l| l.city).collect())
    };
    let mut s = world();
    build_libraries(&mut s);
    assert_eq!(senders(&s), [TOWN, PORT]);
    s.cities.get_mut(&TOWN).unwrap().resistance = 2;
    assert_eq!(senders(&s), [PORT]);
    forecast_is_the_result(&s);

    let mut s = world();
    build_libraries(&mut s);
    s.cities.get_mut(&PORT).unwrap().razing = true;
    assert_eq!(senders(&s), [TOWN]);
    assert!(detail(&s, PORT).capital_supply.is_none());
    forecast_is_the_result(&s);

    let mut s = world();
    build_libraries(&mut s);
    for r in &mut s.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    s.cities.get_mut(&TOWN).unwrap().occupied_from = Some(P1);
    assert_eq!(senders(&s), [PORT]);
    forecast_is_the_result(&s);
}

#[test]
fn a_city_taken_from_or_bought_by_the_empire_changes_hands_with_its_supplies() {
    let mut s = world();
    build_libraries(&mut s);
    let before = detail(&s, CAPITAL).yields.total;
    let lost = detail(&s, TOWN).capital_supply.unwrap().to.unwrap();
    s.cities.get_mut(&TOWN).unwrap().owner = P1;
    let after = detail(&s, CAPITAL).yields.total;
    assert_eq!(after.production, before.production - lost.production);
    assert_eq!(after.food, before.food - lost.food);
    // Rome keeps all that it makes there.
    assert!(!sends(&s, &s.cities[&TOWN]));
    forecast_is_the_result(&s);

    // A purchase, which has no resistance, sends from its first harvest in the empire.
    s.cities.get_mut(&TOWN).unwrap().owner = P0;
    assert_eq!(detail(&s, CAPITAL).yields.total, before);
}

#[test]
fn without_a_capital_at_work_every_city_keeps_what_it_makes() {
    let mut s = world();
    build_libraries(&mut s);
    join(&mut s);
    let ordinary = {
        let mut off = s.clone();
        off.setup
            .rule_experiments
            .faction_rules_off
            .insert(crate::experiments::FactionRule::ByzantiumCapitalSupply);
        off
    };
    let breaks: [fn(&mut crate::state::City); 3] = [
        |c| c.is_capital = false,
        |c| c.resistance = 3,
        |c| c.razing = true,
    ];
    for change in breaks {
        let (mut on, mut off) = (s.clone(), ordinary.clone());
        change(on.cities.get_mut(&CAPITAL).unwrap());
        change(off.cities.get_mut(&CAPITAL).unwrap());
        assert_eq!(capital(&on, P0), None);
        for id in [CAPITAL, TOWN, PORT] {
            assert_eq!(detail(&on, id), detail(&off, id));
        }
    }
}

#[test]
fn the_ablation_switch_and_the_people_decide() {
    let mut s = world();
    build_libraries(&mut s);
    join(&mut s);
    assert_eq!(capital(&s, P0), Some(CAPITAL));
    assert_eq!(capital(&s, P1), None);
    assert_eq!(capital(&s, PlayerId::BARBARIAN), None);

    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::ByzantiumCapitalSupply);
    assert_eq!(capital(&s, P0), None);
    assert!(industry::seen_supply(&s, P0).is_empty());
    let view = serde_json::to_string(&crate::player_view(&s, P0)).unwrap();
    assert!(!view.contains("\"capital_supply\""));
    let flows = food::forecast_flows(&s, P0, None);
    assert!(flows.values().all(|f| f.home == 0));
}

fn at(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

fn give(s: &mut GameState, id: CityId, h: Hex) {
    let owner = s.cities[&id].owner;
    let t = s.map.get_mut(h).unwrap();
    t.owner = Some(owner);
    t.city = Some(id);
}

fn worked(s: &GameState, id: CityId) -> Vec<Hex> {
    economy::worked_tiles(s, &s.cities[&id])
}

fn hand_over(s: &mut GameState) {
    crate::rules::cities::reassign_workable_territory(s, &mut Vec::new());
}

#[test]
fn only_byzantiums_current_capital_reaches_five_tiles() {
    let mut s = world();
    let reaches = |s: &GameState| [CAPITAL, TOWN, PORT, ROME].map(|id| reach_of(s, &s.cities[&id]));
    assert_eq!(reaches(&s), [5, 3, 3, 3]);
    let view = crate::player_view(&s, P0);
    for c in &view.cities {
        assert_eq!(reach_in_view(&view, c), reach_of(&s, &s.cities[&c.id]));
    }
    // Moved, then taken by Rome: the old capital is back to 3 at once.
    s.cities.get_mut(&CAPITAL).unwrap().is_capital = false;
    s.cities.get_mut(&TOWN).unwrap().is_capital = true;
    assert_eq!(reaches(&s), [3, 5, 3, 3]);
    s.cities.get_mut(&TOWN).unwrap().owner = P1;
    assert_eq!(reaches(&s), [3, 3, 3, 3]);
    s = world();
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::ByzantiumCapitalSupply);
    assert_eq!(reaches(&s), [3, 3, 3, 3]);
}

#[test]
fn two_cities_never_work_one_tile_and_each_keeps_what_it_reaches() {
    let mut s = world();
    // Four from the capital and two from the town: whichever has it keeps it.
    let shared = at(8, 8);
    for holder in [CAPITAL, TOWN] {
        give(&mut s, holder, shared);
        hand_over(&mut s);
        assert_eq!(s.map.get(shared).unwrap().city, Some(holder));
    }
    // The port reaches neither tile. The nearest city that does gets each: the town, then the
    // capital, which is the only one within reach of a tile five to its north.
    let north = at(4, 3);
    assert_eq!(north.distance(s.cities[&CAPITAL].pos), 5);
    give(&mut s, PORT, shared);
    give(&mut s, PORT, north);
    hand_over(&mut s);
    assert_eq!(s.map.get(shared).unwrap().city, Some(TOWN));
    assert_eq!(s.map.get(north).unwrap().city, Some(CAPITAL));
    assert!(worked(&s, CAPITAL).contains(&north));
    // As near to both: the lowest id.
    let middle = at(7, 8);
    give(&mut s, PORT, middle);
    hand_over(&mut s);
    assert_eq!(s.map.get(middle).unwrap().city, Some(CAPITAL));

    let all: Vec<Hex> = [CAPITAL, TOWN, PORT]
        .iter()
        .flat_map(|&id| worked(&s, id))
        .collect();
    let once: std::collections::BTreeSet<Hex> = all.iter().copied().collect();
    assert_eq!(all.len(), once.len());
}

#[test]
fn a_lost_or_moved_capital_stops_working_its_far_tiles_at_once() {
    let mut s = world();
    let (north, shared) = (at(4, 3), at(8, 8));
    give(&mut s, CAPITAL, north);
    give(&mut s, CAPITAL, shared);
    let before = detail(&s, CAPITAL);
    assert!(before.yields.worked.contains(&north));

    let mut moved = s.clone();
    moved.cities.get_mut(&CAPITAL).unwrap().is_capital = false;
    moved.cities.get_mut(&TOWN).unwrap().is_capital = true;
    assert_eq!(worked(&moved, CAPITAL).len(), 6);
    hand_over(&mut moved);
    // The town takes the tile it reaches. Nobody reaches the other: it only blocks rivals.
    assert_eq!(moved.map.get(shared).unwrap().city, Some(TOWN));
    assert_eq!(moved.map.get(north).unwrap().city, Some(CAPITAL));
    assert!(!worked(&moved, CAPITAL).contains(&north));
    forecast_is_the_result(&moved);

    let mut lost = s;
    lost.cities.get_mut(&CAPITAL).unwrap().owner = P1;
    for h in [north, shared] {
        give(&mut lost, CAPITAL, h);
    }
    assert_eq!(worked(&lost, CAPITAL).len(), 6);
}

#[test]
fn the_capital_buys_and_improves_tiles_four_and_five_away() {
    use crate::orders::Order;
    use crate::rules::cities::tile_price;
    use crate::types::ImprovementKind::Farm;

    let mut s = world();
    s.player_mut(P0)
        .techs
        .extend([TechId::Irrigation, TechId::Writing]);
    for row in [5, 6] {
        give(&mut s, CAPITAL, at(4, row));
    }
    for (row, ring, percent) in [(4, 4, 175), (3, 5, 200)] {
        let tile = at(4, row);
        let c = s.cities[&CAPITAL].clone();
        assert_eq!(tile.distance(c.pos), ring);
        let price = tile_price(&c, tile);
        assert_eq!(
            price,
            crate::rules::cities::tile_base_price(&c) * percent / 100
        );
        let d = detail(&s, CAPITAL);
        let quote = d.buyable_tiles.iter().find(|b| b.tile == tile).unwrap();
        assert_eq!(quote.price, price);

        let gold = s.player(P0).gold;
        let orders = BTreeMap::from([(
            P0,
            vec![Order::BuyTile {
                city: CAPITAL,
                tile,
            }],
        )]);
        let next = crate::rules::resolve_turn(&s, &orders).0;
        assert_eq!(next.map.get(tile).unwrap().city, Some(CAPITAL));
        let c = &next.cities[&CAPITAL];
        assert!(worked(&next, CAPITAL).contains(&tile));
        assert!(next.player(P0).gold < gold);
        let farm = ProductionItem::Improvement {
            improvement: Farm,
            tile,
        };
        assert!(crate::improvements::candidates(&next, c).contains(&farm));
        assert_eq!(crate::improvements::blocker(&next, c, Farm, tile), None);

        // The farm adds to the capital, and the forecast is still what the turn adds.
        let plain = economy::city_totals(&next, c).food;
        let mut farmed = next.clone();
        let t = farmed.map.get_mut(tile).unwrap();
        t.improved = true;
        t.terrain_improvement = Some(Farm);
        assert!(economy::city_totals(&farmed, &farmed.cities[&CAPITAL]).food > plain);
        forecast_is_the_result(&farmed);
        s = next;
    }
    // Six away is out of reach, and so is four from any other city.
    let far = at(4, 2);
    assert!(
        !detail(&s, CAPITAL)
            .buyable_tiles
            .iter()
            .any(|b| b.tile == far)
    );
    for row in [4, 5, 6] {
        give(&mut s, TOWN, at(10, row));
    }
    let town = &s.cities[&TOWN];
    assert!(crate::improvements::blocker(&s, town, Farm, at(10, 4)).is_some());
    assert!(
        !detail(&s, TOWN)
            .buyable_tiles
            .iter()
            .any(|b| b.tile == at(10, 3))
    );
}

#[test]
fn a_camp_or_a_raider_stops_a_far_tile() {
    let mut s = world();
    let (camp, raider) = (at(4, 3), at(4, 4));
    give(&mut s, CAPITAL, camp);
    give(&mut s, CAPITAL, raider);
    build_libraries(&mut s);
    let free = detail(&s, CAPITAL).yields.total;
    assert_eq!(worked(&s, CAPITAL).len(), 8);
    forecast_is_the_result(&s);

    crate::game::spawn_unit(
        &mut s,
        PlayerId::BARBARIAN,
        crate::UnitKind::Spearman,
        raider,
    );
    assert!(!worked(&s, CAPITAL).contains(&raider));
    assert_eq!(worked(&s, CAPITAL).len(), 7);
    let barbarians = s.barbarians.get_or_insert_with(Default::default);
    barbarians.camps.push(crate::rules::barbarians::Camp {
        id: 1,
        pos: camp,
        founded_turn: 1,
        guard: None,
        scout: None,
        raiders: Vec::new(),
        scout_report: None,
        raid: None,
        next_raid_turn: 0,
        next_spawn_turn: 99,
        rite: None,
        plunder: 0,
    });
    assert_eq!(worked(&s, CAPITAL).len(), 6);
    assert!(detail(&s, CAPITAL).yields.total.food < free.food);
    forecast_is_the_result(&s);
}

#[test]
fn production_only_capital_supply_emits_own_and_rival_caravans() {
    let mut s = world();
    join(&mut s);
    // High population uses all local Food so only Production moves to Constantinople.
    for id in [TOWN, PORT] {
        s.cities.get_mut(&id).unwrap().population = 9;
    }
    let supply = industry::seen_supply(&s, P0);
    assert!(supply[&TOWN] > 0 && supply[&PORT] > 0);
    let own = crate::player_view(&s, P0);
    let cap_tile = s.map.index(s.cities[&CAPITAL].pos).unwrap() as u32;
    for id in [TOWN, PORT] {
        let from_tile = s.map.index(s.cities[&id].pos).unwrap() as u32;
        let row = own
            .caravans
            .iter()
            .find(|c| c.path.first() == Some(&from_tile) && c.path.last() == Some(&cap_tile))
            .expect("Byzantium Production caravan to capital");
        assert_eq!(row.load, supply[&id]);
    }

    // Rival sees no passing traffic before spotting the road.
    assert!(crate::player_view(&s, P1).caravans.is_empty());
    // With a Scout beside the road, the rival sees only visible tiles with coarse passing load.
    crate::game::spawn_unit(&mut s, P1, crate::UnitKind::Scout, Hex::from_offset(13, 8));
    let rival = crate::player_view(&s, P1);
    assert!(!rival.caravans.is_empty());
    for c in &rival.caravans {
        assert!([4, 10, 20].contains(&c.load), "coarse load: {}", c.load);
        assert!(
            c.path.iter().all(|&t| rival.tiles[t as usize].visible),
            "passing caravan must stay in live sight"
        );
    }
}
