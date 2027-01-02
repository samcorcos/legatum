//! Gifts, paying for Peace, Open Borders and offers that will be refused (#3937, round 5 lane 3).

use super::*;
use legatum_core::diplomacy::{DiplomaticAction, DiplomaticReply, NewWar};
use legatum_core::missions::{Deed, DeedProgress, MissionView, Slot, Status};
use legatum_core::view::VictoryHold;

const US: TeamId = TeamId(0);
const A: TeamId = TeamId(1);
const B: TeamId = TeamId(2);
const C: TeamId = TeamId(3);
const D: TeamId = TeamId(4);

fn normal(v: &PlayerView) -> Planner<'_> {
    let mut p = planner(v);
    p.difficulty = legatum_core::AiDifficulty::Normal;
    p
}

fn relate(v: &mut PlayerView, a: TeamId, b: TeamId, state: RelationState, since: u32) {
    let r = v
        .diplomacy
        .relations
        .iter_mut()
        .find(|r| r.between(a, b))
        .unwrap();
    r.state = state;
    r.effective_turn = since;
}

fn set(v: &mut PlayerView, team: TeamId, army: i32, gold: i32) {
    let p = v.players.iter_mut().find(|p| p.team == team).unwrap();
    (p.army, p.gold) = (army, gold);
}

/// Six empires at Peace, all met. Ours has 150 Gold and army 1000, and a mission under way that
/// asks for Gold: a `Deed::Subsidy` or a `Deed::Gift`.
fn mission_game(subsidy: bool) -> PlayerView {
    let (faction, chapter, route) = if subsidy {
        (Faction::Byzantium, 1, 2)
    } else {
        (Faction::Egypt, 4, 1)
    };
    let mut setup = GameSetup::all_ai(44);
    setup.deals = true;
    for (p, f) in setup.players.iter_mut().zip([
        faction,
        Faction::Germany,
        Faction::India,
        Faction::Rome,
        Faction::Sparta,
        Faction::Athens,
    ]) {
        p.faction = f;
    }
    setup.players.truncate(6);
    let mut s = legatum_core::new_game(&setup);
    s.turn = 41;
    s.world_age = 2;
    let teams = s.teams();
    s.diplomacy.as_mut().unwrap().meet_all(&teams);
    let mut v = player_view(&s, PlayerId(0));
    v.economy.gold = 150;
    v.economy.gold_per_turn.total = 40;
    v.economy.bankruptcy = None;
    v.diplomacy.met = [A, B, C, D].into();
    for st in &mut v.standings {
        (st.target, st.vp) = (10, 2);
    }
    for p in &mut v.players {
        (p.army, p.gold) = (1000, 900);
    }
    let slot = Slot::new(chapter, route).unwrap();
    let deeds = slot
        .mission(faction)
        .deeds
        .iter()
        .map(|d| {
            let need = match d {
                Deed::Gift(n) | Deed::Subsidy(n) => *n,
                _ => 0,
            };
            DeedProgress {
                have: 0,
                need,
                done: need == 0,
                now: None,
                saved: None,
                total: None,
            }
        })
        .collect::<Vec<_>>();
    assert!(deeds.iter().any(|d| !d.done), "the mission asks for Gold");
    v.missions.push(MissionView {
        player: PlayerId(0),
        chapter,
        route,
        status: Status::Active,
        blocker: None,
        city: v
            .cities
            .iter()
            .find(|c| c.owner == PlayerId(0))
            .map(|c| c.id),
        city_name: None,
        since: Some(39),
        prize_given: false,
        muster: None,
        prize_use: None,
        demand: None,
        targets: Vec::new(),
        travellers: Default::default(),
        gifts_back: Default::default(),
        deeds,
        stand_in: None,
        next: None,
        cities: Vec::new(),
    });
    v
}

fn paid(v: &PlayerView, declaring: &[TeamId], allying: &[TeamId]) -> Option<TeamId> {
    let mut p = Planner::new(v, Knobs::for_faction(Faction::Egypt), v.faction_of(v.me), 1);
    p.difficulty = legatum_core::AiDifficulty::Normal;
    match p.plan_coalition_gift_with(declaring, allying)? {
        Order::GiveGold { to, .. } => Some(v.team_of(to)),
        o => panic!("{o:?}"),
    }
}

#[test]
fn mission_gold_never_goes_to_an_allys_enemy() {
    let mut v = mission_game(false);
    set(&mut v, B, 100, 50);
    set(&mut v, C, 400, 100);
    relate(&mut v, A, B, RelationState::War, 20);
    v.diplomacy.met = [B, C].into();
    assert_eq!(paid(&v, &[], &[]), Some(B), "control: the weakest is paid");
    // This turn's Alliance counts already.
    assert_eq!(paid(&v, &[], &[A]), Some(C));
    relate(&mut v, US, A, RelationState::Alliance, 10);
    assert_eq!(paid(&v, &[], &[]), Some(C));
    // With nobody else to pay, the mission waits.
    v.diplomacy.met = [B].into();
    assert_eq!(paid(&v, &[], &[]), None);
    // An ally that is out of the game fights nobody.
    v.players[1].alive = false;
    assert_eq!(paid(&v, &[], &[]), Some(B));
}

