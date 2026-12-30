//! Your first unit of a kind (`unitIntroModel.ts`), a natural wonder found (`attachNaturalWondersForTurn` in
//! `app/src/celebrate/moments.ts`) and the first barbarian raid on one of your cities (`raidFilmModel.ts`).

use super::{Moment, MomentFact, MomentFigure, film};
use legatum_core::view::PlayerView;
use legatum_core::wonders::Wonder;
use legatum_core::{Event, Faction, Hex, PlayerId, ProductionItem, UnitKind, Yields};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

/// What this seat has been shown once already. It travels with the save, as the web's does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// "0:archer": the seat and the unit's art, the web's `unitIntros`.
    pub units: BTreeSet<String>,
    /// The raid film has played in this game.
    pub raid: bool,
}

impl Seen {
    /// A game just opened: what its save says, and every unit it already has, so nothing old is introduced.
    pub fn opened(view: &PlayerView, saved: &[String], raid: bool) -> Seen {
        let known = |s: &&String| {
            let slug = s
                .split_once(':')
                .filter(|(seat, _)| seat.parse::<u8>().is_ok());
            slug.is_some_and(|(_, slug)| words().values().any(|w| w.has(slug)))
        };
        let mut units: BTreeSet<String> = saved.iter().filter(known).cloned().collect();
        let faction = view.faction_of(view.me);
        units.extend(
            owned(view)
                .filter_map(|(_, kind, _)| Some(key(view.me, &words_for(kind, faction)?.id))),
        );
        Seen { units, raid }
    }
}

fn key(owner: PlayerId, slug: &str) -> String {
    format!("{}:{slug}", owner.0)
}

/// Your units and aircraft: which, what, and where.
fn owned(
    view: &PlayerView,
) -> impl Iterator<Item = (legatum_core::UnitId, UnitKind, Option<Hex>)> + '_ {
    let base = |id| view.cities.iter().find(|c| c.id == id).map(|c| c.pos);
    let units = view.units.iter().filter(|u| u.owner == view.me);
    let air = view.aircraft.iter().filter(|a| a.owner == view.me);
    units
        .map(|u| (u.id, u.kind, Some(u.pos)))
        .chain(air.map(move |a| (a.id, a.kind, base(a.city))))
}

#[derive(Deserialize)]
struct Stat {
    icon: String,
    text: String,
}

/// A unit's name, numbers and rule, as the web plate says them.
#[derive(Deserialize)]
struct Words {
    id: String,
    name: String,
    stats: Vec<Stat>,
    line: String,
}

#[derive(Deserialize)]
struct UnitWords {
    all: Words,
    #[serde(default)]
    peoples: HashMap<String, Words>,
}

impl UnitWords {
    fn has(&self, slug: &str) -> bool {
        self.all.id == slug || self.peoples.values().any(|w| w.id == slug)
    }
}

/// `units.json`, which `app/src/nativeUnitWords.test.ts` writes from the web's own text.
fn words() -> &'static HashMap<String, UnitWords> {
    static WORDS: OnceLock<HashMap<String, UnitWords>> = OnceLock::new();
    WORDS.get_or_init(|| serde_json::from_str(include_str!("units.json")).expect("units.json"))
}

fn words_for(kind: UnitKind, faction: Faction) -> Option<&'static Words> {
    let unit = words().get(&format!("{kind:?}"))?;
    Some(
        unit.peoples
            .get(&format!("{faction:?}"))
            .unwrap_or(&unit.all),
    )
}

/// The kinds of unit that joined you for the first time this turn: built, bought or upgraded into, never one only
/// ordered or seen on a rival.
pub(super) fn first_units(
    before: &PlayerView,
    after: &PlayerView,
    events: &[Event],
    seen: &mut Seen,
) -> Vec<Moment> {
    let me = after.me;
    let faction = after.faction_of(me);
    let had: HashMap<_, _> = owned(before).map(|(id, kind, _)| (id, kind)).collect();
    let mut out = Vec::new();
    for e in events {
        let (kind, upgraded) = match e {
            Event::UnitUpgraded {
                unit, owner, to, ..
            } if *owner == me => (*to, Some(*unit)),
            Event::ProductionCompleted {
                owner,
                item: ProductionItem::Unit { unit },
                ..
            }
            | Event::ItemBought {
                owner,
                item: ProductionItem::Unit { unit },
                ..
            } if *owner == me => (*unit, None),
            _ => continue,
        };
        let new = owned(after).find(|(id, k, _)| {
            *k == kind
                && match upgraded {
                    Some(unit) => *id == unit && had.get(id).is_some_and(|old| *old != kind),
                    None => !had.contains_key(id),
                }
        });
        let (Some((.., at)), Some(w)) = (new, words_for(kind, faction)) else {
            continue;
        };
        if !seen.units.insert(key(me, &w.id)) {
            continue;
        }
        let mut m = Moment::new("unit", "New unit".into(), w.name.clone(), "good");
        m.facts = w
            .stats
            .iter()
            .map(|s| MomentFact {
                label: None,
                icon: s.icon.clone(),
                tone: "neutral",
                text: s.text.clone(),
            })
            .collect();
        m.lines = vec![w.line.clone()];
        m.figure = MomentFigure::of(&ProductionItem::Unit { unit: kind }, faction);
        m.film = film(&format!("unit/{}", w.id));
        m.art = Some(super::era_art(super::world_era(after)));
        m.at = at;
        m.later = Some("How to Play");
        m.later_action = Some("guide");
        out.push(m);
    }
    out
}

