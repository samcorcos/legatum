//! The payment a mission asks for in a Peace (`missions::demand`): whom it asks and for how much,
//! what counts as paid, and what ends it.
use super::super::demand::{self, Demand, GOLD, GOLD_RATE, Quote};
use super::named::{Field, field, set_war};
use super::*;
use crate::concessions::{Concession, RATE_PER_CITY, Record, Term};
use crate::game::spawn_unit;
use crate::industry::{self, SupplyKind};
use crate::limited_wars::WarToll;
use crate::resources::Resource;
use crate::rules::battle;
use crate::rules::test_support::stock;

const P2: PlayerId = PlayerId(2);

/// The field with trade on and an empty treasury each.
fn arena() -> Field {
    let mut f = field();
    f.s.setup.deals = true;
    for p in [P0, P1, P2] {
        f.s.player_mut(p).gold = 0;
    }
    f
}

fn quote(s: &GameState, want: Want) -> Result<Quote, String> {
    let town = s.cities_of(P0).last().unwrap().id;
    let (_, m) = hand_made(s, town, &[Deed::Concession(want)]);
    demand::preview(&Reach::new(s, P0), &m).unwrap()
}

/// Whom it asks, and for what a turn (None is Gold).
fn asked(s: &GameState, want: Want) -> (PlayerId, Option<(Resource, i32)>) {
    let d = quote(s, want).unwrap().demand;
    (d.payer, d.ask.resource.map(|t| (t.resource, t.amount)))
}

fn ally(s: &mut GameState, foe: PlayerId) {
    let teams = (s.team_of(P0), s.team_of(foe));
    s.diplomacy
        .as_mut()
        .unwrap()
        .start_alliance(teams.0, teams.1);
}

/// `n` working Mines or wells in the land of `city` that everyone has seen, for 1 a turn each.
fn deposits(s: &mut GameState, city: CityId, resource: Resource, n: usize) -> Vec<Hex> {
    let at = s.cities[&city].pos;
    let mut ring: Vec<Hex> = at.neighbors().into_iter().collect();
    ring.sort();
    ring.truncate(n);
    for h in &ring {
        s.map.get_mut(*h).unwrap().resource = Some(resource);
        work(s, *h);
    }
    ring
}

/// Improves the deposit on `h`, and everyone sees it.
fn work(s: &mut GameState, h: Hex) {
    let i = s.map.index(h).unwrap();
    let len = s.map.tiles.len();
    let tile = &mut s.map.tiles[i];
    tile.improved = true;
    let owner = tile.owner;
    for p in [P0, P1, P2] {
        let memory = &mut s.player_mut(p).tile_memory;
        memory.resize(len, None);
        memory[i] = Some(crate::state::TileMemory {
            owner,
            ruin: false,
            improved: true,
            terrain_improvement: None,
            pillaged: false,
            city: None,
        });
    }
}

/// P0 and P1 know Iron and P0 can train a unit that needs it, with none in stock.
fn short_of_iron(s: &mut GameState) {
    for p in [P0, P1, P2] {
        s.player_mut(p).techs.insert(TechId::IronWorking);
    }
    crate::rules::test_support::know_eras_before(s, P0, 3);
    stock(s, P0, &[]);
}

#[test]
fn gold_is_asked_of_the_nearest_empire_that_uses_it() {
    let mut f = arena();
    assert_eq!(asked(&f.s, Want::Gold), (P1, None));
    let close = found(&mut f.s, P2, at(16, 4));
    let q = quote(&f.s, Want::Gold).unwrap();
    assert_eq!((q.demand.payer, q.city), (P2, close));
    // An ally is never asked, nor an empire without Gold.
    let mut friends = f.s.clone();
    ally(&mut friends, P2);
    assert_eq!(asked(&friends, Want::Gold), (P1, None));
    let mut inca = f.s.clone();
    inca.player_mut(P2).faction = Faction::Inca;
    assert_eq!(asked(&inca, Want::Gold), (P1, None));
    inca.player_mut(P0).faction = Faction::Inca;
    let why = quote(&inca, Want::Gold).unwrap_err();
    assert_eq!(why, "No rival you can reach could pay you");
}

/// No treasury blocks a mission for Gold: Gold each turn comes out of what a rival earns.
#[test]
fn the_richest_is_the_empire_with_the_most_gold_the_army_can_get_to() {
    let mut f = arena();
    let close = found(&mut f.s, P2, at(16, 4));
    let gold = |one, two| {
        let mut s = f.s.clone();
        s.player_mut(P1).gold = one;
        s.player_mut(P2).gold = two;
        s
    };
    assert_eq!(asked(&gold(2, 0), Want::Richest), (P1, None));
    assert_eq!(asked(&gold(0, 0), Want::Richest), (P2, None), "the nearer");
    assert_eq!(asked(&gold(300, 301), Want::Richest), (P2, None));
    // Equal: the nearer one.
    assert_eq!(asked(&gold(300, 300), Want::Richest), (P2, None));
    // The richest behind mountains gives way.
    let mut shut = gold(200, 900);
    for h in shut.cities[&close].pos.neighbors() {
        shut.map.get_mut(h).unwrap().terrain = Terrain::Mountains;
    }
    assert_eq!(asked(&shut, Want::Richest), (P1, None));
}

#[test]
fn a_resource_is_asked_of_the_nearest_supplier_at_the_rate_one_city_brings() {
    let mut f = arena();
    let close = found(&mut f.s, P2, at(16, 4));
    short_of_iron(&mut f.s);
    // Nobody has it: Gold each turn instead.
    assert_eq!(asked(&f.s, Want::Resource), (P2, None));
    for (n, rate) in [(1, 1), (2, 2), (5, 4)] {
        let mut s = f.s.clone();
        deposits(&mut s, f.near, Resource::Iron, n);
        let q = quote(&s, Want::Resource).unwrap();
        assert_eq!(
            asked(&s, Want::Resource),
            (P1, Some((Resource::Iron, rate)))
        );
        assert_eq!((q.lacks, q.output), (industry::SMALL_COST, n as i32));
        assert!(rate <= RATE_PER_CITY);
        // The nearer supplier is asked, though it has less.
        deposits(&mut s, close, Resource::Iron, 1);
        assert_eq!(asked(&s, Want::Resource), (P2, Some((Resource::Iron, 1))));
    }
}

#[test]
fn what_is_in_stock_or_owed_already_is_not_asked_for() {
    let mut f = arena();
    short_of_iron(&mut f.s);
    deposits(&mut f.s, f.near, Resource::Iron, 4);
    let iron = |n| (P1, Some((Resource::Iron, n)));
    assert_eq!(asked(&f.s, Want::Resource), iron(4));
    let mut full = f.s.clone();
    stock(&mut full, P0, &[(SupplyKind::Iron, industry::SMALL_COST)]);
    assert_eq!(asked(&full, Want::Resource), (P1, None));
    let mut few = f.s.clone();
    stock(
        &mut few,
        P0,
        &[(SupplyKind::Iron, industry::SMALL_COST - 1)],
    );
    assert_eq!(quote(&few, Want::Resource).unwrap().lacks, 1);
    // What it pays this team already is taken off.
    let mut owing = f.s.clone();
    let running = record_of(&owing, Some(2), 0, vec![f.far]);
    owing.diplomacy.as_mut().unwrap().concessions.push(running);
    assert_eq!(asked(&owing, Want::Resource), iron(2));
}

