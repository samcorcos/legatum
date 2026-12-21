//! The native advisor (`crate::advisor`): which decision it teaches, in what words, and which
//! control each step rings.

use super::{city, game, hex, unit, view_of};
use crate::advisor::{
    AdvisorInput, AdvisorMemory, AdvisorTarget, Control, PRACTICE_TURNS, PracticeKind, Screen,
    Suggestion, advisor_suggestion, practised,
};
use legatum_core::view::PlayerView;
use legatum_core::*;

/// Past the turn report and how-to-win lessons.
fn schooled() -> AdvisorMemory {
    AdvisorMemory {
        seen: vec!["report".into(), "howToWin".into()],
        ..Default::default()
    }
}

fn ask(
    view: &PlayerView,
    orders: &[Order],
    plan: Option<&[Order]>,
    screen: Screen,
    memory: &AdvisorMemory,
) -> Option<Suggestion> {
    advisor_suggestion(&AdvisorInput {
        view,
        orders,
        plan,
        screen,
        memory,
        skipped: &[],
    })
}

fn ring(s: &Suggestion, step: usize) -> Option<&AdvisorTarget> {
    s.steps[step].target.as_ref()
}

fn control_of(s: &Suggestion, step: usize) -> Option<Control> {
    match ring(s, step) {
        Some(AdvisorTarget::Control { name, .. }) => Some(*name),
        _ => None,
    }
}

fn spearman() -> ProductionItem {
    ProductionItem::Unit {
        unit: UnitKind::Spearman,
    }
}

#[test]
fn turn_one_teaches_the_capitals_build_through_the_turn_button() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    s.turn = 1;
    let view = view_of(s, 0);
    let plan = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let memory = AdvisorMemory::default();
    let card = ask(&view, &[], Some(&plan), Screen::default(), &memory).expect("a card");
    assert_eq!(card.id, format!("city:{}", c.0));
    assert_eq!(card.title, "Build Spearman in City 1");
    assert_eq!(card.current, 0);
    // The first decision: the turn button, bottom right, opens its picker.
    assert_eq!(card.steps[0].instruction, "Tap Choose production.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));
    assert_eq!(card.steps[1].instruction, "Tap Spearman.");
    assert_eq!(
        ring(&card, 1),
        Some(&AdvisorTarget::Control {
            name: Control::Build,
            value: serde_json::to_value(spearman()).ok(),
        })
    );
    // Turn 1, nothing in hand: how to look around.
    assert_eq!(
        card.detail.as_deref(),
        Some("Drag to move the map. Pinch to zoom.")
    );
    assert_eq!(card.why, "You have no military units guarding City 1.");

    // With its picker open, the step is the row.
    let open = Screen {
        production_picker: Some(c),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), open, &memory).unwrap();
    assert_eq!(card.current, 1);
    assert_eq!(card.detail, None);

    // While the plan is being worked out, the card still asks for a build.
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.title, "Choose a build in City 1");
    assert_eq!(
        card.steps[1].instruction,
        "Choose a unit or building to build."
    );
}

#[test]
fn a_city_after_the_first_decision_is_reached_through_its_page() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let plan = [
        Order::SetProduction {
            city: c,
            item: ProductionItem::Unit {
                unit: UnitKind::Settler,
            },
        },
        Order::SkipUnit { unit: u },
    ];
    // The unit comes first (turn 5): skip it for now.
    let card = advisor_suggestion(&AdvisorInput {
        view: &view,
        orders: &[],
        plan: Some(&plan),
        screen: Screen::default(),
        memory: &schooled(),
        skipped: &[format!("unit:{}", u.0)],
    })
    .unwrap();
    assert_eq!(card.title, "Build Settler in City 1");
    assert_eq!(
        card.why,
        "A Settler founds a new city, and more cities grow your empire."
    );
    assert_eq!(card.steps[0].instruction, "Tap City 1.");
    assert_eq!(
        ring(&card, 0),
        Some(&AdvisorTarget::Tile { hex: hex(3, 3) })
    );
    assert_eq!(card.steps[1].instruction, "Tap Choose production.");
    assert_eq!(control_of(&card, 1), Some(Control::ChangeProduction));

    // The city's page is the decision in hand, ahead of the unit.
    let page = Screen {
        city_page: Some(c),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), page, &schooled()).unwrap();
    assert_eq!(card.id, format!("city:{}", c.0));
    assert_eq!(card.current, 1);
}

