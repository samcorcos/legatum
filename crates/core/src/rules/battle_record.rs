//! Battle records and earned names (rules 142).
//!
//! Every land and sea unit keeps a record of what it did in battle (`Unit::record`): the
//! battles it fought, the enemy units it destroyed, the cities it took and where its latest
//! battle and capture happened. The record is read from the turn's own events at the end of
//! turn resolution, so it never changes how a battle resolves.
//!
//! A ground combat unit that chooses its third veteran promotion earns a name drawn from that
//! record (`earned_name`): an epithet of its people for the deed it is best known for, and the
//! city nearest the place it did it ("Ironsides of Amyclae"). The player can rename it.
//!
//! Aircraft keep the same record in their hangar (`Aircraft::record`: strikes and air duels are
//! its battles). An aircraft that chooses its third air promotion earns a nose-art name
//! (`earned_air_name`): one of its people's names for its era of flight, propeller or jet.

use crate::events::{Attacker, Defender, Event};
use crate::hex::Hex;
use crate::state::GameState;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// The deed a unit's earned name honours, in order of precedence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NameDeed {
    /// It marched into a city as it was taken.
    TookCity,
    /// It destroyed at least [`SLAYER_KILLS`] enemy units.
    Destroyed,
    /// Anything else: it fought and held its ground.
    HeldGround,
}

/// Enemy units a unit must destroy to be named for its kills.
pub const SLAYER_KILLS: u16 = 3;

/// Update every surviving unit's battle record from this turn's events.
pub fn record(state: &mut GameState, events: &[Event]) {
    let bump = |state: &mut GameState, id: UnitId, f: &dyn Fn(&mut crate::state::BattleRecord)| {
        if let Some(u) = state.units.get_mut(&id) {
            f(&mut u.record);
        } else if let Some(a) = state.aircraft.iter_mut().find(|a| a.id == id) {
            f(&mut a.record);
        }
    };
    for event in events {
        match event {
            Event::Battle {
                attacker,
                defender,
                at,
                attacker_hp_after,
                defender_hp_after,
                ..
            } => {
                let site = *at;
                let attacker_unit = attacker.unit();
                let defender_unit = match defender {
                    Defender::Unit { unit, .. } => Some(*unit),
                    Defender::City { .. } => None,
                };
                if let Some(a) = attacker_unit {
                    let killed = defender_unit.is_some() && *defender_hp_after <= 0;
                    bump(state, a, &|r| {
                        r.battles = r.battles.saturating_add(1);
                        r.kills = r.kills.saturating_add(u16::from(killed));
                        r.site = Some(site);
                    });
                }
                if let Some(d) = defender_unit {
                    let killed = matches!(attacker, Attacker::Unit(_)) && *attacker_hp_after <= 0;
                    bump(state, d, &|r| {
                        r.battles = r.battles.saturating_add(1);
                        r.kills = r.kills.saturating_add(u16::from(killed));
                        r.site = Some(site);
                    });
                }
            }
            Event::CityCaptured { city, to, .. } => {
                let Some(pos) = state.cities.get(city).map(|c| c.pos) else {
                    continue;
                };
                let takers: Vec<UnitId> = state
                    .units_at(pos)
                    .filter(|u| u.owner == *to && crate::data::unit_class(u.kind).is_some())
                    .map(|u| u.id)
                    .collect();
                for id in takers {
                    bump(state, id, &|r| {
                        r.cities = r.cities.saturating_add(1);
                        r.city_site = Some(pos);
                    });
                }
            }
            _ => {}
        }
    }
}

/// The deed a record is best known for.
pub fn deed(record: &crate::state::BattleRecord) -> NameDeed {
    if record.cities > 0 {
        NameDeed::TookCity
    } else if record.kills >= SLAYER_KILLS {
        NameDeed::Destroyed
    } else {
        NameDeed::HeldGround
    }
}