/// A shortage of something nobody can use or see yet is no shortage.
#[test]
fn oil_is_asked_for_only_once_combustion_shows_it() {
    let mut f = arena();
    for p in [P0, P1] {
        f.s.player_mut(p).techs.extend(TechId::ALL);
        f.s.player_mut(p).techs.remove(&TechId::Combustion);
    }
    let all: Vec<_> = [
        SupplyKind::Iron,
        SupplyKind::Niter,
        SupplyKind::Coal,
        SupplyKind::Silicon,
    ]
    .map(|k| (k, 99))
    .into();
    stock(&mut f.s, P0, &all);
    deposits(&mut f.s, f.near, Resource::Oil, 4);
    assert_eq!(asked(&f.s, Want::Resource), (P1, None));
    f.s.player_mut(P0).techs.insert(TechId::Combustion);
    assert_eq!(asked(&f.s, Want::Resource), (P1, None), "Rome can't see it");
    f.s.player_mut(P1).techs.insert(TechId::Combustion);
    assert_eq!(asked(&f.s, Want::Resource), (P1, Some((Resource::Oil, 4))));
}

/// Two games the player can't tell apart show the same cards.
#[test]
fn deposits_in_the_fog_or_on_free_land_change_nothing() {
    let mut f = arena();
    short_of_iron(&mut f.s);
    open_age(&mut f.s, 9);
    f.s.player_mut(P0).faction = Faction::Byzantium;
    f.s.player_mut(P0).techs.insert(TechId::IronWorking);
    let i = |s: &GameState, h| s.map.index(h).unwrap();
    let spots: Vec<Hex> = f.s.cities[&f.near].pos.neighbors().into_iter().collect();
    let mut seen = BitSet::new(f.s.map.len());
    for n in 0..f.s.map.len() {
        if spots.iter().all(|h| i(&f.s, *h) != n) {
            seen.set(n);
        }
    }
    f.s.player_mut(P0).explored = seen;
    // One side stays open, so there is a way.
    let gap = i(&f.s, spots[0]);
    f.s.player_mut(P0).explored.set(gap);
    let shown = |s: &GameState| {
        let v = views(s, P0, &s.player(P0).explored);
        serde_json::to_string(&v).unwrap()
    };
    let plain = shown(&f.s);
    assert!(plain.contains("\"demand\""), "{plain}");
    let mut fog = f.s.clone();
    for h in &spots[1..] {
        fog.map.get_mut(*h).unwrap().resource = Some(Resource::Iron);
    }
    assert_eq!(shown(&fog), plain);
    // In sight, but nobody's.
    let mut free = f.s.clone();
    free.map.get_mut(at(12, 7)).unwrap().resource = Some(Resource::Iron);
    free.map.get_mut(at(12, 7)).unwrap().owner = None;
    free.map.get_mut(at(12, 7)).unwrap().city = None;
    assert_eq!(asked(&free, Want::Resource), (P1, None));
    let seen = f.s.map.len();
    (0..seen).for_each(|n| fog.player_mut(P0).explored.set(n));
    assert_eq!(asked(&fog, Want::Resource), (P1, None), "no Mines yet");
    spots[1..].iter().for_each(|h| work(&mut fog, *h));
    assert_eq!(asked(&fog, Want::Resource), (P1, Some((Resource::Iron, 4))));
}

#[test]
fn nobody_to_ask_says_why() {
    let f = arena();
    for want in [Want::Resource, Want::Gold, Want::Tribute, Want::Richest] {
        let mut off = f.s.clone();
        off.setup.deals = false;
        assert_eq!(quote(&off, want).unwrap_err(), crate::diplomacy::DEALS_OFF);
        let mut friends = f.s.clone();
        ally(&mut friends, P1);
        assert_eq!(
            quote(&friends, want).unwrap_err(),
            "Needs a rival city you have found. Explore to find one"
        );
        let mut shut = f.s.clone();
        for x in 0..20 {
            shut.map.get_mut(at(x, 7)).unwrap().terrain = Terrain::Mountains;
        }
        assert_eq!(
            quote(&shut, want).unwrap_err(),
            "No known route to a rival that could pay"
        );
    }
}

/// The mission of each people that asks for a payment.
fn concession_slot(faction: Faction) -> Option<Slot> {
    Slot::all().find(|s| super::super::demand::want(s.mission(faction)).is_some())
}

#[test]
fn six_peoples_ask_for_a_payment() {
    let asks: Vec<_> = Faction::ALL
        .into_iter()
        .filter_map(|f| {
            let slot = concession_slot(f)?;
            let want = super::super::demand::want(slot.mission(f))?.1;
            Some((f, (slot.chapter, slot.route), want))
        })
        .collect();
    for wanted in [
        (Faction::Aztecs, (2, 2), Want::Tribute),
        (Faction::Byzantium, (5, 1), Want::Resource),
        (Faction::Germany, (5, 1), Want::Gold),
        (Faction::Mali, (3, 2), Want::Resource),
        (Faction::Rome, (6, 1), Want::Richest),
        (Faction::Russia, (6, 2), Want::Resource),
        (Faction::Switzerland, (3, 1), Want::Gold),
    ] {
        assert!(asks.contains(&wanted), "{wanted:?} in {asks:?}");
    }
    assert_eq!(asks.len(), 7);
}

/// A record in the ledger of what Rome pays P0: a resource a turn, or Gold.
fn record_of(s: &GameState, rate: Option<i32>, gold: i32, returned: Vec<CityId>) -> Record {
    Record {
        gold_each: Vec::new(),
        proposal: crate::diplomacy::ProposalId(9),
        war: Some(1),
        signed_turn: s.turn,
        terms: Concession {
            gold_per_turn: 0,
            payer: P1,
            recipient: P0,
            gold,
            resource: rate.map(|amount| Term {
                resource: Resource::Iron,
                amount,
            }),
            at_once: false,
        },
        returned,
        imposed: false,
        gold_paid: gold,
        paid: rate.into_iter().collect(),
        ended: None,
    }
}

/// The same for `GOLD_RATE` each turn, which each of the missions for Gold takes.
fn tribute(s: &GameState, town: CityId) -> Record {
    let mut r = record_of(s, None, 0, vec![town]);
    r.terms.gold_per_turn = GOLD_RATE;
    r
}

/// A mission for a payment under way since last turn, at War with Rome, and a town of Rome's taken
/// by hand.
struct Attempt {
    s: GameState,
    slot: Slot,
    town: CityId,
    taken: CityId,
}