/// The whole turn, so the list of Alliances offered and accepted really reaches the gift.
#[test]
fn mission_gold_counts_the_alliances_of_the_same_turn() {
    let gift = |v: &PlayerView| {
        let mut p = normal(v);
        p.plan_diplomacy();
        let to = p.orders.iter().find_map(|o| match o {
            Order::GiveGold { to, .. } => Some(v.team_of(*to)),
            _ => None,
        });
        (to, p.orders.clone())
    };
    // `A` and we both fight `D`, the leader, so either signs an Alliance the other offers. `B`
    // fights `A`, and would be paid first for being the weakest.
    let mut v = mission_game(false);
    v.economy.gold = 600;
    set(&mut v, B, 100, 50);
    set(&mut v, C, 400, 100);
    set(&mut v, D, 1500, 100);
    relate(&mut v, A, B, RelationState::War, 20);
    relate(&mut v, A, D, RelationState::War, 20);
    relate(&mut v, US, D, RelationState::War, 20);
    v.standings[4].vp = 6;
    let offer = |v: &mut PlayerView, on: bool| {
        for a in &mut v.diplomacy.actions {
            if let Order::ProposeTreaty {
                to,
                kind: TreatyKind::Alliance,
                ..
            } = a.order
            {
                a.blocked_reason = (!on || to != A).then(|| "not now".into());
            }
        }
    };
    offer(&mut v, false);
    let (to, orders) = gift(&v);
    assert_eq!(to, Some(B), "control: no Alliance this turn: {orders:?}");

    let mut offers = v.clone();
    offer(&mut offers, true);
    let (to, orders) = gift(&offers);
    let asks_a = |orders: &[Order]| {
        orders.iter().any(|o| {
            matches!(o, Order::ProposeTreaty { to, kind: TreatyKind::Alliance, .. } if *to == A)
        })
    };
    assert!(asks_a(&orders), "{orders:?}");
    assert_eq!(to, Some(C), "offered: {orders:?}");
    // `A` refused it a moment ago, so we don't ask again, and `B` is paid.
    offers.diplomacy.replies.push(DiplomaticReply {
        proposal: PeaceProposal {
            kind: TreatyKind::Alliance,
            from: US,
            to: A,
            ..peace_from_enemy(0)
        },
        accepted: false,
        effective_turn: v.turn - 2,
    });
    let (to, orders) = gift(&offers);
    assert!(!asks_a(&orders), "{orders:?}");
    assert_eq!(to, Some(B), "refused: {orders:?}");

    let mut answers = v.clone();
    let id = ProposalId(7);
    answers.diplomacy.proposals.push(PeaceProposal {
        id,
        kind: TreatyKind::Alliance,
        created_turn: v.turn - 1,
        respond_by: v.turn + 1,
        ..peace_from_enemy(0)
    });
    let accept = Order::RespondToProposal {
        proposal: id,
        accept: true,
        explanation: None,
    };
    let mut action = v.diplomacy.actions[0].clone();
    (action.order, action.blocked_reason) = (accept, None);
    answers.diplomacy.actions.push(action);
    let (to, orders) = gift(&answers);
    assert!(
        orders.iter().any(|o| matches!(
            o,
            Order::RespondToProposal { proposal, accept: true, .. } if *proposal == id
        )),
        "{orders:?}"
    );
    assert_eq!(to, Some(C), "accepted: {orders:?}");

    // Our offer of last turn, which it may accept as this turn resolves.
    let mut waiting = v.clone();
    waiting.diplomacy.proposals.push(PeaceProposal {
        id,
        kind: TreatyKind::Alliance,
        from: US,
        to: A,
        proposer: PlayerId(0),
        created_turn: v.turn - 1,
        respond_by: v.turn + 1,
        ..peace_from_enemy(0)
    });
    let (to, orders) = gift(&waiting);
    assert_eq!(to, Some(C), "waiting: {orders:?}");
}

#[test]
fn a_subsidy_needs_an_enemy_we_leave_alone_this_turn() {
    for subsidy in [true, false] {
        let mut v = mission_game(subsidy);
        relate(&mut v, B, C, RelationState::War, 20);
        v.diplomacy.met = [B].into();
        assert_eq!(paid(&v, &[], &[]), Some(B));
        // Our own declaration ends what made the payment count. A plain gift still counts.
        assert_eq!(paid(&v, &[C], &[]), (!subsidy).then_some(B));
        relate(&mut v, B, D, RelationState::War, 20);
        assert_eq!(paid(&v, &[C], &[]), Some(B), "it still fights another");
    }
}

