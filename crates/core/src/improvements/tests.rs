use super::*;
use crate::orders::Order;
use crate::rules::cities::tests::{P0, P1, at, test_game};
use crate::rules::test_support::city;
use crate::view::player_view;
use crate::{Faction, resolve_turn};
use std::collections::BTreeMap;

const FARM: ImprovementKind = ImprovementKind::Farm;

fn orders(p: PlayerId, os: Vec<Order>) -> BTreeMap<PlayerId, Vec<Order>> {
    BTreeMap::from([(p, os)])
}

fn farm(tile: Hex) -> ProductionItem {
    ProductionItem::Improvement {
        improvement: FARM,
        tile,
    }
}

/// Byzantium city (no terrain bonuses) at (5,5) owning ring 1 and the radius-3 tile (8,5); Wheat
/// at (6,5) in ring 1, a hidden Iron at (7,5) in ring 2 and Cattle beyond the radius.
fn game() -> (GameState, CityId) {
    let mut s = test_game(&[(Faction::Byzantium, 0), (Faction::Byzantium, 1)]);
    let id = city(&mut s, 0, at(5, 5), 3);
    city(&mut s, 1, at(16, 2), 1);
    for h in at(5, 5).within(3) {
        let t = s.map.get_mut(h).unwrap();
        t.owner = Some(P0);
        t.city = Some(id);
    }
    s.map.get_mut(at(6, 5)).unwrap().resource = Some(Resource::Wheat);
    s.map.get_mut(at(7, 5)).unwrap().resource = Some(Resource::Iron);
    s.player_mut(P0).gold = 1000;
    (s, id)
}

fn food(s: &GameState, id: CityId) -> i32 {
    economy::city_yields(s, &s.cities[&id]).total.food
}

#[test]
fn a_resource_yields_nothing_until_improved() {
    let (mut s, id) = game();
    let bare = food(&s, id);
    s.map.get_mut(at(6, 5)).unwrap().resource = None;
    assert_eq!(food(&s, id), bare, "an unimproved Wheat tile is plain land");
    s.map.get_mut(at(6, 5)).unwrap().resource = Some(Resource::Wheat);
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    assert_eq!(food(&s, id), bare + 2, "a Farm adds the Wheat bonus");
    s.player_mut(P0).techs.insert(TechId::CropRotation);
    let upgraded = food(&s, id);
    // Crop Rotation upgrades the Farm by itself (+1 more Food). Mill isn't built.
    assert_eq!(upgraded, bare + 3);
}

#[test]
fn only_owned_worked_known_matching_tiles_can_be_improved() {
    let (mut s, id) = game();
    let c = s.cities[&id].clone();
    assert_eq!(blocker(&s, &c, FARM, at(6, 5)), None);
    // Plain land without unlock tech, the wrong kind, a hidden strategic deposit without tech, and the centre are refused.
    assert!(
        blocker(&s, &c, FARM, at(4, 5))
            .unwrap()
            .contains("Requires")
    );
    assert!(
        blocker(&s, &c, ImprovementKind::Mine, at(6, 5))
            .unwrap()
            .contains("needs a Farm")
    );
    assert!(
        blocker(&s, &c, ImprovementKind::Mine, at(7, 5))
            .unwrap()
            .contains("needs a Farm")
    );
    s.player_mut(P0)
        .techs
        .extend([TechId::BronzeWorking, TechId::IronWorking]);
    let c = s.cities[&id].clone();
    assert_eq!(blocker(&s, &c, ImprovementKind::Mine, at(7, 5)), None);
    // Owned but beyond the work radius: claimed to block rivals only.
    let far = at(9, 5);
    assert_eq!(far.distance(c.pos), 4);
    s.map.get_mut(far).unwrap().resource = Some(Resource::Wheat);
    {
        let t = s.map.get_mut(far).unwrap();
        t.owner = Some(P0);
        t.city = Some(id);
    }
    assert!(
        blocker(&s, &c, FARM, far)
            .unwrap()
            .contains("Only worked tiles")
    );
    // Not this city's tile.
    s.map.get_mut(at(6, 5)).unwrap().city = None;
    assert!(
        blocker(&s, &c, FARM, at(6, 5))
            .unwrap()
            .contains("isn't owned")
    );
    s.map.get_mut(at(6, 5)).unwrap().city = Some(id);
    // Already improved.
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    assert!(
        blocker(&s, &c, FARM, at(6, 5))
            .unwrap()
            .contains("already improved")
    );
    assert!(candidates(&s, &c).iter().all(|i| *i != farm(at(6, 5))));
}