fn attempt(faction: Faction) -> Attempt {
    let Field {
        mut s, town, near, ..
    } = arena();
    s.turn = 10;
    s.player_mut(P0).faction = faction;
    s.player_mut(P1).gold = 400;
    let (a, b) = (s.team_of(P0), s.team_of(P1));
    s.diplomacy.as_mut().unwrap().limited.tolls = vec![WarToll {
        a: a.min(b),
        b: a.max(b),
        since: 1,
        units_lost: [0; 2],
        cities_destroyed: [0; 2],
    }];
    open_age(&mut s, 9);
    let slot = concession_slot(faction).unwrap();
    begin(&mut s, slot, town);
    Attempt {
        s,
        slot,
        town,
        taken: near,
    }
}

impl Attempt {
    fn demand(&self) -> &Demand {
        let r = record(&self.s, P0, self.slot).expect("the mission goes on");
        r.demand.as_ref().unwrap()
    }

    /// The army takes the town by assault, and the turn ends.
    fn storm(&mut self) {
        let mut events = vec![battle_with(P1, 10)];
        battle::capture_city(&mut self.s, self.taken, P0, &mut events);
        let at = self.s.cities[&self.taken].pos;
        spawn_unit(&mut self.s, P0, UnitKind::Spearman, at);
        update(&mut self.s, &mut events);
        self.s.turn += 1;
    }

    fn offer(&self, imposed: bool, gold: i32) -> Order {
        Order::ProposeSettlement {
            to: self.s.team_of(P1),
            cities: Vec::new(),
            impose: imposed,
            concession: Some(Concession {
                gold_per_turn: 0,
                payer: P1,
                recipient: P0,
                gold,
                resource: None,
                at_once: false,
            }),
        }
    }

    fn turn(&mut self, orders: &[(PlayerId, Order)]) -> Vec<Event> {
        let mut by: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
        for (p, o) in orders {
            by.entry(*p).or_default().push(o.clone());
        }
        for (p, list) in &by {
            let bad = validate_orders(&self.s, *p, list);
            assert!(bad.is_empty(), "{list:?}: {bad:?}");
        }
        let (s, events) = resolve_turn(&self.s, &by);
        self.s = s;
        events
    }

    /// P0 offers, and Rome signs the turn after.
    fn sign(&mut self, gold: i32) -> Vec<Event> {
        let offer = self.offer(false, gold);
        self.turn(&[(P0, offer)]);
        let open = &self.s.diplomacy.as_ref().unwrap().proposals;
        let yes = Order::RespondToProposal {
            proposal: open.first().unwrap().id,
            accept: true,
            explanation: None,
        };
        self.turn(&[(P1, yes)])
    }

    /// The Peace is made by hand with this in the ledger, and the turn ends.
    fn settle(&mut self, r: Record) {
        let city = self.s.cities.get_mut(&self.taken).unwrap();
        city.owner = P1;
        city.occupied_from = None;
        set_war(&mut self.s, P1, None);
        let d = self.s.diplomacy.as_mut().unwrap();
        d.concessions.push(r);
        update(&mut self.s, &mut Vec::new());
    }
}

fn battle_with(foe: PlayerId, damage: i32) -> Event {
    Event::Battle {
        attacker: UnitId(900).into(),
        attacker_owner: P0,
        defender: Defender::Unit {
            unit: UnitId(901),
            owner: foe,
            unit_kind: UnitKind::Spearman,
        },
        at: at(9, 9),
        attacker_at: None,
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        damage_to_attacker: 0,
        damage_to_defender: damage,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 0,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
        support_shared: 0,
        support_reply: 0,
        garrison_loss: 0,
    }
}

/// What is paid counts first, whatever else that turn would have ended the mission.
#[test]
fn a_payment_counts_on_the_turn_the_two_become_allies() {
    for (gold, goes_on) in [(100, true), (99, false)] {
        let mut a = attempt(Faction::Switzerland);
        a.storm();
        let r = record_of(&a.s, None, gold, vec![a.taken]);
        a.s.diplomacy.as_mut().unwrap().concessions.push(r);
        let city = a.s.cities.get_mut(&a.taken).unwrap();
        (city.owner, city.occupied_from) = (P1, None);
        ally(&mut a.s, P1);
        update(&mut a.s, &mut Vec::new());
        let r = record(&a.s, P0, a.slot);
        assert_eq!(r.is_some(), goes_on, "{gold}");
        assert!(r.is_none_or(|r| r.demand.as_ref().unwrap().done));
    }
}

/// The whole of it, through real turns: a town taken, given back, and 100 Gold signed for it.
#[test]
fn a_signed_hundred_for_a_town_given_back_finishes_it() {
    let mut a = attempt(Faction::Switzerland);
    a.storm();
    assert!(a.demand().fought && a.demand().taken.contains(&a.taken));
    let v = views(&a.s, P0, &a.s.player(P0).explored);
    let card = v
        .iter()
        .find(|m| m.demand.as_ref().is_some_and(|d| !d.taken.is_empty()));
    let card = card.unwrap().demand.clone().unwrap();
    assert_eq!(
        (
            card.ask.gold,
            card.ask.gold_per_turn,
            card.fought,
            card.taken
        ),
        (GOLD, GOLD_RATE, true, vec![a.taken])
    );
    a.sign(GOLD);
    assert!(a.demand().done);
    assert!(!a.s.at_war(P0, P1));
    assert_eq!(a.s.cities[&a.taken].owner, P1);
    // Reloaded, it still is, and one more turn takes nothing back.
    let json = serde_json::to_string(&a.s).unwrap();
    a.s = serde_json::from_str(&json).unwrap();
    crate::validation::check_state(&a.s).unwrap();
    a.turn(&[]);
    assert!(a.demand().done);
    // Its other deed was all that was missing.
    let town = a.s.cities.get_mut(&a.town).unwrap();
    town.buildings.insert(BuildingKind::Walls);
    (town.walls_level, town.walls_upgrades) = (1, 1);
    let events = a.turn(&[]);
    let finished = |e: &Event| matches!(e, Event::MissionCompleted { player: P0, .. });
    assert!(events.iter().any(finished), "{events:?}");
}

/// 99 signed ends the attempt, not the mission: another War can still do it.
#[test]
fn ninety_nine_is_not_a_hundred_and_another_war_may_try_again() {
    let mut a = attempt(Faction::Switzerland);
    a.storm();
    a.sign(GOLD - 1);
    let d = a.demand().clone();
    assert!(
        !d.done && !d.fought && d.taken.is_empty() && d.war.is_none(),
        "{d:?}"
    );
    set_war(&mut a.s, P1, Some(2));
    a.s.player_mut(P1).gold = 400;
    a.storm();
    assert!(a.demand().fought);
    a.sign(GOLD);
    assert!(a.demand().done);
}