#[test]
fn a_subsidy_needs_an_enemy_our_coalition_leaves_alone_this_turn() {
    let part = |team: TeamId| legatum_core::diplomacy::pact::PactPart {
        team,
        army: 100,
        distance: None,
        reach: 100,
        no_city: None,
        counted: true,
        points: 100,
    };
    let mut v = mission_game(true);
    relate(&mut v, B, C, RelationState::War, 20);
    v.diplomacy.met = [B].into();
    v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
        betrayal_through: None,
        target: C,
        members: vec![US, A],
        launched: None,
        strength: 120,
        target_strength: 100,
        launch_percent: 120,
        conquest: None,
        neighbour: false,
        join_blocked: None,
        parts: vec![part(US), part(A)],
    });
    let legal = |v: &mut PlayerView, yes: bool| {
        let declare = Order::DeclareWar {
            against: C,
            breach: false,
        };
        let a = v.diplomacy.actions.iter_mut().find(|a| a.order == declare);
        a.unwrap().blocked_reason = (!yes).then(|| "truce".into());
    };
    legal(&mut v, true);
    assert_eq!(paid(&v, &[], &[]), None, "strong enough: it starts now");
    let with = |change: fn(&mut legatum_core::diplomacy::pact::PactView)| {
        let mut v = v.clone();
        change(v.diplomacy.pact.as_mut().unwrap());
        v
    };
    let to = |v: &PlayerView| paid(v, &[], &[]);
    let mut weak = with(|p| p.strength = 119);
    assert_eq!(to(&weak), Some(B), "too weak to start");
    assert_eq!(to(&with(|p| p.target = D)), Some(B), "against another");
    assert_eq!(to(&with(|p| p.members = vec![A, B])), Some(B), "not ours");
    // Once it has launched, the view lists no parts, and we follow as soon as we may.
    let mut launched = with(|p| (p.launched, p.parts) = (Some(30), vec![]));
    assert_eq!(to(&launched), None);
    legal(&mut launched, false);
    assert_eq!(to(&launched), Some(B), "a truce keeps us out");
    launched
        .diplomacy
        .actions
        .retain(|a| !matches!(a.order, Order::DeclareWar { against: C, .. }));
    assert_eq!(to(&launched), Some(B), "nor can we declare on it at all");
    // It also starts for a member that `C` attacked, and never for one that attacked `C`.
    relate(&mut weak, A, C, RelationState::War, 40);
    let war = |v: &mut PlayerView, by: TeamId| {
        let r = v.diplomacy.relations.iter_mut().find(|r| r.between(A, C));
        r.unwrap().declarers = vec![by];
    };
    war(&mut weak, A);
    assert_eq!(to(&weak), Some(B));
    war(&mut weak, C);
    assert_eq!(to(&weak), None);
    // The declaration also brings in `C`'s ally `D`, the only empire `B` fights here.
    let mut ally = v.clone();
    relate(&mut ally, B, C, RelationState::Peace, 1);
    relate(&mut ally, B, D, RelationState::War, 20);
    assert_eq!(to(&ally), Some(B), "control: `D` is no ally of `C`");
    let declare = Order::DeclareWar {
        against: C,
        breach: false,
    };
    let action = |v: &mut PlayerView, change: &dyn Fn(&mut DiplomaticAction)| {
        let a = v.diplomacy.actions.iter_mut().find(|a| a.order == declare);
        change(a.unwrap());
    };
    action(&mut ally, &|a| {
        a.new_wars = vec![NewWar { team: D, enemy: US }];
    });
    assert_eq!(to(&ally), None, "as when we declare it ourselves");
    let ours = normal(&ally).war_before_gifts(std::slice::from_ref(&declare));
    ally.diplomacy.pact = None;
    assert_eq!(paid(&ally, &ours, &[]), None);
    assert_eq!(to(&ally), Some(B), "control: no coalition");
    ally.diplomacy.met = [D].into();
    relate(&mut ally, A, D, RelationState::War, 20);
    assert_eq!(to(&ally), Some(D), "control");
    ally.diplomacy.pact = v.diplomacy.pact.clone();
    assert_eq!(to(&ally), None, "nor is `D` itself paid");
    // A War that starts only after the Gold has moved takes nothing away.
    let mut later = v.clone();
    action(&mut later, &|a| a.effective_turn += 1);
    assert_eq!(to(&later), Some(B));
    // Nor is the coalition's target paid: we are at War before the Gold moves.
    let mut target = v.clone();
    target.diplomacy.met = [C].into();
    assert_eq!(to(&target), None);
    target.diplomacy.pact = None;
    assert_eq!(to(&target), Some(C), "control");
}