#[test]
fn a_city_builds_the_improvement_and_the_tile_changes() {
    let (mut s, id) = game();
    let tile = at(6, 5);
    let cost = economy::production_cost(&s, P0, farm(tile));
    assert_eq!(cost, base_cost(FARM));
    assert!(cost >= 30, "Listed cost, never cheaper");
    let bad = Order::SetProduction {
        city: id,
        item: ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile,
        },
    };
    assert!(!crate::validate_orders(&s, P0, &[bad]).is_empty());
    let order = Order::SetProduction {
        city: id,
        item: farm(tile),
    };
    assert!(crate::validate_orders(&s, P0, std::slice::from_ref(&order)).is_empty());
    let mut next = s.clone();
    let mut orders = orders(P0, vec![order]);
    let mut completed = false;
    for _ in 0..40 {
        let (n, events) = resolve_turn(&next, &orders);
        next = n;
        orders.clear();
        if events.iter().any(|e| {
            matches!(e, crate::events::Event::ProductionCompleted { item, .. } if *item == farm(tile))
        }) {
            completed = true;
            break;
        }
    }
    assert!(completed, "the Farm completes");
    assert!(next.map.get(tile).unwrap().improved);
    assert_eq!(next.cities[&id].producing, None);
    s.map.get_mut(tile).unwrap().improved = true;
    assert!(
        economy::production_blocker(&s, &s.cities[&id], farm(tile), true).is_some(),
        "an improved tile can't be improved again"
    );
}

#[test]
fn population_loss_keeps_the_improvement() {
    let (mut s, id) = game();
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    // Capture keeps the improved land: the conqueror inherits it.
    let mut captured = s.clone();
    let mut events = Vec::new();
    crate::rules::battle::capture_city(&mut captured, id, P1, &mut events);
    assert_eq!(captured.map.get(at(6, 5)).unwrap().owner, Some(P1));
    assert!(captured.map.get(at(6, 5)).unwrap().improved);

    // Growth-claimed tiles are released when population falls.
    let (mut s2, id2) = game();
    s2.map.get_mut(at(6, 5)).unwrap().improved = true;
    s2.cities.get_mut(&id2).unwrap().grown_tiles = vec![at(6, 5)];
    s2.cities.get_mut(&id2).unwrap().population = 1;
    crate::rules::cities::settle_territory(&mut s2, id2, &mut Vec::new());
    assert_eq!(s2.map.get(at(6, 5)).unwrap().owner, None);
    assert!(s2.map.get(at(6, 5)).unwrap().improved);
}

#[test]
fn queued_improvement_is_dropped_when_the_tile_is_lost() {
    let (mut s, id) = game();
    let tile = at(6, 5);
    s.cities.get_mut(&id).unwrap().producing = Some(farm(tile));
    s.cities.get_mut(&id).unwrap().production_stored = 10;
    {
        let t = s.map.get_mut(tile).unwrap();
        t.owner = Some(P1);
        t.city = None;
    }
    let (next, events) = resolve_turn(&s, &BTreeMap::new());
    assert_eq!(next.cities[&id].producing, None);
    assert!(events.iter().any(|e| matches!(
        e,
        crate::events::Event::OrderFailed { reason, .. } if reason.contains("can no longer produce Farm")
    )));
}

#[test]
fn the_view_lists_improvement_options_and_shows_the_built_tile() {
    let (mut s, id) = game();
    let v = player_view(&s, P0);
    let detail = v
        .cities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .as_ref()
        .unwrap();
    let opt = detail
        .options
        .iter()
        .find(|o| o.item == farm(at(6, 5)))
        .expect("the Wheat tile is an option");
    let preview = opt.improvement.as_ref().unwrap();
    assert_eq!(preview.gain, Yields::new(2, 0, 0, 0));
    assert_eq!(preview.upgrade.as_ref().unwrap().name, "Irrigated Farm");
    assert!(opt.turns > 0);
    assert!(
        !detail.options.iter().any(
            |o| matches!(o.item, ProductionItem::Improvement { tile, .. } if tile == at(7, 5))
        ),
        "hidden Iron isn't offered"
    );
    s.map.get_mut(at(6, 5)).unwrap().improved = true;
    let v = player_view(&s, P0);
    let tile = v.tiles[s.map.index(at(6, 5)).unwrap()].improvement.unwrap();
    assert_eq!(tile.kind, FARM);
    assert!(!tile.upgraded);
    s.player_mut(P0).techs.insert(TechId::CropRotation);
    let v = player_view(&s, P0);
    assert!(
        v.tiles[s.map.index(at(6, 5)).unwrap()]
            .improvement
            .unwrap()
            .upgraded
    );
    // A rival never sees the upgraded form.
    let v = player_view(&s, P1);
    if let Some(i) = v.tiles[s.map.index(at(6, 5)).unwrap()].improvement {
        assert!(!i.upgraded);
    }
}

#[test]
fn an_unimproved_tile_keeps_old_hashes() {
    let (s, _) = game();
    let json = serde_json::to_string(&s.map.tiles).unwrap();
    assert!(!json.contains("improved"));
}

#[test]
fn an_improvement_banks_its_progress_like_any_build() {
    let (mut s, id) = game();
    let tile = at(6, 5);
    let spearman = ProductionItem::Unit {
        unit: UnitKind::Spearman,
    };
    let c = s.cities.get_mut(&id).unwrap();
    c.production_stored = 0;
    c.switch_production(Some(farm(tile)));
    c.production_stored = 12;
    c.switch_production(Some(spearman));
    assert_eq!(c.banked(farm(tile)), 12);
    assert_eq!(c.production_stored, 0);
    c.switch_production(Some(farm(tile)));
    assert_eq!(c.production_stored, 12, "switching back resumes the bank");
}

