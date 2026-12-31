//! What the AI asks and pays for cities handed back (`payment.rs`, issue 4506).
use crate::fixture::planner;
use crate::payment::{Gold, Goods, LockedResource, Locks, choices};
use crate::{Brain, ScriptedBrain};
use legatum_core::concessions::{Concession, Term};
use legatum_core::diplomacy::{PeaceProposal, RelationState, ResourceTerm, pair};
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::industry::SupplyKind;
use legatum_core::limited_wars::{Conquest, WarToll, draft_offer};
use legatum_core::resources::Resource;
use legatum_core::rules::battle::capture_city;
use legatum_core::rules::cities::found_city;
use legatum_core::state::{GameSetup, GameState, Map};
use legatum_core::*;
use std::collections::{BTreeMap, BTreeSet};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const LEVELS: [AiDifficulty; 3] = [
    AiDifficulty::VeryEasy,
    AiDifficulty::Easy,
    AiDifficulty::Normal,
];

/// A holds the first `lost` of B's three towns. Armies are counted in Horsemen.
struct War {
    lost: usize,
    turns: u32,
    b: usize,
    /// C's, next door to both.
    c: usize,
    /// A's conquest points from other Wars.
    points: i32,
}

/// A fresh War that B has all but lost, and nobody else to fear.
const WON: War = War {
    lost: 3,
    turns: 4,
    b: 2,
    c: 2,
    points: 0,
};

struct World {
    s: GameState,
    /// B's towns, then its capital.
    b: Vec<CityId>,
}

fn stage(w: &War) -> World {
    let mut setup = GameSetup::all_ai(11);
    (setup.width, setup.height, setup.barbarians) = (40, 24, false);
    setup.rule_experiments.start_met = true;
    setup.deals = true;
    setup.players.truncate(3);
    let factions = [Faction::Rome, Faction::Athens, Faction::Switzerland];
    for (p, f) in setup.players.iter_mut().zip(factions) {
        p.faction = f;
    }
    let mut s = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
    s.turn = 60;
    let at = Hex::from_offset;
    let mut city = |owner, x, y| {
        let settler = spawn_unit(&mut s, owner, UnitKind::Settler, at(x, y));
        let id = found_city(&mut s, settler, &mut Vec::new()).unwrap();
        s.cities.get_mut(&id).unwrap().population = 6;
        id
    };
    city(A, 6, 6);
    city(A, 6, 12);
    let capital = city(B, 20, 6);
    let mut b = [(14, 6), (14, 11), (14, 16)]
        .map(|(x, y)| city(B, x, y))
        .to_vec();
    b.push(capital);
    city(C, 12, 21);
    city(C, 22, 20);
    for p in &mut s.players {
        for i in 0..s.map.tiles.len() {
            p.explored.set(i);
        }
        p.techs.insert(TechId::IronWorking);
        p.gold = 100;
    }
    s.player_mut(B).gold = 600;
    let d = s.diplomacy.as_mut().unwrap();
    let teams = pair(TeamId(0), TeamId(1));
    let war = d.relations.iter_mut().find(|r| (r.a, r.b) == teams);
    war.unwrap().state = RelationState::War;
    d.limited.tolls.push(WarToll {
        a: teams.0,
        b: teams.1,
        since: 60 - w.turns,
        units_lost: [0; 2],
        cities_destroyed: [0; 2],
    });
    if w.points > 0 {
        let old = Conquest::plain(teams.0, 58, w.points);
        d.limited.conquests.push(old);
    }
    for c in &b[..w.lost] {
        capture_city(&mut s, *c, A, &mut Vec::new());
    }
    for (owner, n, x) in [(A, 10, 1), (B, w.b, 26), (C, w.c, 34)] {
        for i in 0..n {
            let (x, y) = (x + (i / 20) as i32, 2 + (i % 20) as i32);
            spawn_unit(&mut s, owner, UnitKind::Horseman, at(x, y));
        }
    }
    World { s, b }
}

/// Four Iron Mines by B's capital, which A never took: four a turn.
fn iron_at_home(w: &mut World) {
    let at = w.s.cities[&w.b[3]].pos;
    mines(w, at, 4);
}

/// `n` Iron Mines beside the town at `at` that both sides have seen: 1 Iron a turn each.
fn mines(w: &mut World, at: Hex, n: usize) {
    let mut land = at.within(2);
    let town = w.s.map.get(at).unwrap().clone();
    land.retain(|h| {
        let tile = w.s.map.get(*h);
        *h != at && tile.is_some_and(|t| t.city.is_none() || t.city == town.city)
    });
    land.sort_by_key(|h| (h.distance(at), *h));
    for h in land.into_iter().take(n) {
        let tile = w.s.map.get_mut(h).unwrap();
        tile.resource = Some(Resource::Iron);
        tile.improved = true;
        (tile.owner, tile.city) = (town.owner, town.city);
        let (i, len) = (w.s.map.index(h).unwrap(), w.s.map.tiles.len());
        for p in [A, B] {
            let player = w.s.player_mut(p);
            player.explored.set(i);
            player.tile_memory.resize(len, None);
            player.tile_memory[i] = Some(legatum_core::state::TileMemory {
                owner: town.owner,
                ruin: false,
                improved: true,
                terrain_improvement: None,
                pillaged: false,
                city: None,
            });
        }
    }
}

fn stock(s: &mut GameState, p: PlayerId, n: i32) {
    s.player_mut(p).stock = [(SupplyKind::Iron, n)].into_iter().collect();
}

fn brain(s: &GameState, p: PlayerId, level: AiDifficulty) -> ScriptedBrain {
    ScriptedBrain::with_difficulty(s.player(p).faction, 7, p, level)
}

fn iron(amount: i32, at_once: bool) -> Option<Goods> {
    Some(Goods {
        resource: Resource::Iron,
        amount,
        at_once,
    })
}

fn pays(gold: i32, goods: Option<Goods>) -> Option<Concession> {
    Some(Concession {
        gold_per_turn: 0,
        payer: B,
        recipient: A,
        gold,
        resource: goods.map(|g| legatum_core::concessions::Term {
            resource: g.resource,
            amount: g.amount,
        }),
        at_once: goods.is_some_and(|g| g.at_once),
    })
}

/// `n` Gold a turn.
fn each(n: i32) -> Option<Concession> {
    Some(Concession {
        gold_per_turn: n,
        ..pays(0, None).unwrap()
    })
}

