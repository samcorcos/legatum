//! What the iPhone's map draws for a selected unit and its orders (`ClientSession::marks`, built by
//! `legatum_client::marks`): the target tags on what it can hit, a queued shot's outline and the shooter's badge,
//! and no line for an order that will fail.

use legatum_client::marks::{OrderMark, TagTone};
use legatum_core::diplomacy::RelationState;
use legatum_core::game::{blank_game, spawn_unit};
use legatum_core::state::Map;
use legatum_core::{Faction, GameSetup, Hex, PlayerId, Terrain, UnitId, UnitKind};
use legatum_native::session::ClientSession;
use serde_json::{Value, json};

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(2);

fn at(c: i32, r: i32) -> Hex {
    Hex::from_offset(c, r)
}

fn call(s: &mut ClientSession, request: Value) {
    s.call(&request.to_string())
        .unwrap_or_else(|e| panic!("{request}: {e}"));
}

/// A 24 x 16 grassland game at War: an Archer of yours, an enemy Spearman two tiles east of it, and a Scout of
/// yours (so a shot moves the selection on).
fn staged() -> (ClientSession, UnitId, Hex) {
    let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Byzantium]);
    setup.players[1].is_human = false;
    (setup.width, setup.height) = (24, 16);
    let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        r.state = RelationState::War;
    }
    let archer = spawn_unit(&mut state, ME, UnitKind::Archer, at(6, 6));
    spawn_unit(&mut state, ME, UnitKind::Scout, at(3, 10));
    spawn_unit(&mut state, FOE, UnitKind::Spearman, at(8, 6));
    legatum_core::visibility::update_explored(&mut state);
    let mut save = serde_json::to_value(&state).unwrap();
    save["save_version"] = json!(legatum_core::RULES_VERSION);
    let mut s = ClientSession::load(&save.to_string()).unwrap();
    call(&mut s, json!({"m": "plan_ahead", "on": false}));
    (s, archer, at(8, 6))
}

#[test]
fn a_selected_archer_tags_its_target_then_marks_its_queued_shot() {
    let (mut s, archer, target) = staged();
    call(&mut s, json!({"m": "select_unit", "unit": archer.0}));
    let marks = s.marks();
    // The phone's tag on the Spearman it can shoot: the damage the forecast strip gives, in red.
    assert_eq!(marks.tags.len(), 1, "{:?}", marks.tags);
    let tag = &marks.tags[0];
    assert_eq!(tag.hex, target);
    assert_eq!(tag.tone, TagTone::Hit);
    assert!(tag.text.starts_with('−'), "{}", tag.text);
    // The tags take the strength cue's place.
    assert!(marks.strength.is_empty());

    // Shoot: two taps on the target.
    let tap = json!({"m": "tap", "hex": {"q": target.q, "r": target.r}});
    call(&mut s, tap.clone());
    call(&mut s, tap);
    // The order moves the selection on; back on the Archer, its shot shows.
    call(&mut s, json!({"m": "select_unit", "unit": archer.0}));
    let marks = s.marks();
    assert_eq!(
        marks.shot,
        Some(target),
        "the queued shot's target is outlined"
    );
    assert!(
        marks.pending.is_empty(),
        "the selected unit's shot draws no line"
    );
    assert!(
        marks
            .badges
            .iter()
            .any(|b| b.unit == archer && b.mark == OrderMark::Ranged)
    );
    // Deselected, its shot is a line in attack ink like any other unit's order.
    call(&mut s, json!({"m": "deselect"}));
    let marks = s.marks();
    assert_eq!(marks.shot, None);
    assert_eq!(marks.pending.len(), 1);
    assert!(marks.pending[0].attack);
    assert!(marks.tags.is_empty());
}