#[test]
fn an_improvement_can_be_bought_and_the_tile_changes_at_once() {
    let (mut s, id) = game();
    let tile = at(6, 5);
    let item = farm(tile);
    let cost = economy::buy_cost_for(&s, &s.cities[&id], item).expect("buyable");
    assert_eq!(cost, 2 * economy::production_cost(&s, P0, item));
    let order = Order::BuyItem { city: id, item };
    assert!(crate::validate_orders(&s, P0, std::slice::from_ref(&order)).is_empty());
    let (next, events) = resolve_turn(&s, &orders(P0, vec![order]));
    assert!(next.map.get(tile).unwrap().improved);
    assert!(events.iter().any(|e| matches!(
        e,
        crate::events::Event::ItemBought { gold, item: bought, .. } if *gold == cost && *bought == item
    )));
    s.map.get_mut(tile).unwrap().improved = true;
    assert!(economy::buy_cost_for(&s, &s.cities[&id], item).is_none());
}

#[test]
fn a_city_founded_on_an_improved_tile_replaces_the_improvement() {
    let (mut s, _) = game();
    let tile = at(9, 9);
    s.map.get_mut(tile).unwrap().resource = Some(Resource::Wheat);
    s.map.get_mut(tile).unwrap().improved = true;
    s.map.get_mut(tile).unwrap().owner = Some(P0);
    let settler = crate::game::spawn_unit(&mut s, P0, UnitKind::Settler, tile);
    crate::rules::cities::found_city(&mut s, settler, &mut Vec::new()).expect("legal site");
    assert!(!s.map.get(tile).unwrap().improved);
    // The centre still yields its resource (a city centre counts as improved).
    let new = s.cities.values().find(|c| c.pos == tile).unwrap();
    let y = economy::city_yields(&s, new);
    assert!(y.sources.iter().any(|x| x.label == "Resources: Wheat"));
}

#[test]
fn egypt_is_not_offered_a_quarry_but_may_still_order_one() {
    let (mut s, id) = game();
    s.player_mut(P0).faction = Faction::Egypt;
    s.map.get_mut(at(4, 5)).unwrap().resource = Some(Resource::Stone);
    let quarry = ProductionItem::Improvement {
        improvement: ImprovementKind::Quarry,
        tile: at(4, 5),
    };
    let offered = |s: &GameState| {
        player_view(s, P0)
            .cities
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .any(|o| o.item == quarry)
    };
    // The Nile: Egypt has no Production, so a Quarry gives it nothing and the view leaves it out.
    assert!(!offered(&s));
    assert!(offered_farm(&s, id), "the Farm is still offered");
    assert!(blocker(&s, &s.cities[&id], ImprovementKind::Quarry, at(4, 5)).is_none());
    s.player_mut(P0).faction = Faction::Byzantium;
    assert!(offered(&s), "other factions see the Quarry");
}

#[test]
fn egypt_is_not_offered_bare_mines_or_lumber_mills_but_keeps_resource_mines() {
    let (mut s, id) = game();
    let hills = at(4, 4);
    let forest = at(6, 4);
    let iron_hills = at(5, 4);
    for (h, terrain) in [
        (hills, Terrain::Hills),
        (forest, Terrain::Forest),
        (iron_hills, Terrain::Hills),
    ] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = terrain;
        t.resource = None;
        t.improved = false;
    }
    s.map.get_mut(iron_hills).unwrap().resource = Some(Resource::Iron);
    for tech in [
        TechId::BronzeWorking,
        TechId::IronWorking,
        TechId::Machinery,
    ] {
        s.player_mut(P0).techs.insert(tech);
    }
    let item = |improvement, tile| ProductionItem::Improvement { improvement, tile };
    let bare_mine = item(ImprovementKind::Mine, hills);
    let mill = item(ImprovementKind::LumberMill, forest);
    let iron_mine = item(ImprovementKind::Mine, iron_hills);
    let offered = |s: &GameState, wanted: ProductionItem| {
        player_view(s, P0)
            .cities
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .any(|o| o.item == wanted)
    };
    for x in [bare_mine, mill, iron_mine] {
        assert!(offered(&s, x), "Byzantium sees {x:?}");
    }
    s.player_mut(P0).faction = Faction::Egypt;
    // The Nile: a bare Mine or Lumber Mill only adds Production, which Egypt does not have.
    assert!(!offered(&s, bare_mine));
    assert!(!offered(&s, mill));
    assert!(offered(&s, iron_mine), "a Mine on Iron still supplies Iron");
    assert!(blocker(&s, &s.cities[&id], ImprovementKind::Mine, hills).is_none());
}

fn offered_farm(s: &GameState, id: CityId) -> bool {
    player_view(s, P0)
        .cities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .detail
        .as_ref()
        .unwrap()
        .options
        .iter()
        .any(|o| o.item == farm(at(6, 5)))
}