/// Whether `who` signs what `from` asks, the same at every level.
fn signs(s: &GameState, who: PlayerId, keeps: &[CityId], pay: Option<Concession>) -> bool {
    let from = if who == A { B } else { A };
    let (s, offer) = draft_offer(s, from, s.team_of(who), keeps, pay).expect("legal terms");
    let said = LEVELS.map(|level| {
        let view = player_view(&s, who);
        brain(&s, who, level).would_settle(&view, &offer).unwrap()
    });
    assert_eq!(said, [said[2]; 3], "every level answers alike");
    said[2]
}

type Sent = (Vec<CityId>, bool, Option<Concession>);

fn sent(s: &GameState, who: PlayerId, level: AiDifficulty) -> Option<Sent> {
    let orders = brain(s, who, level).orders(&player_view(s, who));
    assert!(validate_orders(s, who, &orders).is_empty(), "{orders:?}");
    orders.into_iter().find_map(|o| match o {
        Order::ProposeSettlement {
            cities,
            impose,
            concession,
            ..
        } => Some((cities, impose, concession)),
        _ => None,
    })
}

fn draft(s: &GameState, keeps: &[CityId], pay: Option<Concession>) -> (GameState, PeaceProposal) {
    draft_offer(s, A, TeamId(1), keeps, pay).unwrap()
}

#[test]
fn a_winner_takes_goods_for_cities_its_neighbours_would_unite_over() {
    // One city short of the line, beside a strong neighbour: it hands the towns back, for a price.
    let w = stage(&War {
        c: 16,
        points: 1100,
        ..WON
    });
    for level in [AiDifficulty::Easy, AiDifficulty::Normal] {
        let (cities, impose, pay) = sent(&w.s, A, level).expect("an offer");
        let pay = pay.unwrap_or_else(|| panic!("{level:?} asks nothing for {cities:?}"));
        assert!(cities.is_empty() && !impose, "{level:?} keeps {cities:?}");
        assert_eq!((pay.payer, pay.recipient), (B, A));
        // What it asks is what the other side signs.
        assert!(signs(&w.s, B, &cities, Some(pay)), "{level:?}: {pay:?}");
        let ask = Order::ProposeSettlement {
            to: TeamId(1),
            cities,
            impose,
            concession: Some(pay),
        };
        let (s, _) = resolve_turn(&w.s, &[(A, vec![ask])].into());
        let orders = brain(&s, B, level).orders(&player_view(&s, B));
        let had = s.player(B).gold;
        let (s, _) = resolve_turn(&s, &[(B, orders)].into());
        assert!(!s.at_war(A, B), "{level:?}");
        let r = &s.diplomacy.as_ref().unwrap().concessions[0];
        assert_eq!((r.terms, r.returned.len()), (pay, 3));
        assert!(s.player(B).gold <= had + 60 - pay.gold);
    }
    // With nobody to fear it keeps every town.
    let w = stage(&War { c: 0, ..WON });
    let (cities, ..) = sent(&w.s, A, AiDifficulty::Normal).unwrap();
    assert_eq!(cities.len(), 3);
}

