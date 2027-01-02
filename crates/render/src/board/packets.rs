//! What the host tells the board: rows from one seat's filtered view, never a save or an engine. Every one is checked
//! here, so the rest of the board can trust it.
use crate::noise;
use legatum_core::types::{Faction, ImprovementKind, PlayerId, Terrain, UnitKind};
use legatum_core::wonders::Wonder;
use serde::Deserialize;

/// The form of all the packets. Whoever changes what one of them holds raises it here and in mapSurface.ts together.
pub const FORMAT: u32 = 7;

/// A hex the seat has explored: its land, whether it is in sight now, and its river edges.
pub type Known = (Terrain, bool, u8);

/// A mineral deposit drawn as rocky outcrops on land (`deposits`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deposit {
    Stone,
    Copper,
    Iron,
    Coal,
    Niter,
    Silicon,
}

/// A resource the 3D board draws on the land or water.
/// Live-only resources (such as future `Fish`) are rejected on remembered tiles by [`Sight::read`];
/// mineral deposits may stand on both live and remembered explored tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Resource {
    Stone,
    Copper,
    Iron,
    Coal,
    Niter,
    Silicon,
}

impl Resource {
    /// Whether this resource may appear only on tiles currently in sight (never remembered fog).
    pub const fn live_only(self) -> bool {
        match self {
            Self::Stone | Self::Copper | Self::Iron | Self::Coal | Self::Niter | Self::Silicon => {
                false
            }
        }
    }

    /// The drawable land mineral deposit for this surface resource, or `None` for non-mineral
    /// resources (such as future water resources like `Fish`).
    pub const fn mineral(self) -> Option<Deposit> {
        match self {
            Self::Stone => Some(Deposit::Stone),
            Self::Copper => Some(Deposit::Copper),
            Self::Iron => Some(Deposit::Iron),
            Self::Coal => Some(Deposit::Coal),
            Self::Niter => Some(Deposit::Niter),
            Self::Silicon => Some(Deposit::Silicon),
        }
    }
}

/// The land, row by row. A hex the seat has not explored is null, and nothing else may tell of it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    /// The land comes before every other packet, and speaks for all of them. A packet that names no form is form 1.
    #[serde(default = "first")]
    pub format: u32,
    pub seat: PlayerId,
    pub size: [i32; 2],
    pub tiles: Vec<Option<Known>>,
    /// Explored natural wonders and which each is, in order.
    #[serde(default)]
    pub wonders: Vec<(u32, Wonder)>,
    /// Drawn surface resources this seat can see, sorted by ascending tile index.
    #[serde(default)]
    pub resources: Vec<(u32, Resource)>,
}

fn first() -> u32 {
    1
}

impl Sight {
    pub fn read(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Form {
            #[serde(default = "first")]
            format: u32,
        }
        // A newer page may send what this renderer cannot read at all, so its number is read alone first.
        if let Ok(Form { format }) = serde_json::from_str(json)
            && format != FORMAT
        {
            return Err(format!(
                "The page sends format {format} and this renderer reads format {FORMAT}: build both from one commit"
            ));
        }
        let sight: Self =
            serde_json::from_str(json).map_err(|e| format!("The land, in format {FORMAT}: {e}"))?;
        let [w, h] = sight.size;
        // The largest map the rules allow (core::validation), down to the tiny ones of history.
        let shaped = (1..=128).contains(&w) && (1..=128).contains(&h);
        if !shaped || (w * h) as usize != sight.tiles.len() {
            return Err("Invalid map size".into());
        }
        if sight.tiles.iter().flatten().any(|t| t.2 > 63) {
            return Err("Invalid river edges".into());
        }
        let ordered = sight.wonders.windows(2).all(|w| w[0].0 < w[1].0);
        if !ordered || sight.wonders.iter().any(|&(t, _)| sight.tile(t).is_none()) {
            return Err("Invalid wonders".into());
        }
        let ordered_resources = sight.resources.windows(2).all(|r| r[0].0 < r[1].0);
        let valid_resources = sight.resources.iter().all(|&(t, kind)| {
            sight
                .tile(t)
                .is_some_and(|(_, live, _)| !kind.live_only() || live)
        });
        if !ordered_resources || !valid_resources {
            return Err("Invalid resources".into());
        }
        Ok(sight)
    }

    pub fn tile(&self, tile: u32) -> Option<Known> {
        self.tiles.get(tile as usize).copied().flatten()
    }