#[test]
fn mission_gold_goes_to_the_least_army_and_gold_together() {
    // 2200501 T164: 21 Gold less must not outweigh 636 more army.
    let mut v = mission_game(false);
    v.diplomacy.met = [A, B].into();
    set(&mut v, A, 976, 177);
    set(&mut v, B, 340, 198);
    assert_eq!(paid(&v, &[], &[]), Some(B));
    // Nor does the smaller army win when its Gold more than makes up for it.
    set(&mut v, A, 300, 100);
    set(&mut v, B, 200, 800);
    assert_eq!(paid(&v, &[], &[]), Some(A));
    v.economy.gold = 2000;
    assert_eq!(paid(&v, &[], &[]), Some(A), "also when we are the richest");
}

/// `B`, stronger than us at 100, stands two hexes from our city (Constantinople's distance): its
/// War, declared by `declarer` `age` turns ago, presses us.
fn pressed(ours: i32, declarer: TeamId, age: u32) -> PlayerView {
    let mut s = war_state(40, true);
    let turn = s.turn;
    let r = &mut s.diplomacy.as_mut().unwrap().relations[0];
    r.declarers = vec![declarer];
    r.effective_turn = turn - age;
    let mut v = player_view(&s, PlayerId(0));
    v.players[0].army = ours;
    v.players
        .iter_mut()
        .filter(|p| p.team == A)
        .for_each(|p| p.army = 100);
    v
}

fn damage(v: &mut PlayerView, percent: i32) {
    for c in v.cities.iter_mut().filter(|c| c.owner == PlayerId(0)) {
        c.hp = c.max_hp * percent / 100;
    }
}

/// Its only unit stands `hexes` from our city.
fn enemy_at(v: &mut PlayerView, hexes: i32) {
    let home = Hex::from_offset(4, 6);
    let pos = home
        .within_iter(hexes)
        .find(|h| h.distance(home) == hexes && v.tile(*h).is_some())
        .unwrap();
    let u = v
        .units
        .iter_mut()
        .find(|u| u.owner == PlayerId(1) && u.military)
        .unwrap();
    u.pos = pos;
}

#[test]
fn whoever_declared_pays_for_peace_only_when_badly_beaten() {
    let offer = |v: &PlayerView| normal(v).offer_terms(A, TreatyKind::Peace);
    // 2200506 T239: five turns into our own War, at 86% of their strength.
    let even = pressed(86, US, 5);
    let p = normal(&even);
    assert!(p.losing_war(A) && !p.chose_fresh_war(A) && p.war_balance(A) == 86);
    assert_eq!(offer(&even), (0, 0));
    assert_eq!(offer(&pressed(71, US, 5)), (0, 0));
    assert_eq!(offer(&pressed(70, US, 5)), (100, 0));
    // They declared: the same strength pays, as it does at 54% (2200505 T214).
    assert_eq!(offer(&pressed(86, A, 5)), (100, 0));
    assert_eq!(offer(&pressed(54, A, 5)), (100, 0));
}

#[test]
fn nobody_pays_a_rival_for_harm_it_did_not_do() {
    // 2200506 T272: walls an earlier enemy broke, this one 16 hexes away.
    let mut v = pressed(40, A, 30);
    damage(&mut v, 80);
    enemy_at(&mut v, 16);
    let p = normal(&v);
    assert!(p.losing_war(A) && p.credible_incoming_pressure(A));
    assert_eq!(p.offer_terms(A, TreatyKind::Peace), (0, 0));
    enemy_at(&mut v, 9);
    assert_eq!(normal(&v).offer_terms(A, TreatyKind::Peace), (0, 0));
    // Its own soldiers near the damaged city, or a fight with it, are its doing.
    enemy_at(&mut v, 8);
    assert_eq!(normal(&v).offer_terms(A, TreatyKind::Peace), (100, 0));
    v.units
        .iter_mut()
        .filter(|u| u.owner == PlayerId(1))
        .for_each(|u| u.kind = UnitKind::Scout);
    assert_eq!(normal(&v).offer_terms(A, TreatyKind::Peace), (0, 0));
    let mut fought = normal(&v);
    fought.campaigns.plan.war_fights.insert(A, v.turn - 1);
    assert_eq!(fought.offer_terms(A, TreatyKind::Peace), (100, 0));
}

fn answer(v: &PlayerView, from: TeamId, gold: i32) -> bool {
    let offer = PeaceProposal {
        from,
        proposer: PlayerId(from.0),
        ..peace_from_enemy(gold)
    };
    normal(v)
        .deal_response_score(&offer, from, Some(20))
        .is_some_and(|s| s >= 0)
}

#[test]
fn a_falling_city_is_worth_paying_for_at_any_strength() {
    let mut v = pressed(200, US, 1);
    assert_eq!(normal(&v).offer_terms(A, TreatyKind::Peace), (0, 0));
    assert!(!answer(&v, A, -50));
    damage(&mut v, 50);
    assert!(normal(&v).city_falling_to(A));
    assert_eq!(normal(&v).offer_terms(A, TreatyKind::Peace), (100, 0));
    assert!(answer(&v, A, -50));
}