#[test]
fn terrain_improvements_unlock_yields_and_auto_upgrades() {
    let (mut s, id) = game();
    let grass = at(4, 5);
    let plains = at(5, 4);
    let hills = at(4, 4);
    let forest = at(6, 4);
    let coast = at(5, 6);
    let desert = at(4, 6);
    let tundra = at(6, 6);
    let ocean = at(3, 5);
    let mountain = at(7, 4);

    for (h, terrain) in [
        (grass, Terrain::Grassland),
        (plains, Terrain::Plains),
        (hills, Terrain::Hills),
        (forest, Terrain::Forest),
        (coast, Terrain::Coast),
        (desert, Terrain::Desert),
        (tundra, Terrain::Tundra),
        (ocean, Terrain::Ocean),
        (mountain, Terrain::Mountains),
    ] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = terrain;
        t.resource = None;
        t.improved = false;
        t.pillaged = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }

    let c = s.cities[&id].clone();
    // Un-improvable terrains are always blocked.
    for h in [desert, tundra, ocean, mountain] {
        assert!(blocker(&s, &c, ImprovementKind::Farm, h).is_some());
        assert!(blocker(&s, &c, ImprovementKind::Mine, h).is_some());
        assert!(blocker(&s, &c, ImprovementKind::LumberMill, h).is_some());
        assert!(blocker(&s, &c, ImprovementKind::Aquaculture, h).is_some());
    }

    // All 4 terrain improvements are blocked before their unlock techs.
    assert!(blocker(&s, &c, ImprovementKind::Farm, grass).is_some());
    assert!(blocker(&s, &c, ImprovementKind::Farm, plains).is_some());
    assert!(blocker(&s, &c, ImprovementKind::Mine, hills).is_some());
    assert!(blocker(&s, &c, ImprovementKind::LumberMill, forest).is_some());
    assert!(blocker(&s, &c, ImprovementKind::Aquaculture, coast).is_some());

    // Unlock techs make each improvement legal.
    s.player_mut(P0).techs.extend([
        TechId::Irrigation,
        TechId::BronzeWorking,
        TechId::Machinery,
        TechId::GreenRevolution,
    ]);
    let c = s.cities[&id].clone();
    assert_eq!(blocker(&s, &c, ImprovementKind::Farm, grass), None);
    assert_eq!(blocker(&s, &c, ImprovementKind::Farm, plains), None);
    assert_eq!(blocker(&s, &c, ImprovementKind::Mine, hills), None);
    assert_eq!(blocker(&s, &c, ImprovementKind::LumberMill, forest), None);
    assert_eq!(blocker(&s, &c, ImprovementKind::Aquaculture, coast), None);

    // Base yields before auto-upgrades.
    let base = economy::city_yields(&s, &s.cities[&id]).total;
    s.map.get_mut(grass).unwrap().improved = true;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.food,
        base.food + 1
    );
    s.map.get_mut(hills).unwrap().improved = true;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.production,
        base.production + 1
    );
    s.map.get_mut(forest).unwrap().improved = true;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.production,
        base.production + 2
    );
    s.map.get_mut(coast).unwrap().improved = true;
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.food,
        base.food + 2
    );

    // Rules 87: bare non-resource terrain improvements stay at +1 with no auto-upgrade or Railways bonus.
    let before_upgrades = economy::city_yields(&s, &s.cities[&id]).total;
    s.player_mut(P0).techs.insert(TechId::CropRotation);
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.food,
        before_upgrades.food
    );
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.production,
        before_upgrades.production
    );
    s.player_mut(P0).techs.insert(TechId::Railways);
    assert_eq!(
        economy::city_yields(&s, &s.cities[&id]).total.production,
        before_upgrades.production
    );
    assert_eq!(upgrade_tech(ImprovementKind::LumberMill), None);
    assert_eq!(upgrade_tech(ImprovementKind::Aquaculture), None);
    assert!(!upgraded(ImprovementKind::Aquaculture, |_| true));
}

#[test]
fn terrain_improvements_have_flat_costs() {
    let (mut s, id) = game();
    s.player_mut(P0).techs.extend([
        TechId::Irrigation,
        TechId::BronzeWorking,
        TechId::Machinery,
        TechId::GreenRevolution,
    ]);
    assert_eq!(base_cost(ImprovementKind::Farm), 30);
    assert_eq!(base_cost(ImprovementKind::Mine), 40);
    assert_eq!(base_cost(ImprovementKind::LumberMill), 40);
    assert_eq!(base_cost(ImprovementKind::Aquaculture), 40);

    // Flat costs do not scale when multiple tiles are already improved.
    let t1 = at(4, 5);
    let t2 = at(5, 4);
    for h in [t1, t2] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = Terrain::Grassland;
        t.resource = None;
        t.owner = Some(P0);
        t.city = Some(id);
    }
    let cost_before = economy::production_cost(&s, P0, farm(t2));
    s.map.get_mut(t1).unwrap().improved = true;
    let cost_after = economy::production_cost(&s, P0, farm(t2));
    assert_eq!(cost_before, 30);
    assert_eq!(cost_after, 30);

    // Sparta non-military +50% applies as usual.
    s.player_mut(P0).faction = Faction::Sparta;
    assert_eq!(economy::production_cost(&s, P0, farm(t2)), 45);
    assert_eq!(
        economy::production_cost(
            &s,
            P0,
            ProductionItem::Improvement {
                improvement: ImprovementKind::LumberMill,
                tile: at(6, 4),
            }
        ),
        60
    );
}