    pub fn resource(&self, tile: u32) -> Option<Resource> {
        self.resources
            .binary_search_by_key(&tile, |r| r.0)
            .ok()
            .map(|k| self.resources[k].1)
    }

    pub fn mineral(&self, tile: u32) -> Option<Deposit> {
        self.resource(tile).and_then(Resource::mineral)
    }

    /// The sides of a hex that face land the seat does not know or the end of the map, from the east clockwise. The fog
    /// begins there, and it is the same fog.
    pub fn open(&self, tile: u32) -> impl Iterator<Item = usize> + '_ {
        let [w, h] = self.size;
        (0..6).filter(move |&e| {
            let next = noise::neighbor_index(tile as usize, e, w, h);
            next.is_none_or(|n| self.tiles[n].is_none())
        })
    }
}

/// One city, as `[tile, id, tier, era, faction, walls, approaches, burnt, color, people]`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct City {
    pub tile: u32,
    pub id: u32,
    pub tier: u8,
    pub era: u8,
    /// Null for an empire the seat has not met.
    pub faction: Option<Faction>,
    /// 0 none, 1 to 4 standing, 5 being built with none standing. The Walls of Constantinople: 6 to 8 the stage they are
    /// built to with no others standing, 9 standing, 10 to 12 the stage with ordinary Walls standing.
    pub walls: u8,
    /// Its six road edges.
    pub approaches: u8,
    /// How far it had burnt when last seen: 0 unhurt, 1 smoke alone, 2 to 4 one to three fires, as the page draws them.
    #[serde(default)]
    pub burnt: u8,
    /// Its owner's colour on the map: grey for an empire the seat has not met.
    #[serde(default = "unmet")]
    pub color: [u8; 3],
    /// Its population when last seen, at most 255. 0 if the page does not say.
    #[serde(default)]
    pub people: u8,
}

fn unmet() -> [u8; 3] {
    [0x88; 3]
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Improvement {
    pub tile: u32,
    pub kind: ImprovementKind,
    pub upgraded: bool,
    pub pillaged: bool,
    #[serde(default)]
    pub occupied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SiteKind {
    Camp,
    Ruin,
    /// The Royal Tomb as it is built, then whole.
    TombStage1,
    TombStage2,
    TombStage3,
    Tomb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Site {
    pub tile: u32,
    pub kind: SiteKind,
}

/// The siege gear beside a unit that has bought Siege, each a model of the pack `siege-gear`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gear {
    Ladders,
    SiegeTower,
    Catapult,
    Trebuchet,
    Bombard,
}

impl Gear {
    pub fn model(self) -> &'static str {
        match self {
            Self::Ladders => "ladders",
            Self::SiegeTower => "siege-tower",
            Self::Catapult => "catapult",
            Self::Trebuchet => "trebuchet",
            Self::Bombard => "bombard",
        }
    }
}

/// One unit of the seat's own view, with its people when the seat has met them and its owner's colour.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub kind: UnitKind,
    #[serde(default)]
    pub faction: Option<Faction>,
    pub color: [u8; 4],
    #[serde(default)]
    pub gear: Option<Gear>,
    /// A barbarian's.
    #[serde(default)]
    pub raider: bool,
    /// Remaining health percentage (`0..=100`). Older packets that omit it default to full health (`100`).
    #[serde(default = "full_hp")]
    pub hp: u8,
}

fn full_hp() -> u8 {
    100
}

