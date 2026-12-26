//! The marks the pieces draw from the turn being planned (`legatum_client::marks`, through
//! `legatum_render::pieces::layout::Focus`): own units' order badges, the strength cue, the phone's target tags, the
//! padlock of a unit held in place, and a city under attack drawn alarmed (its siege bar, ring and badge). Checked
//! on the p892 save: what is placed, and that every piece paints.

mod common;

use legatum_client::marks::{OrderMark, StrengthMark, TagTone, TargetTag, UnitMark};
use legatum_core::types::PlayerId;
use legatum_render::pieces::banners::{AlarmLook, BarKind};
use legatum_render::pieces::layout::Focus;
use legatum_render::pieces::units::Badge;
use legatum_render::pieces::{Piece, Placed};
use legatum_render::{Camera, Pieces};

const SAVE: &str = "p892-sea-rect-t141";

#[test]
fn the_turns_marks_are_placed_on_the_units_and_banners() {
    let mut view = common::view(SAVE);
    let me = view.me;
    // An own city hit last turn is under attack; an own unit near it is held in place by an occupation.
    let (city_id, at, mine) = view
        .cities
        .iter()
        .filter(|c| c.owner == me && c.detail.is_some())
        .find_map(|c| {
            let u = view
                .units
                .iter()
                .filter(|u| u.owner == me && u.pos != c.pos)
                .min_by_key(|u| u.pos.distance(c.pos))?;
            (u.pos.distance(c.pos) <= 4).then_some((c.id, c.pos, u.id))
        })
        .expect("an own city with an own unit near it");
    let city = view.cities.iter_mut().find(|c| c.id == city_id).unwrap();
    city.detail.as_mut().unwrap().attacked_last_turn = true;
    let other = view
        .players
        .iter()
        .find(|p| p.id != me)
        .map_or(PlayerId::BARBARIAN, |p| p.id);
    view.units
        .iter_mut()
        .find(|u| u.id == mine)
        .unwrap()
        .occupation_lock = Some(other);

    let mut pieces = Pieces::new(common::art(), 1.0, false);
    pieces.update(&view);
    pieces.set_focus(Focus {
        badges: vec![UnitMark {
            unit: mine,
            mark: OrderMark::Ranged,
        }],
        strength: vec![StrengthMark {
            unit: mine,
            theirs: 26,
            yours: 22,
            neutral: false,
        }],
        tags: vec![TargetTag {
            hex: at,
            text: "−24 ✕".into(),
            tone: TagTone::Kill,
        }],
        ..Focus::default()
    });
    let cam = Camera {
        center: legatum_render::geom::hex_center(at),
        zoom: 1.2,
    };
    let (w, h) = (1000.0, 600.0);
    let placed: Vec<Placed> = pieces.placed(&cam, w, h);
    let has = |f: &dyn Fn(&Piece) -> bool| placed.iter().any(|p| f(&p.piece));
    assert!(has(&|p| matches!(p, Piece::Unit(u)
        if u.badge == Badge::Order(OrderMark::Ranged))));
    assert!(has(&|p| matches!(p, Piece::Strength(s)
        if !s.far && s.chip.theirs == 26 && s.chip.yours == 22)));
    let last_unit = placed
        .iter()
        .rposition(|p| matches!(p.piece, Piece::Unit(_)))
        .expect("units");
    let first_strength = placed
        .iter()
        .position(|p| matches!(p.piece, Piece::Strength(_)))
        .expect("strength mark");
    let first_banner = placed
        .iter()
        .position(|p| matches!(p.piece, Piece::Banner(_)))
        .expect("banners");
    assert!(
        first_strength > last_unit && first_strength < first_banner,
        "strength marks sit after all units and under banners"
    );
    assert!(has(&|p| matches!(p, Piece::Lock(_))));
    assert!(has(
        &|p| matches!(p, Piece::Banner(b) if b.siege && b.spec.name == view
        .cities.iter().find(|c| c.id == city_id).unwrap().name)
    ));
    assert!(has(
        &|p| matches!(p, Piece::Bar(b) if b.kind == BarKind::Siege)
    ));
    assert!(has(&|p| matches!(
        p,
        Piece::Alarm(AlarmLook::Banner { .. })
    )));
    // The tag goes last, over everything, above the city's banner.
    let tag = placed.last().expect("pieces");
    assert!(matches!(&tag.piece, Piece::Tag(t) if t.tone == TagTone::Kill));
    let banner = placed
        .iter()
        .find(|p| matches!(&p.piece, Piece::Banner(b) if b.siege))
        .unwrap();
    assert!(tag.y < banner.y, "the tag sits above the banner");
    // Every piece paints, and all are shown.
    let quads = pieces.visible(&cam, w, h);
    assert_eq!(quads.len(), placed.len());
    // The tag comes apart from the rest, for a map that draws its picker marks and reticles under the tags.
    let (under, tags) = pieces.visible_layers(&cam, w, h);
    assert_eq!((under.len(), tags.len()), (placed.len() - 1, 1));

    // Zoomed out, the city's seal is alarmed too: a narrow bar under it and the round ring.
    let far = Camera { zoom: 0.4, ..cam };
    let placed = pieces.placed(&far, w, h);
    assert!(
        placed
            .iter()
            .any(|p| matches!(&p.piece, Piece::Bar(b) if b.kind == BarKind::SealSiege))
    );
    assert!(
        placed
            .iter()
            .any(|p| matches!(&p.piece, Piece::Alarm(AlarmLook::Seal { .. })))
    );
    assert!(
        placed
            .iter()
            .any(|p| matches!(&p.piece, Piece::Pip(u) if u.has_strength))
    );
    assert!(
        placed
            .iter()
            .any(|p| matches!(&p.piece, Piece::Strength(s) if s.far && s.chip.theirs == 26))
    );
    let last_pip = placed
        .iter()
        .rposition(|p| matches!(p.piece, Piece::Pip(_)))
        .expect("pips");
    let first_far_strength = placed
        .iter()
        .position(|p| matches!(p.piece, Piece::Strength(s) if s.far))
        .expect("far strength mark");
    assert!(
        first_far_strength > last_pip,
        "far strength marks sit after all unit roundels"
    );
    assert_eq!(pieces.visible(&far, w, h).len(), placed.len());
}