#[test]
fn bare_hill_mine_seamlessly_becomes_strategic_mine_on_reveal() {
    let (mut s, id) = game();
    let hill_iron = at(7, 5);
    let hill_coal = at(4, 5);
    {
        let t = s.map.get_mut(hill_iron).unwrap();
        t.terrain = Terrain::Hills;
        t.resource = Some(Resource::Iron);
        t.improved = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }
    {
        let t = s.map.get_mut(hill_coal).unwrap();
        t.terrain = Terrain::Hills;
        t.resource = Some(Resource::Coal);
        t.improved = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }

    // With BronzeWorking (before IronWorking / Industrialization), build bare-Hill Mines.
    s.player_mut(P0).techs.insert(TechId::BronzeWorking);
    let c = s.cities[&id].clone();
    assert_eq!(blocker(&s, &c, ImprovementKind::Mine, hill_iron), None);
    assert_eq!(blocker(&s, &c, ImprovementKind::Mine, hill_coal), None);
    complete(&mut s, hill_iron);
    complete(&mut s, hill_coal);

    // Before reveal: each bare-Hill Mine adds +1 Production (not Iron/Coal supply).
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(hill_iron).unwrap(),
            false,
            |t| s.player(P0).techs.contains(&t)
        ),
        Yields::new(0, 1, 0, 0)
    );

    // Reveal Iron: tile is already improved, so it seamlessly yields Deep Iron Mine (+2 Prod) and +1 supply!
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(hill_iron).unwrap(),
            false,
            |t| s.player(P0).techs.contains(&t)
        ),
        Yields::new(0, 2, 0, 0)
    );
    assert_eq!(
        crate::resources::supply_views(&s, P0)
            .into_iter()
            .find(|v| v.resource == Resource::Iron)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT + crate::resources::SUPPLY_PER_MINE
    );

    // Reveal Coal: tile is already improved, so it seamlessly yields Coal Mine (+3 Prod with IronWorking) and +1 supply!
    s.player_mut(P0).techs.insert(TechId::Industrialization);
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(hill_coal).unwrap(),
            false,
            |t| s.player(P0).techs.contains(&t)
        ),
        Yields::new(0, 3, 0, 0)
    );
    assert_eq!(
        crate::resources::supply_views(&s, P0)
            .into_iter()
            .find(|v| v.resource == Resource::Coal)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT + crate::resources::SUPPLY_PER_MINE
    );
}

#[test]
fn terrain_improvement_pillage_payouts_and_coast_unpillageable() {
    assert_eq!(pillage_payout(ImprovementKind::Farm, 0), (PILLAGE_HEAL, 0));
    assert_eq!(
        pillage_payout(ImprovementKind::Mine, 2),
        (0, PILLAGE_GOLD_PER_ERA * 3)
    );
    assert_eq!(
        pillage_payout(ImprovementKind::LumberMill, 2),
        (0, PILLAGE_GOLD_PER_ERA * 3)
    );
    assert_eq!(pillage_payout(ImprovementKind::Aquaculture, 5), (0, 0));

    let (mut s, id) = game();
    let p1 = PlayerId(1);
    if let Some(d) = &mut s.diplomacy {
        for r in &mut d.relations {
            r.state = crate::diplomacy::RelationState::War;
        }
    }
    s.player_mut(P0).techs.extend([
        TechId::Irrigation,
        TechId::Machinery,
        TechId::GreenRevolution,
    ]);
    let forest = at(4, 5);
    let coast = at(5, 4);
    for (h, terrain) in [(forest, Terrain::Forest), (coast, Terrain::Coast)] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = terrain;
        t.resource = None;
        t.improved = true;
        t.pillaged = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }

    let raider_forest = crate::game::spawn_unit(&mut s, p1, UnitKind::Spearman, forest);
    let preview =
        crate::rules::units::pillage_preview(&s, p1, &s.units[&raider_forest]).expect("legal");
    assert_eq!(preview.improvement, ImprovementKind::LumberMill);
    assert_eq!(preview.heal, 0);
    assert_eq!(preview.gold, PILLAGE_GOLD_PER_ERA);

    // Even if a unit stood on a Coast tile with Aquaculture, pillaging is blocked.
    let raider_coast = crate::game::spawn_unit(&mut s, p1, UnitKind::Spearman, coast);
    assert!(
        crate::rules::units::pillage_blocker(&s, p1, &s.units[&raider_coast])
            .unwrap()
            .contains("cannot be pillaged")
    );
}

#[test]
fn candidates_prioritize_nearest_ring_and_support_multi_queuing() {
    let (mut s, id) = game();
    s.player_mut(P0).techs.insert(TechId::Irrigation);
    let near = at(4, 5); // ring 1
    let far = at(3, 5); // ring 2
    for h in [near, far] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = Terrain::Grassland;
        t.resource = None;
        t.improved = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }
    let c = s.cities[&id].clone();
    let list = candidates(&s, &c);
    let near_pos = list.iter().position(|i| *i == farm(near)).unwrap();
    let far_pos = list.iter().position(|i| *i == farm(far)).unwrap();
    assert!(
        near_pos < far_pos,
        "ring-1 tiles must precede ring-2 tiles in candidates"
    );

    // Queue both farms in one turn and verify both remain valid in the queue.
    let order = Order::SetProductionQueue {
        city: id,
        queue: vec![farm(near), farm(far)],
    };
    assert!(crate::validate_orders(&s, P0, std::slice::from_ref(&order)).is_empty());
    let (next, _) = resolve_turn(&s, &orders(P0, vec![order]));
    assert_eq!(next.cities[&id].producing, Some(farm(near)));
    assert_eq!(next.cities[&id].production_queue, vec![farm(far)]);
}

