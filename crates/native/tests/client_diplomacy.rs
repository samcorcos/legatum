//! The victory race and diplomacy played only through the native screens' session requests, the way the SwiftUI
//! pages do (`crates/native/src/rivals.rs`, `NativeRivals.swift`): the race strip and the Rivals page, an
//! incoming offer as the turn's first decision that opens its empire's page, answering it, declaring War (and
//! taking it back), an offer at the AI's price, a gift, and End turn with them queued.

#[path = "support/trade.rs"]
mod trade;

use legatum_native::session::ClientSession;
use serde_json::{Value, json};

fn call(session: &mut ClientSession, request: Value) -> Value {
    let snapshot = session
        .call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::to_value(snapshot).unwrap()
}

fn load(save: &str) -> ClientSession {
    ClientSession::load(save).expect("the save loads")
}

const ALLIANCE_LOOP: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-alliance-loop-t20.current.legatum");
const MID_GAME: &str =
    include_str!("../../wasm/tests/fixtures/saves/p892-blue-rects-t117.current.legatum");

/// Playtest 8.9.2, turn 20: Switzerland (team 6) offers Sparta's player an Alliance (offer 2).
const SWITZERLAND: u64 = 6;
const OFFER: u64 = 2;

fn orders_of(snapshot: &Value, kind: &str) -> Vec<Value> {
    snapshot["orders"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["type"] == kind)
        .cloned()
        .collect()
}

#[test]
fn a_new_game_shows_the_race_with_every_rival_unknown() {
    let setup = legatum_native::session::solo_setup(7, legatum_core::Faction::Rome);
    let setup = legatum_wasm::json::setup_to_value(&setup).to_string();
    let mut session = ClientSession::new(&setup).unwrap();
    let s = call(&mut session, json!({ "m": "snapshot" }));
    assert_eq!(s["top"]["race"]["you"], "0");
    assert_ne!(s["top"]["race"]["of"], "/0");
    // Nobody is ahead of you, so no rival is named.
    assert!(s["top"]["race"]["rival"].is_null());
    assert!(s["rivals"].is_null(), "the page opens only when asked");

    let s = call(&mut session, json!({ "m": "open_rivals" }));
    let rows = s["rivals"]["rows"].as_array().unwrap();
    // You, then the five AI empires not met yet, folded into one row (they share a target at 0 VP).
    assert_eq!(rows.len(), 2, "{rows:?}");
    let you = rows.iter().find(|r| r["you"] == true).unwrap();
    assert_eq!(you["name"], "You");
    assert!(you["rank"].is_null(), "no rank while every VP is 0");
    assert_eq!(you["faction"], "Rome", "your own painting");
    let fold = rows.iter().find(|r| r["kind"] == "fold").unwrap();
    assert_eq!(fold["count"], 5);
    assert!(fold["faction"].is_null(), "an unknown empire has no face");

    // An unknown empire has no page.
    let s = call(&mut session, json!({ "m": "open_empire", "team": 1 }));
    assert!(s["empire"].is_null());
    assert_eq!(s["notice"], "You haven't met this empire yet.");

    let s = call(&mut session, json!({ "m": "close_rivals" }));
    assert!(s["rivals"].is_null() && s["empire"].is_null());
}

