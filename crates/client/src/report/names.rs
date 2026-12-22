//! How a report line names players, units, places and things (the naming half of `app/src/format.ts`).

use super::Ctx;
use crate::diplomacy::{empire_name, unmet_team};
use crate::founding::empire_of_player;
use crate::pickers::item_name;
use legatum_core::data::{MAX_WALL_UPGRADES, WALL_UPGRADE_BONUS_PERCENT};
use legatum_core::resources::{self, Resource};
use legatum_core::{
    BuildingKind, CityId, Faction, Hex, PlayerId, ProductionItem, TeamId, UnitId, UnitKind,
};

pub const UNKNOWN_EMPIRE: &str = "an unknown empire";

/// TS `possessiveOf`: "Mongols'", "Sparta's".
pub fn possessive_of(name: &str) -> String {
    if name.ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

pub fn cap(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "Your Scout" as it reads inside a sentence.
pub fn lower(text: String) -> String {
    match text.strip_prefix("Your ") {
        Some(rest) => format!("your {rest}"),
        None => text,
    }
}

/// "3 turns", "1 turn".
pub fn turns(n: u32) -> String {
    count(n as usize, "turn", "turns")
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "Iron", "Iron and Coal", "Iron, Coal and Oil".
pub fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// "1,234".
pub fn thousands(n: i32) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// TS `withArticle` and `forceText`'s: "an Archer", "a Scout".
pub fn with_article(name: &str) -> String {
    let vowel = name.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// TS `pluralUnit`.
pub fn plural_unit(name: &str) -> String {
    if ["Infantry", "Cavalry", "Artillery", "Armour"]
        .iter()
        .any(|s| name.ends_with(s))
    {
        return name.into();
    }
    if let Some(stem) = name.strip_suffix("man") {
        return format!("{stem}men");
    }
    if let Some(stem) = name.strip_suffix('y')
        && stem
            .chars()
            .next_back()
            .is_some_and(|c| !"aeiou".contains(c))
    {
        return format!("{stem}ies");
    }
    if name.ends_with('s') {
        name.into()
    } else {
        format!("{name}s")
    }
}

/// TS `theName`: "the Great Library", "Bletchley Park".
pub fn the_name(name: &str) -> String {
    match name {
        "Walls" | "Bletchley Park" | "Kennedy Space Center" | "Fab 18" => name.into(),
        _ => format!("the {name}"),
    }
}

/// TS `ageName`: "Classical Age", "Machine Age".
pub fn age_name(era: &str) -> String {
    if era == "Age" || era.ends_with(" Age") {
        era.into()
    } else {
        format!("{era} Age")
    }
}

/// TS `withThe`: the peoples named in the plural take an article mid-sentence.
pub fn with_the(name: &str) -> String {
    match name.split(" · ").next() {
        // `PEOPLE_NAME`'s values that are also empire names.
        Some("Mongols" | "Aztecs" | "Celts" | "Inca") => format!("the {name}"),
        _ => name.into(),
    }
}

/// TS `FACTION_GOAL[faction].name`.
pub fn goal_name(faction: Faction) -> &'static str {
    match faction {
        Faction::Egypt => "The Royal Tomb",
        Faction::Aztecs => "The New Fire",
        Faction::Switzerland => "The Reserve",
        Faction::India => "The Imperial Diwan",
        Faction::Byzantium => "The Walls of Constantinople",
        Faction::Germany => "Ruhr Foundries",
        Faction::Celts => "Raise the Warbands",
        Faction::Mongols => "The Yam Network",
        Faction::Sparta => "Honour the Veterans",
        Faction::Athens => "Share the Learning",
        Faction::Rome => "Colonia Victrix",
        Faction::Russia => "Scorched Earth",
        Faction::Inca => "The Imperial Granaries",
    }
}

pub fn unit_item(kind: UnitKind, faction: Option<Faction>) -> String {
    item_name(&ProductionItem::Unit { unit: kind }, faction)
}

pub fn building_item(building: BuildingKind, faction: Option<Faction>) -> String {
    item_name(&ProductionItem::Building { building }, faction)
}

/// TS `fixClause`: how to get more of a resource.
pub fn fix_clause(r: Resource, any: bool, faction: Option<Faction>) -> String {
    let name = resources::name(r);
    let works = legatum_core::improvements::name(legatum_core::improvements::kind_for(r), false);
    let works = if works.ends_with('s') {
        works.to_string()
    } else {
        with_article(works)
    };
    let supply = resources::SUPPLY_PER_MINE
        * if faction == Some(Faction::Germany) {
            2
        } else {
            1
        };
    let deposit = if any {
        format!("another {name}")
    } else {
        with_article(name)
    };
    format!(
        "Bring {deposit} deposit inside your borders, or build {works} on one for +{supply} {name}."
    )
}

impl Ctx<'_> {
    /// One player's empire, "Barbarians", or an unknown empire (TS `ctx.empireOf`).
    pub fn empire_of(&self, p: PlayerId) -> String {
        if p.is_barbarian() {
            return "Barbarians".into();
        }
        let unmet = self
            .after
            .players
            .iter()
            .any(|q| q.id == p && unmet_team(self.after, q.team));
        if unmet {
            UNKNOWN_EMPIRE.into()
        } else {
            empire_of_player(self.after, p)
        }
    }

    /// "You" or the empire.
    pub fn who(&self, p: PlayerId) -> String {
        if p == self.me() {
            "You".into()
        } else {
            self.empire_of(p)
        }
    }

    /// The same as an object ("from you").
    pub fn whom(&self, p: PlayerId) -> String {
        if p == self.me() {
            "you".into()
        } else {
            self.empire_of(p)
        }
    }

    /// "Your", "Sparta's", "Barbarian" before a unit or city.
    pub fn possessive(&self, p: PlayerId) -> String {
        if p.is_barbarian() {
            "Barbarian".into()
        } else if p == self.me() {
            "Your".into()
        } else {
            self.whose(p)
        }
    }

    /// "your", "Sparta's", "Barbarians'".
    pub fn whose(&self, p: PlayerId) -> String {
        if p == self.me() {
            "your".into()
        } else {
            possessive_of(&self.empire_of(p))
        }
    }

    /// A team's empire (TS `ctx.empireName`).
    pub fn empire(&self, team: TeamId) -> String {
        if unmet_team(self.after, team) {
            UNKNOWN_EMPIRE.into()
        } else {
            empire_name(self.after, team)
        }
    }

    /// The same, "you" for the player's own (TS `ctx.teamName`).
    pub fn side(&self, team: TeamId) -> String {
        if team == self.own_team() {
            "you".into()
        } else {
            self.empire(team)
        }
    }

    pub fn unit_name(&self, id: UnitId, owner: PlayerId, kind: Option<UnitKind>) -> String {
        match kind.or_else(|| self.unit_kind(id)) {
            Some(k) => unit_item(k, self.faction(owner)),
            None => "unit".into(),
        }
    }

    /// "Your Warrior", "Sparta's Spartan Hoplite", "Barbarian Archer".
    pub fn unit(&self, id: UnitId, owner: PlayerId, kind: Option<UnitKind>) -> String {
        format!(
            "{} {}",
            self.possessive(owner),
            self.unit_name(id, owner, kind)
        )
    }

    /// The owner's name for its Walls ("Alpine Redoubt").
    pub fn walls(&self, owner: PlayerId) -> String {
        building_item(BuildingKind::Walls, self.faction(owner))
    }

    /// TS `placeName`: a tile by the nearest known city ("Bern", "2 tiles NE of Bern").
    pub fn place(&self, h: Hex) -> Option<String> {
        let c = self.after.cities.iter().min_by_key(|c| c.pos.distance(h))?;
        let n = c.pos.distance(h);
        Some(if n == 0 {
            c.name.clone()
        } else {
            format!(
                "{} {} of {}",
                count(n as usize, "tile", "tiles"),
                crate::city::bearing(c.pos, h),
                c.name
            )
        })
    }

    /// "at Bern", "2 tiles NE of Bern", "at this tile".
    pub fn at(&self, h: Hex) -> String {
        match self.place(h) {
            Some(p) if p.contains(" of ") => p,
            Some(p) => format!("at {p}"),
            None => "at this tile".into(),
        }
    }

    pub fn location(&self, h: Hex) -> String {
        self.place(h).unwrap_or_else(|| "this tile".into())
    }

    /// TS `builtName`: an improvement with its tile, a Walls upgrade with its bonus.
    pub fn built_name(
        &self,
        item: &ProductionItem,
        city: CityId,
        faction: Option<Faction>,
    ) -> String {
        match item {
            ProductionItem::Building {
                building: BuildingKind::UpgradeWalls,
            } => {
                let walls = building_item(BuildingKind::Walls, faction);
                let bonus = WALL_UPGRADE_BONUS_PERCENT;
                let done = self.walls_upgrades(city, self.before).unwrap_or(0);
                if done >= MAX_WALL_UPGRADES {
                    format!(
                        "Upgrade {walls} (max +{}%)",
                        i32::from(MAX_WALL_UPGRADES) * bonus
                    )
                } else {
                    format!("Upgrade {walls} (+{}%)", (i32::from(done) + 1) * bonus)
                }
            }
            ProductionItem::Improvement { tile, .. } => {
                let name = item_name(item, faction);
                match self.city_pos(city) {
                    Some(from) => {
                        let n = from.distance(*tile);
                        format!(
                            "{name}, {n}\u{a0}tile{}\u{a0}{}",
                            if n == 1 { "" } else { "s" },
                            crate::city::bearing(from, *tile)
                        )
                    }
                    None => name,
                }
            }
            _ => item_name(item, faction),
        }
    }

    /// TS `completedText`.
    pub fn completed_text(
        &self,
        item: &ProductionItem,
        city: CityId,
        faction: Option<Faction>,
    ) -> String {
        let name = self.city(city);
        if let ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        } = item
        {
            let walls = building_item(BuildingKind::Walls, faction);
            let after = self.walls_upgrades(city, Some(self.after));
            let before = self.walls_upgrades(city, self.before);
            if after.is_some() && after == before {
                return format!("{name} repaired its {walls}");
            }
            if let Some(n) = after.filter(|n| *n > 0) {
                let bonus = i32::from(n) * WALL_UPGRADE_BONUS_PERCENT;
                return format!("{name} fortified its {walls} (+{bonus}%)");
            }
        }
        format!("{name} completed {}", self.built_name(item, city, faction))
    }

    fn walls_upgrades(
        &self,
        city: CityId,
        view: Option<&legatum_core::view::PlayerView>,
    ) -> Option<u8> {
        view?
            .cities
            .iter()
            .find(|c| c.id == city)
            .map(|c| c.walls_upgrades)
    }
}