/// "mount-fuji": how its painting and its film are named (`WONDER_INFO`).
fn slug(wonder: Wonder) -> String {
    wonder
        .name()
        .to_lowercase()
        .replace('\'', "")
        .replace(' ', "-")
}

/// Its painting, from the web's own folder beside `terrain`, so the app carries it once.
pub(super) fn painting(wonder: Wonder) -> String {
    format!("../wonders/{}-a-512.png", slug(wonder))
}

/// "The city that owns this tile gets +25% Science. It scores no VP."
fn bonus(wonder: Wonder) -> String {
    let b = wonder.bonus(Yields::new(4, 4, 4, 4));
    let what = match (b.food, b.production, b.gold) {
        (1.., ..) => "Food",
        (_, 1.., _) => "Production",
        (.., 1..) => "Gold",
        _ => "Science",
    };
    format!("The city that owns this tile gets +25% {what}. It scores no VP.")
}

/// A natural wonder this seat's map shows for the first time with no discovery of its own team's.
pub(super) struct Sighting {
    pub wonder: Wonder,
    pub at: Hex,
    /// An empire has had its reward already.
    pub claimed: bool,
}

pub(super) fn sightings(
    before: &PlayerView,
    after: &PlayerView,
    events: &[Event],
) -> Vec<Sighting> {
    if before.turn >= after.turn || before.tiles.len() != after.tiles.len() {
        return Vec::new();
    }
    let ours = |at: Hex| {
        events.iter().any(|e| {
            matches!(e, Event::WonderDiscovered { owner, at: found, .. }
                if *found == at && after.team_of(*owner) == after.team)
        })
    };
    let tiles = before.tiles.iter().zip(&after.tiles).enumerate();
    tiles
        .filter(|(_, (old, new))| new.explored && !(old.explored && old.wonder.is_some()))
        .filter_map(|(i, (_, new))| {
            let at = Hex::from_offset(i as i32 % after.width, i as i32 / after.width);
            let wonder = new.wonder.filter(|_| !ours(at))?;
            Some(Sighting {
                wonder,
                at,
                claimed: new.wonder_found,
            })
        })
        .collect()
}

/// What an unclaimed wonder's strip says: "Unclaimed. Move a unit within sight first to earn 80 Gold."
pub(super) fn unclaimed(view: &PlayerView, wonder: Wonder) -> String {
    let (gold, science) = wonder.discovery();
    let moneyless = legatum_core::data::no_gold_rules(
        view.rule_experiments.faction_rules_off,
        view.faction_of(view.me),
    );
    let reward = if gold > 0 && !moneyless {
        format!("{gold} Gold")
    } else {
        format!(
            "{} Science",
            science.max(legatum_core::wonders::DISCOVERY_SCIENCE)
        )
    };
    format!("Unclaimed. Move a unit within sight first to earn {reward}.")
}

/// The natural wonders your team discovered this turn, then those another empire had found before you.
pub(super) fn natural_wonders(
    before: &PlayerView,
    after: &PlayerView,
    events: &[Event],
) -> Vec<Moment> {
    let plate = |wonder: Wonder, at: Hex, lines: Vec<String>| {
        let mut m = Moment::new(
            "natural",
            "Natural wonder discovered".into(),
            wonder.name().into(),
            "good",
        );
        m.lines = lines;
        m.figure = Some(MomentFigure {
            art: painting(wonder),
            unit: false,
        });
        m.film = film(&format!("natural-wonders/{}", slug(wonder)));
        m.at = Some(at);
        m
    };
    let mut out = Vec::new();
    for e in events {
        let Event::WonderDiscovered {
            owner,
            at,
            wonder,
            gold,
            science,
        } = e
        else {
            continue;
        };
        if after.team_of(*owner) != after.team {
            continue;
        }
        let reward = match gold {
            1.. => format!("+{gold} Gold"),
            _ => format!("+{science} stored Science"),
        };
        let mut m = plate(*wonder, *at, vec![reward, bonus(*wonder)]);
        if let Some(mate) = super::points::mate(after, *owner) {
            m.kicker = format!("{} · {mate}", m.kicker);
        }
        out.push(m);
    }
    let late = sightings(before, after, events)
        .into_iter()
        .filter(|s| s.claimed);
    out.extend(late.map(|s| {
        let lines = vec![
            "Another empire found it first.".into(),
            bonus(s.wonder),
            "Discovery reward already paid.".into(),
        ];
        let mut m = plate(s.wonder, s.at, lines);
        m.tone = "neutral";
        m
    }));
    out
}

/// Barbarians looted or burned one of your cities: a film and no plate, before that city's own news, the first time in
/// a game. The screen skips it under Reduce Motion.
pub(super) fn raid(after: &PlayerView, events: &[Event], seen: &mut Seen) -> Option<Moment> {
    let raided = events.iter().any(|e| match e {
        Event::CityLooted { owner, .. } => *owner == after.me,
        // Not the towns the fall of Constantinople leaves behind: nobody raided them.
        Event::CityRazed { city, from, by, .. } => {
            *from == after.me
                && by.is_barbarian()
                && !events.iter().any(
                    |x| matches!(x, Event::CapitalFell { cities, .. } if cities.contains(city)),
                )
        }
        _ => false,
    });
    if !raided || seen.raid {
        return None;
    }
    let mut m = Moment::new(
        "raid",
        String::new(),
        "Barbarians raid your city".into(),
        "bad",
    );
    m.film = Some(film("barbarian-raid")?);
    seen.raid = true;
    Some(m)
}