/// While a third empire is about to win, the price of peace would only prolong the wrong War.
#[test]
fn a_winner_asks_for_no_payment_while_a_third_empire_is_about_to_win() {
    let w = stage(&War {
        c: 16,
        points: 1100,
        ..WON
    });
    // The payment A asks for in its offer, with C at `vp` of 10 points; `None` without an offer.
    let asks = |vp: u32, allied: bool| {
        let mut v = player_view(&w.s, A);
        v.standings = (v.standings.iter().cloned())
            .map(|mut s| {
                s.target = 10;
                if s.team == TeamId(2) {
                    s.vp = vp;
                }
                s
            })
            .collect::<Vec<_>>()
            .into();
        if allied {
            let r = v.diplomacy.relations.iter_mut();
            for r in r.filter(|r| r.between(TeamId(1), TeamId(2))) {
                r.state = RelationState::Alliance;
            }
        }
        let mut p = planner(&v, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.runaway_coalition = 0;
        p.decisions.settle_for_runaway = 30;
        match p.settlement_offer(TeamId(1)) {
            Some(Order::ProposeSettlement { concession, .. }) => Some(concession.is_some()),
            _ => None,
        }
    };
    assert_eq!(
        asks(8, false),
        Some(true),
        "it leads, but is not about to win"
    );
    assert_eq!(asks(9, false), Some(false), "peace without a price");
    assert_eq!(
        asks(9, true),
        Some(true),
        "peace with its ally frees nothing"
    );
}

#[test]
fn a_loser_pays_a_fair_price_and_never_for_what_it_can_win_back() {
    let mut w = stage(&War { lost: 1, ..WON });
    stock(&mut w.s, B, 200);
    assert!(signs(&w.s, B, &[], pays(50, None)));
    assert!(signs(&w.s, B, &[], pays(0, iron(5, true))));
    // Storming left a village, worth 220 Gold: not all of that, and not all its Iron besides.
    assert!(!signs(&w.s, B, &[], pays(600, None)));
    assert!(!signs(&w.s, B, &[], pays(200, iron(200, true))));
    // Three times as strong as A, it takes the town back itself.
    let strong = stage(&War {
        lost: 1,
        b: 36,
        ..WON
    });
    assert!(!signs(&strong.s, B, &[], pays(200, None)));
}

#[test]
fn a_loser_never_pays_a_rival_about_to_win() {
    let mut w = stage(&War { lost: 1, ..WON });
    assert!(signs(&w.s, B, &[], pays(50, None)));
    missions::fixture::score(&mut w.s, A, 6);
    w.s.setup.rule_experiments.vp_target = Some(8);
    let view = player_view(&w.s, B);
    let near = |s: &legatum_core::view::TeamStanding| s.team == TeamId(0) && s.vp + 2 >= s.target;
    assert!(view.standings.iter().any(near));
    assert!(!signs(&w.s, B, &[], pays(50, None)));
}

#[test]
fn a_loser_asked_too_much_answers_with_what_it_can_pay() {
    let w = stage(&War { lost: 1, ..WON });
    let ask = Order::ProposeSettlement {
        to: TeamId(1),
        cities: Vec::new(),
        impose: false,
        concession: pays(600, None),
    };
    let (s, _) = resolve_turn(&w.s, &[(A, vec![ask])].into());
    for level in [AiDifficulty::Easy, AiDifficulty::Normal] {
        let (cities, impose, pay) = sent(&s, B, level).expect("a counter-offer");
        let gold = pay.expect("a payment").gold;
        assert!(cities.is_empty() && !impose);
        assert!((1..600).contains(&gold), "{level:?} offers {gold}");
        assert!(signs(&s, B, &[], pays(gold, None)));
    }
}

/// The table's quote, the live answer and the orders left after the AI's last planning step.
#[test]
fn a_quoted_answer_to_a_payment_is_the_one_the_ai_sends() {
    let mut w = stage(&War { lost: 1, ..WON });
    iron_at_home(&mut w);
    stock(&mut w.s, B, 200);
    let mut said = BTreeSet::new();
    for pay in [
        pays(50, None),
        pays(600, None),
        pays(20, iron(2, false)),
        pays(300, iron(4, false)),
        pays(20, iron(10, true)),
        pays(0, iron(200, true)),
    ] {
        let quoted = signs(&w.s, B, &[], pay);
        let ask = Order::ProposeSettlement {
            to: TeamId(1),
            cities: Vec::new(),
            impose: false,
            concession: pay,
        };
        let (s, _) = resolve_turn(&w.s, &[(A, vec![ask])].into());
        let open = s.diplomacy.as_ref().unwrap().proposals[0].id;
        for level in LEVELS {
            let orders = brain(&s, B, level).orders(&player_view(&s, B));
            let yes = orders.iter().any(|o| {
                matches!(o, Order::RespondToProposal { proposal, accept: true, .. }
                    if *proposal == open)
            });
            assert_eq!(yes, quoted, "{level:?}: {pay:?}");
        }
        said.insert(quoted);
    }
    assert_eq!(said.len(), 2, "some signed and some refused");
}

/// How many Gold B adds to `goods` for its three towns back.
fn gold_with(w: &World, goods: Option<Goods>) -> Option<i32> {
    let (s, offer) = draft(&w.s, &[], None);
    let view = player_view(&s, B);
    let brain = brain(&s, B, AiDifficulty::Normal);
    let limits = brain.payment_limits(&view, &offer, A, &[goods]).unwrap();
    limits.first().map(|(_, most)| most.once)
}

#[test]
fn payments_after_the_truce_count_by_who_could_end_them() {
    let turns = |b: usize| {
        let mut w = stage(&War { b, ..WON });
        iron_at_home(&mut w);
        let v = player_view(&w.s, A);
        let p = planner(&v, 7);
        let ours = p.turns_paid(B, A);
        let v = player_view(&w.s, B);
        assert_eq!(planner(&v, 7).turns_paid(B, A), ours, "both sides agree");
        ours
    };
    // Ten under the truce, and 90, 60, 30 or 10 percent of the other twenty.
    let of = |percent: i32| 100 * 10 + percent * 20;
    assert_eq!([2, 9, 14, 30].map(turns), [of(90), of(60), of(30), of(10)]);
    // At once there is nothing to end.
    let w = stage(&WON);
    let v = player_view(&w.s, A);
    let p = planner(&v, 7);
    let lump = iron(20, true).unwrap();
    assert_eq!(p.amount_paid(B, A, lump), 20);
}

#[test]
fn a_payer_as_strong_as_its_creditor_has_a_reason_to_end_the_payments() {
    let relief = |b: usize, rate: i32| {
        let mut w = stage(&War { b, ..WON });
        iron_at_home(&mut w);
        let pay = pays(0, iron(rate, false)).filter(|_| rate > 0);
        let ask = Order::ProposeSettlement {
            to: TeamId(1),
            cities: Vec::new(),
            impose: false,
            concession: pay,
        };
        let (s, _) = resolve_turn(&w.s, &[(A, vec![ask])].into());
        let yes = Order::RespondToProposal {
            proposal: s.diplomacy.as_ref().unwrap().proposals[0].id,
            accept: true,
            explanation: None,
        };
        let (s, _) = resolve_turn(&s, &[(B, vec![yes])].into());
        assert!(!s.at_war(A, B));
        let v = player_view(&s, B);
        planner(&v, 7).relief(TeamId(0))
    };
    assert_eq!(relief(2, 4), 0, "it could not win that War");
    assert_eq!(relief(20, 0), 0);
    let (one, four) = (relief(20, 1), relief(20, 4));
    assert!(0 < one && one < four && four <= 40, "{one}, {four}");
}

/// Everything A could ask for its three towns, within `locks`.
fn offered(w: &World, locks: &Locks, impose: bool) -> Vec<Option<Goods>> {
    let view = player_view(&w.s, A);
    let front = &view.diplomacy.limited.as_ref().unwrap().wars[0];
    let row = front.payments.iter().find(|p| p.payer == B).unwrap();
    let none = BTreeMap::new();
    let stock = view.diplomacy.spare_supply.get(&B).unwrap_or(&none);
    choices(
        row,
        &front.cities,
        &BTreeSet::new(),
        A,
        stock,
        impose,
        locks,
    )
}

#[test]
fn choices_stay_within_the_deposits_and_the_stock() {
    let mut w = stage(&WON);
    assert_eq!(offered(&w, &Locks::default(), false), [None]);
    iron_at_home(&mut w);
    stock(&mut w.s, B, 150);
    let most = |impose: bool, at_once: bool| {
        let all = offered(&w, &Locks::default(), impose);
        let form = all.into_iter().flatten().filter(|g| g.at_once == at_once);
        form.map(|g| g.amount).max()
    };
    assert_eq!(
        (most(false, false), most(false, true)),
        (Some(4), Some(150))
    );
    // Imposed, forty at once for each of the three towns.
    assert_eq!((most(true, false), most(true, true)), (Some(4), Some(120)));
    // An amount the steps leave out can be locked; one beyond reach cannot.
    let lock = |g: Option<Goods>| Locks {
        gold: None,
        resource: Some(g.map_or(LockedResource::None, LockedResource::Term)),
    };
    for fine in [None, iron(4, false), iron(37, true)] {
        assert_eq!(offered(&w, &lock(fine), false), [fine]);
    }
    for beyond in [iron(5, false), iron(151, true)] {
        assert_eq!(offered(&w, &lock(beyond), false), []);
    }
}

/// The payment A would fill in for its three towns, as the peace table asks for it.
fn filled(w: &World, locks: &Locks, impose: bool) -> Option<Option<Concession>> {
    let terms = offered(w, locks, impose);
    let limits = (!impose).then(|| {
        let (s, offer) = draft(&w.s, &[], None);
        let view = player_view(&s, B);
        let payer = brain(&s, B, AiDifficulty::Normal);
        payer.payment_limits(&view, &offer, A, &terms).unwrap()
    });
    let view = player_view(&w.s, A);
    let own = brain(&w.s, A, AiDifficulty::Normal);
    let none = BTreeSet::new();
    let best = own.suggest_payment(&view, &none, [B, A], terms, limits, locks);
    best.map(|(pay, _)| pay)
}

/// Asked for more, the table stops below the coalition's line and says so.
#[test]
fn what_is_filled_in_never_crosses_the_line() {
    let ask = |points: i32, locks: &Locks| {
        let mut w = stage(&War { points, ..WON });
        iron_at_home(&mut w);
        let terms = offered(&w, locks, true);
        let view = player_view(&w.s, A);
        let own = brain(&w.s, A, AiDifficulty::Normal);
        let none = BTreeSet::new();
        let (pay, held) = own
            .suggest_payment(&view, &none, [B, A], terms, None, locks)
            .unwrap();
        (pay.map_or(0, |c| c.points()), held)
    };
    let free = Locks::default();
    assert_eq!(ask(0, &free), (200, false), "far from the line");
    let (points, held) = ask(1050, &free);
    assert!(points < 200 && held, "{points}");
    assert_eq!(ask(1190, &free), (0, true));
    // What the player locked crosses it already, by their own choice.
    let gold = Locks {
        gold: Some(Gold::once(300)),
        resource: None,
    };
    assert_eq!(ask(1190, &gold), (200, false));
}

#[test]
fn what_is_locked_stays_and_the_rest_is_filled_in() {
    let mut w = stage(&WON);
    iron_at_home(&mut w);
    stock(&mut w.s, B, 100);
    let lock = |gold, resource| Locks { gold, resource };
    let four = Some(LockedResource::Term(iron(4, false).unwrap()));
    let free = filled(&w, &Locks::default(), false).unwrap().unwrap();
    assert!(free.gold > 0);
    assert!(signs(&w.s, B, &[], Some(free)));
    // Four Iron a turn, and whatever Gold B adds.
    let with_iron = filled(&w, &lock(None, four), false).unwrap().unwrap();
    assert_eq!(Goods::of(&with_iron), iron(4, false));
    assert!(signs(&w.s, B, &[], Some(with_iron)));
    // One town kept and one handed back for four a turn: B gets them out of
    // the ground at home.
    let mut two = stage(&War { lost: 2, ..WON });
    iron_at_home(&mut two);
    stock(&mut two.s, B, 100);
    let (small, large) = (pays(0, iron(2, false)), pays(0, iron(4, false)));
    let agrees = |s: &GameState, pay| signs(s, B, &two.b[..1], pay);
    assert!(agrees(&two.s, small) && !agrees(&two.s, large), "a village");
    let mut town = two.s.clone();
    town.cities.get_mut(&two.b[1]).unwrap().population = 10;
    // B knows how large it is.
    spawn_unit(&mut town, B, UnitKind::Scout, Hex::from_offset(15, 11));
    assert!(agrees(&town, large), "a city of ten");
    assert!(!signs(&two.s, B, &two.b[..1], pays(0, iron(100, true))));
    // A locked zero stays zero, for either part.
    let no_gold = filled(&w, &lock(Some(Gold::once(0)), None), false).unwrap();
    assert!(no_gold.is_none_or(|c| c.gold == 0));
    let no_goods = filled(&w, &lock(None, Some(LockedResource::None)), false);
    assert_eq!(no_goods.unwrap().unwrap().resource, None);
    let nothing = lock(Some(Gold::once(0)), Some(LockedResource::None));
    assert_eq!(filled(&w, &nothing, false), Some(None));
    // More than it has or would pay: nothing fits, and nothing is changed.
    assert_eq!(filled(&w, &lock(Some(Gold::once(999)), None), false), None);
    // Imposed, only the caps count: 5 a turn for each town, or 100 at once and half of what B has.
    let forced = filled(&w, &lock(None, Some(LockedResource::None)), true);
    assert_eq!(forced.unwrap().unwrap().gold_per_turn, 15);
    assert_eq!(
        filled(&w, &lock(Some(Gold::each_turn(16)), None), true),
        None
    );
    let once = filled(&w, &lock(Some(Gold::once(300)), None), true);
    assert_eq!(once.unwrap().unwrap().gold, 300);
    assert_eq!(filled(&w, &lock(Some(Gold::once(301)), None), true), None);
}

#[test]
fn a_town_back_costs_a_payer_less_gold_the_more_iron_it_gives() {
    let mut w = stage(&WON);
    iron_at_home(&mut w);
    stock(&mut w.s, B, 100);
    let gold = |goods| gold_with(&w, goods).expect("it would sign");
    let (none, one, two) = (gold(None), gold(iron(1, false)), gold(iron(2, false)));
    assert!(
        none >= one && one >= two && none > two,
        "{none} {one} {two}"
    );
}

#[test]
fn a_brain_neither_spends_nor_promises_what_it_pays() {
    let w = stage(&War { lost: 1, ..WON });
    let v = player_view(&w.s, B);
    let mut p = planner(&v, 7);
    let before = p.gold_left;
    p.commit_payment(pays(200, iron(30, true)));
    assert_eq!(p.gold_left, before - 200);
    assert_eq!(p.resource_committed[&SupplyKind::Iron], 30);
    p.commit_payment(pays(200, None).map(|c| Concession { payer: A, ..c }));
    assert_eq!(p.gold_left, before - 200, "what another pays is not ours");
}

/// Give A a mission for a payment, with its army's part done: it fought B and took every town A
/// holds of B's.
fn mission(w: &mut World, resource: Option<Term>) {
    use legatum_core::missions::{Deed, Demand, MissionRecord, Slot};
    let faction = if resource.is_some() {
        Faction::Byzantium
    } else {
        Faction::Switzerland
    };
    w.s.player_mut(A).faction = faction;
    let asks = |s: &Slot| {
        let deeds = s.mission(faction).deeds;
        deeds.iter().any(|d| matches!(d, Deed::Concession(_)))
    };
    let slot = Slot::all().find(asks).unwrap();
    w.s.world_age = 9;
    let d = w.s.diplomacy.as_mut().unwrap();
    let war = d
        .relations
        .iter_mut()
        .find(|r| r.state == RelationState::War);
    war.unwrap().war_id = Some(1);
    d.next_war_id = 1;
    let city = w.s.cities_of(A).next().unwrap().clone();
    let held = w.b.iter().copied().filter(|c| w.s.cities[c].owner == A);
    let record = MissionRecord {
        city: city.id,
        city_name: city.name.clone(),
        started: 50,
        base_population: city.population,
        base_gold: 0,
        active: true,
        done: None,
        scoring: false,
        counts: Vec::new(),
        ran: None,
        auto: false,
        cut_off: false,
        targets: Vec::new(),
        demand: Some(Demand {
            payer: B,
            ask: legatum_core::missions::Ask {
                resource,
                gold: if resource.is_some() { 0 } else { 100 },
                gold_per_turn: if resource.is_some() { 0 } else { 5 },
            },
            war: Some(1),
            fought: true,
            taken: held.collect(),
            done: false,
        }),
        travellers: Default::default(),
        gifts: Default::default(),
        done_in: None,
    };
    w.s.player_mut(A).missions.insert(slot.key(), record);
}

/// What a mission asks for is what the AI asks for, and what the other AI signs.
#[test]
fn a_mission_for_a_payment_is_asked_for_exactly_and_signed() {
    let iron = Term {
        resource: Resource::Iron,
        amount: 4,
    };
    for resource in [None, Some(iron)] {
        // With nobody to fear it would keep every town, unless a mission pays more. Iron it has no use
        // for pays less, so there a neighbour watches.
        let c = if resource.is_some() { WON.c } else { 0 };
        let mut w = stage(&War { c, ..WON });
        iron_at_home(&mut w);
        mission(&mut w, resource);
        for level in LEVELS {
            let (cities, impose, pay) = sent(&w.s, A, level).expect("an offer");
            let pay = pay.unwrap_or_else(|| panic!("{level:?} asks nothing"));
            assert!(cities.len() < 3, "{level:?} gives nothing back");
            match resource {
                None => assert!(pay.all_gold() >= 100, "{level:?}: {pay:?}"),
                Some(t) => {
                    assert!(!pay.at_once, "{level:?}: {pay:?}");
                    let got = pay.resource.expect("a resource");
                    assert_eq!(got.resource, t.resource);
                    assert!(got.amount >= t.amount, "{level:?}: {pay:?}");
                }
            }
            assert!(!impose);
            // B signs, or offers what it can pay, and A takes that. The mission is done.
            let mut s = w.s.clone();
            let paid = (0..5).any(|_| {
                let orders = [A, B].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
                s = resolve_turn(&s, &orders.into()).0;
                // It may have begun another mission too, and a finished one forgets its payment.
                let mut all = s.player(A).missions.values();
                all.any(|r| r.done.is_some() || r.demand.as_ref().is_some_and(|d| d.done))
            });
            let ledger = &s.diplomacy.as_ref().unwrap().concessions;
            assert!(paid, "{level:?} asked {pay:?}, got {ledger:?}");
        }
    }
}

/// A Peace that brings no payment throws the War away, so A doesn't offer one just for its mission.
#[test]
fn no_plain_peace_is_offered_for_a_mission_that_wants_a_payment() {
    let mut w = stage(&War { c: 0, ..WON });
    w.s.player_mut(B).gold = 0;
    mission(&mut w, None);
    for level in LEVELS {
        let offer = sent(&w.s, A, level);
        let plain = |(_, impose, pay): &Sent| !impose && pay.is_none();
        assert!(
            offer.is_none_or(|o| !plain(&o) || o.0.len() == 3),
            "{level:?}"
        );
    }
}

/// An older mission waits to give the same towns back, so the Peace counts for that one. The AI
/// expects exactly what the end of the turn then gives.
#[test]
fn the_payment_it_expects_is_the_one_that_is_counted() {
    use legatum_core::missions::{Deed, Slot, Target, Terms, demand};
    let returns = |s: &Slot| {
        let deeds = s.mission(Faction::Switzerland).deeds;
        deeds.iter().any(|d| {
            matches!(
                d,
                Deed::Take {
                    terms: Terms::Return,
                    ..
                }
            )
        })
    };
    let other = Slot::all().find(returns).unwrap();
    for (started, counts) in [(40, false), (55, true)] {
        let mut w = stage(&War { c: 0, ..WON });
        mission(&mut w, None);
        let missions = &mut w.s.player_mut(A).missions;
        let (key, mut r) = missions
            .iter()
            .next()
            .map(|(k, r)| (*k, r.clone()))
            .unwrap();
        let payment = Slot::all().find(|s| s.key() == key).unwrap();
        let town = |city: &CityId| Target {
            city: *city,
            name: String::new(),
            owner: B,
            own: false,
            taken: Some(58),
            captor: None,
            ringed: false,
            done: false,
        };
        r.targets = w.b[..3].iter().map(town).collect();
        (r.demand, r.started) = (None, started);
        w.s.player_mut(A).missions.insert(other.key(), r);
        for level in LEVELS {
            let v = player_view(&w.s, A);
            let pay = pays(100, None).unwrap();
            let waits = demand::waits(&v, &pay);
            let expected = demand::counts_for(&waits, &w.b[..3]);
            assert_eq!(expected == Some(payment), counts, "{level:?}");
            let mut p = planner(&v, 7);
            p.difficulty = level;
            assert_eq!(
                p.finishes_mission(&BTreeSet::new(), &pay),
                counts,
                "{level:?}"
            );
            // What the AI itself offers, played to the end.
            let Some((kept, _, Some(pay))) = sent(&w.s, A, level) else {
                assert!(!counts, "{level:?} offers no payment");
                continue;
            };
            let kept: BTreeSet<CityId> = kept.into_iter().collect();
            let expected = p.finishes_mission(&kept, &pay);
            assert!(!counts || expected, "{level:?}: {pay:?}");
            let mut s = w.s.clone();
            for _ in 0..3 {
                let orders = [A, B].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
                s = resolve_turn(&s, &orders.into()).0;
                if !s.at_war(A, B) {
                    break;
                }
            }
            let ledger = &s.diplomacy.as_ref().unwrap().concessions;
            if ledger.iter().any(|r| r.terms == pay) {
                let r = s.player(A).missions.get(&key);
                let done = r.is_some_and(|r| r.done.is_some() || r.demand.as_ref().unwrap().done);
                assert_eq!(done, expected, "{level:?}: {ledger:?}");
            }
        }
    }
}

/// A Yam Relay Station opens its holder's land. Of an empire A never met, that changes neither the
/// missions A is shown nor the one it chooses.
#[test]
fn a_strangers_station_changes_no_mission() {
    let mut w = stage(&War { lost: 0, ..WON });
    w.s.world_age = 9;
    w.s.player_mut(A).faction = Faction::Switzerland;
    // C's land cuts A off from B, and A has not seen the city it belongs to.
    let town = w.s.cities_of(C).next().unwrap().id;
    let hidden = w.s.map.index(w.s.cities[&town].pos).unwrap();
    for y in 0..w.s.map.height {
        let i = w.s.map.index(Hex::from_offset(10, y)).unwrap();
        (w.s.map.tiles[i].owner, w.s.map.tiles[i].city) = (Some(C), Some(town));
    }
    let seen = &mut w.s.player_mut(A).explored;
    let mut left = legatum_core::bitset::BitSet::new(seen.len());
    (0..seen.len())
        .filter(|i| *i != hidden && seen.get(*i))
        .for_each(|i| left.set(i));
    *seen = left;
    let met = w.s.clone();
    let contacts = &mut w.s.diplomacy.as_mut().unwrap().contacts;
    contacts.as_mut().unwrap().remove(&(TeamId(0), TeamId(2)));
    let with = |s: &GameState| {
        let mut s = s.clone();
        let city = s.cities.get_mut(&town).unwrap();
        city.buildings.insert(BuildingKind::YamRelayStation);
        s.player_mut(C).hall_city = Some(town);
        s
    };
    let shown = |s: &GameState| format!("{:?}", player_view(s, A).missions);
    let built = with(&w.s);
    assert_eq!(shown(&w.s), shown(&built));
    for level in LEVELS {
        let chosen = |s: &GameState| brain(s, A, level).orders(&legatum_core::ai_view(s, A));
        assert_eq!(chosen(&w.s), chosen(&built), "{level:?}");
    }
    // Of an empire it has met, the station is no secret.
    assert_ne!(shown(&met), shown(&with(&met)));
}

/// The world market comes last in a turn: it sells no Iron and spends no Gold that a Peace takes.
#[test]
fn the_market_gets_what_a_payment_leaves() {
    let mut w = stage(&War { lost: 1, ..WON });
    iron_at_home(&mut w);
    stock(&mut w.s, B, 200);
    let traded = |pay: Option<Concession>, gold: i32| {
        let mut s = w.s.clone();
        s.player_mut(B).gold = gold;
        let (s, offer) = draft(&s, &[], pay);
        let v = player_view(&s, B);
        let p = planner(&v, 7);
        let orders = [Order::RespondToProposal {
            proposal: offer.id,
            accept: true,
            explanation: None,
        }];
        let trades = &p.campaigns.trades;
        let purse = crate::market::Purse {
            reserve: 0,
            percent: 100,
        };
        let market = crate::market::plan(&v, &orders, trades, purse, p.supply_demand.arms);
        let all: Vec<_> = orders.iter().chain(&market).cloned().collect();
        assert!(validate_orders(&s, B, &all).is_empty(), "{all:?}");
        market.iter().fold((0, 0), |(sold, spent), o| match o {
            Order::MarketSell { amount, .. } => (sold + amount, spent),
            Order::MarketBuy { kind, amount } => {
                let q = legatum_core::market::traded(&s, *kind);
                let cost = legatum_core::market::buy_total(*kind, q, *amount);
                (sold, spent + cost.unwrap())
            }
            _ => (sold, spent),
        })
    };
    assert!(traded(None, 0).0 > 0, "it has Iron to spare");
    assert_eq!(traded(pays(0, iron(195, true)), 0).0, 0);
    let (_, spent) = traded(pays(300, None), 340);
    assert!(spent <= 40, "{spent}");
}

/// `best_payment` weighs the Gold at a few amounts only, and must miss nothing by it.
#[test]
fn nothing_better_than_what_is_filled_in_can_be_found() {
    let iron = Term {
        resource: Resource::Iron,
        amount: 4,
    };
    let wars = [(0, 0), (0, 16), (1050, 16), (1150, 16)];
    let asks = [None, Some(None), Some(Some(iron))];
    for ((points, c), asks) in wars.into_iter().flat_map(|w| asks.map(|a| (w, a))) {
        let mut w = stage(&War { points, c, ..WON });
        iron_at_home(&mut w);
        stock(&mut w.s, B, 45);
        stock(&mut w.s, A, 0);
        if let Some(resource) = asks {
            mission(&mut w, resource);
        }
        let terms = offered(&w, &Locks::default(), false);
        assert_eq!(terms.len(), 1 + 4 + 45);
        let limits = {
            let (s, offer) = draft(&w.s, &[], None);
            let view = player_view(&s, B);
            let payer = brain(&s, B, AiDifficulty::Normal);
            payer.payment_limits(&view, &offer, A, &terms).unwrap()
        };
        let v = player_view(&w.s, A);
        let p = planner(&v, 7);
        let front = p.war_front(TeamId(1)).unwrap();
        let o = p.outlook(front, v.team, v.turn + 1, A);
        let none = BTreeSet::new();
        let free = Locks::default();
        let best = p.best_payment(&o, &none, [B, A], &limits, &free, |_| true);
        let best = p.package_value(&o, &none, best.unwrap().as_ref());
        let mut most = p.package_value(&o, &none, None);
        for (goods, gold) in &limits {
            let once = (0..=gold.once).map(|n| (n, 0));
            for (gold, gold_per_turn) in once.chain((1..=gold.each_turn).map(|n| (0, n))) {
                let c = pays(gold, *goods).filter(|_| gold + gold_per_turn > 0 || goods.is_some());
                let c = c.map(|c| Concession { gold_per_turn, ..c });
                most = most.max(p.package_value(&o, &none, c.as_ref()));
            }
        }
        assert_eq!(best, most, "{points} points, {c} neighbours, {asks:?}");
    }
}

/// What a payer says to one payment, to a list of them and to the live offer is one judgement, whatever
/// it has promised already.
#[test]
fn goods_already_promised_are_not_offered_again() {
    let mut w = stage(&War { lost: 1, ..WON });
    iron_at_home(&mut w);
    stock(&mut w.s, B, 25);
    let iron_left = |s: &GameState, n: i32| {
        let (d, offer) = draft(s, &[], None);
        let view = player_view(&d, B);
        let limits = brain(&d, B, AiDifficulty::Normal)
            .payment_limits(&view, &offer, A, &[iron(n, true)])
            .unwrap();
        let quoted = signs(s, B, &[], pays(0, iron(n, true)));
        assert_eq!(quoted, !limits.is_empty(), "{n}");
        quoted
    };
    assert!(iron_left(&w.s, 10));
    // Twenty of them are in an open offer to C.
    let mut sale = draft(&w.s, &[], None).1;
    sale.kind = diplomacy::TreatyKind::Trade;
    (sale.id, sale.proposer) = (diplomacy::ProposalId(77), B);
    (sale.from, sale.to) = (TeamId(1), TeamId(2));
    (sale.consents, sale.needs) = (vec![TeamId(1)], vec![TeamId(2)]);
    sale.settlement = None;
    sale.resources = vec![ResourceTerm {
        resource: SupplyKind::Iron,
        amount: 20,
    }];
    let mut s = w.s.clone();
    s.diplomacy.as_mut().unwrap().proposals.push(sale);
    assert!(iron_left(&s, 5) && !iron_left(&s, 6));
}

/// Goods at once and goods each turn are promised from different things.
#[test]
fn a_lump_and_a_stream_are_counted_apart() {
    let mut w = stage(&War { lost: 1, ..WON });
    iron_at_home(&mut w);
    stock(&mut w.s, B, 100);
    let v = player_view(&w.s, B);
    let mut p = planner(&v, 7);
    let front = p.war_front(TeamId(0)).unwrap().clone();
    let none = BTreeSet::new();
    let can = |p: &crate::scripted::Planner, goods| {
        let o = p.outlook(&front, v.team, v.turn, A);
        let purse = p.peace_purse(&o, &none, [B, A]).unwrap();
        p.gold_on_top(&purse, goods).is_some()
    };
    assert!(can(&p, iron(1, false)) && can(&p, iron(5, true)));
    p.commit_payment(pays(0, iron(4, false)));
    assert!(!can(&p, iron(1, false)) && can(&p, iron(5, true)));
    p.commit_payment(pays(0, iron(98, true)));
    assert!(!can(&p, iron(5, true)));
}

/// What is promised each turn lowers the output left to promise, not the four a city that comes home
/// allows.
#[test]
fn two_wars_share_the_output_and_each_city_allows_four() {
    let mut w = stage(&War { lost: 1, ..WON });
    let at = w.s.cities[&w.b[3]].pos;
    mines(&mut w, at, 8);
    let v = player_view(&w.s, B);
    let mut p = planner(&v, 7);
    let front = p.war_front(TeamId(0)).unwrap().clone();
    let cap = |p: &crate::scripted::Planner| {
        let o = p.outlook(&front, v.team, v.turn, A);
        p.peace_purse(&o, &BTreeSet::new(), [B, A]).unwrap().rates[&Resource::Iron]
    };
    assert_eq!(cap(&p), 4, "eight a turn, one city");
    for left in [4, 0] {
        p.commit_payment(pays(0, iron(4, false)));
        assert_eq!(cap(&p), left);
    }
}

/// Both sides price a payment each turn alike, so the winner asks what the loser signs: here for
/// Coal, with one town kept and one handed back.
#[test]
fn a_winner_asks_for_coal_every_turn_and_the_loser_signs() {
    let mut w = stage(&War {
        lost: 2,
        c: 16,
        points: 200,
        ..WON
    });
    for p in &mut w.s.players {
        for t in TechId::ALL {
            if eras::era_of_tech(t) <= eras::era_of_tech(TechId::Industrialization) {
                p.techs.insert(t);
            }
        }
    }
    iron_at_home(&mut w);
    for t in &mut w.s.map.tiles {
        if t.resource == Some(Resource::Iron) {
            t.resource = Some(Resource::Coal);
        }
    }
    w.s.player_mut(B).gold = 0;
    w.s.player_mut(B).stock = [(SupplyKind::Coal, 60)].into_iter().collect();
    for id in &w.b[..2] {
        w.s.cities.get_mut(id).unwrap().population = 14;
    }
    // B sees how large they are.
    for y in [6, 11] {
        spawn_unit(&mut w.s, B, UnitKind::Scout, Hex::from_offset(15, y));
    }
    for level in [AiDifficulty::Easy, AiDifficulty::Normal] {
        let (cities, impose, pay) = sent(&w.s, A, level).expect("an offer");
        let pay = pay.unwrap_or_else(|| panic!("{level:?} asks nothing for {cities:?}"));
        let coal = legatum_core::concessions::Term {
            resource: Resource::Coal,
            amount: 4,
        };
        assert_eq!((cities.len(), impose), (1, false), "{level:?}");
        assert_eq!(
            (pay.resource, pay.at_once),
            (Some(coal), false),
            "{level:?}"
        );
        assert!(signs(&w.s, B, &cities, Some(pay)), "{level:?}: {pay:?}");
    }
}

/// The largest payment there can be is still counted right.
#[test]
fn a_huge_payment_does_not_overflow() {
    let w = stage(&WON);
    for (who, other) in [(A, B), (B, A)] {
        let v = player_view(&w.s, who);
        let p = planner(&v, 7);
        let all = pays(999, iron(999, false)).unwrap();
        let small = pays(999, iron(9, false)).unwrap();
        for team in [v.team, v.team_of(other)] {
            let (all, small) = (p.payment_worth(team, &all), p.payment_worth(team, &small));
            assert_eq!(all.signum() * small.signum(), 1);
            assert!(all.abs() >= small.abs(), "{all} {small}");
        }
    }
}

/// A city that burns down is counted for the empire it belongs to by law, on the turn it is gone.
#[test]
fn a_burning_city_counts_on_the_turn_it_is_gone() {
    use crate::settlement::Burnt;
    let w = stage(&War { lost: 2, ..WON });
    let v = player_view(&w.s, A);
    let mut city = v.cities.iter().find(|c| c.id == w.b[0]).unwrap().clone();
    city.population = 3;
    let burnt = Burnt {
        turn: v.turn + 3,
        legal: B,
        points: 400,
    };
    assert_eq!(Burnt::of(&city, v.turn), Some(burnt));
    city.occupied_from = None;
    assert_eq!(Burnt::of(&city, v.turn), None, "our own");
}

/// Normal looks over its orders once more: it signs no payment the plan refused, and spends neither the
/// Gold nor the goods of one it signed.
#[test]
fn the_normal_search_keeps_to_the_payment_agreed() {
    let mut w = stage(&War { lost: 1, ..WON });
    stock(&mut w.s, B, 40);
    let ask = |pay| Order::ProposeSettlement {
        to: TeamId(1),
        cities: Vec::new(),
        impose: false,
        concession: pay,
    };
    for (pay, agreed) in [(pays(90, iron(10, true)), true), (pays(600, None), false)] {
        let (mut s, _) = resolve_turn(&w.s, &[(A, vec![ask(pay)])].into());
        // Holding its victory target, it would sign almost any ordinary Peace.
        s.vp_holds.insert(TeamId(1), 2);
        s.fought.insert(TeamId(1));
        s.player_mut(B).gold = 600;
        let id = s.diplomacy.as_ref().unwrap().proposals[0].id;
        let view = player_view(&s, B);
        let plan = brain(&s, B, AiDifficulty::Normal).orders(&view);
        let mut memory = crate::search::win_plan::WinPlanMemory::default();
        let all = crate::OperationAllocation::default();
        let orders = crate::search::win_plan::refine_turn(&mut memory, &view, plan, &all);
        let yes = Order::RespondToProposal {
            proposal: id,
            accept: true,
            explanation: None,
        };
        let signed = orders.iter().any(|o| diplomacy::same_action(o, &yes));
        assert!(agreed || !signed, "{pay:?}");
        // With the payment signed, both views of what is left count it.
        let one = [yes];
        let spent = crate::air::planned_gold_spent(&view, &one);
        assert_eq!(spent, pay.unwrap().gold);
        let left = crate::supply::Stock::after(&view, &one).free(SupplyKind::Iron);
        assert_eq!(left, 40 - pay.unwrap().lump());
    }
}

/// Gold each turn is worth less to its recipient than the same sum at once, and costs its payer less.
#[test]
fn gold_each_turn_is_worth_less_than_the_same_at_once_to_both() {
    let w = stage(&WON);
    for who in [A, B] {
        let v = player_view(&w.s, who);
        let p = planner(&v, 7);
        for n in [1, 5, 15] {
            let (now, later) = (pays(30 * n, None).unwrap(), each(n).unwrap());
            assert_eq!(now.points(), later.points());
            let worth = |team, c| p.payment_worth(team, c);
            let [a, b] = [TeamId(0), TeamId(1)];
            assert!(0 < worth(a, &later) && worth(a, &later) < worth(a, &now));
            assert!(worth(b, &now) < worth(b, &later) && worth(b, &later) < 0);
            assert!(worth(a, &later) > -worth(b, &later), "both gain by it");
        }
    }
}

/// With nothing in the treasury the winner asks for Gold each turn, and the loser signs it.
#[test]
fn a_poor_loser_pays_gold_each_turn() {
    let mut w = stage(&War {
        c: 16,
        points: 1100,
        ..WON
    });
    w.s.player_mut(B).gold = 0;
    for level in LEVELS {
        let (cities, impose, pay) = sent(&w.s, A, level).expect("an offer");
        let pay = pay.unwrap_or_else(|| panic!("{level:?} asks nothing"));
        assert!(!impose && pay.gold == 0 && pay.gold_per_turn > 0, "{pay:?}");
        assert!(signs(&w.s, B, &cities, Some(pay)), "{level:?}: {pay:?}");
    }
}

/// A rival's answer comes from what the cities are worth, so it says nothing of what it earns.
#[test]
fn no_answer_or_limit_depends_on_what_the_payer_earns() {
    let rich = stage(&WON);
    // B owes a friend far away 30 Gold a turn, which nobody else is told.
    let mut poor = rich.s.clone();
    let d = poor.diplomacy.as_mut().unwrap();
    d.gpt_deals = vec![legatum_core::diplomacy::ActiveGptDeal {
        from: B,
        to: PlayerId(2),
        gold_per_turn: 30,
        turns_left: 20,
    }];
    let free = |s: &GameState| {
        let v = player_view(s, B);
        let wars = &v.diplomacy.limited.as_ref().unwrap().wars;
        wars[0].payments[0].gold_free.unwrap()
    };
    assert!(free(&poor) < free(&rich.s));
    let limits = |s: &GameState| {
        let (s, offer) = draft(s, &[], None);
        let view = player_view(&s, B);
        let payer = brain(&s, B, AiDifficulty::Normal);
        payer.payment_limits(&view, &offer, A, &[None]).unwrap()
    };
    assert_eq!(limits(&poor), limits(&rich.s));
    let most = limits(&poor)[0].1.each_turn;
    assert!(most > 0);
    for n in 1..=15 {
        for s in [&poor, &rich.s] {
            assert_eq!(signs(s, B, &[], each(n)), n <= most, "{n}");
        }
    }
}

/// What the loser offers by itself is within its income, and counts against its other promises.
#[test]
fn a_loser_offers_no_more_each_turn_than_it_earns() {
    let mut w = stage(&War { lost: 1, ..WON });
    w.s.player_mut(B).gold = 0;
    let v = player_view(&w.s, B);
    let mut p = planner(&v, 7);
    let front = p.war_front(TeamId(0)).unwrap().clone();
    let free = front.payments[0].gold_free.unwrap();
    let none = BTreeSet::new();
    let most = |p: &crate::scripted::Planner| {
        let o = p.outlook(&front, v.team, v.turn + 1, B);
        let purse = p.peace_purse(&o, &none, [B, A]).unwrap();
        p.gold_on_top(&purse, None).unwrap().each_turn
    };
    let before = most(&p);
    assert!(before <= free.min(5), "{before} of {free}");
    let deals = p.available_gpt();
    p.commit_payment(each(2));
    assert_eq!(p.available_gpt(), (deals - 2).max(0));
    assert!(most(&p) <= (free - 2).max(0));
}

/// Two AI empires finish a mission for Gold each turn between them, though the loser has none.
#[test]
fn two_ai_empires_finish_a_mission_for_gold_each_turn() {
    for (gold, level) in [0, 400].into_iter().flat_map(|g| LEVELS.map(|l| (g, l))) {
        let mut w = stage(&War { c: 0, ..WON });
        mission(&mut w, None);
        w.s.player_mut(B).gold = gold;
        for r in w.s.player_mut(A).missions.values_mut() {
            r.demand.as_mut().unwrap().ask.gold = 0;
        }
        let mut s = w.s.clone();
        let paid = (0..5).any(|_| {
            let orders = [A, B].map(|p| (p, brain(&s, p, level).orders(&player_view(&s, p))));
            s = resolve_turn(&s, &orders.into()).0;
            let mut all = s.player(A).missions.values();
            all.any(|r| r.done.is_some() || r.demand.as_ref().is_some_and(|d| d.done))
        });
        let ledger = &s.diplomacy.as_ref().unwrap().concessions;
        assert!(paid, "{level:?} with {gold}: {ledger:?}");
        assert!(ledger[0].terms.gold_per_turn >= 5, "{ledger:?}");
    }
}

/// Asked for more Gold than it has, a loser offers Gold each turn instead.
#[test]
fn a_loser_without_gold_answers_with_gold_each_turn() {
    let mut w = stage(&War { lost: 1, ..WON });
    let ask = Order::ProposeSettlement {
        to: TeamId(1),
        cities: Vec::new(),
        impose: false,
        concession: pays(150, None),
    };
    w.s.player_mut(B).gold = 200;
    let (mut s, _) = resolve_turn(&w.s, &[(A, vec![ask])].into());
    s.player_mut(B).gold = 0;
    let v = player_view(&s, B);
    let free = v.diplomacy.limited.as_ref().unwrap().wars[0].payments[0].gold_free;
    for level in LEVELS {
        let (cities, _, pay) = sent(&s, B, level).expect("a counter-offer");
        let pay = pay.expect("a payment");
        assert!(cities.is_empty() && pay.gold == 0, "{level:?}: {pay:?}");
        assert!((1..=5).contains(&pay.gold_per_turn), "{pay:?} of {free:?}");
    }
}