/// We and `A`, whose unit presses our city, and `B` far away, both at War with us.
fn two_fronts(ours: i32) -> PlayerView {
    let mut s = three_player_state(true);
    spawn_unit(
        &mut s,
        PlayerId(1),
        UnitKind::Spearman,
        Hex::from_offset(6, 6),
    );
    visibility::update_explored(&mut s);
    let mut v = player_view(&s, PlayerId(0));
    for p in &mut v.players {
        p.army = 100;
    }
    v.players[0].army = ours;
    v.economy.gold = 600;
    v
}

#[test]
fn the_larger_army_refuses_to_pay_and_an_equal_one_may() {
    assert!(normal(&pressed(101, A, 20)).losing_war(A));
    assert!(!answer(&pressed(101, A, 20), A, -50));
    assert!(answer(&pressed(99, A, 20), A, -50));
    let v = two_fronts(101);
    assert!(normal(&v).pragmatic_two_front_tribute_ok(A, 50, 0));
    assert!(!answer(&v, A, -50), "leaving a second front is no reason");
    assert!(answer(&two_fronts(100), A, -50));
    // The same while we lose neither War: `A` has hurt our city and gone back.
    for (ours, pays) in [(101, false), (100, true)] {
        let mut v = two_fronts(ours);
        enemy_at(&mut v, 8);
        damage(&mut v, 90);
        assert!(!normal(&v).losing_war(A) && normal(&v).credible_incoming_pressure(A));
        assert_eq!(answer(&v, A, -50), pays, "{ours}");
    }
    // Nor does an empire pay to leave the War it has just started.
    assert!(!answer(&pressed(40, US, 4), A, -50));
    assert!(answer(&pressed(40, US, 5), A, -50));
}

#[test]
fn a_quoted_payment_is_honoured_next_turn_and_no_payment_is_stored_as_none() {
    let stored = |v: &PlayerView| {
        let mut p = normal(v);
        p.note_front_states();
        p.campaigns.plan.credible_pressure_states[&A]
    };
    let next_turn = |before: &PlayerView, after: &PlayerView| {
        let mut after = after.clone();
        after.turn = before.turn + 1;
        let mut p = normal(&after);
        p.campaigns
            .plan
            .credible_pressure_states
            .insert(A, stored(before));
        let offer = PeaceProposal {
            created_turn: after.turn,
            respond_by: after.turn + 2,
            ..peace_from_enemy(-50)
        };
        p.deal_response_score(&offer, A, Some(20))
            .is_some_and(|s| s >= 0)
    };
    let quoted = pressed(40, A, 20);
    assert_eq!(stored(&quoted), (quoted.turn, true));
    let mut grown = pressed(60, A, 20);
    enemy_at(&mut grown, 12);
    assert!(next_turn(&quoted, &grown), "it stepped back");
    let stronger = pressed(101, A, 20);
    assert!(next_turn(&quoted, &stronger), "our army grew");
    // Pressed, yet too strong to pay: the quote says no, so nothing is owed a turn later.
    assert!(normal(&stronger).credible_incoming_pressure(A));
    assert_eq!(stored(&stronger), (stronger.turn, false));
    assert!(!next_turn(&stronger, &stronger));
}

/// We have a city at (4, 6), and Open Borders with `A`, whose only known unit stands `hexes` from
/// it. Every army is 100 strong.
fn passage(hexes: Option<i32>) -> PlayerView {
    let mut s = three_player_state(false);
    if hexes.is_some() {
        spawn_unit(
            &mut s,
            PlayerId(1),
            UnitKind::Spearman,
            Hex::from_offset(5, 6),
        );
    }
    spawn_unit(
        &mut s,
        PlayerId(0),
        UnitKind::Spearman,
        Hex::from_offset(4, 6),
    );
    s.diplomacy.as_mut().unwrap().open_borders.insert((US, A));
    visibility::update_explored(&mut s);
    let mut v = player_view(&s, PlayerId(0));
    v.cities.retain(|c| c.owner == PlayerId(0));
    for p in &mut v.players {
        p.army = 100;
    }
    for st in &mut v.standings {
        (st.target, st.vp) = (10, 1);
    }
    if let Some(n) = hexes {
        enemy_at(&mut v, n);
    }
    v
}

fn holding(v: &mut PlayerView, team: TeamId) {
    let st = v.standings.iter_mut().find(|s| s.team == team).unwrap();
    st.vp = st.target;
    st.victory_hold = Some(VictoryHold {
        turns_held: 3,
        turns_needed: 10,
    });
}

/// We need Iron and `A` has plenty to sell. Also the turn we ask `A` again after a likely refusal.
fn buyer() -> (PlayerView, u32) {
    let mut s = peaceful_deals_game(3);
    hold(&mut s, PlayerId(1), SupplyKind::Iron, PLENTY);
    let city = s
        .cities
        .values_mut()
        .find(|c| c.owner == PlayerId(0))
        .unwrap();
    city.population = 5;
    city.buildings.insert(legatum_core::BuildingKind::Workshop);
    s.players[0].gold = 2000;
    s.turn = 7;
    visibility::update_explored(&mut s);
    let mut v = player_view(&s, PlayerId(0));
    for p in &mut v.players {
        p.army = 100;
    }
    for st in &mut v.standings {
        (st.target, st.vp) = (10, 1);
    }
    (v, 1 + OPEN_BORDERS_SLOW_RETRY_TURNS)
}