#[test]
fn a_unit_is_moved_with_two_taps_then_its_button() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let view = view_of(s, 0);
    let to = hex(5, 6);
    let plan = [Order::MoveUnit { unit: u, to }];
    let card = ask(&view, &[], Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.id, format!("unit:{}", u.0));
    assert_eq!(card.title, "Move your Spearman");
    assert_eq!(card.why, "Keeps it near City 1.");
    assert_eq!(card.steps[0].instruction, "Tap your Spearman.");
    assert_eq!(card.steps[1].instruction, "Tap the ringed tile twice.");
    assert_eq!(ring(&card, 1), Some(&AdvisorTarget::Tile { hex: to }));

    let held = Screen {
        selected_unit: Some(u),
        ..Default::default()
    };
    assert_eq!(
        ask(&view, &[], Some(&plan), held, &schooled())
            .unwrap()
            .current,
        1
    );

    // Previewed: the strip's Move button, or the tile again.
    let previewed = Screen {
        selected_unit: Some(u),
        preview: Some((u, to)),
        ..Default::default()
    };
    let card = ask(&view, &[], Some(&plan), previewed, &schooled()).unwrap();
    assert_eq!(card.current, 2);
    assert_eq!(
        card.steps[2].instruction,
        "Tap Move, or tap the ringed tile again."
    );
    assert_eq!(control_of(&card, 2), Some(Control::Confirm));
}

#[test]
fn an_attack_names_its_target() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    unit(&mut s, 1, UnitKind::Archer, hex(5, 6));
    let view = view_of(s, 0);
    let plan = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    let card = ask(&view, &[], Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Attack with your Spearman");
    assert_eq!(card.why, "This attacks an enemy unit.");
    assert_eq!(card.steps[1].instruction, "Tap the Archer twice.");
}

#[test]
fn found_sleep_and_orders_native_screens_cannot_give() {
    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(8, 7));
    let view = view_of(s, 0);
    let found = [Order::FoundCity { unit: settler }];
    let card = ask(&view, &[], Some(&found), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Found a new city");
    assert_eq!(card.steps[1].instruction, "Tap Found city.");
    assert_eq!(control_of(&card, 1), Some(Control::Found));

    // No plan for a Settler: the city site step, with no ring.
    let card = ask(&view, &[], Some(&[]), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Move your Settler to a city site");
    assert_eq!(ring(&card, 1), None);

    let mut s = game(&[0, 1]);
    city(&mut s, 0, hex(3, 3));
    let w = unit(&mut s, 0, UnitKind::Spearman, hex(8, 7));
    let view = view_of(s, 0);
    let sleep = [Order::SleepUnit {
        unit: w,
        until_healed: false,
    }];
    let card = ask(&view, &[], Some(&sleep), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Put your Spearman to sleep");
    assert_eq!(
        card.why,
        "Sleeping keeps it in place: it defends better and heals."
    );
    assert_eq!(control_of(&card, 1), Some(Control::Sleep));

    // A Hard skip teaches waiting for reasons the card cannot show: the plain step instead.
    let skip = [Order::SkipUnit { unit: w }];
    let card = ask(&view, &[], Some(&skip), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.title, "Give your Spearman an order");
    assert_eq!(
        card.steps[1].instruction,
        "Tap Sleep, or move it, or tap Skip."
    );
}

#[test]
fn research_goes_through_the_turn_button_or_the_research_line() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [Order::SetProduction {
        city: c,
        item: spearman(),
    }];
    let plan = [Order::SetResearch { tech }];
    let card = ask(&view, &orders, Some(&plan), Screen::default(), &schooled()).unwrap();
    assert_eq!(card.id, "research");
    assert_eq!(card.title, format!("Research {}", data::tech_name(tech)));
    assert_eq!(card.steps[0].instruction, "Tap Choose research.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));
    assert_eq!(control_of(&card, 1), Some(Control::Tech));
    let open = Screen {
        research_picker: true,
        ..Default::default()
    };
    assert_eq!(
        ask(&view, &orders, Some(&plan), open, &schooled())
            .unwrap()
            .current,
        1
    );

    // Behind another decision, the research line at the top opens it.
    let card = ask(&view, &[], Some(&plan), open, &schooled()).unwrap();
    assert_eq!(card.id, "research", "the open picker is in hand");
    assert_eq!(
        card.steps[0].instruction,
        "Tap the research line at the top."
    );
    assert_eq!(control_of(&card, 0), Some(Control::Research));
}

#[test]
fn lessons_come_first_and_end_turn_last() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    s.turn = 3;
    let view = view_of(s, 0);
    let mut memory = AdvisorMemory::default();
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "report");
    assert!(card.acknowledge);
    assert_eq!(control_of(&card, 0), Some(Control::Menu));
    // The report open: it teaches itself.
    let reading = Screen {
        report_open: true,
        ..Default::default()
    };
    assert_eq!(ask(&view, &[], None, reading, &memory), None);
    // So do the race and rival pages: none of its steps can be done there.
    let race = Screen {
        rivals_open: true,
        ..Default::default()
    };
    assert_eq!(ask(&view, &[], None, race, &memory), None);

    memory.mark_seen("report");
    let card = ask(&view, &[], None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "howToWin");
    assert!(card.why.starts_with("Get "), "{}", card.why);
    assert!(
        card.why.contains("and keep them for 10 turns"),
        "{}",
        card.why
    );

    memory.mark_seen("howToWin");
    let tech = view.research.available[0].tech;
    let done = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let card = ask(&view, &done, None, Screen::default(), &memory).unwrap();
    assert_eq!(card.id, "endTurn");
    assert_eq!(card.steps[0].instruction, "Tap End turn.");
    assert_eq!(control_of(&card, 0), Some(Control::Turn));

    // Turned off: nothing.
    memory.enabled = false;
    assert_eq!(ask(&view, &done, None, Screen::default(), &memory), None);
}