/// An imposed Peace takes at most half the treasury.
#[test]
fn an_imposed_peace_needs_two_hundred_in_the_treasury() {
    for (gold, done) in [(2 * GOLD, true), (2 * GOLD - 1, false)] {
        let mut a = attempt(Faction::Switzerland);
        a.storm();
        // Rome holds no free city, so it can't refuse.
        let left: Vec<CityId> = a.s.cities_of(P1).map(|c| c.id).collect();
        for city in left {
            battle::capture_city(&mut a.s, city, P0, &mut Vec::new());
            let at = a.s.cities[&city].pos;
            spawn_unit(&mut a.s, P0, UnitKind::Spearman, at);
        }
        a.s.player_mut(P1).gold = gold;
        let order = a.offer(true, GOLD);
        a.turn(&[(P0, order)]);
        assert!(!a.s.at_war(P0, P1));
        assert_eq!(a.demand().done, done, "{gold}: {:?}", a.demand());
    }
}

/// The army must do it all itself, in one War: fight, take the town, and give that town back.
#[test]
fn a_payment_nobody_fought_for_does_not_count() {
    let paid = |a: &Attempt, city| record_of(&a.s, None, GOLD, vec![city]);
    // No battle.
    let mut a = attempt(Faction::Switzerland);
    let mut fall = Vec::new();
    battle::capture_city(&mut a.s, a.taken, P0, &mut fall);
    update(&mut a.s, &mut fall);
    a.s.turn += 1;
    let r = paid(&a, a.taken);
    a.settle(r);
    assert!(!a.demand().done);
    // A battle without damage.
    let mut a = attempt(Faction::Switzerland);
    update(&mut a.s, &mut vec![battle_with(P1, 0), battle_with(P2, 10)]);
    assert!(!a.demand().fought);
    // Another city given back than the one it took.
    let mut a = attempt(Faction::Switzerland);
    a.storm();
    let other = a.s.cities_of(P1).next().unwrap().id;
    let r = paid(&a, other);
    a.settle(r);
    assert!(!a.demand().done);
    // Another empire is paid.
    let mut a = attempt(Faction::Switzerland);
    a.storm();
    let mut r = paid(&a, a.taken);
    r.terms.recipient = P2;
    a.settle(r);
    assert!(!a.demand().done);
    // Everything as it should be.
    let mut a = attempt(Faction::Switzerland);
    a.storm();
    let r = paid(&a, a.taken);
    a.settle(r);
    assert!(a.demand().done);
}

/// What happens on the turn it begins comes before it.
#[test]
fn a_town_taken_as_the_mission_begins_does_not_count() {
    let mut a = attempt(Faction::Switzerland);
    let started = a.s.turn;
    let key = a.slot.key();
    a.s.player_mut(P0).missions.get_mut(&key).unwrap().started = started;
    a.storm();
    assert!(!a.demand().fought && a.demand().taken.is_empty());
}

/// Russia's Iron: the first turn's payment has to arrive in full, and a sum at once is another deal.
#[test]
fn a_resource_counts_when_the_first_payment_arrives_in_full() {
    let run = |change: &dyn Fn(&mut Record)| {
        let mut a = attempt(Faction::Russia);
        short_of_iron(&mut a.s);
        let key = a.slot.key();
        let term = Term {
            resource: Resource::Iron,
            amount: 4,
        };
        let far = a.s.cities_of(P1).next().unwrap().id;
        deposits(&mut a.s, far, Resource::Iron, 4);
        let r = a.s.player_mut(P0).missions.get_mut(&key).unwrap();
        r.demand.as_mut().unwrap().ask.resource = Some(term);
        a.storm();
        let mut r = record_of(&a.s, Some(4), 0, vec![a.taken]);
        change(&mut r);
        a.settle(r);
        a.demand().done
    };
    assert!(run(&|_| ()));
    assert!(!run(&|r| r.paid = vec![3]), "a short first turn");
    assert!(!run(&|r| r.paid.clear()));
    assert!(!run(&|r| r.terms.at_once = true), "all at once");
    let less = |r: &mut Record| {
        r.terms.resource.as_mut().unwrap().amount = 3;
        r.paid = vec![3];
    };
    assert!(!run(&less));
    assert!(!run(
        &|r| r.terms.resource.as_mut().unwrap().resource = Resource::Niter
    ));
    assert!(!run(&|r| r.signed_turn -= 1), "an older Peace");
}

/// Real turns with a real delivery, in full and short.
#[test]
fn a_real_delivery_finishes_or_fails_it() {
    for (deposits_left, done) in [(true, true), (false, false)] {
        let mut a = attempt(Faction::Russia);
        short_of_iron(&mut a.s);
        let home = a.s.cities_of(P1).next().unwrap().id;
        let ring = deposits(&mut a.s, home, Resource::Iron, 4);
        begin(&mut a.s, a.slot, a.town);
        let term = a.demand().ask.resource.unwrap();
        assert_eq!((term.resource, term.amount), (Resource::Iron, 4));
        a.storm();
        stock(&mut a.s, P1, &[]);
        let mut offer = a.offer(false, 0);
        if let Order::ProposeSettlement { concession, .. } = &mut offer {
            concession.as_mut().unwrap().resource = Some(term);
        }
        a.turn(&[(P0, offer)]);
        if !deposits_left {
            // Raiders on every Mine this turn: nothing arrives.
            stock(&mut a.s, P1, &[]);
            let (rome, raiders) = (a.s.team_of(P1), a.s.team_of(P2));
            let d = a.s.diplomacy.as_mut().unwrap();
            let r = d.relations.iter_mut().find(|r| r.between(rome, raiders));
            r.unwrap().state = crate::diplomacy::RelationState::War;
            for h in &ring {
                spawn_unit(&mut a.s, P2, UnitKind::Spearman, *h);
            }
        }
        let open = &a.s.diplomacy.as_ref().unwrap().proposals;
        let yes = Order::RespondToProposal {
            proposal: open.first().unwrap().id,
            accept: true,
            explanation: None,
        };
        a.turn(&[(P1, yes)]);
        let ledger = &a.s.diplomacy.as_ref().unwrap().concessions;
        let first = ledger[0].paid[0];
        assert_eq!(a.demand().done, first >= 4, "paid {first}");
        assert_eq!(first >= 4, done, "paid {first}");
    }
}

/// Once begun, the payer and the sum stay whatever the game does.
#[test]
fn nothing_changes_the_payer_or_the_sum_once_it_has_begun() {
    let mut a = attempt(Faction::Rome);
    a.s.player_mut(P1).faction = Faction::India;
    let before = a.demand().clone();
    assert_eq!((before.payer, before.ask.resource), (P1, None));
    found(&mut a.s, P2, at(16, 4));
    a.s.player_mut(P2).gold = 900;
    a.s.player_mut(P1).gold = 0;
    a.turn(&[]);
    assert_eq!(a.demand().payer, P1);
    // Stopped and begun again, it asks the richest there is now, and nothing is kept.
    a.storm();
    let stop = Order::PursueMission {
        target: None,
        chapter: a.slot.chapter,
        route: a.slot.route,
        city: None,
    };
    a.turn(&[(P0, stop)]);
    assert!(record(&a.s, P0, a.slot).is_none_or(|r| !r.active));
    begin(&mut a.s, a.slot, a.town);
    let after = a.demand();
    assert_eq!(
        (after.payer, after.fought, after.taken.len()),
        (P2, false, 0)
    );
}