/// The `(Gold, Gold per turn)` we offer `A` for its Iron.
fn bid(v: &PlayerView) -> Option<(i32, i32)> {
    let offers = normal(v).plan_trade_offers(&BTreeSet::new());
    offers.into_iter().find_map(|(_, to, _, o)| match o {
        Order::ProposeTreaty {
            gold,
            gold_per_turn,
            resources,
            ..
        } if to == A && resources.iter().any(|r| r.amount < 0) => Some((gold, gold_per_turn)),
        _ => None,
    })
}

#[test]
fn no_purchase_offer_to_a_seller_that_will_refuse() {
    let (v, retry) = buyer();
    assert!(bid(&v).is_some_and(|(gold, _)| gold > 0), "control");
    type Change = fn(&mut PlayerView);
    let cases: [(&str, Change); 5] = [
        ("two points from winning", |v| v.standings[0].vp = 8),
        ("holding our victory target", |v| {
            holding(v, US);
            v.standings[0].vp = 0;
        }),
        ("at War with its ally", |v| {
            relate(v, US, B, RelationState::War, 2);
            relate(v, A, B, RelationState::Alliance, 2);
        }),
        ("the leader of the race", |v| v.standings[0].vp = 2),
        ("the target of a coalition", |v| {
            v.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
                betrayal_through: None,
                target: US,
                members: vec![],
                launched: None,
                strength: 0,
                target_strength: 0,
                launch_percent: 100,
                conquest: None,
                neighbour: false,
                join_blocked: None,
                parts: vec![],
            });
        }),
    ];
    for (why, change) in cases {
        let mut v = v.clone();
        change(&mut v);
        assert_eq!(bid(&v), None, "{why}");
        // We may be wrong about what it sees, so we still ask now and then.
        v.turn = retry;
        assert!(bid(&v).is_some(), "{why}, on the retry turn");
        // Only our own offers are held back.
        let (now, mut later) = (normal(&v).trade_answer(), v.clone());
        later.turn = 7;
        assert_eq!(normal(&later).trade_answer(), now, "{why}");
    }
    // An ally sells to the leader too.
    let mut ally = v.clone();
    ally.standings[0].vp = 2;
    relate(&mut ally, US, A, RelationState::Alliance, 2);
    assert!(bid(&ally).is_some());
}

impl Planner<'_> {
    /// Our answer to `A` offering Iron for 20 Gold.
    fn trade_answer(&self) -> Option<i32> {
        let offer = PeaceProposal {
            kind: TreatyKind::Trade,
            resources: vec![ResourceTerm {
                resource: SupplyKind::Iron,
                amount: LOT,
            }],
            ..peace_from_enemy(-20)
        };
        self.deal_response_score(&offer, A, Some(0))
    }
}

#[test]
fn no_gold_per_turn_for_a_seller_that_gives_no_credit() {
    let (mut v, _) = buyer();
    // A cheap material: over time the seller counts 70% of what we pay, which at a higher price is
    // less than the market pays it.
    v.market.iter_mut().for_each(|m| m.q -= 280);
    let price = normal(&v).likely_ask(SupplyKind::Iron, LOT);
    // Too poor to pay at once.
    let mut poor = v.clone();
    poor.economy.gold = price / 2;
    poor.economy.gold_per_turn.total = 100;
    let (gold, gpt) = bid(&poor).expect("control: pays over time");
    assert!(gold == 0 && trade_gpt_value(gpt) >= price, "{gpt} {price}");
    relate(&mut poor, A, B, RelationState::War, 2);
    assert_eq!(bid(&poor), None);
    // It still takes cash.
    relate(&mut v, A, B, RelationState::War, 2);
    assert!(bid(&v).is_some_and(|(gold, _)| gold > 0));
}