/// A people's three epithets, one per deed: taking a city, destroying enemies, holding ground.
/// Era-neutral on purpose, so a name earned by a Spearman still fits the Rifleman it becomes.
pub fn epithets(faction: Option<Faction>) -> [&'static str; 3] {
    use Faction::*;
    match faction {
        Some(Switzerland) => ["Bears", "Halberds", "Alpine Wall"],
        Some(India) => ["Elephants", "Tigers", "Lotus Guard"],
        Some(Byzantium) => ["Double Eagles", "Greek Fire", "Golden Wall"],
        Some(Germany) => ["Black Eagles", "Hammers", "Iron Guard"],
        Some(Celts) => ["Ravens", "Wolves", "Oak Shields"],
        Some(Mongols) => ["Blue Wolves", "Sky Hawks", "Golden Guard"],
        Some(Sparta) => ["Lions", "Red Cloaks", "Bronze Shields"],
        Some(Athens) => ["Owls", "Tridents", "Marathon Guard"],
        Some(Aztecs) => ["Feathered Serpents", "Jaguars", "Obsidian Guard"],
        Some(Egypt) => ["Falcons", "Jackals", "Sun Guard"],
        Some(Rome) => ["Eagles", "Thunderbolts", "Ironsides"],
        Some(Russia) => ["Firebirds", "Wolfhounds", "Winter Guard"],
        Some(Inca) => ["Condors", "Pumas", "Stone Guard"],
        Some(Mali) => ["Lions of Manden", "Desert Lancers", "Sankore Guard"],
        None => ["Conquerors", "Slayers", "Old Guard"],
    }
}

fn epithet(faction: Option<Faction>, deed: NameDeed) -> &'static str {
    let e = epithets(faction);
    match deed {
        NameDeed::TookCity => e[0],
        NameDeed::Destroyed => e[1],
        NameDeed::HeldGround => e[2],
    }
}

/// The name of the city nearest `at` (ties to the lower city id), if any city stands.
/// The nearest city `owner` knows: its own team's cities by their current names, any other city
/// only as the owner last saw it (its remembered name), so a name never reveals a city in fog
/// that the owner has not seen, such as one founded near the battle site later.
fn nearest_city(state: &GameState, owner: PlayerId, at: Hex) -> Option<&str> {
    let team = (!owner.is_barbarian()).then(|| state.team_of(owner));
    let memory = (!owner.is_barbarian()).then(|| &state.player(owner).tile_memory);
    state
        .cities
        .values()
        .filter_map(|c| {
            if team.is_none() || team == Some(state.team_of(c.owner)) {
                return Some((c, c.name.as_str()));
            }
            let seen = memory?
                .get(state.map.index(c.pos)?)?
                .as_ref()?
                .city
                .as_ref()?;
            (seen.id == c.id && !seen.name.is_empty()).then_some((c, seen.name.as_str()))
        })
        .min_by_key(|(c, _)| (c.pos.distance(at), c.id))
        .map(|(_, name)| name)
}

fn roman(n: usize) -> &'static str {
    const R: [&str; 11] = [
        "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X",
    ];
    R.get(n).copied().unwrap_or("X")
}

/// The name a unit earns with its third veteran promotion, the deed it honours and the place.
/// Deterministic and RNG-free. A second unit of the same empire earning the same name carries a
/// number ("Ironsides of Amyclae II").
pub fn earned_name(state: &GameState, id: UnitId) -> Option<(String, NameDeed, String)> {
    let u = state.units.get(&id)?;
    let deed = deed(&u.record);
    let at = match deed {
        NameDeed::TookCity => u.record.city_site,
        _ => u.record.site,
    }
    .unwrap_or(u.pos);
    let faction = (!u.owner.is_barbarian()).then(|| state.player(u.owner).faction);
    let title = epithet(faction, deed);
    let place = nearest_city(state, u.owner, at)
        .unwrap_or("the Frontier")
        .to_string();
    let mut base = format!("{title} of {place}");
    if base.chars().count() + 5 > super::promotion::MAX_UNIT_NAME_CHARS {
        base = title.to_string();
    }
    let taken = |name: &str| {
        state
            .units
            .values()
            .any(|o| o.owner == u.owner && o.id != id && o.name.as_deref() == Some(name))
    };
    let mut name = base.clone();
    let mut n = 1;
    while taken(&name) && n < 10 {
        n += 1;
        name = format!("{base} {}", roman(n));
    }
    Some((name, deed, place))
}