fn cancelled(events: &[Event]) -> Option<(PlayerId, Retarget)> {
    events.iter().find_map(|e| match e {
        Event::MissionCancelled { payer, .. } => *payer,
        _ => None,
    })
}

#[test]
fn it_ends_only_when_that_empire_can_never_pay() {
    let end = |change: &dyn Fn(&mut Attempt)| {
        let mut a = attempt(Faction::Switzerland);
        change(&mut a);
        let mut events = Vec::new();
        update(&mut a.s, &mut events);
        assert_eq!(
            cancelled(&events).is_some(),
            !record(&a.s, P0, a.slot).is_some_and(|r| r.active)
        );
        cancelled(&events)
    };
    assert_eq!(end(&|_| ()), None);
    assert_eq!(
        end(&|a| a.s.player_mut(P1).gold = 0),
        None,
        "a poor empire may earn it"
    );
    assert_eq!(end(&|a| set_war(&mut a.s, P1, None)), None, "Peace");
    assert_eq!(end(&|a| ally(&mut a.s, P1)), Some((P1, Retarget::Allied)));
    let fallen = end(&|a| a.s.player_mut(P1).alive = false);
    assert_eq!(fallen, Some((P1, Retarget::Fallen)));
}

/// An explored city shows its colour on the map, but a mission says nothing of an empire not yet met
/// (#4553): it names no city of it and asks it for nothing.
#[test]
fn an_empire_never_met_is_neither_named_nor_asked() {
    let mut f = arena();
    set_war(&mut f.s, P1, None);
    let town = f.town;
    let named = |s: &GameState| {
        let deed = Deed::Take {
            aim: Aim::Nearest,
            cities: 1,
            terms: Terms::Return,
        };
        hand_made(s, town, &[deed]).0.targets.len()
    };
    assert_eq!(quote(&f.s, Want::Gold).unwrap().demand.payer, P1);
    assert_eq!(named(&f.s), 2);
    let teams = (f.s.team_of(P0), f.s.team_of(P1));
    let contacts = f.s.diplomacy.as_mut().unwrap().contacts.as_mut().unwrap();
    contacts.remove(&(teams.0.min(teams.1), teams.0.max(teams.1)));
    let refused = quote(&f.s, Want::Gold).unwrap_err();
    assert_eq!(
        refused,
        "Needs a rival city you have found. Explore to find one"
    );
    assert_eq!(named(&f.s), 0);
}

/// Whoever takes Constantinople ends Byzantium, so its capital is no city to give back for a payment.
#[test]
fn byzantium_pays_for_a_town_but_never_for_its_capital() {
    let mut f = arena();
    f.s.players[1].faction = Faction::Byzantium;
    f.s.player_mut(P1).gold = 400;
    for (id, capital) in [(f.near, true), (f.far, false)] {
        f.s.cities.get_mut(&id).unwrap().is_capital = capital;
    }
    let q = quote(&f.s, Want::Gold).unwrap();
    assert_eq!(
        (q.demand.payer, q.city),
        (P1, f.far),
        "the town farther off"
    );
    let reach = Reach::new(&f.s, P0);
    assert_eq!(demand::approaches(&f.s, P0, &reach, P1), [f.far]);
    // With nothing else to give back it is not asked at all.
    let mut alone = f.s.clone();
    alone.cities.remove(&f.far);
    assert!(quote(&alone, Want::Gold).is_err());
    // Another people's capital can go home.
    alone.players[1].faction = Faction::Rome;
    assert_eq!(quote(&alone, Want::Gold).unwrap().city, f.near);
}

/// The fall ends the empire that was to pay, the same turn, and Byzantium's own missions with it.
#[test]
fn the_fall_of_constantinople_ends_a_payment_and_byzantiums_own_missions() {
    let mut a = attempt(Faction::Germany);
    a.s.players[1].faction = Faction::Byzantium;
    let towns: Vec<CityId> = a.s.cities_of(P1).map(|c| c.id).collect();
    let capital = *towns.iter().find(|c| **c != a.taken).unwrap();
    for id in towns {
        a.s.cities.get_mut(&id).unwrap().is_capital = id == capital;
    }
    let theirs = Slot::all().next().unwrap();
    let mut r = record(&a.s, P0, a.slot).unwrap().clone();
    (r.city, r.demand) = (a.taken, None);
    a.s.player_mut(P1).missions.insert(theirs.key(), r);
    a.s.cities.get_mut(&capital).unwrap().hp = 0;
    let gate = a.s.cities[&capital].pos;
    let unit = spawn_unit(&mut a.s, P0, UnitKind::Spearman, gate.neighbor(3));
    a.s.units.get_mut(&unit).unwrap().goto = Some(gate);
    let events = a.turn(&[]);
    assert!(!a.s.player(P1).alive);
    assert_eq!(cancelled(&events), Some((P1, Retarget::Fallen)));
    assert!(!record(&a.s, P1, theirs).is_some_and(|r| r.active));
}

#[test]
fn a_resource_mission_ends_when_the_deposits_are_gone_for_good() {
    let end = |change: &dyn Fn(&mut GameState, &[Hex])| {
        let mut a = attempt(Faction::Russia);
        short_of_iron(&mut a.s);
        let ring = deposits(&mut a.s, a.taken, Resource::Iron, 4);
        begin(&mut a.s, a.slot, a.town);
        assert_eq!(a.demand().ask.resource.unwrap().amount, 4);
        change(&mut a.s, &ring);
        let mut events = Vec::new();
        update(&mut a.s, &mut events);
        cancelled(&events)
    };
    let near = attempt(Faction::Russia).taken;
    assert_eq!(end(&|_, _| ()), None);
    let raided = |s: &mut GameState, ring: &[Hex]| {
        ring.iter()
            .for_each(|h| s.map.get_mut(*h).unwrap().pillaged = true)
    };
    assert_eq!(end(&raided), None);
    // Held by an army, the town may still go home in the Peace.
    assert_eq!(
        end(&|s, _| battle::capture_city(s, near, P0, &mut Vec::new())),
        None
    );
    assert_eq!(
        end(&|s, _| s.cities.get_mut(&near).unwrap().owner = P2),
        Some((P1, Retarget::Barren))
    );
}

/// Beside the payment, a mission of `a`'s that took `cities` and waits for the Peace.
fn waits_too(
    a: &mut Attempt,
    terms: Terms,
    older: bool,
    cities: &[(CityId, Option<UnitId>)],
) -> Slot {
    let faction = a.s.player(P0).faction;
    let fits = |s: &Slot| targets::take(s.mission(faction)).is_some_and(|(.., t)| t == terms);
    let other = Slot::all().find(fits).unwrap();
    let mut r = record(&a.s, P0, a.slot).unwrap().clone();
    r.city = a.s.cities_of(P0).next().unwrap().id;
    r.demand = None;
    let target = |&(city, captor): &(CityId, Option<UnitId>)| Target {
        taken: Some(a.s.turn - 1),
        city,
        name: String::new(),
        owner: P1,
        own: false,
        captor,
        ringed: false,
        done: false,
    };
    r.targets = cities.iter().map(target).collect();
    r.started = if older { 1 } else { 10 };
    a.s.player_mut(P0).missions.insert(other.key(), r);
    other
}