#[test]
fn bare_hill_mine_stays_at_one_production() {
    assert_eq!(
        terrain_yields(ImprovementKind::Mine, |_| false),
        Yields::new(0, 1, 0, 0)
    );
    assert_eq!(
        terrain_yields(ImprovementKind::Mine, |t| t == TechId::IronWorking),
        Yields::new(0, 1, 0, 0)
    );
    assert_eq!(
        terrain_yields(ImprovementKind::Mine, |t| {
            matches!(t, TechId::IronWorking | TechId::Railways)
        }),
        Yields::new(0, 1, 0, 0)
    );
    assert_eq!(
        terrain_yields(ImprovementKind::Mine, |t| t == TechId::Railways),
        Yields::new(0, 1, 0, 0)
    );
}

#[test]
fn hidden_resource_reveal_preserves_mismatched_terrain_improvements_until_replaced() {
    let (mut s, id) = game();
    let oil_grass = at(4, 5);
    let niter_plains = at(5, 4);
    let coal_forest = at(6, 4);
    let silicon_hill = at(4, 6);
    let iron_hill = at(5, 6);

    s.player_mut(P0)
        .techs
        .extend([TechId::Irrigation, TechId::BronzeWorking, TechId::Machinery]);

    for (h, terrain, res, kind) in [
        (
            oil_grass,
            Terrain::Grassland,
            Resource::Oil,
            ImprovementKind::Farm,
        ),
        (
            niter_plains,
            Terrain::Plains,
            Resource::Niter,
            ImprovementKind::Farm,
        ),
        (
            coal_forest,
            Terrain::Forest,
            Resource::Coal,
            ImprovementKind::LumberMill,
        ),
        (
            silicon_hill,
            Terrain::Hills,
            Resource::Silicon,
            ImprovementKind::Mine,
        ),
        (
            iron_hill,
            Terrain::Hills,
            Resource::Iron,
            ImprovementKind::Mine,
        ),
    ] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = terrain;
        t.resource = Some(res);
        t.improved = false;
        t.terrain_improvement = None;
        t.pillaged = false;
        t.owner = Some(P0);
        t.city = Some(id);
        complete_kind(&mut s, h, kind);
    }

    // Before reveal, each tile records its terrain improvement kind.
    assert_eq!(
        s.map.get(oil_grass).unwrap().terrain_improvement,
        Some(ImprovementKind::Farm)
    );
    assert_eq!(
        s.map.get(coal_forest).unwrap().terrain_improvement,
        Some(ImprovementKind::LumberMill)
    );
    assert_eq!(
        s.map.get(iron_hill).unwrap().terrain_improvement,
        Some(ImprovementKind::Mine)
    );

    let mut events = Vec::new();
    // Revealing Iron on a mined bare Hill carries over seamlessly (Mine == Mine).
    crate::eras::learn(&mut s, P0, TechId::IronWorking, &mut events);
    assert!(has_resource_improvement(
        s.map.get(iron_hill).unwrap(),
        Resource::Iron
    ));
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(iron_hill).unwrap(),
            false,
            |t| { s.player(P0).techs.contains(&t) }
        ),
        Yields::new(0, 2, 0, 0)
    );

    // Revealing Oil on a Grassland Farm keeps the Farm yielding +1 Food (no silent deletion,
    // no free Oil Well, no free +1 Oil supply) and allows building OilWell over it.
    crate::eras::learn(&mut s, P0, TechId::Combustion, &mut events);
    assert!(s.map.get(oil_grass).unwrap().improved);
    assert!(!has_resource_improvement(
        s.map.get(oil_grass).unwrap(),
        Resource::Oil
    ));
    assert_eq!(
        tile_kind(&s, s.map.get(oil_grass).unwrap()),
        Some(ImprovementKind::Farm)
    );
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(oil_grass).unwrap(),
            false,
            |t| { s.player(P0).techs.contains(&t) }
        ),
        Yields::new(1, 0, 0, 0)
    );
    assert_eq!(
        crate::resources::supply_views(&s, P0)
            .into_iter()
            .find(|v| v.resource == Resource::Oil)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT
    );
    let c = s.cities[&id].clone();
    assert_eq!(blocker(&s, &c, ImprovementKind::OilWell, oil_grass), None);

    // Building OilWell replaces the Farm with the Oil Well (clears terrain_improvement).
    complete_kind(&mut s, oil_grass, ImprovementKind::OilWell);
    assert!(has_resource_improvement(
        s.map.get(oil_grass).unwrap(),
        Resource::Oil
    ));
    assert_eq!(s.map.get(oil_grass).unwrap().terrain_improvement, None);
    assert_eq!(
        crate::resources::supply_views(&s, P0)
            .into_iter()
            .find(|v| v.resource == Resource::Oil)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT + crate::resources::SUPPLY_PER_MINE
    );

    // Revealing Niter on a Plains Farm keeps the Farm yielding +1 Food and lets SaltpetreWorks build.
    crate::eras::learn(&mut s, P0, TechId::Gunpowder, &mut events);
    assert!(!has_resource_improvement(
        s.map.get(niter_plains).unwrap(),
        Resource::Niter
    ));
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(niter_plains).unwrap(),
            false,
            |t| { s.player(P0).techs.contains(&t) }
        ),
        Yields::new(1, 0, 0, 0)
    );
    assert_eq!(
        blocker(&s, &c, ImprovementKind::SaltpetreWorks, niter_plains),
        None
    );

    // Revealing Coal on a Forest Lumber Mill keeps the Lumber Mill (+1 Prod) and no free +1 Coal supply.
    crate::eras::learn(&mut s, P0, TechId::Industrialization, &mut events);
    assert!(!has_resource_improvement(
        s.map.get(coal_forest).unwrap(),
        Resource::Coal
    ));
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(coal_forest).unwrap(),
            false,
            |t| { s.player(P0).techs.contains(&t) }
        ),
        Yields::new(0, 1, 0, 0)
    );
    assert_eq!(
        crate::resources::supply_views(&s, P0)
            .into_iter()
            .find(|v| v.resource == Resource::Coal)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT
    );
    assert_eq!(blocker(&s, &c, ImprovementKind::Mine, coal_forest), None);

    // Revealing Silicon on a bare-Hill Mine keeps the bare-Hill Mine (+1 Prod) and lets QuartzMine build.
    crate::eras::learn(&mut s, P0, TechId::AutonomousSystems, &mut events);
    assert!(!has_resource_improvement(
        s.map.get(silicon_hill).unwrap(),
        Resource::Silicon
    ));
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(silicon_hill).unwrap(),
            false,
            |t| { s.player(P0).techs.contains(&t) }
        ),
        Yields::new(0, 1, 0, 0)
    );
    assert_eq!(
        blocker(&s, &c, ImprovementKind::QuartzMine, silicon_hill),
        None
    );
}