/// Rows of one kind for one seat, each on a tile it knows, in order.
pub fn rows<T: serde::de::DeserializeOwned>(
    json: &str,
    sight: &Sight,
    tile: impl Fn(&T) -> u32,
) -> Result<Vec<T>, String> {
    let (seat, rows): (PlayerId, Vec<T>) = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat {
        return Err("Another seat's rows".into());
    }
    if rows.windows(2).any(|w| tile(&w[0]) >= tile(&w[1])) {
        return Err("Rows out of order".into());
    }
    if rows.iter().any(|r| sight.tile(tile(r)).is_none()) {
        return Err("A row on unexplored land".into());
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight() -> Sight {
        Sight::read(r#"{"format":7,"seat":1,"size":[2,2],"tiles":[["Plains",true,0],null,["Hills",false,0],["Coast",true,0]]}"#)
            .unwrap()
    }

    #[test]
    fn land_is_read_and_checked() {
        let s = sight();
        assert_eq!(s.tile(0), Some((Terrain::Plains, true, 0)));
        assert_eq!((s.tile(1), s.tile(9)), (None, None));
        let red = r#"{"format":7,"seat":1,"size":[1,1],"tiles":[["Desert",false,0]],"wonders":[[0,"Uluru"]]}"#;
        assert_eq!(Sight::read(red).unwrap().wonders, [(0, Wonder::Uluru)]);
        let ore = r#"{"format":7,"seat":1,"size":[2,1],"tiles":[["Hills",true,0],["Hills",false,0]],"resources":[[0,"Copper"],[1,"Iron"]]}"#;
        let ore = Sight::read(ore).unwrap();
        assert_eq!(ore.resource(0), Some(Resource::Copper));
        assert_eq!(ore.mineral(0), Some(Deposit::Copper));
        assert_eq!(ore.resource(1), Some(Resource::Iron));
        assert_eq!(ore.mineral(1), Some(Deposit::Iron));
        assert_eq!(ore.resource(2), None);
        assert_eq!(ore.mineral(2), None);
        let newer = r#"{"format":8,"seat":1,"size":[1,1],"tiles":["new"]}"#;
        let said = Sight::read(newer).unwrap_err();
        assert!(
            said.contains("format 8") && said.contains("format 7"),
            "{said}"
        );
        let odd = r#"{"format":7,"seat":1,"size":[1,1],"tiles":[null],"moon":3}"#;
        let said = Sight::read(odd).unwrap_err();
        assert!(said.contains("moon") && said.contains("format 7"), "{said}");
        for bad in [
            r#"{"format":7,"seat":1,"size":[2,2],"tiles":[null,null]}"#,
            r#"{"format":7,"seat":1,"size":[0,2],"tiles":[]}"#,
            r#"{"format":7,"seat":1,"size":[1,1],"tiles":[["Plains",true,64]]}"#,
            r#"{"format":7,"seat":1,"size":[1,1],"tiles":[null],"wonders":[[0,"Uluru"]]}"#,
            r#"{"format":7,"seat":1,"size":[1,1],"tiles":[["Plains",true,0]],"wonders":[[0,"Atlantis"]]}"#,
            r#"{"format":7,"seat":1,"size":[2,1],"tiles":[["Plains",true,0],["Coast",true,0]],"wonders":[[1,"Uluru"],[0,"Uluru"]]}"#,
            r#"{"format":7,"seat":1,"size":[1,1],"tiles":[null],"resources":[[0,"Iron"]]}"#,
            r#"{"format":7,"seat":1,"size":[1,1],"tiles":[["Hills",true,0]],"resources":[[0,"Wheat"]]}"#,
            r#"{"format":7,"seat":1,"size":[2,1],"tiles":[["Hills",true,0],["Hills",true,0]],"resources":[[1,"Copper"],[0,"Stone"]]}"#,
            r#"{"format":7,"seat":1,"size":[2,1],"tiles":[["Hills",true,0],["Hills",true,0]],"resources":[[0,"Copper"],[0,"Iron"]]}"#,
        ] {
            assert!(Sight::read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rows_are_this_seats_in_order_and_on_known_land() {
        let read = |json: &str| rows(json, &sight(), |s: &Site| s.tile);
        assert!(read(r#"[1,[{"tile":0,"kind":"Camp"},{"tile":2,"kind":"Ruin"}]]"#).is_ok());
        for bad in [
            r#"[2,[{"tile":0,"kind":"Camp"}]]"#,
            r#"[1,[{"tile":1,"kind":"Camp"}]]"#,
            r#"[1,[{"tile":2,"kind":"Camp"},{"tile":0,"kind":"Camp"}]]"#,
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn unit_packet_defaults_hp_when_omitted_and_reads_explicit_hp() {
        let (_, units): (PlayerId, Vec<Unit>) = serde_json::from_str(
            r#"[1,[
                {"id":1,"kind":"Spearman","color":[20,80,100,255]},
                {"id":2,"kind":"Scout","color":[20,80,100,255],"hp":60},
                {"id":3,"kind":"Horseman","color":[20,80,100,255],"hp":0}
            ]]"#,
        )
        .unwrap();
        assert_eq!(units[0].hp, 100);
        assert_eq!(units[1].hp, 60);
        assert_eq!(units[2].hp, 0);
    }
}