fn reload(s: &mut GameState) {
    let json = serde_json::to_string(s).unwrap();
    *s = serde_json::from_str(&json).unwrap();
}

/// Two towns go home for one payment, and each of two missions took one: only the older counts.
#[test]
fn two_cities_given_back_pay_one_mission() {
    for older in [true, false] {
        let mut a = attempt(Faction::Germany);
        a.storm();
        let port = a.s.cities_of(P1).next().unwrap().id;
        battle::capture_city(&mut a.s, port, P0, &mut Vec::new());
        let other = waits_too(&mut a, Terms::Return, older, &[(port, None)]);
        // The card says so beforehand.
        let v = views(&a.s, P0, &a.s.player(P0).explored);
        let card = v
            .iter()
            .find_map(|m| m.demand.as_ref().filter(|d| d.fought));
        assert_eq!(card.unwrap().taken, [a.taken]);
        assert_eq!(
            card.unwrap().claimed,
            if older { vec![port] } else { vec![] }
        );
        reload(&mut a.s);
        let r = record_of(&a.s, None, GOLD, vec![port, a.taken]);
        let c = a.s.cities.get_mut(&port).unwrap();
        (c.owner, c.occupied_from) = (P1, None);
        a.settle(r);
        let given = record(&a.s, P0, other).unwrap().targets[0].clone();
        assert_eq!((a.demand().done, given.done), (!older, older));
        assert_eq!(given.taken.is_some(), older, "taken again, or not at all");
        // Nothing is left over for the next turn.
        reload(&mut a.s);
        a.s.turn += 1;
        update(&mut a.s, &mut Vec::new());
        assert!(!record(&a.s, P0, other).is_some_and(|r| r.targets[0].done && !older));
        assert_eq!(a.demand().done, !older);
    }
    // Only the payment's own town goes home: nothing to share.
    let mut a = attempt(Faction::Germany);
    a.storm();
    let port = a.s.cities_of(P1).next().unwrap().id;
    battle::capture_city(&mut a.s, port, P0, &mut Vec::new());
    waits_too(&mut a, Terms::Return, true, &[(port, None)]);
    let r = record_of(&a.s, None, GOLD, vec![a.taken]);
    a.settle(r);
    assert!(a.demand().done);
}

/// A mission that ends on the turn of the Peace takes no credit from one that goes on: it lost its
/// own city, the city it was first done in came back, or its victor fell.
#[test]
fn a_mission_that_ends_with_the_peace_takes_no_credit() {
    type End = fn(&mut Attempt, Slot, UnitId);
    let ends: [(Faction, Terms, End); 3] = [
        (Faction::Germany, Terms::Return, |a, other, _| {
            let host = record(&a.s, P0, other).unwrap().city;
            battle::capture_city(&mut a.s, host, P2, &mut Vec::new());
        }),
        (Faction::Germany, Terms::Return, |a, other, _| {
            let back = (a.town, String::new());
            let r = a.s.player_mut(P0).missions.get_mut(&other.key());
            let r = r.unwrap();
            (r.done, r.done_in) = (Some(1), Some(back));
        }),
        (Faction::Rome, Terms::Triumph, |a, _, victor| {
            a.s.units.remove(&victor);
        }),
    ];
    for (n, (faction, terms, end)) in ends.into_iter().enumerate() {
        for ended in [false, true] {
            let mut a = attempt(faction);
            a.storm();
            let (town, at) = (a.taken, a.s.cities[&a.taken].pos);
            let victor = a.s.units_of(P0).find(|u| u.pos == at).unwrap().id;
            let other = waits_too(&mut a, terms, true, &[(town, Some(victor))]);
            if ended {
                end(&mut a, other, victor);
            }
            let r = tribute(&a.s, town);
            a.settle(r);
            assert_eq!(a.demand().done, ended, "{n}");
            let on = record(&a.s, P0, other).is_some_and(|r| r.active);
            assert_eq!(on, !ended, "{n}");
        }
    }
}

/// The payer took the town back, so a closed way matters again.
#[test]
fn a_town_lost_again_does_not_hide_that_the_way_is_closed() {
    let mut a = attempt(Faction::Germany);
    a.s.player_mut(P0).is_human = true;
    a.storm();
    let warned = |s: &mut GameState| {
        let mut events = Vec::new();
        update(s, &mut events);
        s.turn += 1;
        let cut = |e: &&Event| matches!(e, Event::MissionCutOff { player: P0, .. });
        events.iter().filter(cut).count()
    };
    let wall = |s: &mut GameState, terrain| {
        for x in 0..s.map.width {
            s.map.get_mut(at(x, 7)).unwrap().terrain = terrain;
        }
    };
    // While it holds the town it needs no way.
    let open = a.s.clone();
    wall(&mut a.s, Terrain::Mountains);
    assert_eq!(warned(&mut a.s), 0);
    let city = a.s.cities.get_mut(&a.taken).unwrap();
    (city.owner, city.occupied_from) = (P1, None);
    assert!(a.demand().taken.contains(&a.taken));
    assert_eq!((warned(&mut a.s), warned(&mut a.s)), (1, 0), "said once");
    a.s.map = open.map.clone();
    assert_eq!(warned(&mut a.s), 0);
    wall(&mut a.s, Terrain::Mountains);
    assert_eq!(warned(&mut a.s), 1, "and again after it opened");
}

/// A town the older mission waits to give back is not one that can pay, and the card says which.
#[test]
fn a_town_claimed_by_an_older_mission_is_shown_apart() {
    for older in [true, false] {
        let mut a = attempt(Faction::Germany);
        a.storm();
        let town = a.taken;
        waits_too(&mut a, Terms::Return, older, &[(town, None)]);
        let v = views(&a.s, P0, &a.s.player(P0).explored);
        let card = v
            .iter()
            .find_map(|m| m.demand.as_ref().filter(|d| d.fought));
        let (taken, claimed) = (&card.unwrap().taken, &card.unwrap().claimed);
        assert_eq!(
            (taken.len(), claimed.len()),
            if older { (0, 1) } else { (1, 0) }
        );
    }
}

/// Rome's victor is still on the way home when the Peace pays for the town it took.
#[test]
fn a_paid_town_does_not_also_bring_a_victor_home() {
    for older in [true, false] {
        let mut a = attempt(Faction::Rome);
        a.storm();
        let at = a.s.cities[&a.taken].pos;
        let victor = a.s.units_of(P0).find(|u| u.pos == at).unwrap().id;
        let town = a.taken;
        let other = waits_too(&mut a, Terms::Triumph, older, &[(town, Some(victor))]);
        let r = tribute(&a.s, town);
        a.settle(r);
        assert_eq!(a.demand().done, !older);
        reload(&mut a.s);
        a.s.turn += 1;
        let home = home(&a.s, P0).unwrap().pos;
        a.s.units.get_mut(&victor).unwrap().pos = home;
        let mut events = Vec::new();
        update(&mut a.s, &mut events);
        let r = record(&a.s, P0, other);
        let done = r.is_some_and(|r| r.done.is_some() || r.targets.iter().any(|t| t.done));
        assert_eq!(done, older, "{events:?}");
        assert_eq!(a.demand().done, !older);
    }
}