#[test]
fn ownership_transfers_buy_city_and_release_then_claim_never_turn_farm_into_oil_well() {
    let (mut s, id) = game();
    let p1 = PlayerId(1);
    let oil_grass = at(4, 5);

    // P0 (no Combustion) builds a Grassland Farm over hidden Oil.
    s.player_mut(P0).techs.insert(TechId::Irrigation);
    {
        let t = s.map.get_mut(oil_grass).unwrap();
        t.terrain = Terrain::Grassland;
        t.resource = Some(Resource::Oil);
        t.improved = false;
        t.terrain_improvement = None;
        t.pillaged = false;
        t.owner = Some(P0);
        t.city = Some(id);
    }
    complete_kind(&mut s, oil_grass, ImprovementKind::Farm);

    // P1 knows Combustion (can see Oil).
    s.player_mut(p1).techs.insert(TechId::Combustion);

    // 1. Simulate buy_city transfer of city & tiles from P0 to P1.
    s.cities.get_mut(&id).unwrap().owner = p1;
    for t in &mut s.map.tiles {
        if t.city == Some(id) {
            t.owner = Some(p1);
        }
    }
    assert!(!has_resource_improvement(
        s.map.get(oil_grass).unwrap(),
        Resource::Oil
    ));
    assert_eq!(
        tile_kind(&s, s.map.get(oil_grass).unwrap()),
        Some(ImprovementKind::Farm)
    );
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(oil_grass).unwrap(),
            false,
            |t| { s.player(p1).techs.contains(&t) }
        ),
        Yields::new(1, 0, 0, 0)
    );
    assert_eq!(
        crate::resources::supply_views(&s, p1)
            .into_iter()
            .find(|v| v.resource == Resource::Oil)
            .unwrap()
            .supplied
            .total,
        crate::resources::SUPPLY_PER_DEPOSIT
    );

    // 2. Simulate release-then-claim (tile becomes unowned, then claimed by P1).
    {
        let t = s.map.get_mut(oil_grass).unwrap();
        t.owner = None;
        t.city = None;
    }
    assert_eq!(
        tile_kind(&s, s.map.get(oil_grass).unwrap()),
        Some(ImprovementKind::Farm)
    );
    {
        let t = s.map.get_mut(oil_grass).unwrap();
        t.owner = Some(p1);
        t.city = Some(id);
    }
    assert!(!has_resource_improvement(
        s.map.get(oil_grass).unwrap(),
        Resource::Oil
    ));
    assert_eq!(
        tile_improvement_yields(
            Default::default(),
            s.map.get(oil_grass).unwrap(),
            false,
            |t| { s.player(p1).techs.contains(&t) }
        ),
        Yields::new(1, 0, 0, 0)
    );
    assert_eq!(
        blocker(&s, &s.cities[&id], ImprovementKind::OilWell, oil_grass),
        None
    );
}

#[test]
fn the_yield_breakdown_names_a_mismatched_terrain_improvement_on_a_deposit() {
    let (mut s, id) = game();
    let tile = at(6, 5);
    s.player_mut(P0)
        .techs
        .extend([TechId::Irrigation, TechId::Combustion]);
    let t = s.map.get_mut(tile).unwrap();
    t.terrain = Terrain::Grassland;
    t.resource = Some(Resource::Oil);
    t.improved = true;
    t.terrain_improvement = Some(ImprovementKind::Farm);
    let y = economy::city_yields(&s, &s.cities[&id]);
    assert!(y.worked.contains(&tile), "the Farm tile is worked");
    let labels: Vec<_> = y.sources.iter().map(|x| x.label.to_string()).collect();
    assert!(
        labels.iter().any(|l| l == "Improvements: Farm"),
        "the Farm's Food is listed as the Farm: {labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l.contains("Oil Well")),
        "no Oil Well is built: {labels:?}"
    );
}