#[test]
fn routines_stop_after_three_turns_of_practice() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let u = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let plan = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    let mut memory = schooled();
    let moved = [Order::MoveUnit {
        unit: u,
        to: hex(5, 6),
    }];
    for turn in 0..PRACTICE_TURNS {
        assert_eq!(
            ask(&view, &orders, Some(&plan), Screen::default(), &memory)
                .unwrap()
                .id,
            format!("unit:{}", u.0),
            "turn {turn}"
        );
        // Two moves in one turn count once.
        let mut kinds = practised(&view, &moved);
        kinds.extend(practised(&view, &moved));
        memory.practise(&kinds);
    }
    assert_eq!(
        memory.practice.get(&PracticeKind::Move),
        Some(&PRACTICE_TURNS)
    );
    assert_eq!(
        memory.practice.get(&PracticeKind::EndTurn),
        Some(&PRACTICE_TURNS)
    );
    // The move is known, and so is End turn: quiet.
    assert_eq!(
        ask(&view, &orders, Some(&plan), Screen::default(), &memory),
        None
    );
    // Founding is advice, never a routine.
    let settler_plan = [Order::FoundCity { unit: u }];
    assert!(
        ask(
            &view,
            &orders,
            Some(&settler_plan),
            Screen::default(),
            &memory
        )
        .is_some()
    );
}

#[test]
fn memory_reads_old_and_partial_json() {
    let memory: AdvisorMemory = serde_json::from_str(r#"{"seen":["report"]}"#).unwrap();
    assert!(memory.enabled);
    assert!(memory.seen("report"));
    let memory: AdvisorMemory =
        serde_json::from_str(r#"{"enabled":false,"practice":{"move":2,"endTurn":3}}"#).unwrap();
    assert!(!memory.enabled);
    assert!(memory.learned(Some(PracticeKind::EndTurn)));
    assert!(!memory.learned(Some(PracticeKind::Move)));
}

#[test]
fn a_city_with_a_unit_in_it_counts_the_taps() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let guard = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let other = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let plan = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SkipUnit { unit: guard },
        Order::SkipUnit { unit: other },
    ];
    // Moves are practised, so the waiting unit elsewhere goes quiet and the city (not the
    // turn's first decision) is reached through the map.
    let mut memory = schooled();
    memory.practice.insert(PracticeKind::Move, PRACTICE_TURNS);
    let orders = [Order::SkipUnit { unit: guard }];
    let tap_city = |screen: Screen| {
        let card = ask(&view, &orders, Some(&plan), screen, &memory).expect("a card");
        assert_eq!(card.id, format!("city:{}", c.0));
        card.steps[card.current].instruction.clone()
    };
    // From nothing: the first tap selects the garrison, the second the city.
    assert_eq!(crate::cycle::taps_to_city(&view, hex(3, 3), None), 2);
    assert_eq!(tap_city(Screen::default()), "Tap City 1 twice.");
    // With the garrison in hand, one more tap.
    let held = Screen {
        selected_unit: Some(guard),
        ..Default::default()
    };
    assert_eq!(tap_city(held), "Tap City 1 again.");
    // With a unit elsewhere in hand, the count starts over.
    let away = Screen {
        selected_unit: Some(other),
        ..Default::default()
    };
    assert_eq!(tap_city(away), "Tap City 1 twice.");
}