#[test]
fn a_refused_alliance_offer_waits_for_something_to_change() {
    let base = three_player_state(false);
    let mut v = player_view(&base, PlayerId(0));
    for st in &mut v.standings {
        (st.target, st.vp) = (10, 1);
    }
    let waits = |v: &PlayerView| normal(v).alliance_offer_throttled(A);
    assert!(!waits(&v), "control");
    let reply = |turn: u32, accepted: bool| DiplomaticReply {
        proposal: PeaceProposal {
            kind: TreatyKind::Alliance,
            from: US,
            to: A,
            proposer: PlayerId(0),
            ..peace_from_enemy(0)
        },
        accepted,
        effective_turn: turn,
    };
    v.diplomacy.replies = vec![reply(v.turn - 14, false)];
    assert!(waits(&v));
    let mut later = v.clone();
    later.turn += 1;
    assert!(!waits(&later), "fifteen turns are enough");
    for (a, b) in [(US, B), (A, B)] {
        for state in [RelationState::War, RelationState::Peace] {
            let mut changed = v.clone();
            relate(&mut changed, a, b, state, v.turn - 3);
            assert!(!waits(&changed), "{a:?} {b:?} {state:?}");
            relate(&mut changed, a, b, state, v.turn - 15);
            assert!(waits(&changed), "that was before the refusal");
        }
    }
    // The last answer counts, and only `A`'s own to us.
    let mut signed = v.clone();
    signed.diplomacy.replies.push(reply(v.turn - 5, true));
    assert!(!waits(&signed));
    let mut other = v.clone();
    other.diplomacy.replies[0].proposal.to = B;
    assert!(!waits(&other));

    // Nobody signs with an empire this near victory, unless both fight the leader.
    let mut near = player_view(&base, PlayerId(0));
    for st in &mut near.standings {
        (st.target, st.vp) = (10, 1);
    }
    near.standings[0].vp = 5;
    assert!(!waits(&near));
    near.standings[0].vp = 6;
    assert!(waits(&near));
    holding(&mut near, B);
    relate(&mut near, US, B, RelationState::War, 2);
    relate(&mut near, A, B, RelationState::War, 2);
    assert!(!waits(&near));
}

/// The least Gold (-999 to 999, negative when we pay) for which we say yes to an offer from `A`
/// that arrived `age` turns ago, and the price we quote. Each reply goes the way a real one does.
fn prices(v: &PlayerView, kind: TreatyKind, age: u32) -> (Option<i32>, DealSuggestion) {
    let goods = if kind == TreatyKind::Trade {
        vec![ResourceTerm {
            resource: SupplyKind::Iron,
            amount: LOT,
        }]
    } else {
        Vec::new()
    };
    let quote = normal(v).suggest_deal_gold_with_food(A, kind, 0, &goods, 0, 999, 999);
    let mut p = normal(v);
    p.hold_offer_gold();
    let accept = Order::RespondToProposal {
        proposal: peace_from_enemy(0).id,
        accept: true,
        explanation: None,
    };
    let base = p.response_base_score(A, kind, &accept, &TreatyBudget::of(v), None, None);
    let agrees = |gold: i32| {
        let offer = PeaceProposal {
            kind,
            resources: goods.clone(),
            created_turn: v.turn - age,
            respond_by: v.turn + 2,
            ..peace_from_enemy(gold)
        };
        p.deal_response_score_with_veto(&offer, A, base)
            .is_some_and(|s| s >= 0)
    };
    let first = (-999..=999).find(|&gold| agrees(gold));
    if let Some(first) = first {
        let refused = (first..=999).find(|&gold| !agrees(gold));
        assert_eq!(refused, None, "{kind:?}: {first} is taken, so more is too");
    }
    (first, quote)
}

/// Things about us that `A` cannot see, one at a time.
fn hidden_from_the_asker(v: &PlayerView) -> Vec<(&'static str, PlayerView)> {
    let mut out = Vec::new();
    let corner = (0..v.height)
        .flat_map(|y| (0..v.width).map(move |x| Hex::from_offset(x, y)))
        .filter(|&h| v.index(h).is_some())
        .max_by_key(|h| {
            let others = v.units.iter().map(|u| u.pos);
            let near = others.chain(v.cities.iter().map(|c| c.pos));
            near.map(|p| p.distance(*h)).min()
        })
        .unwrap();
    if let Some(mut unit) = v.units.first().cloned() {
        (unit.id, unit.owner, unit.kind) = (UnitId(990), PlayerId(0), UnitKind::Spearman);
        unit.pos = corner;
        let mut far = v.clone();
        far.units.push(unit);
        out.push(("a soldier of ours far from everyone", far));
    }
    let mut land = v.clone();
    let i = v.index(corner).unwrap();
    land.tiles[i].explored = !land.tiles[i].explored;
    out.push(("what we have explored", land));
    if let Some(third) = v
        .standings
        .iter()
        .map(|s| s.team)
        .find(|t| ![US, A].contains(t))
    {
        let mut refused = v.clone();
        refused.diplomacy.replies.push(DiplomaticReply {
            proposal: PeaceProposal {
                kind: TreatyKind::Alliance,
                from: US,
                to: third,
                ..peace_from_enemy(0)
            },
            accepted: false,
            effective_turn: v.turn - 1,
        });
        out.push(("a refusal by a third empire", refused));
    }
    out
}