#[test]
fn fishing_boats_improve_fish_on_turn_one_and_upgrade_to_aquaculture() {
    let (mut s, id) = game();
    let fish = at(6, 5);
    {
        let t = s.map.get_mut(fish).unwrap();
        t.terrain = Terrain::Coast;
        t.resource = Some(Resource::Fish);
        t.improved = false;
        t.terrain_improvement = None;
        t.owner = Some(P0);
        t.city = Some(id);
    }

    // Turn 1 (no techs): Fishing Boats are legal at 30 Production.
    assert_eq!(base_cost(ImprovementKind::FishingBoats), 30);
    assert_eq!(kind_for(Resource::Fish), ImprovementKind::FishingBoats);
    assert_eq!(name(ImprovementKind::FishingBoats, false), "Fishing Boats");
    assert_eq!(name(ImprovementKind::FishingBoats, true), "Aquaculture");
    assert_eq!(
        blocker(&s, &s.cities[&id], ImprovementKind::FishingBoats, fish),
        None
    );
    assert!(
        candidates(&s, &s.cities[&id]).contains(&ProductionItem::Improvement {
            improvement: ImprovementKind::FishingBoats,
            tile: fish,
        })
    );

    // Unimproved Fish yields only Coast base (1F 1G).
    let before = resources::tile_yields(
        Default::default(),
        Faction::Switzerland,
        s.map.get(fish).unwrap(),
        |_| false,
    );
    assert_eq!(before, Yields::new(1, 0, 1, 0));

    // Built Fishing Boats add +2 Food (3F 1G total), and cannot be pillaged.
    complete_kind(&mut s, fish, ImprovementKind::FishingBoats);
    let improved = resources::tile_yields(
        Default::default(),
        Faction::Switzerland,
        s.map.get(fish).unwrap(),
        |_| false,
    );
    assert_eq!(improved, Yields::new(3, 0, 1, 0));
    assert_eq!(pillage_payout(ImprovementKind::FishingBoats, 0), (0, 0));
    assert!(!crate::rules::barbarians::pillageable(&s, fish));

    // Green Revolution upgrades Fishing Boats in place to Aquaculture (+1 Food -> 4F 1G total).
    s.player_mut(P0).techs.insert(TechId::GreenRevolution);
    let upgraded_y = resources::tile_yields(
        Default::default(),
        Faction::Switzerland,
        s.map.get(fish).unwrap(),
        |t| s.player(P0).techs.contains(&t),
    );
    assert_eq!(upgraded_y, Yields::new(4, 0, 1, 0));
    assert!(upgraded(ImprovementKind::FishingBoats, |t| {
        s.player(P0).techs.contains(&t)
    }));
}

#[test]
fn the_inca_are_not_offered_a_copper_mine_until_steam_power_gives_it_production() {
    let (mut s, id) = game();
    let copper = at(4, 4);
    let iron = at(5, 4);
    for (h, r) in [(copper, Resource::Copper), (iron, Resource::Iron)] {
        let t = s.map.get_mut(h).unwrap();
        t.terrain = Terrain::Hills;
        t.resource = Some(r);
        t.improved = false;
    }
    s.player_mut(P0).techs.insert(TechId::IronWorking);
    let copper_mine = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile: copper,
    };
    let iron_mine = ProductionItem::Improvement {
        improvement: ImprovementKind::Mine,
        tile: iron,
    };
    let offered = |s: &GameState, wanted: ProductionItem| {
        player_view(s, P0)
            .cities
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .any(|o| o.item == wanted)
    };
    assert!(offered(&s, copper_mine), "Copper's Gold for Byzantium");
    s.player_mut(P0).faction = Faction::Egypt;
    assert!(offered(&s, copper_mine), "Egypt keeps Copper's Gold");
    s.player_mut(P0).faction = Faction::Inca;
    s.player_mut(P0).gold = 0;
    // Mit'a: a Copper Mine only adds Gold, which the Inca do not have.
    assert!(!offered(&s, copper_mine));
    assert!(offered(&s, iron_mine), "a Mine on Iron supplies Iron");
    assert!(blocker(&s, &s.cities[&id], ImprovementKind::Mine, copper).is_none());
    // Steam Power adds Production to resource Mines: now it gives the Inca something.
    s.player_mut(P0).techs.insert(TechId::SteamPower);
    assert!(offered(&s, copper_mine));
}

#[test]
fn deep_mine_card_lines_name_only_what_the_faction_can_use() {
    use crate::data::tech_card_effects_for;
    let line = |f| tech_card_effects_for(f, TechId::IronWorking);
    assert_eq!(
        line(Faction::Byzantium),
        ["Mines upgrade: Deep Mine (+1 Gold on Copper, +1 Production on Iron and Coal)"]
    );
    assert_eq!(
        line(Faction::Inca),
        ["Mines upgrade: Deep Mine (+1 Production on Iron and Coal)"]
    );
    assert_eq!(
        line(Faction::Egypt),
        ["Mines upgrade: Deep Mine (+1 Gold on Copper)"]
    );
}