#[test]
fn the_tile_cycle_goes_round_and_keeps_a_lone_unit() {
    use crate::cycle::{CycleEntry, next_in_cycle};
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(3, 3));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
    let lone = unit(&mut s, 0, UnitKind::Spearman, hex(8, 8));
    let view = view_of(s, 0);
    let at = hex(3, 3);
    // Military first, then the civilian, then the city, then round again.
    let mut seen = Vec::new();
    let mut cur = None;
    for _ in 0..4 {
        cur = next_in_cycle(&view, at, cur);
        seen.push(cur.unwrap());
    }
    assert_eq!(
        seen,
        vec![
            CycleEntry::Unit(spear),
            CycleEntry::Unit(settler),
            CycleEntry::City(c),
            CycleEntry::Unit(spear),
        ]
    );
    // A repeat tap on a lone unit keeps it.
    let lone_entry = Some(CycleEntry::Unit(lone));
    assert_eq!(next_in_cycle(&view, hex(8, 8), lone_entry), lone_entry);
}

#[test]
fn exploring_by_hand_quiets_the_explore_step() {
    // The native screens have no Auto-explore: a Scout the plan sends exploring is moved by hand,
    // and three turns of that quiet its step.
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let scout = unit(&mut s, 0, UnitKind::Scout, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
    ];
    let plan = [Order::SetAutomation {
        unit: scout,
        automation: Some(Automation::Explore),
        path: Vec::new(),
        stop_reason: None,
    }];
    let moved = [Order::MoveUnit {
        unit: scout,
        to: hex(5, 6),
    }];
    let mut memory = schooled();
    for turn in 0..PRACTICE_TURNS {
        let card = ask(&view, &orders, Some(&plan), Screen::default(), &memory).expect("a card");
        assert_eq!(card.id, format!("unit:{}", scout.0), "turn {turn}");
        assert_eq!(
            card.steps[1].instruction,
            "Tap a tile near the dark edge, twice."
        );
        memory.practise(&practised(&view, &moved));
    }
    assert_eq!(
        ask(&view, &orders, Some(&plan), Screen::default(), &memory),
        None
    );
}

#[test]
fn a_unit_on_a_shared_tile_counts_the_taps() {
    let mut s = game(&[0, 1]);
    let c = city(&mut s, 0, hex(3, 3));
    let spear = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
    let settler = unit(&mut s, 0, UnitKind::Settler, hex(5, 5));
    let view = view_of(s, 0);
    let tech = view.research.available[0].tech;
    let orders = [
        Order::SetProduction {
            city: c,
            item: spearman(),
        },
        Order::SetResearch { tech },
        Order::SkipUnit { unit: spear },
    ];
    let plan = [Order::SkipUnit { unit: spear }];
    let first = |screen: Screen| {
        let card = ask(&view, &orders, Some(&plan), screen, &schooled()).expect("a card");
        assert_eq!(card.id, format!("unit:{}", settler.0));
        card.steps[0].instruction.clone()
    };
    // The Spearman stands first on the tile: two taps reach the Settler, one with it in hand.
    assert_eq!(first(Screen::default()), "Tap your Settler twice.");
    let held = Screen {
        selected_unit: Some(spear),
        ..Default::default()
    };
    assert_eq!(first(held), "Tap your Settler again.");
}