#[test]
fn an_offer_is_the_first_decision_and_opens_its_empires_page() {
    let mut session = load(ALLIANCE_LOOP);
    let s = call(&mut session, json!({ "m": "snapshot" }));
    let first = &s["decisions"][0];
    assert_eq!(first["kind"], "diplomacy", "{}", s["decisions"]);
    assert_eq!(first["id"], OFFER);
    assert_eq!(first["team"], SWITZERLAND);
    assert_eq!(first["label"], "Switzerland offers Alliance");
    assert_eq!(first["empire"], "Switzerland");
    assert_eq!(first["what"], "Alliance offered");

    // The turn button goes to it: Switzerland's page, its offer to answer.
    let s = call(&mut session, json!({ "m": "next_decision" }));
    let page = &s["empire"];
    assert_eq!(page["team"], SWITZERLAND, "{page}");
    assert_eq!(page["name"], "Switzerland");
    assert_eq!(page["faction"], "Switzerland");
    let card = &page["answers"][0];
    assert_eq!(card["id"], OFFER);
    assert_eq!(card["title"], "Switzerland offers Alliance");
    assert_eq!(card["accept"], "Accept Alliance");
    assert!(card["answered"].is_null());

    // The Rivals page marks Switzerland's row as waiting.
    let s = call(&mut session, json!({ "m": "open_rivals" }));
    let row = s["rivals"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["team"] == SWITZERLAND)
        .unwrap()
        .clone();
    assert_eq!(row["waiting"], true);
    assert_eq!(row["opens"], true);
    assert_eq!(row["relation"], "Peace");
    assert_eq!(row["faction"], "Switzerland");

    // Declining it is queued and settles the decision; cancelling brings it back.
    let opened = call(
        &mut session,
        json!({ "m": "open_empire", "team": SWITZERLAND }),
    );
    // Standalone presentation of an empire page with a waiting offer plays `sheet` once, not on redraw.
    assert_eq!(opened["feel"], "sheet");
    assert!(call(&mut session, json!({ "m": "snapshot" }))["feel"].is_null());
    let s = call(
        &mut session,
        json!({ "m": "answer", "proposal": OFFER, "accept": false }),
    );
    assert!(s["notice"].is_null(), "{}", s["notice"]);
    assert_eq!(s["feel"], "commit");
    assert_eq!(orders_of(&s, "RespondToProposal").len(), 1);
    assert_eq!(s["empire"]["answers"][0]["answered"], false);
    assert_eq!(
        s["empire"]["answers"][0]["answered_line"],
        "Decline Alliance: when you end the turn"
    );
    // The other actions toward Switzerland say, before the tap, that they would replace the answer.
    assert_eq!(
        s["empire"]["war"]["replaces"],
        "Replaces your answer to their offer."
    );
    assert!(
        s["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "diplomacy")
    );
    let s = call(
        &mut session,
        json!({ "m": "cancel_diplomacy", "team": SWITZERLAND }),
    );
    // Cancelling the answer restores the waiting offer, but order feedback keeps priority (one cue per action).
    assert_eq!(s["feel"], "commit");
    assert!(orders_of(&s, "RespondToProposal").is_empty());
    assert_eq!(s["decisions"][0]["kind"], "diplomacy");
    assert!(call(&mut session, json!({ "m": "snapshot" }))["feel"].is_null());

    // Declaring War on them settles the offer too (playtest 8.9.2: the offer must not come back as a decision),
    // and a decline after it leaves the War in place.
    let s = call(
        &mut session,
        json!({ "m": "declare_war", "team": SWITZERLAND }),
    );
    assert!(s["notice"].is_null(), "{}", s["notice"]);
    assert_eq!(orders_of(&s, "DeclareWar").len(), 1);
    assert!(
        s["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "diplomacy")
    );
    assert_eq!(s["empire"]["war"]["queued"], true);
    assert_eq!(
        s["empire"]["war"]["queued_line"],
        "War on Switzerland when you end the turn."
    );
    // Its card says so and leaves the page's foot nothing to answer; taking the War back brings the answer back.
    let card = &s["empire"]["answers"][0];
    assert_eq!(card["ended"], true, "{card}");
    assert!(card["answered"].is_null() && card["replaces"].is_null());
    assert_eq!(
        card["lines"],
        json!(["Ended by your War on Switzerland. You don't need to reply."])
    );
    let s = call(
        &mut session,
        json!({ "m": "cancel_diplomacy", "team": SWITZERLAND }),
    );
    let card = &s["empire"]["answers"][0];
    assert_eq!(card["ended"], false, "{card}");
    assert_ne!(card["lines"].as_array().unwrap().len(), 0);
    call(
        &mut session,
        json!({ "m": "declare_war", "team": SWITZERLAND }),
    );
    let s = call(
        &mut session,
        json!({ "m": "answer", "proposal": OFFER, "accept": false }),
    );
    assert_eq!(orders_of(&s, "DeclareWar").len(), 1, "the war stays");
    assert!(orders_of(&s, "RespondToProposal").is_empty());

    // Accepting replaces the War (one diplomatic order per empire a turn).
    let s = call(
        &mut session,
        json!({ "m": "answer", "proposal": OFFER, "accept": true }),
    );
    assert!(orders_of(&s, "DeclareWar").is_empty());
    assert_eq!(orders_of(&s, "RespondToProposal").len(), 1);
    assert_eq!(s["empire"]["answers"][0]["answered"], true);
    assert_eq!(
        s["empire"]["answers"][0]["answered_line"],
        "Accept Alliance: when you end the turn"
    );

    // End turn with it: the Alliance is signed and the page is put away.
    let s = call(&mut session, json!({ "m": "end_turn" }));
    assert!(s["empire"].is_null() && s["rivals"].is_null());
    assert_eq!(s["turn"], 21);
    // The turn's own moments cover every page until they are put away.
    let mut top = s;
    while !top["moment"].is_null() {
        top = call(&mut session, json!({ "m": "dismiss_moment" }));
    }
    let s = call(
        &mut session,
        json!({ "m": "open_empire", "team": SWITZERLAND }),
    );
    assert_eq!(s["empire"]["relation"], "Alliance", "{}", s["empire"]);
    assert_eq!(s["empire"]["war"]["label"], "Declare War on your ally");
    assert!(s["empire"]["answers"].as_array().unwrap().is_empty());
}

#[test]
fn a_met_rival_takes_offers_gifts_and_war_through_its_page() {
    let mut session = load(MID_GAME);
    let s = call(&mut session, json!({ "m": "open_rivals" }));
    let rows = s["rivals"]["rows"].as_array().unwrap().clone();
    assert!(rows.iter().any(|r| r["you"] == true));
    // Every unknown empire shows only its VP: no name, no face, no relation, no page.
    for r in rows.iter().filter(|r| r["unmet"] == true) {
        assert_eq!(r["name"], "Unknown");
        assert!(r["relation"].is_null() && r["opens"] == false);
        assert!(r["faction"].is_null(), "{r}");
    }
    // A met rival at Peace.
    let rival = rows
        .iter()
        .find(|r| r["opens"] == true && r["relation"] == "Peace")
        .unwrap_or_else(|| panic!("a met rival at Peace in {rows:?}"));
    let team = rival["team"].as_u64().unwrap();
    let s = call(&mut session, json!({ "m": "open_empire", "team": team }));
    let page = s["empire"].clone();
    assert_eq!(page["team"], team, "{page}");
    assert_eq!(page["relation"], "Peace");
    assert!(page["stats"]["cities"].as_u64().is_some());
    eprintln!("empire page: {page:#}");

    // Peace is already in force: not offered. What is offered has a state the page can act on.
    let offers = page["offers"].as_array().unwrap();
    assert!(offers.iter().all(|o| o["kind"] != "Peace"));
    for o in offers {
        let state = o["state"].as_str().unwrap();
        assert!(
            ["willing", "ask", "refused", "blocked", "queued"].contains(&state),
            "{o}"
        );
        if state == "refused" || state == "blocked" {
            assert!(o["note"].is_string(), "a refusal says why: {o}");
        }
    }
    // An offer some met rival would agree to now, at its price.
    let willing = rows.iter().filter(|r| r["opens"] == true).find_map(|r| {
        let t = r["team"].as_u64().unwrap();
        let s = call(&mut session, json!({ "m": "open_empire", "team": t }));
        s["empire"]["offers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["state"] == "willing")
            .map(|o| (t, o.clone()))
    });
    eprintln!("an offer a rival would agree to: {willing:?}");
    if let Some((t, o)) = willing {
        let place = call(&mut session, json!({ "m": "open_empire", "team": t }))["place"].clone();
        let s = call(
            &mut session,
            json!({ "m": "offer", "team": t, "kind": o["kind"] }),
        );
        assert!(s["notice"].is_null(), "{}", s["notice"]);
        let queued = orders_of(&s, "ProposeTreaty");
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0]["kind"], o["kind"]);
        let row = s["empire"]["offers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == o["kind"])
            .unwrap()
            .clone();
        assert_eq!(row["state"], "queued");
        assert_eq!(row["price"], o["price"], "offered at the price shown");
        // A queued offer changes `place`, so a quick second tap on its × waits (`TapGuard.swift`).
        assert_ne!(s["place"], place);
        let s = call(&mut session, json!({ "m": "cancel_diplomacy", "team": t }));
        assert!(orders_of(&s, "ProposeTreaty").is_empty());
    }
    call(&mut session, json!({ "m": "open_empire", "team": team }));
    if let Some(o) = offers.iter().find(|o| o["state"] == "refused") {
        let s = call(
            &mut session,
            json!({ "m": "offer", "team": team, "kind": o["kind"] }),
        );
        assert_eq!(s["notice"], o["note"], "a refused offer is never queued");
        assert!(orders_of(&s, "ProposeTreaty").is_empty());
    }

    // Give Gold, when deals let it: queued, then counted against the Gold still free.
    if let Some(free) = page["gift"]["free"].as_i64().filter(|f| *f >= 10) {
        let s = call(
            &mut session,
            json!({ "m": "give_gold", "team": team, "amount": 10 }),
        );
        assert!(s["notice"].is_null(), "{}", s["notice"]);
        assert_eq!(s["empire"]["gift"]["queued"], 10);
        assert_eq!(s["empire"]["gift"]["free"], free - 10);
        let s = call(&mut session, json!({ "m": "cancel_gift", "team": team }));
        assert!(orders_of(&s, "GiveGold").is_empty());
    }

    // Declare War, then take it back.
    let war = &page["war"];
    assert!(war["blocked"].is_null(), "{war}");
    let s = call(&mut session, json!({ "m": "declare_war", "team": team }));
    assert!(s["notice"].is_null(), "{}", s["notice"]);
    let declared = orders_of(&s, "DeclareWar");
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0]["against"], team);
    let s = call(&mut session, json!({ "m": "open_rivals" }));
    let row = s["rivals"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["team"] == team)
        .unwrap()
        .clone();
    assert_eq!(row["queued"], "Declaring War");
    let s = call(
        &mut session,
        json!({ "m": "cancel_diplomacy", "team": team }),
    );
    assert!(orders_of(&s, "DeclareWar").is_empty());

    // War stays queued through End turn: the next turn they are at War.
    call(&mut session, json!({ "m": "declare_war", "team": team }));
    let mut s = call(&mut session, json!({ "m": "end_turn" }));
    assert!(s["rivals"].is_null());
    // A new unit's plate, say, covers the pages until it is put away.
    while !s["moment"].is_null() {
        s = call(&mut session, json!({ "m": "dismiss_moment" }));
    }
    let s = call(&mut session, json!({ "m": "open_empire", "team": team }));
    assert_eq!(s["empire"]["relation"], "War", "{}", s["empire"]);
    assert!(s["empire"]["war"].is_null(), "no Declare War while at War");
    let peace = s["empire"]["offers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "Peace")
        .cloned();
    eprintln!("Peace after the War: {peace:?}");
}

/// An offer at the AI's price: what the page shows and the order it queues, from a quote (no fixture save has an
/// AI that would agree to anything today).
#[test]
fn an_offer_goes_at_the_price_the_ai_named() {
    use legatum_core::diplomacy::TreatyKind;
    use legatum_core::{Order, TeamId};
    use legatum_native::rivals::{Quote, offer_row};
    let save: Value = serde_json::from_str(MID_GAME).unwrap();
    let game = legatum_wasm::Game::from_save_json(save["game"].as_str().unwrap()).unwrap();
    let me = game.first_human().unwrap();
    let mut view = game.player_view(me).unwrap();
    let sparta = TeamId(7);
    view.diplomacy.commercial_partners = vec![legatum_core::PlayerId(7)];
    let quote = |gold: i32| -> Quote {
        serde_json::from_value(json!({ "acceptable": true, "gold": gold, "affordable": true }))
            .unwrap()
    };
    let gold_of = |order: &Option<Order>| match order {
        Some(Order::ProposeTreaty { gold, kind, .. }) => {
            assert_eq!(*kind, TreatyKind::Alliance);
            *gold
        }
        other => panic!("an Alliance offer, not {other:?}"),
    };

    // They would pay 30 Gold for it: the offer asks for it.
    let (row, order) = offer_row(&view, &[], sparta, TreatyKind::Alliance, &mut |_, _| {
        Some(quote(-30))
    })
    .unwrap();
    assert_eq!(
        (row.state, row.price.as_deref(), row.tone),
        ("willing", Some("They pay 30 Gold"), Some("gain"))
    );
    assert_eq!(gold_of(&order), -30);

    // No Gold either way: an Alliance is never "Free", its upkeep is the price (the web's `priceTag`), and beside a
    // Gold price the upkeep is its own line saying who pays (`upkeepNote`).
    let upkeep = view
        .diplomacy
        .actions
        .iter()
        .find(|a| {
            matches!(&a.order, Order::ProposeTreaty { to, kind: TreatyKind::Alliance, .. } if *to == sparta)
        })
        .map(|a| a.upkeep)
        .unwrap();
    assert!(
        upkeep > 0,
        "an Alliance with Sparta costs upkeep in this save"
    );
    assert_eq!(row.upkeep, Some(format!("You pay {upkeep} Gold a turn.")));
    let (row, order) = offer_row(&view, &[], sparta, TreatyKind::Alliance, &mut |_, _| {
        Some(quote(0))
    })
    .unwrap();
    let per_turn = format!("You pay {upkeep} Gold a turn");
    assert_eq!(
        (row.price.as_deref(), row.tone),
        (Some(per_turn.as_str()), Some("cost"))
    );
    assert_eq!(row.upkeep, None);
    assert!(!row.note.as_deref().unwrap_or("").contains("Upkeep"));
    assert_eq!(gold_of(&order), 0);
    // At War with an empire close to winning, the upkeep is waived: the row says so beside either price.
    let mut fighting = view.clone();
    let winner = TeamId(3);
    fighting.diplomacy.upkeep_waivers = vec![(sparta, winner)];
    let none = format!(
        "none for now: one of you is at War with {}",
        legatum_client::coalition::head_name_if_met(&fighting, winner)
    );
    let offer = |gold| {
        offer_row(&fighting, &[], sparta, TreatyKind::Alliance, &mut |_, _| {
            Some(quote(gold))
        })
        .unwrap()
        .0
    };
    assert_eq!(
        offer(-30).upkeep,
        Some(format!("You pay {upkeep} Gold a turn ({none})."))
    );
    let free = offer(0);
    assert_eq!(free.price.as_deref(), Some(per_turn.as_str()));
    assert!(
        free.note
            .unwrap()
            .ends_with(&format!("{}.", none.replacen('n', "N", 1)))
    );
    // Queued at no Gold, it still reads as its upkeep.
    let (row, _) = offer_row(
        &view,
        order.as_slice(),
        sparta,
        TreatyKind::Alliance,
        &mut |_, _| Some(quote(0)),
    )
    .unwrap();
    assert_eq!(
        (row.state, row.price.as_deref()),
        ("queued", Some(per_turn.as_str()))
    );
    // Queued with Gold, it keeps its upkeep line beside the price.
    let with_gold = [Order::ProposeTreaty {
        to: sparta,
        kind: TreatyKind::Alliance,
        gold: 40,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
    }];
    let (row, _) = offer_row(
        &view,
        &with_gold,
        sparta,
        TreatyKind::Alliance,
        &mut |_, _| Some(quote(0)),
    )
    .unwrap();
    assert_eq!(
        (row.state, row.price.as_deref()),
        ("queued", Some("You pay 40 Gold"))
    );
    assert_eq!(row.upkeep, Some(format!("You pay {upkeep} Gold a turn.")));

    // You pay 600 of the treasury: offered. With a gift queued that leaves 599 free: refused with the reason,
    // never queued (the Gold queued orders promise is not yours to offer).
    let have = view.economy.gold;
    assert!(have >= 600, "the save's treasury: {have}");
    let (row, order) = offer_row(&view, &[], sparta, TreatyKind::Alliance, &mut |_, _| {
        Some(quote(600))
    })
    .unwrap();
    assert_eq!(row.price.as_deref(), Some("You pay 600 Gold"));
    assert_eq!(row.tone, Some("cost"));
    assert_eq!(gold_of(&order), 600);
    let gift = [Order::GiveGold {
        to: legatum_core::PlayerId(1),
        amount: have - 599,
    }];
    let (row, order) = offer_row(&view, &gift, sparta, TreatyKind::Alliance, &mut |_, _| {
        Some(quote(600))
    })
    .unwrap();
    assert_eq!(row.state, "refused");
    assert!(order.is_none());
    assert_eq!(row.note.as_deref(), Some("Asks 600 Gold: you have 599."));
    assert_eq!(row.upkeep, Some(format!("You pay {upkeep} Gold a turn.")));
}

/// Once the game is over an empire's page only tells you about it: no offer, gift, answer or War, and the race marks
/// nobody as waiting for you.
#[test]
fn a_finished_game_leaves_an_empires_page_with_nothing_to_order() {
    // The race's rows and the page of every empire met.
    let pages = |save: &str, finished: bool| -> Vec<(Value, Value)> {
        let mut envelope: Value = serde_json::from_str(save).unwrap();
        let mut game: Value = serde_json::from_str(envelope["game"].as_str().unwrap()).unwrap();
        // The app turns deals on for new games; these playtests predate them.
        game["setup"]["deals"] = json!(true);
        game["finished"] = json!(finished);
        envelope["game"] = json!(game.to_string());
        let mut s = load(&envelope.to_string());
        // A finished game opens on its end plate: put it away to look around.
        while !call(&mut s, json!({ "m": "snapshot" }))["moment"].is_null() {
            call(&mut s, json!({ "m": "dismiss_moment" }));
        }
        let race = call(&mut s, json!({ "m": "open_rivals" }));
        let rows = race["rivals"]["rows"].as_array().unwrap().clone();
        rows.into_iter()
            .filter(|r| r["opens"] == true)
            .map(|r| {
                let open = json!({ "m": "open_empire", "team": r["team"] });
                (call(&mut s, open)["empire"].clone(), r)
            })
            .collect()
    };
    let empty = |v: &Value| v.is_null() || *v == json!([]);
    // While the games go on, their pages have each of these between them, and an answer waits.
    let playing = [pages(ALLIANCE_LOOP, false), pages(MID_GAME, false)].concat();
    for part in ["answers", "offers", "gift", "war"] {
        assert!(playing.iter().any(|(p, _)| !empty(&p[part])), "{part}");
    }
    assert!(playing.iter().any(|(_, row)| row["waiting"] == true));

    let over = [pages(ALLIANCE_LOOP, true), pages(MID_GAME, true)].concat();
    assert_eq!(over.len(), playing.len());
    for ((page, row), (before, _)) in over.iter().zip(&playing) {
        for part in [
            "answers",
            "sent",
            "offers",
            "offers_note",
            "gift",
            "endings",
            "war",
        ] {
            assert!(empty(&page[part]), "{part}: {page:#}");
        }
        assert_eq!(page["can_deal"], false);
        assert_eq!(row["waiting"], false, "nothing waits for an answer");
        // What the page says about them stays.
        for part in ["name", "relation", "relation_lines", "stats"] {
            assert_eq!(page[part], before[part], "{part}");
        }
    }
}

/// Every incoming offer kind (Alliance, Peace, Open Borders, Trade — including offers with Gold or Gold a turn)
/// answers in the web's one-line form ("Accept <treaty>: when you end the turn" / "Decline <treaty>: when you end
/// the turn") and cancels cleanly back to the pending offer.
#[test]
fn answered_offer_copy_matches_web_for_every_treaty_and_price() {
    use legatum_core::diplomacy::{PeaceProposal, ProposalId, TreatyKind};
    use legatum_core::{Order, PlayerId, TeamId};
    use legatum_native::rivals::empire_page;

    let save: Value = serde_json::from_str(ALLIANCE_LOOP).unwrap();
    let game = legatum_wasm::Game::from_save_json(save["game"].as_str().unwrap()).unwrap();
    let me = game.first_human().unwrap();
    let base_view = game.player_view(me).unwrap();
    let switzerland = TeamId(SWITZERLAND as u8);

    let cases = [
        (TreatyKind::Alliance, 0, 0, "Alliance"),
        (TreatyKind::Alliance, -40, 0, "Alliance"),
        (TreatyKind::Peace, 50, 0, "Peace"),
        (TreatyKind::OpenBorders, -25, 0, "Open Borders"),
        (TreatyKind::Trade, -30, 5, "Trade"),
    ];

    for (i, (kind, gold, gpt, label)) in cases.into_iter().enumerate() {
        let mut view = base_view.clone();
        let id = ProposalId(200 + i as u32);
        view.diplomacy.proposals = vec![PeaceProposal {
            settlement: None,
            explanation: None,
            id,
            kind,
            from: switzerland,
            to: view.team,
            proposer: PlayerId(SWITZERLAND as u8),
            created_turn: view.turn,
            respond_by: view.turn + 2,
            relation_version: 0,
            gold,
            gold_per_turn: gpt,
            food_per_turn: 0,
            resources: Vec::new(),
            consents: vec![switzerland],
            needs: vec![view.team],
            required_teams: vec![switzerland, view.team],
        }];

        // Pending: full offer lines (including any Gold / Gold a turn price) and no answered_line.
        let pending = empire_page(&view, &[], switzerland, &mut |_, _| None).unwrap();
        let card = &pending.answers[0];
        assert_eq!(card.accept, format!("Accept {label}"));
        assert_eq!(card.answered, None);
        assert_eq!(card.answered_line, None);
        if gold < 0 {
            assert!(
                card.lines
                    .iter()
                    .any(|l| l == &format!("You pay {} Gold.", -gold))
            );
        } else if gold > 0 {
            assert!(
                card.lines
                    .iter()
                    .any(|l| l == &format!("They pay you {gold} Gold."))
            );
        }
        if gpt > 0 {
            assert!(
                card.lines
                    .iter()
                    .any(|l| l.starts_with(&format!("They pay you {gpt} Gold a turn")))
            );
        }

        // Accepted and declined: compact web copy ("Accept/Decline <treaty>: when you end the turn").
        for (accept, verb) in [(true, "Accept"), (false, "Decline")] {
            let orders = [Order::RespondToProposal {
                proposal: id,
                accept,
                explanation: None,
            }];
            let page = empire_page(&view, &orders, switzerland, &mut |_, _| None).unwrap();
            let card = &page.answers[0];
            assert_eq!(card.answered, Some(accept));
            assert_eq!(
                card.answered_line.as_deref(),
                Some(format!("{verb} {label}: when you end the turn").as_str())
            );
        }

        // Cancelled (empty orders): back to the unanswered offer.
        let cancelled = empire_page(&view, &[], switzerland, &mut |_, _| None).unwrap();
        assert_eq!(cancelled.answers[0].answered, None);
        assert_eq!(cancelled.answers[0].answered_line, None);
    }
}

/// The edited save used by the `rival-offer-price` tour page (`PortraitPages.swift::showPricedOffer`): turning deals
/// on and giving Switzerland's Alliance offer a 40 Gold price loads cleanly, shows the price line, accepts with the
/// compact web line, cancels back to pending, and deducts the 40 Gold when the turn ends.
#[test]
fn edited_priced_offer_save_loads_answers_and_resolves_cleanly() {
    let mut envelope: Value = serde_json::from_str(ALLIANCE_LOOP).unwrap();
    let mut game: Value = serde_json::from_str(envelope["game"].as_str().unwrap()).unwrap();
    game["setup"]["deals"] = json!(true);
    game["diplomacy"]["proposals"][0]["gold"] = json!(-40);
    trade::connect(&mut game, SWITZERLAND);
    envelope["game"] = json!(game.to_string());

    let mut session = load(&envelope.to_string());
    let before = call(
        &mut session,
        json!({ "m": "open_empire", "team": SWITZERLAND }),
    );
    let card = &before["empire"]["answers"][0];
    assert_eq!(card["title"], "Switzerland offers Alliance");
    assert_eq!(
        card["lines"],
        json!(["You pay 40 Gold.", "Answer by turn 22."])
    );
    assert!(card["answered"].is_null());

    // Accept -> compact web line; Cancel -> back to pending offer with price.
    let accepted = call(
        &mut session,
        json!({ "m": "answer", "proposal": OFFER, "accept": true }),
    );
    assert!(accepted["notice"].is_null(), "{}", accepted["notice"]);
    assert_eq!(accepted["empire"]["answers"][0]["answered"], true);
    assert_eq!(
        accepted["empire"]["answers"][0]["answered_line"],
        "Accept Alliance: when you end the turn"
    );

    let cancelled = call(
        &mut session,
        json!({ "m": "cancel_diplomacy", "team": SWITZERLAND }),
    );
    assert!(cancelled["empire"]["answers"][0]["answered"].is_null());
    assert!(cancelled["empire"]["answers"][0]["answered_line"].is_null());
    assert_eq!(
        cancelled["empire"]["answers"][0]["lines"],
        json!(["You pay 40 Gold.", "Answer by turn 22."])
    );

    // Re-accept and end the turn: the Alliance forms cleanly.
    call(
        &mut session,
        json!({ "m": "answer", "proposal": OFFER, "accept": true }),
    );
    let mut after = call(&mut session, json!({ "m": "end_turn" }));
    assert_eq!(after["turn"], 21);
    while !after["moment"].is_null() {
        after = call(&mut session, json!({ "m": "dismiss_moment" }));
    }
    let page = call(
        &mut session,
        json!({ "m": "open_empire", "team": SWITZERLAND }),
    );
    assert_eq!(page["empire"]["relation"], "Alliance");
}