/// The payment must come from the War the town was taken in.
#[test]
fn a_payment_from_another_war_does_not_count() {
    for (war, done) in [(Some(1), true), (Some(2), false), (None, false)] {
        let mut a = attempt(Faction::Switzerland);
        a.storm();
        assert_eq!(a.demand().war, Some(1));
        let mut r = record_of(&a.s, None, GOLD, vec![a.taken]);
        r.war = war;
        a.settle(r);
        assert_eq!(a.demand().done, done, "{war:?}");
        assert!(a.demand().taken.is_empty() && a.demand().war.is_none());
    }
}

#[test]
fn only_an_active_payment_mission_needs_a_saved_demand() {
    let Attempt { mut s, slot, .. } = attempt(Faction::Switzerland);
    let key = slot.key();
    let mut mission = s.player_mut(P0).missions.remove(&key).unwrap();
    reload(&mut s);
    crate::validation::check_state(&s).unwrap();

    mission.started = s.turn;
    s.player_mut(P0).missions.insert(key, mission);
    reload(&mut s);
    crate::validation::check_state(&s).unwrap();

    s.player_mut(P0).missions.get_mut(&key).unwrap().demand = None;
    reload(&mut s);
    assert_eq!(
        crate::validation::check_state(&s).unwrap_err(),
        "The save is damaged: an active payment mission has no demand"
    );
}

/// A game saved between the capture and the payment goes on as if it had not been.
#[test]
fn a_game_saved_before_the_payment_ends_the_same() {
    let play = |saved: bool| {
        let mut a = attempt(Faction::Switzerland);
        a.storm();
        if saved {
            reload(&mut a.s);
            crate::validation::check_state(&a.s).unwrap();
        }
        let offer = a.offer(false, GOLD);
        a.turn(&[(P0, offer)]);
        if saved {
            reload(&mut a.s);
        }
        let yes = Order::RespondToProposal {
            proposal: a.s.diplomacy.as_ref().unwrap().proposals[0].id,
            accept: true,
            explanation: None,
        };
        a.turn(&[(P1, yes)]);
        assert!(a.demand().done);
        a.s.hash()
    };
    assert_eq!(play(true), play(false));
}

/// Iron in a city a third empire holds can't be promised in the Peace, so it isn't asked for. One
/// under way waits for the city to be free again.
#[test]
fn deposits_a_third_empire_holds_are_not_asked_for() {
    let mut a = attempt(Faction::Russia);
    short_of_iron(&mut a.s);
    let ring = deposits(&mut a.s, a.taken, Resource::Iron, 4);
    let iron = (P1, Some((Resource::Iron, 4)));
    assert_eq!(asked(&a.s, Want::Resource), iron);
    begin(&mut a.s, a.slot, a.town);
    // Our own army there: it can come home in the Peace.
    let mut ours = a.s.clone();
    battle::capture_city(&mut ours, a.taken, P0, &mut Vec::new());
    assert_eq!(asked(&ours, Want::Resource), iron);
    // India's.
    battle::capture_city(&mut a.s, a.taken, P2, &mut Vec::new());
    assert_eq!(a.s.cities[&a.taken].occupied_from, Some(P1));
    assert_eq!(asked(&a.s, Want::Resource), (P1, None));
    // Where P0 never found the city, it knows only whose land it is.
    let i = a.s.map.index(a.s.cities[&a.taken].pos).unwrap();
    let mut left = BitSet::new(a.s.map.len());
    (0..a.s.map.len())
        .filter(|n| *n != i)
        .for_each(|n| left.set(n));
    let mut unfound = a.s.clone();
    unfound.player_mut(P0).explored = left;
    unfound.player_mut(P0).tile_memory[i] = None;
    let with = |by: Option<PlayerId>| {
        let mut s = unfound.clone();
        s.cities.get_mut(&a.taken).unwrap().occupied_from = by;
        asked(&s, Want::Resource)
    };
    assert_eq!(with(Some(P1)), with(None), "nothing tells the two apart");
    for s in [&mut a.s, &mut unfound] {
        update(s, &mut Vec::new());
        assert!(record(s, P0, a.slot).is_some_and(|r| r.active));
    }
    assert!(
        ring.iter()
            .all(|h| a.s.map.get(*h).unwrap().owner == Some(P2))
    );
}

/// One Peace pays one mission: the older of the two that wait for it.
#[test]
fn one_city_given_back_pays_one_mission() {
    for older_first in [true, false] {
        let mut a = attempt(Faction::Germany);
        a.storm();
        let town = a.taken;
        let other = waits_too(&mut a, Terms::Return, older_first, &[(town, None)]);
        let r = record_of(&a.s, None, GOLD, vec![a.taken]);
        a.settle(r);
        let target = &record(&a.s, P0, other).unwrap().targets;
        let gave = target.first().is_some_and(|t| t.done);
        assert_eq!((a.demand().done, gave), (!older_first, older_first));
    }
}

/// A new rival city or a full treasury can never close a tree: whoever has nobody to ask still
/// finishes the seventh Age and opens the last.
#[test]
fn every_people_finishes_without_anybody_to_ask() {
    let alone: [fn(&mut GameState); 4] = [
        |s| s.cities.retain(|_, c| c.owner == P0),
        |s| {
            ally(s, P1);
            ally(s, P2);
        },
        |s| s.setup.deals = false,
        // Two rivals with cities close by, who use no Gold and have no resources to give.
        |s| {
            for p in [P1, P2] {
                s.player_mut(p).faction = Faction::Inca;
            }
            assert!(quote(s, Want::Gold).is_err() && quote(s, Want::Resource).is_err());
        },
    ];
    for f in Faction::ALL {
        for (n, change) in alone.iter().enumerate() {
            let Field { mut s, town, .. } = arena();
            let third = found(&mut s, P0, at(17, 4));
            let fourth = found(&mut s, P0, at(4, 9));
            s.player_mut(P0).faction = f;
            s.player_mut(P0).techs.extend(TechId::ALL);
            open_age(&mut s, 9);
            change(&mut s);
            let open = |x: &Slot| x.chapter == CHAPTERS - 1 && always_open(x.mission(f));
            let seventh = Slot::all().find(open).expect("an independent mission");
            finish(&mut s, slot(6, 1), third);
            let why = |x| city_blocker(&s, P0, x, town);
            assert_eq!(why(seventh), None, "{f:?} {n}");
            let last = slot(CHAPTERS, 1);
            assert!(locked(&s, P0, last).is_some());
            begin(&mut s, seventh, town);
            do_deeds(&mut s, seventh, town, &[third, fourth]);
            let mut events = Vec::new();
            update(&mut s, &mut events);
            let r = record(&s, P0, seventh).unwrap();
            assert!(
                r.done.is_some(),
                "{f:?} {n}: {:?}",
                seventh.mission(f).deeds
            );
            assert_eq!(locked(&s, P0, last), None, "{f:?} {n}");
        }
    }
}