#[test]
fn replies_match_the_quote_and_do_not_move_with_what_the_asker_cannot_see() {
    let set_up = |v: &mut PlayerView| {
        v.economy.gold = 999;
        v.economy.gold_per_turn.total = 60;
    };
    let mut cases: Vec<(&str, TreatyKind, PlayerView)> = Vec::new();
    for (name, ours, declarer, age) in [
        ("they beat us", 40, A, 20),
        ("our army is larger", 101, A, 20),
        ("as strong as they are", 100, A, 20),
        ("our own fresh War", 40, US, 3),
        ("our own older War", 86, US, 5),
    ] {
        cases.push((name, TreatyKind::Peace, pressed(ours, declarer, age)));
    }
    let mut falling = pressed(200, US, 1);
    damage(&mut falling, 50);
    cases.push(("a falling city", TreatyKind::Peace, falling));
    cases.push(("two fronts, stronger", TreatyKind::Peace, two_fronts(101)));
    cases.push(("two fronts, equal", TreatyKind::Peace, two_fronts(100)));
    let (peace, _) = buyer();
    for kind in [
        TreatyKind::Alliance,
        TreatyKind::Trade,
        TreatyKind::OpenBorders,
    ] {
        cases.push(("at Peace", kind, peace.clone()));
        let mut hold = peace.clone();
        holding(&mut hold, B);
        cases.push(("during a victory hold", kind, hold));
    }
    let mut strong = passage(Some(5));
    strong.diplomacy.open_borders.clear();
    set(&mut strong, A, 200, 100);
    cases.push(("a stronger neighbour", TreatyKind::OpenBorders, strong));

    for (name, kind, mut v) in cases {
        set_up(&mut v);
        let (old, quote) = prices(&v, kind, 2);
        let (fresh, _) = prices(&v, kind, 0);
        let quoted = match quote {
            DealSuggestion::Accepted { gold, .. } => Some(gold),
            _ => None,
        };
        assert_eq!(old, quoted, "{name}, {kind:?}: the reply and the quote");
        // Peace gives a fresh offer a little grace, so a quote is always honoured.
        assert!(
            quoted.is_none_or(|q| fresh.is_some_and(|f| f <= q)),
            "{name}, {kind:?}: {fresh:?} {quoted:?}"
        );
        for (what, hidden) in hidden_from_the_asker(&v) {
            assert_eq!(
                (prices(&hidden, kind, 2), prices(&hidden, kind, 0).0),
                ((old, quote.clone()), fresh),
                "{name}, {kind:?}: {what}"
            );
        }
    }
}

/// One Spearman of ours guards the city from `hexes` away, out of sight of everyone else.
fn guarded(v: &PlayerView, hexes: i32) -> PlayerView {
    let mut v = v.clone();
    let home = Hex::from_offset(4, 6);
    let theirs: Vec<Hex> = v
        .units
        .iter()
        .filter(|u| u.owner != PlayerId(0))
        .map(|u| u.pos)
        .collect();
    let pos = home
        .within_iter(hexes)
        .find(|h| {
            h.distance(home) == hexes
                && v.tile(*h).is_some()
                && theirs.iter().all(|t| t.distance(*h) > 3)
        })
        .unwrap();
    let mut unit = v.units.first().cloned().unwrap();
    (unit.id, unit.owner, unit.kind) = (UnitId(991), PlayerId(0), UnitKind::Spearman);
    (unit.pos, unit.military) = (pos, true);
    v.units.push(unit);
    v
}

#[test]
fn a_price_for_peace_does_not_tell_where_our_defenders_stand() {
    let mut on_target = two_fronts(101);
    on_target.diplomacy.pact = Some(legatum_core::diplomacy::pact::PactView {
        betrayal_through: None,
        target: A,
        members: Vec::new(),
        launched: None,
        strength: 0,
        target_strength: 100,
        launch_percent: 100,
        conquest: None,
        neighbour: false,
        join_blocked: None,
        parts: Vec::new(),
    });
    for (name, mut v) in [
        ("two fronts, stronger", two_fronts(101)),
        ("two fronts, equal", two_fronts(100)),
        ("one front, stronger", pressed(101, A, 20)),
        ("the coalition's target", on_target),
    ] {
        v.economy.gold = 999;
        v.economy.gold_per_turn.total = 60;
        damage(&mut v, 50);
        let (near, far) = (guarded(&v, 2), guarded(&v, 3));
        // Our own judgement does turn on the defender: it saves the city only from close by.
        assert!(!normal(&near).city_falling_to(A), "{name}");
        assert!(normal(&far).city_falling_to(A), "{name}");
        for age in [0, 2] {
            let (reply, quote) = prices(&near, TreatyKind::Peace, age);
            assert_eq!(
                (reply, quote),
                prices(&far, TreatyKind::Peace, age),
                "{name}, {age}"
            );
            assert!(reply.is_some_and(|gold| gold < 0), "{name}: {reply:?}");
        }
        // With no soldier of theirs in sight of the city, the larger army pays nothing.
        enemy_at(&mut v, 3);
        assert_eq!(
            prices(&v, TreatyKind::Peace, 2).0.is_some_and(|g| g < 0),
            name == "two fronts, equal",
            "{name}"
        );
    }
}