/// Nose-art names a people paints on its aircraft: six for the propeller era (Biplane, Fighter,
/// Bomber) and six for the jet era (every later aircraft). Drawn from each people's own history,
/// places and legends, in the style of the names crews painted on their planes.
pub fn nose_art(faction: Option<Faction>, jet: bool) -> [&'static str; 6] {
    use Faction::*;
    match (faction, jet) {
        (Some(Switzerland), false) => [
            "Edelweiss",
            "Helvetia",
            "Alpenrose",
            "Matterhorn",
            "Föhn",
            "William Tell",
        ],
        (Some(Switzerland), true) => ["Jungfrau", "Eiger", "Gotthard", "Säntis", "Bise", "Rütli"],
        (Some(India), false) => [
            "Lakshmi",
            "Rani of Jhansi",
            "Ganga",
            "Kamala",
            "Monsoon Lady",
            "Saraswati",
        ],
        (Some(India), true) => ["Garuda", "Agni", "Indra", "Vayu", "Surya", "Himalaya"],
        (Some(Byzantium), false) => [
            "Theodora",
            "Golden Horn",
            "Basilissa",
            "Purple Born",
            "Bosporus Belle",
            "Varangian",
        ],
        (Some(Byzantium), true) => [
            "Akritas",
            "Komnene",
            "Nike of Nicaea",
            "Chrysopolis",
            "Strategos",
            "Digenis",
        ],
        (Some(Germany), false) => [
            "Lili Marleen",
            "Lorelei",
            "Rheingold",
            "Schwarzwald",
            "Berlin Bear",
            "Rote Rose",
        ],
        (Some(Germany), true) => [
            "Donnerkeil",
            "Falke",
            "Brocken",
            "Zugspitze",
            "Morgenstern",
            "Adler",
        ],
        (Some(Celts), false) => ["Brigid", "Epona", "Boudica", "Emerald Lass", "Tara", "Lugh"],
        (Some(Celts), true) => [
            "Morrigan",
            "Cú Chulainn",
            "Taranis",
            "Belenos",
            "Fionn",
            "Medb",
        ],
        (Some(Mongols), false) => [
            "Börte",
            "Khulan",
            "Gobi Rose",
            "Kherlen",
            "Steppe Wind",
            "Altan",
        ],
        (Some(Mongols), true) => ["Tengri", "Erdene", "Onon", "Altai", "Khangai", "Blue Sky"],
        (Some(Sparta), false) => [
            "Helen",
            "Gorgo",
            "Laconia",
            "Eurotas",
            "Taygetus",
            "Spartan Belle",
        ],
        (Some(Sparta), true) => [
            "Leonidas",
            "Lykourgos",
            "Thermopylae",
            "Agoge",
            "Xiphos",
            "Ares",
        ],
        (Some(Athens), false) => [
            "Pallas",
            "Nike",
            "Aspasia",
            "Sappho",
            "Piraeus",
            "Athena's Owl",
        ],
        (Some(Athens), true) => [
            "Pericles",
            "Salamis",
            "Parthenon",
            "Hermes",
            "Zephyros",
            "Marathon",
        ],
        (Some(Aztecs), false) => [
            "Xochitl",
            "Citlali",
            "Texcoco",
            "Chapultepec",
            "Flower Song",
            "Coyolxauhqui",
        ],
        (Some(Aztecs), true) => [
            "Quetzal",
            "Ehecatl",
            "Tlaloc",
            "Itzpapalotl",
            "Tezcatl",
            "Popocatepetl",
        ],
        (Some(Egypt), false) => [
            "Nefertiti",
            "Cleopatra",
            "Hathor",
            "Nile Queen",
            "Bastet",
            "Lotus of Thebes",
        ],
        (Some(Egypt), true) => ["Horus", "Khepri", "Sekhmet", "Amun", "Ra", "Thoth"],
        (Some(Rome), false) => [
            "Lady Fortuna",
            "Lupa",
            "Aquila",
            "Victrix",
            "Bella Roma",
            "Mars Ultor",
        ],
        (Some(Rome), true) => [
            "Fulmen",
            "Gladius",
            "Celer",
            "Iuppiter",
            "Sol Invictus",
            "Caelestis",
        ],
        (Some(Russia), false) => [
            "Katyusha",
            "Rodina",
            "Volga",
            "Natasha",
            "Snegurochka",
            "Matryoshka",
        ],
        (Some(Russia), true) => ["Sokol", "Taiga", "Baikal", "Zvezda", "Ural", "Yastreb"],
        (Some(Inca), false) => [
            "Mama Quilla",
            "Coya",
            "Cusi Coyllur",
            "Titicaca",
            "Vilcanota",
            "Ñusta",
        ],
        (Some(Inca), true) => [
            "Inti",
            "Illapa",
            "Viracocha",
            "Machu Picchu",
            "Apu",
            "Huayna",
        ],
        (Some(Mali), false) => ["Niani", "Djenné", "Bambuk", "Sankore", "Kirina", "Kangaba"],
        (Some(Mali), true) => ["Harmattan", "Sirocco", "Sahel", "Simoom", "Niger", "Sahara"],
        (None, false) => [
            "Lady Luck",
            "Lucky Star",
            "Night Owl",
            "Wanderer",
            "Morning Star",
            "Old Faithful",
        ],
        (None, true) => ["Thunder", "Comet", "Falcon", "Arrow", "Meteor", "Tempest"],
    }
}