/// Do everything an independent mission asks for, by hand.
fn do_deeds(s: &mut GameState, x: Slot, town: CityId, others: &[CityId]) {
    let deeds = x.mission(s.player(P0).faction).deeds;
    let hub = s.cities[&town].pos;
    for (i, d) in deeds.iter().enumerate() {
        let mut counted = 0;
        let city = s.cities.get_mut(&town).unwrap();
        match *d {
            Deed::Grow(n) => city.population += n,
            Deed::Build(b) => drop(city.buildings.insert(b)),
            Deed::Fortify(n) => {
                city.buildings.insert(BuildingKind::Walls);
                (city.walls_level, city.walls_upgrades) = (1, n);
            }
            Deed::Road | Deed::Link(_) => {
                let mut ends: Vec<Hex> = others.iter().map(|c| s.cities[c].pos).collect();
                ends.extend(home(s, P0).map(|c| c.pos).filter(|h| *h != hub));
                crate::roads::connect(&mut s.map, hub, &ends);
            }
            Deed::Treasury(n) => s.player_mut(P0).gold += n,
            Deed::Improve(kind, n) => {
                let own = |t: &&mut crate::state::Tile| t.city == Some(town);
                for t in s.map.tiles.iter_mut().filter(own).take(n as usize + 1) {
                    (t.improved, t.terrain_improvement) = (true, Some(kind));
                }
            }
            Deed::Garrison { units, turns } => {
                counted = turns;
                for _ in 0..units {
                    spawn_unit(s, P0, UnitKind::Spearman, hub);
                }
            }
            Deed::Work(_, n) => counted = n,
            Deed::Voyage(_) => counted = 2,
            Deed::Tour(n) => counted = n as u32 + 1,
            Deed::Wonder(which) => {
                let building = which.unwrap_or(BuildingKind::GreatLibrary);
                let near = hub.neighbors().into_iter().next().unwrap();
                s.map.get_mut(near).unwrap().landmark = Some(crate::landmarks::Landmark {
                    of: P0,
                    building,
                    city: town,
                });
            }
            _ => unreachable!("{d:?} is not independent"),
        }
        let key = x.key();
        let r = s.player_mut(P0).missions.get_mut(&key).unwrap();
        r.counts.resize(deeds.len(), 0);
        r.counts[i] = counted;
    }
}

/// An offer of Peace that asks Rome for this much Gold a turn.
fn each(gold_per_turn: i32) -> Order {
    Order::ProposeSettlement {
        to: TeamId(1),
        cities: Vec::new(),
        impose: false,
        concession: Some(Concession {
            payer: P1,
            recipient: P0,
            gold: 0,
            gold_per_turn,
            resource: None,
            at_once: false,
        }),
    }
}

/// Every one of the six is done the turn a Peace promises Gold each turn, and not for less.
#[test]
fn gold_each_turn_finishes_each_of_the_six_as_the_peace_is_signed() {
    for faction in [
        Faction::Aztecs,
        Faction::Byzantium,
        Faction::Germany,
        Faction::Rome,
        Faction::Russia,
        Faction::Switzerland,
    ] {
        for (rate, done) in [(GOLD_RATE, true), (GOLD_RATE - 1, false)] {
            let mut a = attempt(faction);
            a.s.player_mut(P1).gold = 0;
            let ask = a.demand().ask;
            assert_eq!((ask.resource, ask.gold_per_turn), (None, GOLD_RATE));
            let once = [Faction::Germany, Faction::Switzerland].contains(&faction);
            assert_eq!(ask.gold, if once { GOLD } else { 0 }, "{faction:?}");
            a.storm();
            a.s.player_mut(P1).gold = 0;
            a.turn(&[(P0, each(rate))]);
            let yes = Order::RespondToProposal {
                proposal: a.s.diplomacy.as_ref().unwrap().proposals[0].id,
                accept: true,
                explanation: None,
            };
            a.turn(&[(P1, yes)]);
            assert!(!a.s.at_war(P0, P1));
            // Byzantium's has nothing else to do, so it is finished and forgets its payment.
            let r = record(&a.s, P0, a.slot).unwrap();
            let paid = r.done.is_some() || r.demand.as_ref().is_some_and(|d| d.done);
            assert_eq!(paid, done, "{faction:?} for {rate}");
            if faction == Faction::Byzantium && done {
                assert!(!r.active && r.demand.is_none());
                reload(&mut a.s);
                crate::validation::check_state(&a.s).unwrap();
            }
            let ledger = &a.s.diplomacy.as_ref().unwrap().concessions[0];
            assert!(ledger.gold_each.is_empty(), "nothing was paid yet");
        }
    }
}

/// 100 Gold at once is no answer to a people that asks for tribute.
#[test]
fn a_hundred_at_once_does_not_finish_a_mission_for_gold_each_turn() {
    for faction in [Faction::Aztecs, Faction::Rome, Faction::Byzantium] {
        let mut a = attempt(faction);
        a.storm();
        a.sign(GOLD);
        assert!(!a.demand().done, "{faction:?}");
    }
}

/// Imposed on an empty treasury it is done all the same: nothing depends on what the loser has.
#[test]
fn an_imposed_peace_for_gold_each_turn_needs_no_treasury() {
    let mut a = attempt(Faction::Rome);
    a.storm();
    let left: Vec<CityId> = a.s.cities_of(P1).map(|c| c.id).collect();
    for city in left {
        battle::capture_city(&mut a.s, city, P0, &mut Vec::new());
        let at = a.s.cities[&city].pos;
        spawn_unit(&mut a.s, P0, UnitKind::Spearman, at);
    }
    a.s.player_mut(P1).gold = 0;
    let mut order = each(GOLD_RATE);
    if let Order::ProposeSettlement { impose, .. } = &mut order {
        *impose = true;
    }
    a.turn(&[(P0, order)]);
    assert!(!a.s.at_war(P0, P1) && a.demand().done);
}

#[test]
fn concession_deed_progress_reports_city_held_before_peace() {
    let mut a = attempt(Faction::Switzerland);
    let deed_index = a
        .slot
        .mission(Faction::Switzerland)
        .deeds
        .iter()
        .position(|d| matches!(d, Deed::Concession(_)))
        .unwrap();
    let slot = a.slot;
    let read = |s: &GameState| {
        let v = crate::view::player_view(s, P0);
        let m = v
            .missions
            .iter()
            .find(|m| m.player == P0 && (m.chapter, m.route) == (slot.chapter, slot.route))
            .unwrap();
        m.deeds[deed_index]
    };

    let d = read(&a.s);
    assert_eq!((d.done, d.total), (false, Some((0, 2))));

    a.storm();
    let d = read(&a.s);
    assert_eq!((d.done, d.total), (false, Some((1, 2))));

    a.sign(GOLD);
    assert!(a.demand().done);
    let d = read(&a.s);
    assert_eq!((d.done, d.total), (true, None));
}