/// Whether an aircraft belongs to the jet era for its nose-art name (`nose_art`).
pub fn jet_era(kind: UnitKind) -> bool {
    !matches!(
        kind,
        UnitKind::Biplane | UnitKind::Fighter | UnitKind::Bomber
    )
}

/// The name a based aircraft earns with its third air promotion, the deed it honours and the
/// place: a nose-art name of its people for its era (`nose_art`), the first its empire does not
/// already fly, starting from its id so games differ. Deterministic and RNG-free. The deed is
/// destroying [`SLAYER_KILLS`] enemy units or else its sorties, near the city closest to its
/// latest battle (its home city before any).
pub fn earned_air_name(state: &GameState, id: UnitId) -> Option<(String, NameDeed, String)> {
    let a = state.aircraft.iter().find(|a| a.id == id)?;
    let home = state.cities.get(&a.city)?;
    let owner = home.owner;
    let deed = if a.record.kills >= SLAYER_KILLS {
        NameDeed::Destroyed
    } else {
        NameDeed::HeldGround
    };
    let place = nearest_city(state, owner, a.record.site.unwrap_or(home.pos))
        .unwrap_or(home.name.as_str())
        .to_string();
    let taken = |name: &str| {
        state
            .units
            .values()
            .any(|o| o.owner == owner && o.name.as_deref() == Some(name))
            || state.aircraft.iter().any(|o| {
                o.id != id
                    && o.name.as_deref() == Some(name)
                    && state.cities.get(&o.city).map(|c| c.owner) == Some(owner)
            })
    };
    let faction = (!owner.is_barbarian()).then(|| state.player(owner).faction);
    let names = nose_art(faction, jet_era(a.kind));
    let start = id.0 as usize % names.len();
    let order = (0..names.len()).map(|i| names[(start + i) % names.len()]);
    let name = order
        .clone()
        .find(|n| !taken(n))
        .map(str::to_string)
        .unwrap_or_else(|| {
            let base = names[start];
            (2..=10)
                .map(|n| format!("{base} {}", roman(n)))
                .find(|n| !taken(n))
                .unwrap_or_else(|| base.to_string())
        });
    Some((name, deed, place))
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::orders::Order;
    use crate::state::BattleRecord;

    /// `who` has seen city `c` as it stands now (its tile memory holds the city).
    fn remember(s: &mut GameState, who: PlayerId, c: CityId) {
        let city = &s.cities[&c];
        let (i, memory) = (
            s.map.index(city.pos).unwrap(),
            crate::state::CityMemory::from(city),
        );
        let len = s.map.len();
        let p = s.player_mut(who);
        p.tile_memory.resize(len, None);
        p.tile_memory[i] = Some(crate::state::TileMemory {
            owner: Some(memory.owner),
            ruin: false,
            improved: false,
            terrain_improvement: None,
            pillaged: false,
            city: Some(memory),
        });
    }

    #[test]
    fn a_kill_is_recorded_for_the_attacker_and_a_battle_for_both_sides() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 3));
        let d = unit(&mut s, 1, UnitKind::Scout, hex(4, 3));
        s.units.get_mut(&d).unwrap().hp = 1;
        let r = unit(&mut s, 0, UnitKind::Archer, hex(6, 6));
        let t = unit(&mut s, 1, UnitKind::Spearman, hex(8, 6));
        let os = orders(
            0,
            vec![
                Order::MoveUnit {
                    unit: a,
                    to: hex(4, 3),
                },
                Order::RangedAttack {
                    unit: r,
                    target: hex(8, 6),
                },
            ],
        );
        let (next, _) = resolve_units(&s, &os);
        assert!(!next.units.contains_key(&d), "the scout falls");
        let rec = &next.units[&a].record;
        assert_eq!((rec.battles, rec.kills, rec.cities), (1, 1, 0));
        assert_eq!(rec.site, Some(hex(4, 3)));
        assert_eq!(next.units[&r].record.battles, 1);
        assert_eq!(next.units[&r].record.kills, 0);
        assert_eq!(
            next.units[&t].record.battles, 1,
            "a defender's battle counts too"
        );
        assert_eq!(next.units[&t].record.site, Some(hex(8, 6)));
    }

    #[test]
    fn a_unit_in_a_city_as_it_falls_is_credited_with_taking_it() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 5), 3);
        let taker = unit(&mut s, 0, UnitKind::Spearman, hex(5, 5));
        let bystander = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let mut events = Vec::new();
        super::super::battle::capture_city(&mut s, c, PlayerId(0), &mut events);
        record(&mut s, &events);
        assert_eq!(s.units[&taker].record.cities, 1);
        assert_eq!(s.units[&taker].record.city_site, Some(hex(5, 5)));
        assert!(s.units[&bystander].record.is_empty());
    }

    #[test]
    fn earned_name_tells_the_deed_and_the_nearest_city() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Rome;
        let near = city(&mut s, 1, hex(8, 5), 3);
        let far = city(&mut s, 1, hex(1, 1), 3);
        s.cities.get_mut(&near).unwrap().name = "Amyclae".into();
        s.cities.get_mut(&far).unwrap().name = "Sparta".into();
        remember(&mut s, PlayerId(0), near);
        remember(&mut s, PlayerId(0), far);
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        let set = |s: &mut GameState, r: BattleRecord| s.units.get_mut(&u).unwrap().record = r;

        set(
            &mut s,
            BattleRecord {
                battles: 4,
                kills: 1,
                site: Some(hex(7, 5)),
                ..Default::default()
            },
        );
        let (name, deed, place) = earned_name(&s, u).unwrap();
        assert_eq!(
            (name.as_str(), deed, place.as_str()),
            ("Ironsides of Amyclae", NameDeed::HeldGround, "Amyclae")
        );

        set(
            &mut s,
            BattleRecord {
                battles: 4,
                kills: 3,
                site: Some(hex(7, 5)),
                ..Default::default()
            },
        );
        assert_eq!(earned_name(&s, u).unwrap().0, "Thunderbolts of Amyclae");

        // Taking a city outranks kills, and names the city it took, not the latest battle.
        set(
            &mut s,
            BattleRecord {
                battles: 6,
                kills: 5,
                cities: 1,
                site: Some(hex(7, 5)),
                city_site: Some(hex(1, 1)),
            },
        );
        let (name, deed, _) = earned_name(&s, u).unwrap();
        assert_eq!(
            (name.as_str(), deed),
            ("Eagles of Sparta", NameDeed::TookCity)
        );

        // No battle on record: the city nearest where it stands.
        set(&mut s, BattleRecord::default());
        assert_eq!(earned_name(&s, u).unwrap().0, "Ironsides of Sparta");
    }

    #[test]
    fn a_second_unit_earning_the_same_name_is_numbered() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Rome;
        let c = city(&mut s, 1, hex(8, 5), 3);
        s.cities.get_mut(&c).unwrap().name = "Amyclae".into();
        remember(&mut s, PlayerId(0), c);
        let first = unit(&mut s, 0, UnitKind::Spearman, hex(7, 5));
        let second = unit(&mut s, 0, UnitKind::Spearman, hex(7, 4));
        s.units.get_mut(&first).unwrap().name = Some("Ironsides of Amyclae".into());
        assert_eq!(
            earned_name(&s, second).unwrap().0,
            "Ironsides of Amyclae II"
        );
        // A rival's namesake does not count.
        let mut s2 = s.clone();
        s2.units.get_mut(&first).unwrap().owner = PlayerId(1);
        assert_eq!(earned_name(&s2, second).unwrap().0, "Ironsides of Amyclae");
    }

    #[test]
    fn every_earned_name_passes_the_name_rules() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(8, 5), 3);
        s.cities.get_mut(&c).unwrap().name = "Tenochtitlan-by-the-Lake".into();
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(7, 5));
        for faction in Faction::ALL {
            s.player_mut(PlayerId(0)).faction = faction;
            for kills in [0, SLAYER_KILLS] {
                for cities in [0, 1] {
                    s.units.get_mut(&u).unwrap().record = BattleRecord {
                        kills,
                        cities,
                        site: Some(hex(7, 5)),
                        city_site: Some(hex(8, 5)),
                        battles: 3,
                    };
                    let (name, _, _) = earned_name(&s, u).unwrap();
                    assert_eq!(
                        super::super::promotion::sanitize_unit_name(&name).as_deref(),
                        Ok(name.as_str())
                    );
                }
            }
        }
    }

    #[test]
    fn a_name_never_reveals_a_city_the_owner_has_not_seen() {
        let mut s = game(&[0, 1]);
        s.player_mut(PlayerId(0)).faction = Faction::Rome;
        let seen = city(&mut s, 1, hex(1, 1), 3);
        let hidden = city(&mut s, 1, hex(8, 5), 3);
        s.cities.get_mut(&seen).unwrap().name = "Sparta".into();
        s.cities.get_mut(&hidden).unwrap().name = "Amyclae".into();
        remember(&mut s, PlayerId(0), seen);
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        s.units.get_mut(&u).unwrap().record = BattleRecord {
            battles: 2,
            site: Some(hex(7, 5)),
            ..Default::default()
        };
        // Amyclae is nearer the battle but unseen: the name uses the city the owner knows.
        assert_eq!(earned_name(&s, u).unwrap().0, "Ironsides of Sparta");
        // A city renamed since it was last seen keeps its remembered name.
        s.cities.get_mut(&seen).unwrap().name = "Lacedaemon".into();
        assert_eq!(earned_name(&s, u).unwrap().0, "Ironsides of Sparta");
        // Own cities are always known, by their current names.
        let own = city(&mut s, 0, hex(6, 6), 3);
        s.cities.get_mut(&own).unwrap().name = "Roma Nova".into();
        assert_eq!(earned_name(&s, u).unwrap().0, "Ironsides of Roma Nova");
    }
}
