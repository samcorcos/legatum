//! Supply as the player reads it (TS `app/src/ui/SupplyChips.tsx` and `app/src/resources.ts`): each revealed
//! strategic resource's chip (short, missing, the one-line summary) and the whole sum behind it (what uses it, unit
//! by unit and building by building, with the map places to show; what builds in progress hold; what is idle; what
//! the spare can still pay for; and which deposits supply it). The numbers and the core's lines come from
//! `SupplyView`.

use legatum_core::data;
use legatum_core::experiments::RuleExperiments;
use legatum_core::improvements;
use legatum_core::industry::{self, IndustryView, MUNITIONS_PER_WORKS};
use legatum_core::orders::{Order, OrderError};
use legatum_core::resources::{self, ERA_RESOURCES, Resource, SupplyView};
use legatum_core::types::Breakdown;
use legatum_core::types::ProductionItem;
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, CityId, Faction, Hex, TechId, UnitId, UnitKind};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::city::bearing;
use crate::founding::empire_if_met;
use crate::pickers::item_name;
use crate::report::{plural_unit, with_article, with_the};

fn me_faction(view: &PlayerView) -> Option<Faction> {
    view.players
        .iter()
        .find(|p| p.id == view.me)
        .map(|p| p.faction)
}

fn rname(r: Resource) -> &'static str {
    resources::name(r)
}

/// TS `forgesName`: the viewer's word for Forges ("Forges", "Smithies").
pub fn forges_name(faction: Option<Faction>) -> String {
    let name = item_name(
        &ProductionItem::Building {
            building: BuildingKind::Forge,
        },
        faction,
    );
    match name.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => format!("{name}s"),
    }
}

/// TS `resourceUsers`: who needs a resource ("your gunpowder units and Banks"), in the viewer's building names.
pub fn resource_users(r: Resource, faction: Option<Faction>) -> Option<String> {
    resource_users_in(r, faction, false)
}

/// Rule-aware `resource_users` (Industry mode routes raw deposits through converter buildings).
pub fn resource_users_in(r: Resource, faction: Option<Faction>, industry: bool) -> Option<String> {
    let users = if industry {
        match r {
            Resource::Iron => "your Forges (1 Iron → 1 Steel)",
            Resource::Niter => {
                "your Fertilizer Works and Munitions Works (1 Niter + 1 Coal → 1 Munitions)"
            }
            Resource::Coal => "your Munitions Works (1 Niter + 1 Coal → 1 Munitions)",
            Resource::Oil => "your Factories (1 Steel + 1 Oil → 1 Machines)",
            Resource::Silicon => "your Chip Fabs",
            _ => return None,
        }
    } else {
        match r {
            Resource::Iron => "your Classical and Medieval units, Forges and Universities",
            Resource::Niter => "your gunpowder units and Banks",
            Resource::Coal => "your Industrial units and Factories",
            Resource::Oil => {
                "your Machine Age, World War and Modern units, aircraft, Stock Exchanges and Research Labs"
            }
            Resource::Silicon => "your Future units",
            _ => return None,
        }
    };
    Some(users.replacen("Forges", &forges_name(faction), 1))
}

/// TS `resourceUsersThisEra`: the units and key building newly using this resource in the era (0-based).
pub fn resource_users_this_era(r: Resource, era: u8, faction: Option<Faction>) -> String {
    resource_users_this_era_in(r, era, faction, false)
}

/// Rule-aware `resource_users_this_era` (mirrors TS `resourceUsersThisEra(..., industry)`).
pub fn resource_users_this_era_in(
    r: Resource,
    era: u8,
    faction: Option<Faction>,
    industry: bool,
) -> String {
    let forges = forges_name(faction);
    if industry {
        return match r {
            Resource::Iron => format!("{forges} (1 Iron → 1 Steel)"),
            Resource::Niter if era != 3 => "Fertilizer Works and Munitions Works".into(),
            Resource::Niter | Resource::Coal => {
                "Munitions Works (1 Niter + 1 Coal → 1 Munitions)".into()
            }
            Resource::Oil => match era {
                5 => "Early Tanks and Biplanes (via Machines)".into(),
                6 => "Tanks, Fighters and Bombers (via Machines)".into(),
                7 => "Mechanised Infantry and Main Battle Tanks (via Machines), jets and Rocket Artillery (via Microchips)".into(),
                8 => "Hunter-Killers (via Machines), drones, Autonomous Armour and Stealth aircraft (via Microchips)".into(),
                _ => "Factories (1 Steel + 1 Oil → 1 Machines)".into(),
            },
            _ if ERA_RESOURCES[ERA_RESOURCES.len() - 1] == Some(r) => {
                "Chip Fabs for jets, Rocket Artillery, Combat Drones, Autonomous Armour and stealth aircraft".into()
            }
            _ => "bonus Gold on a worked Copper tile".into(),
        };
    }
    match r {
        Resource::Iron => match era {
            1 => format!("Phalangites, Composite Archers, Cataphracts, {forges} and Siege"),
            2 => format!("Pikemen, Crossbowmen, Knights, Universities, {forges} and Siege"),
            _ => format!("{forges}, Universities, Siege and Iron units from earlier eras"),
        },
        Resource::Niter if era == 3 => "Musketmen, Arquebusiers, Cuirassiers and Banks".into(),
        Resource::Niter => "Banks and gunpowder units from earlier eras".into(),
        Resource::Coal if era == 4 => "Riflemen, Field Cannons, Cavalry and Factories".into(),
        Resource::Coal => "Factories and Industrial units from earlier eras".into(),
        Resource::Oil => match era {
            5 => "Trench Infantry, Howitzers, Early Tanks, Biplanes and Stock Exchanges".into(),
            6 => "Infantry, Artillery, Tanks, Fighters, Bombers, Stock Exchanges and Research Labs"
                .into(),
            7 => "Mechanised Infantry, Rocket Artillery, Main Battle Tanks, Jet Fighters, Jet Bombers, Stock Exchanges and Research Labs".into(),
            _ => "Stock Exchanges, Research Labs and Oil units from earlier eras".into(),
        },
        _ if ERA_RESOURCES[ERA_RESOURCES.len() - 1] == Some(r) => {
            "Hunter-Killers, Combat Drones, Autonomous Armour and Stealth aircraft".into()
        }
        _ => "bonus Gold on a worked Copper tile".into(),
    }
}

fn is_industry(view: &PlayerView) -> bool {
    view.industry.is_some() || view.rule_experiments.industry
}

fn unit_uses_resource(view: &PlayerView, unit: UnitKind, resource: Resource) -> bool {
    resources::unit_uses_resource_in(rules_for_view(view), unit, resource)
}

/// TS `aWorks`: "a Mine", "an Oil Well", "Fishing Boats".
pub fn a_works(r: Resource) -> String {
    let name = improvements::name(improvements::kind_for(r), false);
    if name.ends_with('s') {
        name.into()
    } else {
        with_article(name)
    }
}

fn germany(faction: Option<Faction>) -> i32 {
    if faction == Some(Faction::Germany) {
        2
    } else {
        1
    }
}

pub fn supply_per_deposit(faction: Option<Faction>) -> i32 {
    resources::SUPPLY_PER_DEPOSIT * germany(faction)
}

pub fn supply_per_mine(faction: Option<Faction>) -> i32 {
    resources::SUPPLY_PER_MINE * germany(faction)
}

/// TS `fixClause`: how to get more of a resource. With none yet (`any` false), only the deposit.
pub fn fix_clause(r: Resource, any: bool, faction: Option<Faction>) -> String {
    let name = rname(r);
    if !any {
        return format!("Bring {} deposit inside your borders.", with_article(name));
    }
    format!(
        "Bring another {name} deposit inside your borders, or build {} on one for +{} {name}.",
        a_works(r),
        supply_per_mine(faction)
    )
}

/// TS `suppliesAny`: some deposit or import gives supply, even if a lease then takes all of it.
pub fn supplies_any(s: &SupplyView) -> bool {
    s.supplied.parts.iter().any(|(_, v)| *v > 0)
}

/// TS `supplyAtWork`.
pub fn supply_at_work(s: &SupplyView) -> i32 {
    s.used.total - s.idle.len() as i32
}

/// TS `idleCountText`.
pub fn idle_count_text(n: usize) -> String {
    if n == 1 {
        "1 building or unit is idle".into()
    } else {
        format!("{n} buildings or units are idle")
    }
}

/// TS `revealHint`: "Coal: revealed by Machine Tools".
pub fn reveal_hint(rules: RuleExperiments, r: Resource) -> String {
    let tech = resources::revealed_by(rules, r).map_or("no technology", data::tech_name);
    format!("{}: revealed by {tech}", rname(r))
}

/// TS `supplyRuleText`.
pub fn supply_rule_text(r: Resource, faction: Option<Faction>) -> String {
    let name = rname(r);
    format!(
        "Each {name} deposit inside your borders supplies {} {name}, {} with {}.",
        supply_per_deposit(faction),
        supply_per_deposit(faction) + supply_per_mine(faction),
        a_works(r)
    )
}

/// TS `placeName`: "Bern", "1 tile NE of Bern", or None beyond 6 tiles of every city the viewer knows.
pub fn place_name(view: &PlayerView, hex: Hex) -> Option<String> {
    let mut best: Option<(&str, Hex, i32)> = None;
    for c in &view.cities {
        let tiles = c.pos.distance(hex);
        if tiles <= 6 && best.is_none_or(|b| tiles < b.2) {
            best = Some((&c.name, c.pos, tiles));
        }
    }
    let (name, pos, tiles) = best?;
    Some(if tiles == 0 {
        name.into()
    } else {
        format!(
            "{tiles} tile{} {} of {name}",
            if tiles == 1 { "" } else { "s" },
            bearing(pos, hex)
        )
    })
}

/// What a row shows on the map: a unit or aircraft to select, or a city.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum SupplyTarget {
    Unit { id: u32, hex: Hex },
    Air { id: u32, hex: Hex },
    City { id: u32, hex: Hex },
}

impl SupplyTarget {
    pub fn hex(&self) -> Hex {
        match *self {
            SupplyTarget::Unit { hex, .. }
            | SupplyTarget::Air { hex, .. }
            | SupplyTarget::City { hex, .. } => hex,
        }
    }
}

/// TS `IdleEntry`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IdleEntry {
    pub label: String,
    pub hex: Option<Hex>,
}

/// TS `UsedEntry`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UsedEntry {
    pub label: String,
    pub count: i32,
    pub targets: Vec<SupplyTarget>,
    /// How many of these are idle for lack of supply (TS leaves it out for held builds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle: Option<usize>,
}

fn my_cities_longest_first(view: &PlayerView) -> Vec<&legatum_core::view::CityView> {
    let mut cities: Vec<_> = view.cities.iter().filter(|c| c.owner == view.me).collect();
    cities.sort_by_key(|c| std::cmp::Reverse(c.name.chars().count()));
    cities
}

fn unit_name(kind: UnitKind, faction: Option<Faction>) -> String {
    item_name(&ProductionItem::Unit { unit: kind }, faction)
}

/// TS `idleEntries`: where each idle entry is (a building's city, the newest idle unit of that name, a plane's
/// hangar).
pub fn idle_entries(view: &PlayerView, s: &SupplyView) -> Vec<IdleEntry> {
    let cities = my_cities_longest_first(view);
    let faction = me_faction(view);
    let mut units: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && u.unsupplied == Some(s.resource))
        .collect();
    units.sort_by_key(|u| std::cmp::Reverse(u.id.0));
    let mut aircraft: Vec<_> = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me && a.unsupplied == Some(s.resource))
        .collect();
    aircraft.sort_by_key(|a| std::cmp::Reverse(a.id.0));
    let mut taken: Vec<u32> = Vec::new();
    s.idle
        .iter()
        .map(|label| {
            if let Some(city) = cities
                .iter()
                .find(|c| label.ends_with(&format!(" in {}", c.name)))
            {
                return IdleEntry {
                    label: label.clone(),
                    hex: Some(city.pos),
                };
            }
            let unit = units
                .iter()
                .find(|u| !taken.contains(&u.id.0) && unit_name(u.kind, faction) == *label);
            if let Some(u) = unit {
                taken.push(u.id.0);
            }
            let plane = aircraft
                .iter()
                .find(|a| !taken.contains(&a.id.0) && unit_name(a.kind, faction) == *label);
            if let Some(a) = plane {
                taken.push(a.id.0);
            }
            let hex = unit.map(|u| u.pos).or_else(|| {
                plane.and_then(|a| view.cities.iter().find(|c| c.id == a.city).map(|c| c.pos))
            });
            IdleEntry {
                label: label.clone(),
                hex,
            }
        })
        .collect()
}

fn strip_count(raw: &str) -> &str {
    match raw.rfind(" ×") {
        Some(i)
            if raw[i + " ×".len()..].chars().all(|c| c.is_ascii_digit()) && raw.len() > i + 3 =>
        {
            &raw[..i]
        }
        _ => raw,
    }
}

/// TS `usedEntries`: the core's "needed" lines ("Bank in Bern": 1, "Musketman ×3": 3, "Spearman with Siege": 1) as
/// the player reads them, each with its users to step through on the map, idle ones first.
pub fn used_entries(view: &PlayerView, s: &SupplyView) -> Vec<UsedEntry> {
    let faction = me_faction(view);
    let cities = my_cities_longest_first(view);
    let mut units: Vec<_> = view.units.iter().filter(|u| u.owner == view.me).collect();
    units.sort_by_key(|u| u.id.0);
    let mut aircraft: Vec<_> = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me)
        .collect();
    aircraft.sort_by_key(|a| a.id.0);
    let idle_of = |label: &str| s.idle.iter().filter(|x| *x == label).count();
    let mut taken: Vec<(char, u32)> = Vec::new();
    s.used
        .parts
        .iter()
        .map(|(raw, count)| {
            let count = *count;
            if let Some(city) = cities
                .iter()
                .find(|c| raw.ends_with(&format!(" in {}", c.name)))
            {
                return UsedEntry {
                    label: raw.clone(),
                    count,
                    idle: Some(idle_of(raw)),
                    targets: vec![SupplyTarget::City {
                        id: city.id.0,
                        hex: city.pos,
                    }],
                };
            }
            let base = strip_count(raw);
            let siege = base.ends_with(" with Siege");
            let name = base.strip_suffix(" with Siege").unwrap_or(base);
            let mut targets = Vec::new();
            // Idle units first, so Show on map finds the ones short of supply before the rest.
            let mut ordered = units.clone();
            ordered.sort_by_key(|u| u.unsupplied != Some(s.resource));
            for u in ordered {
                if targets.len() as i32 >= count {
                    break;
                }
                let key = (if siege { 's' } else { 'u' }, u.id.0);
                if taken.contains(&key) || u.siege != siege || unit_name(u.kind, faction) != name {
                    continue;
                }
                if !siege && !unit_uses_resource(view, u.kind, s.resource) {
                    continue;
                }
                taken.push(key);
                targets.push(SupplyTarget::Unit {
                    id: u.id.0,
                    hex: u.pos,
                });
            }
            if !siege {
                for a in &aircraft {
                    if targets.len() as i32 >= count {
                        break;
                    }
                    if taken.contains(&('a', a.id.0)) || unit_name(a.kind, faction) != name {
                        continue;
                    }
                    if !unit_uses_resource(view, a.kind, s.resource) {
                        continue;
                    }
                    let Some(hangar) = view.cities.iter().find(|c| c.id == a.city) else {
                        continue;
                    };
                    taken.push(('a', a.id.0));
                    targets.push(SupplyTarget::Air {
                        id: a.id.0,
                        hex: hangar.pos,
                    });
                }
            }
            let shown = if count == 1 {
                name.to_string()
            } else {
                plural_unit(name)
            };
            UsedEntry {
                label: format!("{shown}{}", if siege { " with Siege" } else { "" }),
                count,
                idle: Some(idle_of(base)),
                targets,
            }
        })
        .collect()
}

/// TS `heldEntries`: a build in progress holding supply ("Bank in Bern"), with its city.
pub fn held_entries(view: &PlayerView, s: &SupplyView) -> Vec<UsedEntry> {
    let cities = my_cities_longest_first(view);
    s.held
        .iter()
        .map(|label| UsedEntry {
            label: label.clone(),
            count: 1,
            idle: None,
            targets: cities
                .iter()
                .find(|c| label.ends_with(&format!(" in {}", c.name)))
                .map(|c| SupplyTarget::City {
                    id: c.id.0,
                    hex: c.pos,
                })
                .into_iter()
                .collect(),
        })
        .collect()
}

/// TS `DepositSurvey`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositSurvey {
    pub empires: Vec<String>,
    pub held: usize,
    pub unclaimed: usize,
    pub nearest_unclaimed: Option<Hex>,
    pub nearest: Option<Hex>,
}

/// TS `depositHolders`: the deposits of a resource the viewer has seen that it could still take.
pub fn deposit_holders(view: &PlayerView, r: Resource) -> DepositSurvey {
    let team = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .map(|p| p.team);
    let cities: Vec<Hex> = view
        .cities
        .iter()
        .filter(|c| c.owner == view.me)
        .map(|c| c.pos)
        .collect();
    let origins: Vec<Hex> = if cities.is_empty() {
        view.units
            .iter()
            .filter(|u| u.owner == view.me)
            .map(|u| u.pos)
            .collect()
    } else {
        cities
    };
    let away = |h: Hex| origins.iter().map(|o| o.distance(h)).min().unwrap_or(0);
    let mut holders: Vec<legatum_core::PlayerId> = Vec::new();
    let (mut held, mut unclaimed) = (0, 0);
    let (mut nearest, mut nearest_unclaimed): (Option<Hex>, Option<Hex>) = (None, None);
    for (i, t) in view.tiles.iter().enumerate() {
        if t.resource != Some(r) || !t.explored {
            continue;
        }
        let hex = crate::reach::hex_at(view, i);
        match t.owner {
            None => {
                unclaimed += 1;
                if nearest_unclaimed.is_none_or(|n| away(hex) < away(n)) {
                    nearest_unclaimed = Some(hex);
                }
            }
            Some(owner)
                if owner != view.me
                    && view.players.iter().find(|p| p.id == owner).map(|p| p.team) != team =>
            {
                held += 1;
                if !holders.contains(&owner) {
                    holders.push(owner);
                }
            }
            _ => continue,
        }
        if nearest.is_none_or(|n| away(hex) < away(n)) {
            nearest = Some(hex);
        }
    }
    holders.sort_by_key(|p| p.0);
    // However many of them you have not met, "an unknown empire" is said once.
    let mut empires: Vec<String> = Vec::new();
    for name in holders.into_iter().map(|p| empire_if_met(view, p)) {
        if !empires.contains(&name) {
            empires.push(name);
        }
    }
    DepositSurvey {
        empires,
        held,
        unclaimed,
        nearest_unclaimed,
        nearest,
    }
}

/// TS `listEmpires`.
pub fn list_empires(names: &[String]) -> String {
    let named: Vec<String> = names.iter().map(|n| with_the(n)).collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// TS `empireHolds`: "Switzerland holds", "The Mongols hold".
pub fn empire_holds(names: &[String]) -> String {
    let list = list_empires(names);
    let plural = names.len() > 1 || names.first().is_some_and(|n| with_the(n) != *n);
    format!(
        "{} {}",
        crate::report::cap(&list),
        if plural { "hold" } else { "holds" }
    )
}

/// TS `blockedUpgrade`: a unit of yours whose upgrade waits on this resource (and whose next kind is researched).
fn blocked_upgrade(view: &PlayerView, r: Resource) -> bool {
    view.units.iter().any(|u| {
        if u.owner != view.me || u.upgrade_need != Some(r) || u.upgrade_supply_blocker.is_none() {
            return false;
        }
        let Some(to) = data::unit_stats(u.kind).upgrades_to else {
            return false;
        };
        data::unit_requires(view.rule_experiments, to)
            .is_none_or(|t| view.research.known.contains(&t))
    })
}

/// TS `isMissing`.
pub fn is_missing(view: &PlayerView, s: &SupplyView) -> bool {
    if !s.revealed || s.supplied.total > 0 {
        return false;
    }
    s.used.total > 0 || !s.held.is_empty() || blocked_upgrade(view, s.resource)
}

/// TS `missingText`.
pub fn missing_text(r: Resource, faction: Option<Faction>) -> String {
    missing_text_in(r, faction, false)
}

pub fn missing_text_in(r: Resource, faction: Option<Faction>, industry: bool) -> String {
    format!(
        "Missing {}: {} need it.",
        rname(r),
        resource_users_in(r, faction, industry)
            .unwrap_or_else(|| "your buildings and units".into())
    )
}

/// TS `holdersText`: the unclaimed deposits first, then the empires that hold others.
pub fn holders_text(view: &PlayerView, r: Resource) -> String {
    let name = rname(r);
    let survey = deposit_holders(view, r);
    let deposits = |n: usize| format!("{n} {name} deposit{}", if n == 1 { "" } else { "s" });
    let place = survey.nearest_unclaimed.and_then(|h| place_name(view, h));
    let mut parts = Vec::new();
    if survey.unclaimed > 0 {
        parts.push(match (&place, survey.unclaimed) {
            (Some(p), 1) => format!("One {name} deposit is unclaimed, {p}."),
            (None, 1) => format!("One {name} deposit is unclaimed."),
            (Some(p), n) => format!("{n} {name} deposits are unclaimed, the nearest one {p}."),
            (None, n) => format!("{n} {name} deposits are unclaimed."),
        });
    }
    if survey.held > 0 {
        let holds = empire_holds(&survey.empires);
        parts.push(if survey.unclaimed > 0 {
            if survey.held == 1 {
                format!("{holds} another {name} deposit.")
            } else {
                format!("{holds} {} other {name} deposits.", survey.held)
            }
        } else {
            format!("{holds} {} you have seen.", deposits(survey.held))
        });
    }
    if parts.is_empty() {
        format!("You have seen no {name} deposit yet. Explore for one.")
    } else {
        parts.join(" ")
    }
}

/// TS `supplyFraction`: "1/6".
pub fn supply_fraction(s: &SupplyView) -> String {
    format!("{}/{}", s.spare.max(0), s.supplied.total)
}

/// TS `inactiveDepositAdvice`: advice naming an owned deposit currently supplying 0
/// (ungarrisoned outpost, enemy-occupied, or both), preferring 1-step recoveries over
/// 2-step contested outposts, and always pairing a contested deposit with its own city and hex.
fn inactive_deposit_advice(s: &SupplyView, view: Option<&PlayerView>) -> Option<(String, Hex)> {
    let name = rname(s.resource);
    let city_name_of = |city_id: Option<legatum_core::CityId>| {
        let id = city_id?;
        view?
            .cities
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.as_str())
    };

    let unblocked_outposts: Vec<_> = s
        .deposits
        .iter()
        .filter(|d| !d.blocked && d.unguarded_outpost)
        .collect();
    if let Some(first_outpost) = unblocked_outposts.first() {
        let mut city_names: Vec<&str> = Vec::new();
        for d in &unblocked_outposts {
            if let Some(cname) = city_name_of(d.city)
                && !city_names.contains(&cname)
            {
                city_names.push(cname);
            }
        }
        let target = first_outpost
            .city
            .and_then(|id| view?.cities.iter().find(|c| c.id == id).map(|c| c.pos))
            .unwrap_or(first_outpost.hex);
        let text = match city_names.as_slice() {
            [one] => format!("Garrison {one} with one of your military units to use its {name}."),
            many if many.len() > 1 => format!(
                "Garrison {} with one of your military units to use their {name}.",
                many.join(" or ")
            ),
            _ => format!(
                "Garrison your occupied outpost with one of your military units to use its {name}."
            ),
        };
        return Some((text, target));
    }

    let has_outpost = s.deposits.iter().any(|d| d.unguarded_outpost);
    if (s.supplied.total == 0 || has_outpost)
        && let Some(first_blocked) = s
            .deposits
            .iter()
            .find(|d| d.blocked && !d.unguarded_outpost)
    {
        let where_clause = match city_name_of(first_blocked.city) {
            Some(cname) => format!(" near {cname}"),
            None => String::new(),
        };
        return Some((
            format!("Clear the enemy from the {name} deposit{where_clause} to use its {name}."),
            first_blocked.hex,
        ));
    }

    if let Some(first_contested) = s.deposits.iter().find(|d| d.blocked && d.unguarded_outpost) {
        let text = match city_name_of(first_contested.city) {
            Some(cname) => format!(
                "Clear the enemy from the {name} deposit near {cname} and garrison {cname} with one of your military units."
            ),
            None => format!(
                "Clear the enemy from the {name} deposit and garrison your occupied outpost with one of your military units."
            ),
        };
        return Some((text, first_contested.hex));
    }

    None
}

/// TS `supplySummary`: the one line, without its last period.
pub fn supply_summary(s: &SupplyView, view: Option<&PlayerView>) -> String {
    supply_summary_with_pending(s, view, 0, 0)
}

/// TS `supplySummary` with counts of orders queued and freed this turn.
pub fn supply_summary_with_pending(
    s: &SupplyView,
    view: Option<&PlayerView>,
    queued: i32,
    freed: i32,
) -> String {
    let name = rname(s.resource);
    if !s.revealed {
        return reveal_hint(
            view.map(|v| v.rule_experiments).unwrap_or_default(),
            s.resource,
        );
    }
    let idle = s.idle.len();
    if idle > 0 {
        return format!(
            "{name}: needs {}, supplies {}, so {}",
            s.used.total,
            s.supplied.total,
            idle_count_text(idle)
        );
    }
    if s.supplied.total == 0 {
        if supplies_any(s) {
            return format!("{name}: all of it is leased out");
        }
        return match inactive_deposit_advice(s, view) {
            Some((text, _)) => {
                let trimmed = text.trim_end_matches('.');
                let mut chars = trimmed.chars();
                let lower = match chars.next() {
                    Some(c) => format!("{}{}", c.to_lowercase(), chars.as_str()),
                    None => String::new(),
                };
                format!("{name}: {lower}")
            }
            None => format!("{name}: no deposit inside your borders yet"),
        };
    }
    let mut pending = Vec::new();
    if queued > 0 {
        pending.push(format!("{queued} queued this turn"));
    }
    if freed > 0 {
        pending.push(format!("{freed} freed this turn"));
    }
    let mid = if pending.is_empty() {
        String::new()
    } else {
        format!(", {}", pending.join(", "))
    };
    format!(
        "{name}: {} of {} at work{mid}, {} to spare",
        supply_at_work(s),
        s.supplied.total,
        s.spare.max(0)
    )
}

/// Germany's doubling as its own row (TS `GERMANY_DOUBLE_ROW`).
pub const GERMANY_DOUBLE_ROW: &str = "Germany: deposits supply double";

/// TS `depositRows`: each deposit by its tile ("Coal with a Mine, 3 tiles N of Aarau"), then the core's other rows.
pub fn deposit_rows(s: &SupplyView, view: &PlayerView, faction: Option<Faction>) -> Breakdown {
    if s.deposits.is_empty() {
        return s.supplied.clone();
    }
    let name = rname(s.resource);
    let mut parts = Vec::new();
    for d in &s.deposits {
        let cause: Vec<&str> = [
            d.pillaged.then_some("pillaged"),
            d.blocked.then_some("occupied by the enemy"),
            d.unguarded_outpost.then_some("outpost needs a garrison"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let sep = if d.blocked && d.unguarded_outpost {
            "; "
        } else {
            " and "
        };
        let label = format!(
            "{name}{}, {}{}",
            if d.mined {
                format!(" with {}", a_works(s.resource))
            } else {
                String::new()
            },
            place_name(view, d.hex).unwrap_or_else(|| "in your land".into()),
            if cause.is_empty() {
                String::new()
            } else {
                format!(" ({})", cause.join(sep))
            }
        );
        if faction == Some(Faction::Germany) && d.supply % 2 == 0 {
            parts.push((label, d.supply / 2));
            parts.push((GERMANY_DOUBLE_ROW.to_string(), d.supply / 2));
        } else {
            parts.push((label, d.supply));
        }
    }
    parts.extend(s.supplied.parts.iter().skip(s.deposits.len()).cloned());
    Breakdown {
        total: s.supplied.total,
        parts,
    }
}

/// TS `signedRows`: the rows that change the deposits' sum read signed.
pub fn signed_rows(s: &SupplyView) -> Vec<String> {
    std::iter::once(GERMANY_DOUBLE_ROW.to_string())
        .chain(
            s.supplied
                .parts
                .iter()
                .skip(s.deposits.len())
                .map(|(l, _)| l.clone()),
        )
        .collect()
}

/// TS `asChoice`: the first " and " with no comma after it reads " or ".
fn as_choice(list: &str) -> String {
    match list
        .match_indices(" and ")
        .find(|(i, _)| !list[i + 5..].contains(','))
    {
        Some((i, _)) => format!("{} or {}", &list[..i], &list[i + 5..]),
        None => list.into(),
    }
}

/// TS `spareText`: what the spare can still pay for, or the fix.
pub fn spare_text(
    s: &SupplyView,
    era: Option<u8>,
    faction: Option<Faction>,
    view: Option<&PlayerView>,
) -> String {
    spare_text_in(s, era, faction, view.is_some_and(is_industry), view)
}

pub fn spare_text_in(
    s: &SupplyView,
    era: Option<u8>,
    faction: Option<Faction>,
    industry: bool,
    view: Option<&PlayerView>,
) -> String {
    if industry && s.spare > 0 {
        match s.resource {
            Resource::Coal => return "Each spare Coal can supply 1 Munitions with 1 Niter at a Munitions Works.".into(),
            Resource::Niter => return "Each spare Niter can supply a Fertilizer Works or make 1 Munitions with 1 Coal at a Munitions Works.".into(),
            _ => {}
        }
    }
    let users = match era {
        None => resource_users_in(s.resource, faction, industry)
            .unwrap_or_else(|| "buildings and units".into()),
        Some(e) => resource_users_this_era_in(s.resource, e, faction, industry),
    };
    let list = as_choice(users.strip_prefix("your ").unwrap_or(&users));
    if s.spare > 0 {
        return if s.spare == 1 {
            format!("Enough for one more of these: {list}.")
        } else {
            format!("Enough for {} more {list}, in any mix.", s.spare)
        };
    }
    if let Some((text, _)) = inactive_deposit_advice(s, view) {
        return text;
    }
    fix_clause(s.resource, supplies_any(s), faction)
}

/// TS `MissingNote`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MissingNote {
    pub users: String,
    pub holders: String,
    pub target: Option<Hex>,
}

/// TS `takenText`: why a supply is 0 although a source gives some: a lease takes it all.
/// `None` when nothing gives any.
fn taken_text(s: &SupplyView) -> Option<String> {
    supplies_any(s).then(|| format!("All your {} is leased out.", rname(s.resource)))
}

/// TS `missingNote`.
pub fn missing_note(view: &PlayerView, s: &SupplyView) -> MissingNote {
    let r = s.resource;
    let taken = taken_text(s);
    let inactive = taken
        .is_none()
        .then(|| inactive_deposit_advice(s, Some(view)))
        .flatten();
    let users = resource_users_in(r, me_faction(view), is_industry(view))
        .unwrap_or_else(|| "your buildings and units".into());
    let target = if taken.is_some() {
        None
    } else {
        inactive
            .as_ref()
            .map(|(_, h)| *h)
            .or_else(|| deposit_holders(view, r).nearest)
    };
    let holders = taken
        .or_else(|| inactive.map(|(text, _)| text))
        .unwrap_or_else(|| holders_text(view, r));
    MissingNote {
        users: format!("{} need it.", crate::report::cap(&users)),
        holders,
        target,
    }
}

/// TS `noDepositText`: with no deposit supplying it, the one step that helps. `None` when missing: the title
/// says you have none, and who holds the deposits is the step.
fn no_deposit_text(s: &SupplyView, missing: bool) -> Option<String> {
    if !s.supplied.parts.is_empty() || missing {
        return None;
    }
    let name = rname(s.resource);
    Some(format!(
        "No {name} deposit inside your borders yet. Bring one inside to get {name}."
    ))
}

/// TS `missingLine`.
pub fn missing_line(view: &PlayerView, s: &SupplyView) -> String {
    let tail = taken_text(s)
        .or_else(|| inactive_deposit_advice(s, Some(view)).map(|(text, _)| text))
        .unwrap_or_else(|| holders_text(view, s.resource));
    format!(
        "{} {tail}",
        missing_text_in(s.resource, me_faction(view), is_industry(view))
    )
}

/// TS `chipSupplies`: every revealed strategic resource, in era order, once you have a city.
pub fn chip_supplies(view: &PlayerView) -> Vec<&SupplyView> {
    if !view.cities.iter().any(|c| c.owner == view.me) {
        return Vec::new();
    }
    let order = |r: Resource| Resource::STRATEGIC.iter().position(|x| *x == r);
    let mut out: Vec<_> = view
        .supply
        .iter()
        .filter(|s| s.revealed && order(s.resource).is_some())
        .collect();
    out.sort_by_key(|s| order(s.resource));
    out
}

/// One supply as a chip shows it (TS `supplyChip`, less the tip's markup).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SupplyChip {
    pub resource: Resource,
    pub name: String,
    pub short: bool,
    pub missing: bool,
    /// The hover line without its last sentence (TS adds "Click to see what uses it.").
    pub summary: String,
    pub idle: usize,
}

fn rules_for_view(view: &PlayerView) -> legatum_core::experiments::RuleExperiments {
    let mut rules = view.rule_experiments;
    if view.industry.is_some() {
        rules.industry = true;
    }
    rules
}

fn unit_needs_for_view(view: &PlayerView, unit: UnitKind) -> Vec<Resource> {
    resources::unit_supply_resources_in(rules_for_view(view), unit)
        .into_iter()
        .flatten()
        .collect()
}

fn item_needs_for_view(view: &PlayerView, item: Option<ProductionItem>) -> Vec<Resource> {
    let Some(item) = item else {
        return Vec::new();
    };
    let rules = rules_for_view(view);
    match item {
        ProductionItem::Unit { unit } => unit_needs_for_view(view, unit),
        ProductionItem::Building { building } => resources::building_need_with_techs(
            rules,
            view.research.known.contains(&TechId::FusionPower),
            building,
        )
        .into_iter()
        .collect(),
        _ => Vec::new(),
    }
}

fn option_needs_for_view(
    view: &PlayerView,
    option: Option<&legatum_core::view::ProductionOption>,
    item: ProductionItem,
) -> Vec<Resource> {
    let Some(option) = option else {
        return item_needs_for_view(view, Some(item));
    };
    if is_industry(view)
        && let ProductionItem::Unit { unit } = item
    {
        return unit_needs_for_view(view, unit);
    }
    option.supply_need.into_iter().collect()
}

const PLANT_ITEM: ProductionItem = ProductionItem::Building {
    building: BuildingKind::HaberBoschPlant,
};

const FORGE_ITEM: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Forge,
};

const MUNITIONS_WORKS_ITEM: ProductionItem = ProductionItem::Building {
    building: BuildingKind::MunitionsWorks,
};

const CHIP_FAB_ITEM: ProductionItem = ProductionItem::Building {
    building: BuildingKind::ChipFab,
};

const FACTORY_ITEM: ProductionItem = ProductionItem::Building {
    building: BuildingKind::Factory,
};

fn is_constructed_item(item: ProductionItem) -> bool {
    matches!(
        item,
        ProductionItem::Building { .. }
            | ProductionItem::Wonder { .. }
            | ProductionItem::Improvement { .. }
    )
}

/// Strategic supply committed or freed by this turn's valid queued orders (TS `pendingSupply`).
#[derive(Clone, Debug, Default)]
pub struct PendingSupply {
    pub net: BTreeMap<Resource, i32>,
    pub added_supply: BTreeMap<Resource, i32>,
    pub added_supply_parts: BTreeMap<Resource, Vec<(String, i32)>>,
    pub queued: BTreeMap<Resource, i32>,
    pub freed: BTreeMap<Resource, i32>,
    pub entries: Vec<(Resource, UsedEntry)>,
    pub replaced_cities: BTreeSet<CityId>,
    pub effective_producing: BTreeMap<CityId, Option<ProductionItem>>,
    pub steel_supply_delta: i32,
    pub steel_demand_delta: i32,
    pub munitions_delta: i32,
    pub machines_delta: i32,
    pub microchips_delta: i32,
    deployed_chip_delta: i32,
    pub bought_forge_cities: BTreeSet<CityId>,
    pub bought_munitions_works_cities: BTreeSet<CityId>,
    pub bought_chip_fab_cities: BTreeSet<CityId>,
    pub bought_factory_cities: BTreeSet<CityId>,
    pub bought_plant_cities: BTreeSet<CityId>,
}

fn batch_delta(iv: &IndustryView, delta: i32) -> i32 {
    let held = iv.microchips_used + iv.microchips_reserved;
    industry::chip_batches(held + delta) - industry::chip_batches(held)
}

/// Existing Fab batches are already in the machine count. Only direct Machines
/// compete with Fabs for supplies, so remove the batch delta before projecting.
fn chip_inputs(
    iv: &IndustryView,
    chips: i32,
    deployed_delta: i32,
    machines: i32,
    steel: i32,
) -> industry::FabInputs {
    let direct = machines - batch_delta(iv, chips);
    let mut inputs = iv.fab_inputs(-direct);
    // A queued build cannot inherit a disbanded unit's supply priority.
    inputs.covered_chips = inputs
        .covered_chips
        .min(iv.microchips_used + deployed_delta);
    inputs.steel -= steel;
    inputs
}

impl PendingSupply {
    pub(crate) fn chip_blocker(&self, view: &PlayerView, release_machine: i32) -> Option<String> {
        let Some(iv) = &view.industry else {
            return Some("Needs 1 Microchip from a Chip Fab.".into());
        };
        let mut inputs = chip_inputs(
            iv,
            self.microchips_delta,
            self.deployed_chip_delta,
            self.machines_delta - release_machine,
            self.steel_demand_delta - self.steel_supply_delta,
        );
        inputs.fabs += self.bought_chip_fab_cities.len() as i32;
        inputs.factories +=
            self.bought_factory_cities.len() as i32 * industry::MACHINES_PER_FACTORY;
        inputs.silicon += self
            .added_supply
            .get(&Resource::Silicon)
            .copied()
            .unwrap_or(0);
        inputs.oil += self.added_supply.get(&Resource::Oil).copied().unwrap_or(0);
        let needed = iv.microchips_used + iv.microchips_reserved + self.microchips_delta + 1;
        (inputs.capacity() < needed).then(|| inputs.shortage_reason(needed))
    }

    pub fn effective_view(&self, s: &SupplyView) -> SupplyView {
        let delta = self.net.get(&s.resource).copied().unwrap_or(0);
        let added = self.added_supply.get(&s.resource).copied().unwrap_or(0);
        let freed = self.freed.get(&s.resource).copied().unwrap_or(0);
        let parts = self.added_supply_parts.get(&s.resource);
        if delta == 0 && added == 0 && freed == 0 && parts.is_none_or(Vec::is_empty) {
            s.clone()
        } else {
            let mut out = s.clone();
            if let Some(parts) = parts
                && !parts.is_empty()
            {
                out.supplied.total += added;
                out.supplied.parts.extend(parts.iter().cloned());
            }
            let effective_existing_used = (s.used.total - freed).max(0);
            if freed != 0 {
                out.used.total = effective_existing_used;
            }
            let shortfall = (effective_existing_used - out.supplied.total).max(0) as usize;
            if shortfall < out.idle.len() {
                out.idle.truncate(shortfall);
            }
            out.spare += added - delta;
            out
        }
    }
}

struct ResolvedUpgradePlan {
    to: UnitKind,
    cost: i32,
    added_needs: Vec<Resource>,
    freed_needs: Vec<Resource>,
}

fn resolve_upgrade_plan(
    u: &legatum_core::view::UnitView,
    view: &PlayerView,
    reserved: &BTreeMap<Resource, i32>,
    reserved_steel: i32,
    reserved_munitions: i32,
    reserved_machines: i32,
    reserved_chips: i32,
) -> Option<ResolvedUpgradePlan> {
    let full = u.upgrade_full_plan.as_ref();
    let newest = full
        .map(|f| f.to)
        .or(u.upgrade_to)
        .or(data::unit_stats(u.kind).upgrades_to)?;
    let steps: Vec<UnitKind> = if let Some(f) = full
        && !f.steps.is_empty()
    {
        f.steps.clone()
    } else if u.upgrade_steps.is_empty() {
        vec![newest]
    } else {
        u.upgrade_steps.clone()
    };
    let breakdown: Option<&Breakdown> = full
        .map(|f| &*f.breakdown)
        .or(u.upgrade_breakdown.as_deref());
    let no_gold = me_faction(view)
        .is_some_and(|f| data::no_gold_rules(view.rule_experiments.faction_rules_off, f));
    let base_cost = if no_gold {
        u.upgrade_cost
            .or_else(|| breakdown.map(|b| b.total))
            .unwrap_or(0)
    } else {
        breakdown.map(|b| b.total).or(u.upgrade_cost).unwrap_or(0)
    };
    let step_costs: Option<Vec<i32>> = breakdown.and_then(|b| {
        if b.parts.first().map(|(l, _)| l.as_str()) != Some("Base upgrade Gold") {
            return None;
        }
        let mut groups = Vec::new();
        for (i, (label, value)) in b.parts.iter().enumerate() {
            if label == "Base upgrade Gold" || i == 0 {
                groups.push(*value);
            } else if let Some(last) = groups.last_mut() {
                *last += *value;
            }
        }
        (groups.len() == steps.len()).then_some(groups)
    });
    let cost_for = |k: usize| -> i32 {
        if no_gold || k == steps.len() {
            return base_cost;
        }
        if let Some(groups) = &step_costs {
            return groups[..k].iter().sum();
        }
        base_cost
    };
    let industry = is_industry(view);
    let rules = rules_for_view(view);
    let old_needs = unit_needs_for_view(view, u.kind);
    let primary_need = |step_kind: UnitKind| -> Option<Resource> {
        if ((full.is_none() && step_kind == newest)
            || (full.is_some() && Some(step_kind) == u.upgrade_to))
            && u.upgrade_need.is_some()
        {
            return u.upgrade_need;
        }
        let target = resources::unit_need_in(rules, step_kind)?;
        (resources::unit_need_in(rules, u.kind) != Some(target)).then_some(target)
    };
    let added_for = |step_kind: UnitKind| -> Vec<Resource> {
        let mut added: Vec<Resource> = unit_needs_for_view(view, step_kind)
            .into_iter()
            .filter(|r| !old_needs.contains(r))
            .collect();
        if let Some(need) = primary_need(step_kind)
            && !added.contains(&need)
        {
            added.push(need);
        }
        added
    };
    let freed_for = |step_kind: UnitKind| -> Vec<Resource> {
        let new_needs = unit_needs_for_view(view, step_kind);
        old_needs
            .iter()
            .copied()
            .filter(|r| !new_needs.contains(r))
            .collect()
    };
    // No form can be supplied: name the next one up, as the core does
    // (`rules::units::next_upgrade_step`).
    let blocked = |to: UnitKind| {
        let own = u
            .upgrade_breakdown
            .as_ref()
            .filter(|_| u.upgrade_to == Some(to));
        ResolvedUpgradePlan {
            to,
            cost: match own {
                Some(b) if full.is_some() => b.total,
                _ => steps
                    .iter()
                    .position(|&k| k == to)
                    .map_or(base_cost, |i| cost_for(i + 1)),
            },
            added_needs: added_for(to),
            freed_needs: freed_for(to),
        }
    };
    let any_freed = reserved_steel < 0
        || reserved_munitions < 0
        || reserved_machines < 0
        || reserved_chips < 0
        || reserved.values().any(|&v| v < 0);
    if u.upgrade_supply_blocker.is_some() && !any_freed {
        return Some(blocked(full.and(u.upgrade_to).unwrap_or(newest)));
    }
    let step_has_supply = |step_kind: UnitKind| -> bool {
        use legatum_core::industry::ManufacturedGood;
        let has =
            |kind, good| industry && industry::unit_manufactured_needs(kind).any(|g| g == good);
        let adds = |good| has(step_kind, good) && !has(u.kind, good);
        let siege_frees_steel =
            industry && u.siege && data::SIEGE_USES_IRON && data::built_in_siege(step_kind);
        let steel_release =
            i32::from(industry::unit_steel_need(u.kind)) + i32::from(siege_frees_steel);
        let needs_steel = adds(ManufacturedGood::Steel);
        let needs_munitions = adds(ManufacturedGood::Munitions);
        let needs_machine = adds(ManufacturedGood::Machines);
        if [u.unsupplied_manufactured, u.also_unsupplied]
            .into_iter()
            .flatten()
            .any(|g| has(step_kind, g))
        {
            return false;
        }
        if adds(ManufacturedGood::Microchips) {
            let Some(iv) = &view.industry else {
                return false;
            };
            let inputs = chip_inputs(
                iv,
                reserved_chips,
                reserved_chips,
                reserved_machines - i32::from(industry::unit_machines_need(u.kind)),
                reserved_steel - steel_release,
            );
            if inputs.capacity() <= iv.microchips_used + iv.microchips_reserved + reserved_chips {
                return false;
            }
        }
        if needs_steel && let Some(iv) = &view.industry {
            let steel_used_total = iv.steel_direct_used
                + iv.steel_reserved
                + iv.machines_used
                + iv.machines_reserved
                + reserved_steel
                + reserved_machines
                - i32::from(siege_frees_steel);
            if iv.steel_supply - steel_used_total < 1 {
                return false;
            }
        }
        if needs_munitions {
            let niter_reserved = reserved.get(&Resource::Niter).copied().unwrap_or(0);
            let coal_reserved = reserved.get(&Resource::Coal).copied().unwrap_or(0);
            let niter_view = view.supply.iter().find(|s| s.resource == Resource::Niter);
            let coal_view = view.supply.iter().find(|s| s.resource == Resource::Coal);
            if let Some(iv) = &view.industry {
                let mw_spare = iv.munitions_cities.len() as i32 * MUNITIONS_PER_WORKS
                    - iv.munitions_used
                    - iv.munitions_reserved
                    - reserved_munitions;
                let niter_spare = niter_view.map_or(0, |s| s.spare) - niter_reserved;
                let coal_spare = coal_view.map_or(0, |s| s.spare) - coal_reserved;
                if mw_spare < 1 || niter_spare < 1 || coal_spare < 1 {
                    return false;
                }
            }
        }
        if needs_machine {
            let oil_reserved = reserved.get(&Resource::Oil).copied().unwrap_or(0);
            if reserved_machines != 0
                || reserved_steel != 0
                || oil_reserved != 0
                || step_kind != newest
                || u.upgrade_supply_blocker.is_some()
                || full.is_some()
            {
                let oil_view = view.supply.iter().find(|s| s.resource == Resource::Oil);
                let oil_revealed = oil_view.is_some_and(|s| s.revealed)
                    || view.research.known.contains(&TechId::Combustion);
                if !oil_revealed && !view.supply.is_empty() {
                    return false;
                }
                let oil_spare = oil_view.map_or(0, |s| s.spare) - oil_reserved;
                if let Some(iv) = &view.industry {
                    let factory_spare = iv.factory_cities.len() as i32
                        - iv.machines_used
                        - iv.machines_reserved
                        - reserved_machines;
                    let steel_spare = iv.steel_supply
                        - iv.steel_direct_used
                        - iv.steel_reserved
                        - iv.machines_used
                        - iv.machines_reserved
                        - reserved_steel
                        - reserved_machines
                        + steel_release;
                    if factory_spare < 1 || steel_spare < 1 || oil_spare < 1 {
                        return false;
                    }
                } else if oil_view.is_some() && oil_spare < 1 {
                    return false;
                }
            }
        }
        let step_need = primary_need(step_kind);
        for r in added_for(step_kind) {
            if needs_machine && r == Resource::Oil {
                continue;
            }
            if needs_munitions && matches!(r, Resource::Niter | Resource::Coal) {
                continue;
            }
            let r_reserved = reserved.get(&r).copied().unwrap_or(0);
            if r_reserved == 0
                && step_kind == newest
                && Some(r) != step_need
                && u.upgrade_supply_blocker.is_none()
                && full.is_none()
            {
                continue;
            }
            let sv = view.supply.iter().find(|s| s.resource == r);
            if sv.is_none() && view.supply.is_empty() {
                continue;
            }
            if !sv.is_some_and(|s| s.revealed) || sv.map_or(0, |s| s.spare) - r_reserved < 1 {
                return false;
            }
        }
        true
    };
    if step_has_supply(newest) {
        return Some(ResolvedUpgradePlan {
            to: newest,
            cost: base_cost,
            added_needs: added_for(newest),
            freed_needs: freed_for(newest),
        });
    }
    let can_fallback_steps = steps.len() > 1 && (no_gold || step_costs.is_some());
    if can_fallback_steps {
        for k in (1..steps.len()).rev() {
            let step_kind = steps[k - 1];
            if step_has_supply(step_kind) {
                return Some(ResolvedUpgradePlan {
                    to: step_kind,
                    cost: cost_for(k),
                    added_needs: added_for(step_kind),
                    freed_needs: freed_for(step_kind),
                });
            }
        }
    }
    // The step and its reason both come from what is left after the queued orders.
    let next = steps[0];
    Some(blocked(if step_has_supply(next) { newest } else { next }))
}

pub fn pending_supply(view: &PlayerView, orders: &[Order], errors: &[OrderError]) -> PendingSupply {
    let mut out = PendingSupply::default();
    if orders.is_empty() {
        return out;
    }
    let rejected: BTreeSet<usize> = errors.iter().map(|e| e.index).collect();
    let faction = me_faction(view);
    let industry = is_industry(view);
    let deposit_supply_gain = |mined: bool| -> i32 {
        faction.map_or_else(
            || resources::SUPPLY_PER_DEPOSIT + if mined { resources::SUPPLY_PER_MINE } else { 0 },
            |f| resources::deposit_supply(f, view.rule_experiments.faction_rules_off, mined),
        )
    };
    let known_techs: legatum_core::kind_set::KindSet<TechId> =
        view.research.known.iter().copied().collect();
    let mine_supply_gain = |r: Resource| -> i32 {
        faction.map_or(resources::SUPPLY_PER_MINE, |f| {
            resources::mine_supply_gain_for(view.rule_experiments, f, &known_techs, r)
        })
    };

    // Replay Phase 0 unit actions (DisbandUnit, UpgradeUnit, UpgradeSiege) sequentially in list
    // order (core `rules/units.rs:638-660`), resolving multi-step UpgradeUnit fallbacks against
    // prior disbands, Gold spend, and supply/Machines reservations.
    let mut remaining_gold = view.economy.gold;
    let mut affordable_entries: Vec<(u8, usize, &Order)> = Vec::new();
    let mut affordable_indices: BTreeSet<usize> = BTreeSet::new();
    let mut resolved_upgrades: BTreeMap<usize, ResolvedUpgradePlan> = BTreeMap::new();
    let mut running_net: BTreeMap<Resource, i32> = BTreeMap::new();
    let mut running_steel_demand: i32 = 0;
    let mut running_munitions_delta: i32 = 0;
    let mut running_machines_delta: i32 = 0;
    let mut running_chips_delta = 0;
    let adjust_chips =
        |delta: i32, chips: &mut i32, machines: &mut i32, net: &mut BTreeMap<Resource, i32>| {
            let Some(iv) = &view.industry else { return };
            let batches = batch_delta(iv, *chips + delta) - batch_delta(iv, *chips);
            *chips += delta;
            if batches != 0 {
                *machines += batches;
                *net.entry(Resource::Silicon).or_default() += batches;
                *net.entry(Resource::Oil).or_default() +=
                    batches * industry::oil_per_batch(iv.nuclear_fission);
            }
        };
    let mut acted_pre: BTreeSet<UnitId> = BTreeSet::new();
    let mut disbanded_units: BTreeSet<UnitId> = BTreeSet::new();
    let viewer_alive = view
        .players
        .iter()
        .find(|p| p.id == view.me)
        .is_some_and(|p| p.alive);
    for (idx, order) in orders.iter().enumerate() {
        if let Some(unit_id) = crate::plan::unit_action(order) {
            let own_unit_or_air = view
                .units
                .iter()
                .any(|u| u.id == unit_id && u.owner == view.me)
                || view
                    .aircraft
                    .iter()
                    .any(|a| a.id == unit_id && a.owner == view.me);
            if own_unit_or_air && !acted_pre.insert(unit_id) {
                continue;
            }
        }
        if rejected.contains(&idx) {
            continue;
        }
        match order {
            Order::DisbandUnit { unit } => {
                if let Some(u) = view
                    .units
                    .iter()
                    .find(|u| u.id == *unit && u.owner == view.me)
                {
                    if viewer_alive {
                        disbanded_units.insert(*unit);
                    }
                    for need in unit_needs_for_view(view, u.kind) {
                        *running_net.entry(need).or_default() -= 1;
                    }
                    if industry {
                        if legatum_core::industry::unit_steel_need(u.kind) {
                            running_steel_demand -= 1;
                        }
                        if legatum_core::industry::unit_munitions_need(u.kind) {
                            running_munitions_delta -= 1;
                        }
                        if legatum_core::industry::unit_machines_need(u.kind) {
                            running_machines_delta -= 1;
                        }
                        if industry::unit_microchips_need(u.kind) {
                            adjust_chips(
                                -1,
                                &mut running_chips_delta,
                                &mut running_machines_delta,
                                &mut running_net,
                            );
                        }
                    }
                    if u.siege && data::SIEGE_USES_IRON {
                        if industry {
                            running_steel_demand -= 1;
                        } else {
                            *running_net.entry(Resource::Iron).or_default() -= 1;
                        }
                    }
                } else if let Some(a) = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == *unit && a.owner == view.me)
                {
                    for need in unit_needs_for_view(view, a.kind) {
                        *running_net.entry(need).or_default() -= 1;
                    }
                    if industry && legatum_core::industry::unit_munitions_need(a.kind) {
                        running_munitions_delta -= 1;
                    }
                    if industry && legatum_core::industry::unit_machines_need(a.kind) {
                        running_machines_delta -= 1;
                    }
                    if industry && industry::unit_microchips_need(a.kind) {
                        adjust_chips(
                            -1,
                            &mut running_chips_delta,
                            &mut running_machines_delta,
                            &mut running_net,
                        );
                    }
                }
            }
            Order::UpgradeUnit { unit } => {
                let u = view
                    .units
                    .iter()
                    .find(|u| u.id == *unit && u.owner == view.me);
                let plan = u.and_then(|u| {
                    resolve_upgrade_plan(
                        u,
                        view,
                        &running_net,
                        running_steel_demand,
                        running_munitions_delta,
                        running_machines_delta,
                        running_chips_delta,
                    )
                });
                let cost = plan.as_ref().map_or_else(
                    || {
                        u.and_then(|u| {
                            u.upgrade_breakdown
                                .as_ref()
                                .map(|b| b.total)
                                .or(u.upgrade_cost)
                        })
                        .unwrap_or(0)
                    },
                    |p| p.cost,
                );
                if cost <= remaining_gold {
                    remaining_gold -= cost;
                    affordable_indices.insert(idx);
                    affordable_entries.push((0, idx, order));
                    if let (Some(u), Some(p)) = (u, plan) {
                        for r in &p.added_needs {
                            *running_net.entry(*r).or_default() += 1;
                        }
                        for r in &p.freed_needs {
                            *running_net.entry(*r).or_default() -= 1;
                        }
                        if industry {
                            let old_steel = legatum_core::industry::unit_steel_need(u.kind);
                            let new_steel = legatum_core::industry::unit_steel_need(p.to);
                            running_steel_demand += i32::from(new_steel) - i32::from(old_steel);
                            let old_mun = legatum_core::industry::unit_munitions_need(u.kind);
                            let new_mun = legatum_core::industry::unit_munitions_need(p.to);
                            running_munitions_delta += i32::from(new_mun) - i32::from(old_mun);
                            let old_mach = legatum_core::industry::unit_machines_need(u.kind);
                            let new_mach = legatum_core::industry::unit_machines_need(p.to);
                            running_machines_delta += i32::from(new_mach) - i32::from(old_mach);
                            adjust_chips(
                                i32::from(industry::unit_microchips_need(p.to))
                                    - i32::from(industry::unit_microchips_need(u.kind)),
                                &mut running_chips_delta,
                                &mut running_machines_delta,
                                &mut running_net,
                            );
                        }
                        if u.siege && data::SIEGE_USES_IRON && data::built_in_siege(p.to) {
                            if industry {
                                running_steel_demand -= 1;
                            } else {
                                *running_net.entry(Resource::Iron).or_default() -= 1;
                            }
                        }
                        resolved_upgrades.insert(idx, p);
                    } else if let Some(need) = u.and_then(|u| u.upgrade_need) {
                        *running_net.entry(need).or_default() += 1;
                    }
                }
            }
            Order::UpgradeSiege { unit } => {
                let cost = view
                    .units
                    .iter()
                    .find(|u| u.id == *unit && u.owner == view.me)
                    .and_then(|u| u.siege_offer.as_ref().map(|o| o.price.total))
                    .unwrap_or(0);
                if cost <= remaining_gold {
                    remaining_gold -= cost;
                    affordable_indices.insert(idx);
                    affordable_entries.push((0, idx, order));
                    if data::SIEGE_USES_IRON {
                        if industry {
                            running_steel_demand += 1;
                        } else {
                            *running_net.entry(Resource::Iron).or_default() += 1;
                        }
                    }
                }
            }
            Order::RemoveSiege { unit }
                if data::SIEGE_USES_IRON
                    && view
                        .units
                        .iter()
                        .any(|u| u.id == *unit && u.owner == view.me && u.siege) =>
            {
                if industry {
                    running_steel_demand -= 1;
                } else {
                    *running_net.entry(Resource::Iron).or_default() -= 1;
                }
            }
            _ => {}
        }
    }

    out.deployed_chip_delta = running_chips_delta;

    // Quote Phase 1 (`BuyItem`, `BuyTile`) and Phase 2 (`UpgradeAircraft`) spend orders against
    // the treasury remaining after Phase 0.
    let mut late_quoted: Vec<(u8, usize, usize, i32, &Order)> = Vec::new();
    for (idx, order) in orders.iter().enumerate() {
        if rejected.contains(&idx) {
            continue;
        }
        match order {
            Order::BuyItem { city, item } => {
                let cost = crate::purchase::buy_price(view, orders, *city, *item).unwrap_or(0);
                late_quoted.push((1, idx, idx, cost, order));
            }
            Order::BuyTile { city, tile } => {
                let cost = view
                    .cities
                    .iter()
                    .find(|c| c.id == *city)
                    .and_then(|c| c.detail.as_ref())
                    .and_then(|d| d.buyable_tiles.iter().find(|b| b.tile == *tile))
                    .map_or(0, |b| b.price);
                late_quoted.push((1, idx, idx, cost, order));
            }
            Order::UpgradeAircraft { plane, to } => {
                let cost = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == *plane && a.owner == view.me)
                    .and_then(|a| {
                        a.upgrade_options
                            .iter()
                            .find(|o| to.is_none_or(|v| o.via == v))
                            .map(|o| o.cost)
                            .or(a.upgrade_cost)
                    })
                    .unwrap_or(0);
                late_quoted.push((2, plane.0 as usize, idx, cost, order));
            }
            _ => {}
        }
    }
    late_quoted.sort_by_key(|(phase, rank, idx, _, _)| (*phase, *rank, *idx));
    for (phase, _, idx, cost, order) in late_quoted {
        if cost > remaining_gold {
            continue;
        }
        remaining_gold -= cost;
        affordable_indices.insert(idx);
        affordable_entries.push((phase, idx, order));
    }

    // 1. Replay owned cities' active builds & queue tails in city-order sequence
    // (core `rules/cities.rs:450-485`: buying the active building/wonder/improvement clears
    // `producing` and calls `advance_queue` immediately).
    let mut effective_queue: BTreeMap<CityId, Vec<ProductionItem>> = BTreeMap::new();
    let mut effective_automation: BTreeMap<CityId, Option<legatum_core::types::CityBuildFocus>> =
        BTreeMap::new();
    let mut effective_auto_queued: BTreeMap<CityId, Option<ProductionItem>> = BTreeMap::new();
    let mut running_added: BTreeMap<Resource, i32> = BTreeMap::new();
    let mut running_steel_delta: i32 = 0;
    let mut running_factories: BTreeSet<CityId> = BTreeSet::new();
    let mut running_chip_fabs: BTreeSet<CityId> = BTreeSet::new();
    let mut running_munitions_works: BTreeSet<CityId> = BTreeSet::new();
    let mut running_diverted: BTreeSet<CityId> = BTreeSet::new();
    let mut running_buildings: BTreeMap<CityId, BTreeSet<BuildingKind>> = BTreeMap::new();
    let mut bought_buildings_in_city: BTreeSet<CityId> = BTreeSet::new();
    let mut bought_tiles: BTreeSet<legatum_core::Hex> = BTreeSet::new();
    let mut mined_tiles: BTreeSet<legatum_core::Hex> = BTreeSet::new();
    let mut unfilled_exports: BTreeMap<Resource, Vec<(String, u32, i32)>> = BTreeMap::new();
    if !view.diplomacy.resource_deals.is_empty() {
        let mut rem_start: BTreeMap<Resource, i32> = BTreeMap::new();
        for sv in &view.supply {
            let exported: i32 = sv
                .supplied
                .parts
                .iter()
                .filter(|(label, v)| label.starts_with("Exported to ") && *v < 0)
                .map(|(_, v)| -*v)
                .sum();
            if exported > 0 {
                rem_start.insert(sv.resource, exported);
            }
        }
        for deal in &view.diplomacy.resource_deals {
            if deal.from != view.me
                || deal.turns_left == 0
                || deal.amount <= 0
                || !resources::is_strategic(deal.resource)
            {
                continue;
            }
            let Some(target) = view.players.iter().find(|p| p.id == deal.to) else {
                continue;
            };
            if !target.alive || crate::rel::at_war(view, deal.to) {
                continue;
            }
            let to_faction = data::faction_name(target.faction);
            // Whether a running deal's road is open is told, not read off the known roads.
            if view.diplomacy.blocked_partners.contains(&deal.to) {
                continue;
            }
            let already = rem_start.entry(deal.resource).or_default();
            let delivered_start = deal.amount.min(*already);
            *already -= delivered_start;
            let unfilled = deal.amount - delivered_start;
            if unfilled > 0 {
                unfilled_exports.entry(deal.resource).or_default().push((
                    to_faction.to_string(),
                    deal.turns_left,
                    unfilled,
                ));
            }
        }
    }
    for c in &view.cities {
        if c.owner == view.me
            && let Some(d) = &c.detail
        {
            out.effective_producing.insert(c.id, d.producing);
            effective_queue.insert(c.id, d.production_queue.clone());
            effective_automation.insert(c.id, d.build_automation);
            effective_auto_queued.insert(c.id, d.auto_queued);
            running_buildings.insert(c.id, d.buildings.iter().copied().collect());
            let has_factory = view
                .industry
                .as_ref()
                .map(|iv| iv.factory_cities.contains(&c.id))
                .unwrap_or_else(|| d.buildings.contains(&BuildingKind::Factory));
            if has_factory {
                running_factories.insert(c.id);
            }
            let has_mw = view
                .industry
                .as_ref()
                .map(|iv| iv.munitions_cities.contains(&c.id))
                .unwrap_or_else(|| d.buildings.contains(&BuildingKind::MunitionsWorks));
            if view
                .industry
                .as_ref()
                .is_some_and(|iv| iv.chip_fab_cities.contains(&c.id))
            {
                running_chip_fabs.insert(c.id);
            }
            if has_mw {
                running_munitions_works.insert(c.id);
            }
            if d.buildings.contains(&BuildingKind::HaberBoschPlant)
                || d.producing == Some(PLANT_ITEM)
            {
                running_diverted.insert(c.id);
            }
        }
    }
    let has_building = |buildings: &BTreeMap<CityId, BTreeSet<BuildingKind>>,
                        city_id: CityId,
                        required: BuildingKind|
     -> bool {
        buildings
            .get(&city_id)
            .is_some_and(|set| set.iter().any(|&b| data::building_satisfies(b, required)))
    };
    let disband_frees_spawn = |city: &legatum_core::view::CityView, item: ProductionItem| -> bool {
        let ProductionItem::Unit { unit } = item else {
            return false;
        };
        if data::is_aircraft(unit) || disbanded_units.is_empty() {
            return false;
        }
        let military = data::unit_stats(unit).military;
        let friendly =
            |owner: legatum_core::PlayerId| crate::rel::team_of(view, owner) == Some(view.team);
        let mut ring = Vec::with_capacity(7);
        ring.push(city.pos);
        ring.extend(city.pos.neighbors());
        ring.into_iter().any(|pos| {
            let Some(tile) = view.tile(pos) else {
                return false;
            };
            if !tile.visible
                || tile.terrain.and_then(|t| t.move_cost()).is_none()
                || !crate::rel::can_enter(view, unit, tile.owner, false)
            {
                return false;
            }
            let mut had_disbanded = false;
            for u in view.units.iter().filter(|u| u.pos == pos) {
                if disbanded_units.contains(&u.id) {
                    had_disbanded = true;
                } else if !(friendly(u.owner) && u.military != military) {
                    return false;
                }
            }
            had_disbanded
                && !view
                    .cities
                    .iter()
                    .any(|c| c.pos == pos && !friendly(c.owner))
        })
    };
    let tile_occupied_by_enemy = |at: legatum_core::Hex| -> bool {
        if view
            .cities
            .iter()
            .any(|c| c.owner == view.me && c.pos == at)
        {
            return false;
        }
        if view.barbarian_camps.iter().any(|camp| camp.pos == at) {
            return true;
        }
        view.units.iter().any(|u| {
            u.pos == at
                && !disbanded_units.contains(&u.id)
                && (u.owner.is_barbarian() || (u.military && crate::rel::at_war(view, u.owner)))
        })
    };
    let deposit_suppressed = |c: &legatum_core::view::CityView| -> bool {
        if c.occupied_from.is_some() {
            return true;
        }
        if !view.rule_experiments.provinces {
            return false;
        }
        let Some(d) = &c.detail else {
            return false;
        };
        if d.disposition == legatum_core::CityDisposition::Annexed {
            return false;
        }
        !view.units.iter().any(|u| {
            u.owner == view.me && u.military && u.pos == c.pos && !disbanded_units.contains(&u.id)
        })
    };
    let switch_build =
        |city_id: CityId,
         next: Option<ProductionItem>,
         eff_prod: &mut BTreeMap<CityId, Option<ProductionItem>>,
         run_net: &mut BTreeMap<Resource, i32>,
         run_steel_demand: &mut i32,
         run_munitions: &mut i32,
         run_machines: &mut i32,
         run_chips: &mut i32,
         run_steel: &mut i32,
         run_factories: &BTreeSet<CityId>,
         run_diverted: &mut BTreeSet<CityId>,
         run_buildings: &BTreeMap<CityId, BTreeSet<BuildingKind>>| {
            let prev = eff_prod.get(&city_id).copied().flatten();
            if prev == next {
                return;
            }
            for r in item_needs_for_view(view, prev) {
                *run_net.entry(r).or_default() -= 1;
            }
            for r in item_needs_for_view(view, next) {
                *run_net.entry(r).or_default() += 1;
            }
            if industry {
                if prev.is_some_and(legatum_core::industry::item_steel_need) {
                    *run_steel_demand -= 1;
                }
                if next.is_some_and(legatum_core::industry::item_steel_need) {
                    *run_steel_demand += 1;
                }
                if prev.is_some_and(legatum_core::industry::item_munitions_need) {
                    *run_munitions -= 1;
                }
                if next.is_some_and(legatum_core::industry::item_munitions_need) {
                    *run_munitions += 1;
                }
                if prev.is_some_and(legatum_core::industry::item_machines_need) {
                    *run_machines -= 1;
                }
                if next.is_some_and(legatum_core::industry::item_machines_need) {
                    *run_machines += 1;
                }
                adjust_chips(
                    i32::from(next.is_some_and(industry::item_microchips_need))
                        - i32::from(prev.is_some_and(industry::item_microchips_need)),
                    run_chips,
                    run_machines,
                    run_net,
                );
                let has_built_plant =
                    has_building(run_buildings, city_id, BuildingKind::HaberBoschPlant);
                if run_factories.contains(&city_id) && !has_built_plant {
                    if prev == Some(PLANT_ITEM)
                        && next != Some(PLANT_ITEM)
                        && run_diverted.remove(&city_id)
                    {
                        *run_steel += legatum_core::industry::STEEL_PER_FACTORY;
                    } else if prev != Some(PLANT_ITEM)
                        && next == Some(PLANT_ITEM)
                        && run_diverted.insert(city_id)
                    {
                        *run_steel -= legatum_core::industry::STEEL_PER_FACTORY;
                    }
                }
            }
            eff_prod.insert(city_id, next);
        };
    for (idx, order) in orders.iter().enumerate() {
        if rejected.contains(&idx) {
            continue;
        }
        match order {
            Order::SetProduction { city, item } if out.effective_producing.contains_key(city) => {
                effective_auto_queued.insert(*city, None);
                effective_queue.insert(*city, Vec::new());
                switch_build(
                    *city,
                    Some(*item),
                    &mut out.effective_producing,
                    &mut running_net,
                    &mut running_steel_demand,
                    &mut running_munitions_delta,
                    &mut running_machines_delta,
                    &mut running_chips_delta,
                    &mut running_steel_delta,
                    &running_factories,
                    &mut running_diverted,
                    &running_buildings,
                );
            }
            Order::SetProductionQueue { city, queue }
                if out.effective_producing.contains_key(city) =>
            {
                effective_auto_queued.insert(*city, None);
                switch_build(
                    *city,
                    queue.first().copied(),
                    &mut out.effective_producing,
                    &mut running_net,
                    &mut running_steel_demand,
                    &mut running_munitions_delta,
                    &mut running_machines_delta,
                    &mut running_chips_delta,
                    &mut running_steel_delta,
                    &running_factories,
                    &mut running_diverted,
                    &running_buildings,
                );
                effective_queue.insert(*city, queue.iter().skip(1).copied().collect());
            }
            Order::SetCityAutomation {
                city,
                focus,
                picked,
            } if out.effective_producing.contains_key(city) => {
                let prev_focus = effective_automation.get(city).copied().flatten();
                let tail = effective_queue.entry(*city).or_default();
                if prev_focus != *focus {
                    let aq = effective_auto_queued.get(city).copied().flatten();
                    if aq.is_some() && tail.last().copied() == aq {
                        tail.pop();
                    }
                    effective_auto_queued.insert(*city, None);
                }
                effective_automation.insert(*city, *focus);
                if let Some(item) = picked.filter(|_| focus.is_some()) {
                    effective_auto_queued
                        .insert(*city, (tail.last() == Some(&item)).then_some(item));
                }
            }
            Order::SetCityDisposition {
                city,
                disposition: legatum_core::CityDispositionChoice::Occupy,
            } if out.effective_producing.contains_key(city) => {
                effective_auto_queued.insert(*city, None);
                effective_queue.insert(*city, Vec::new());
                switch_build(
                    *city,
                    None,
                    &mut out.effective_producing,
                    &mut running_net,
                    &mut running_steel_demand,
                    &mut running_munitions_delta,
                    &mut running_machines_delta,
                    &mut running_chips_delta,
                    &mut running_steel_delta,
                    &running_factories,
                    &mut running_diverted,
                    &running_buildings,
                );
            }
            Order::BuyTile { city, tile } if affordable_indices.contains(&idx) => {
                let city_v = view
                    .cities
                    .iter()
                    .find(|c| c.id == *city && c.owner == view.me);
                if let Some(c) = city_v
                    && let Some(t) = view.tile(*tile)
                    && t.owner != Some(view.me)
                    && bought_tiles.insert(*tile)
                    && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                    && view.supply.iter().any(|s| s.resource == r && s.revealed)
                    && !tile_occupied_by_enemy(*tile)
                    && !deposit_suppressed(c)
                {
                    let mined = t.improvement.as_ref().is_some_and(|imp| {
                        imp.kind == legatum_core::improvements::kind_for(r) && !imp.pillaged
                    });
                    let gain = deposit_supply_gain(mined);
                    let parts = out.added_supply_parts.entry(r).or_default();
                    parts.push((format!("Buying {} deposit in {}", rname(r), c.name), gain));
                    let mut export_taken = 0;
                    if let Some(deals) = unfilled_exports.get_mut(&r) {
                        let mut left = gain;
                        for (to_faction, turns_left, rem) in deals.iter_mut() {
                            if left <= 0 {
                                break;
                            }
                            let taken = left.min(*rem);
                            if taken <= 0 {
                                continue;
                            }
                            *rem -= taken;
                            left -= taken;
                            export_taken += taken;
                            let turns_word = if *turns_left == 1 { "turn" } else { "turns" };
                            parts.push((
                                format!(
                                    "Additional export to {to_faction} ({turns_left} {turns_word})"
                                ),
                                -taken,
                            ));
                        }
                    }
                    let net_gain = gain - export_taken;
                    if net_gain > 0 {
                        *running_added.entry(r).or_default() += net_gain;
                        *out.added_supply.entry(r).or_default() += net_gain;
                    }
                }
            }
            Order::BuyItem { city, item } if affordable_indices.contains(&idx) => {
                let city_v = view
                    .cities
                    .iter()
                    .find(|c| c.id == *city && c.owner == view.me);
                let opt = city_v
                    .and_then(|c| c.detail.as_ref())
                    .and_then(|d| d.options.iter().find(|o| o.item == *item));
                for r in option_needs_for_view(view, opt, *item) {
                    *running_net.entry(r).or_default() += 1;
                }
                if industry {
                    if legatum_core::industry::item_steel_need(*item) {
                        running_steel_demand += 1;
                    }
                    if legatum_core::industry::item_munitions_need(*item) {
                        running_munitions_delta += 1;
                    }
                    if legatum_core::industry::item_machines_need(*item) {
                        running_machines_delta += 1;
                    }
                    if industry::item_microchips_need(*item) {
                        adjust_chips(
                            1,
                            &mut running_chips_delta,
                            &mut running_machines_delta,
                            &mut running_net,
                        );
                    }
                }
                let had_plant_before = city_v.is_some_and(|c| {
                    has_building(&running_buildings, c.id, BuildingKind::HaberBoschPlant)
                });
                if let Some(c) = city_v
                    && let ProductionItem::Building { building }
                    | ProductionItem::Wonder { building, .. } = *item
                    && building != BuildingKind::UpgradeWalls
                    && let Some(set) = running_buildings.get_mut(&c.id)
                {
                    let family = data::building_family(building);
                    set.retain(|&b| data::building_family(b) != family);
                    set.insert(building);
                    bought_buildings_in_city.insert(c.id);
                }
                if let Some(c) = city_v
                    && let ProductionItem::Improvement { improvement, tile } = *item
                    && let Some(t) = view.tile(tile)
                    && let Some(r) = t.resource.filter(|r| resources::is_strategic(*r))
                    && improvement == legatum_core::improvements::kind_for(r)
                    && view.supply.iter().any(|s| s.resource == r && s.revealed)
                    && (t.owner == Some(view.me) || bought_tiles.contains(&tile))
                    && !mined_tiles.contains(&tile)
                    && !tile_occupied_by_enemy(tile)
                    && !deposit_suppressed(c)
                {
                    let is_centre = view
                        .cities
                        .iter()
                        .any(|x| x.owner == view.me && x.pos == tile);
                    let already_mined = is_centre
                        || t.improvement
                            .as_ref()
                            .is_some_and(|imp| imp.kind == improvement && !imp.pillaged);
                    if !already_mined {
                        mined_tiles.insert(tile);
                        let gain = mine_supply_gain(r);
                        let parts = out.added_supply_parts.entry(r).or_default();
                        parts.push((
                            format!("Buying {} in {}", item_name(item, faction), c.name),
                            gain,
                        ));
                        let mut export_taken = 0;
                        if let Some(deals) = unfilled_exports.get_mut(&r) {
                            let mut left = gain;
                            for (to_faction, turns_left, rem) in deals.iter_mut() {
                                if left <= 0 {
                                    break;
                                }
                                let taken = left.min(*rem);
                                if taken <= 0 {
                                    continue;
                                }
                                *rem -= taken;
                                left -= taken;
                                export_taken += taken;
                                let turns_word = if *turns_left == 1 { "turn" } else { "turns" };
                                parts.push((
                                    format!(
                                        "Additional export to {to_faction} ({turns_left} {turns_word})"
                                    ),
                                    -taken,
                                ));
                            }
                        }
                        let net_gain = gain - export_taken;
                        if net_gain > 0 {
                            *running_added.entry(r).or_default() += net_gain;
                            *out.added_supply.entry(r).or_default() += net_gain;
                        }
                    }
                }
                if industry
                    && let Some(c) = city_v
                    && let Some(d) = &c.detail
                {
                    let annexed = d.disposition == legatum_core::CityDisposition::Annexed;
                    if *item == FORGE_ITEM && d.resistance == 0 && annexed {
                        let had_forge = view
                            .industry
                            .as_ref()
                            .is_some_and(|iv| iv.forge_cities.contains(&c.id));
                        if !had_forge && !running_diverted.contains(&c.id) {
                            running_steel_delta += legatum_core::industry::STEEL_PER_FORGE;
                        }
                    }
                    if *item == MUNITIONS_WORKS_ITEM
                        && !running_munitions_works.contains(&c.id)
                        && d.resistance == 0
                        && annexed
                    {
                        running_munitions_works.insert(c.id);
                    }
                    if *item == CHIP_FAB_ITEM
                        && d.resistance == 0
                        && annexed
                        && running_chip_fabs.insert(c.id)
                    {
                        out.bought_chip_fab_cities.insert(c.id);
                    }
                    if *item == FACTORY_ITEM
                        && !running_factories.contains(&c.id)
                        && d.resistance == 0
                        && annexed
                    {
                        running_factories.insert(c.id);
                    }
                    if *item == PLANT_ITEM {
                        if running_factories.contains(&c.id) && running_diverted.insert(c.id) {
                            running_steel_delta -= legatum_core::industry::STEEL_PER_FORGE;
                        }
                        if running_factories.contains(&c.id) && !had_plant_before {
                            *running_added.entry(Resource::Niter).or_default() +=
                                legatum_core::industry::NITER_PER_PLANT;
                            *out.added_supply.entry(Resource::Niter).or_default() +=
                                legatum_core::industry::NITER_PER_PLANT;
                            out.added_supply_parts
                                .entry(Resource::Niter)
                                .or_default()
                                .push((
                                    "Queued: Synthetic ammonia (Haber–Bosch)".into(),
                                    legatum_core::industry::NITER_PER_PLANT,
                                ));
                        }
                    }
                }
                if let Some(c) = city_v
                    && is_constructed_item(*item)
                {
                    let was_active =
                        out.effective_producing.get(city).copied().flatten() == Some(*item);
                    let tail = effective_queue.entry(*city).or_default();
                    if *item
                        == (ProductionItem::Building {
                            building: BuildingKind::UpgradeWalls,
                        })
                    {
                        if !was_active && let Some(pos) = tail.iter().position(|q| *q == *item) {
                            tail.remove(pos);
                        }
                    } else {
                        tail.retain(|q| *q != *item);
                    }
                    if was_active {
                        switch_build(
                            *city,
                            None,
                            &mut out.effective_producing,
                            &mut running_net,
                            &mut running_steel_demand,
                            &mut running_munitions_delta,
                            &mut running_machines_delta,
                            &mut running_chips_delta,
                            &mut running_steel_delta,
                            &running_factories,
                            &mut running_diverted,
                            &running_buildings,
                        );
                        let next_pos = tail.iter().position(|&q| {
                            let Some(d) = &c.detail else {
                                return false;
                            };
                            let q_opt = d.options.iter().find(|o| o.item == q);
                            if q_opt.is_none() && !bought_buildings_in_city.contains(&c.id) {
                                return false;
                            }
                            let raw_no_room = if let Some(opt) = q_opt {
                                opt.no_room
                            } else if let ProductionItem::Unit { unit } = q {
                                let air = data::is_aircraft(unit);
                                let mil = data::unit_stats(unit).military;
                                d.options.iter().any(|o| {
                                    matches!(
                                        o.item,
                                        ProductionItem::Unit { unit: u }
                                            if data::is_aircraft(u) == air
                                                && (air || data::unit_stats(u).military == mil)
                                    ) && o.no_room
                                })
                            } else {
                                false
                            };
                            if raw_no_room && !disband_frees_spawn(c, q) {
                                return false;
                            }
                            if let Some(b) = q_opt.and_then(|o| o.resource_blocker.as_deref())
                                && (b.starts_with("This city's ")
                                    || b.contains("Combustion reveals Oil")
                                    || (b.starts_with("Needs a working Factory")
                                        && !running_factories.contains(&c.id)))
                            {
                                return false;
                            }
                            match q {
                                ProductionItem::Building { building }
                                | ProductionItem::Wonder { building, .. } => {
                                    if building == BuildingKind::UpgradeWalls {
                                        if !c.walls
                                            && !has_building(
                                                &running_buildings,
                                                c.id,
                                                BuildingKind::Walls,
                                            )
                                        {
                                            return false;
                                        }
                                    } else {
                                        if has_building(&running_buildings, c.id, building) {
                                            return false;
                                        }
                                        if let Some(pred) = data::building_predecessor(building)
                                            && !running_buildings
                                                .get(&c.id)
                                                .is_some_and(|set| set.contains(&pred))
                                        {
                                            return false;
                                        }
                                        if building == BuildingKind::FertilizerWorks
                                            && !has_building(
                                                &running_buildings,
                                                c.id,
                                                BuildingKind::Mill,
                                            )
                                        {
                                            return false;
                                        }
                                        if building == BuildingKind::HaberBoschPlant
                                            && !running_factories.contains(&c.id)
                                        {
                                            return false;
                                        }
                                        if c.population
                                            < view
                                                .rule_experiments
                                                .building_min_population(building)
                                        {
                                            return false;
                                        }
                                        if let Some((req, count)) =
                                            data::great_work_requirement(building)
                                        {
                                            if !has_building(&running_buildings, c.id, req) {
                                                return false;
                                            }
                                            let owned = running_buildings
                                                .keys()
                                                .filter(|&&cid| {
                                                    has_building(&running_buildings, cid, req)
                                                })
                                                .count();
                                            if owned < count {
                                                return false;
                                            }
                                        }
                                    }
                                }
                                ProductionItem::Unit { unit } => {
                                    if industry
                                        && legatum_core::industry::unit_machines_need(unit)
                                        && !running_factories.contains(&c.id)
                                    {
                                        return false;
                                    }
                                    if unit == UnitKind::Settler && c.population < 2 {
                                        return false;
                                    }
                                }
                                _ => {}
                            }
                            if industry && q == PLANT_ITEM {
                                let Some(iv) = &view.industry else {
                                    return false;
                                };
                                if !running_factories.contains(&c.id) {
                                    return false;
                                }
                                let diverted = if running_diverted.contains(&c.id) {
                                    0
                                } else {
                                    legatum_core::industry::STEEL_PER_FORGE
                                };
                                let steel_committed = iv.steel_direct_used
                                    + iv.steel_reserved
                                    + running_steel_demand
                                    + iv.machines_used
                                    + iv.machines_reserved
                                    + running_machines_delta;
                                return (iv.steel_supply + running_steel_delta) - diverted
                                    >= steel_committed;
                            }
                            let is_steel = industry && legatum_core::industry::item_steel_need(q);
                            let is_munitions =
                                industry && legatum_core::industry::item_munitions_need(q);
                            let is_machines =
                                industry && legatum_core::industry::item_machines_need(q);
                            let needs = option_needs_for_view(view, q_opt, q);
                            if is_steel && let Some(iv) = &view.industry {
                                let steel_committed = iv.steel_direct_used
                                    + iv.steel_reserved
                                    + running_steel_demand
                                    + iv.machines_used
                                    + iv.machines_reserved
                                    + running_machines_delta;
                                if iv.steel_supply + running_steel_delta - steel_committed <= 0 {
                                    return false;
                                }
                            }
                            let pending = || {
                                out.effective_producing
                                    .iter()
                                    .filter(|(id, item)| **id != c.id && **item == Some(q))
                                    .count() as i32
                            };
                            if industry && q == MUNITIONS_WORKS_ITEM {
                                let Some(iv) = &view.industry else {
                                    return false;
                                };
                                let available = |r| {
                                    view.supply
                                        .iter()
                                        .find(|s| s.resource == r && s.revealed)
                                        .map_or(0, |sv| {
                                            sv.spare + running_added.get(&r).copied().unwrap_or(0)
                                                - running_net.get(&r).copied().unwrap_or(0)
                                        })
                                };
                                let spare = (running_munitions_works.len() as i32 + pending())
                                    * MUNITIONS_PER_WORKS
                                    - iv.munitions_used
                                    - iv.munitions_reserved
                                    - running_munitions_delta;
                                return industry::works_blocker(
                                    available(Resource::Niter),
                                    available(Resource::Coal),
                                    spare,
                                )
                                .is_none();
                            }
                            if is_munitions {
                                if let Some(iv) = &view.industry {
                                    let mw_spare = running_munitions_works.len() as i32
                                        * MUNITIONS_PER_WORKS
                                        - (iv.munitions_used
                                            + iv.munitions_reserved
                                            + running_munitions_delta);
                                    if mw_spare <= 0 {
                                        return false;
                                    }
                                }
                                for r in [Resource::Niter, Resource::Coal] {
                                    let Some(sv) = view.supply.iter().find(|s| s.resource == r)
                                    else {
                                        return false;
                                    };
                                    let avail = sv.spare
                                        + running_added.get(&r).copied().unwrap_or(0)
                                        - running_net.get(&r).copied().unwrap_or(0);
                                    if !sv.revealed || avail <= 0 {
                                        return false;
                                    }
                                }
                            }
                            if industry && (industry::item_microchips_need(q) || q == CHIP_FAB_ITEM)
                            {
                                let Some(iv) = &view.industry else {
                                    return false;
                                };
                                let mut inputs = chip_inputs(
                                    iv,
                                    running_chips_delta,
                                    out.deployed_chip_delta,
                                    running_machines_delta,
                                    running_steel_demand - running_steel_delta,
                                );
                                inputs.fabs = running_chip_fabs.len() as i32;
                                inputs.factories += (running_factories.len() as i32
                                    - iv.factory_cities.len() as i32)
                                    * industry::MACHINES_PER_FACTORY;
                                inputs.silicon +=
                                    running_added.get(&Resource::Silicon).copied().unwrap_or(0);
                                inputs.oil +=
                                    running_added.get(&Resource::Oil).copied().unwrap_or(0);
                                if q == CHIP_FAB_ITEM {
                                    return inputs.new_fab_blocker(pending()).is_none();
                                }
                                if inputs.capacity()
                                    <= iv.microchips_used
                                        + iv.microchips_reserved
                                        + running_chips_delta
                                {
                                    return false;
                                }
                            }
                            if is_machines {
                                let oil_view =
                                    view.supply.iter().find(|s| s.resource == Resource::Oil);
                                let oil_revealed = oil_view.is_some_and(|s| s.revealed)
                                    || view.research.known.contains(&TechId::Combustion);
                                if !oil_revealed {
                                    return false;
                                }
                                let avail_oil = oil_view.map_or(0, |s| s.spare)
                                    + running_added.get(&Resource::Oil).copied().unwrap_or(0)
                                    - running_net.get(&Resource::Oil).copied().unwrap_or(0);
                                if avail_oil <= 0 {
                                    return false;
                                }
                                if let Some(iv) = &view.industry {
                                    let factory_spare = running_factories.len() as i32
                                        - (iv.machines_used
                                            + iv.machines_reserved
                                            + running_machines_delta);
                                    let avail_steel = (iv.steel_supply + running_steel_delta)
                                        - (iv.steel_direct_used
                                            + iv.steel_reserved
                                            + running_steel_demand
                                            + iv.machines_used
                                            + iv.machines_reserved
                                            + running_machines_delta);
                                    if factory_spare <= 0 || avail_steel <= 0 {
                                        return false;
                                    }
                                }
                            }
                            for r in needs {
                                if is_machines && r == Resource::Oil {
                                    continue;
                                }
                                if is_munitions && matches!(r, Resource::Niter | Resource::Coal) {
                                    continue;
                                }
                                let Some(sv) = view.supply.iter().find(|s| s.resource == r) else {
                                    return false;
                                };
                                let avail = sv.spare + running_added.get(&r).copied().unwrap_or(0)
                                    - running_net.get(&r).copied().unwrap_or(0);
                                if !sv.revealed || avail <= 0 {
                                    return false;
                                }
                            }
                            true
                        });
                        if let Some(pos) = next_pos {
                            let next_item = tail.remove(pos);
                            if effective_auto_queued.get(city).copied().flatten() == Some(next_item)
                            {
                                effective_auto_queued.insert(*city, None);
                            }
                            switch_build(
                                *city,
                                Some(next_item),
                                &mut out.effective_producing,
                                &mut running_net,
                                &mut running_steel_demand,
                                &mut running_munitions_delta,
                                &mut running_machines_delta,
                                &mut running_chips_delta,
                                &mut running_steel_delta,
                                &running_factories,
                                &mut running_diverted,
                                &running_buildings,
                            );
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out.microchips_delta = running_chips_delta;
    for c in &view.cities {
        if c.owner != view.me {
            continue;
        }
        let Some(d) = &c.detail else {
            continue;
        };
        let start_item = d.producing;
        let end_item = out.effective_producing.get(&c.id).copied().flatten();
        if start_item == end_item {
            continue;
        }
        let start_needs = item_needs_for_view(view, start_item);
        if !start_needs.is_empty() {
            out.replaced_cities.insert(c.id);
            for start_need in start_needs {
                *out.net.entry(start_need).or_default() -= 1;
            }
        }
        if let Some(item) = end_item {
            for end_need in item_needs_for_view(view, Some(item)) {
                *out.net.entry(end_need).or_default() += 1;
                *out.queued.entry(end_need).or_default() += 1;
                out.entries.push((
                    end_need,
                    UsedEntry {
                        label: format!("Queued: {} in {}", item_name(&item, faction), c.name),
                        count: 1,
                        targets: vec![SupplyTarget::City {
                            id: c.id.0,
                            hex: c.pos,
                        }],
                        idle: None,
                    },
                ));
            }
        }
        if industry {
            if start_item.is_some_and(legatum_core::industry::item_steel_need) {
                out.steel_demand_delta -= 1;
            }
            if end_item.is_some_and(legatum_core::industry::item_steel_need) {
                out.steel_demand_delta += 1;
            }
            if start_item.is_some_and(legatum_core::industry::item_munitions_need) {
                out.munitions_delta -= 1;
            }
            if end_item.is_some_and(legatum_core::industry::item_munitions_need) {
                out.munitions_delta += 1;
            }
            if start_item.is_some_and(legatum_core::industry::item_machines_need) {
                out.machines_delta -= 1;
            }
            if end_item.is_some_and(legatum_core::industry::item_machines_need) {
                out.machines_delta += 1;
            }
        }
    }

    // 2. Unit & aircraft disbands freeing existing supply (first action per unit wins).
    let mut acted: BTreeSet<UnitId> = BTreeSet::new();
    for (idx, order) in orders.iter().enumerate() {
        let Some(unit_id) = crate::plan::unit_action(order) else {
            continue;
        };
        if !acted.insert(unit_id) || rejected.contains(&idx) {
            continue;
        }
        if !matches!(order, Order::DisbandUnit { .. }) {
            continue;
        }
        if let Some(u) = view
            .units
            .iter()
            .find(|u| u.id == unit_id && u.owner == view.me)
        {
            let name = unit_name(u.kind, faction);
            let target = vec![SupplyTarget::Unit {
                id: u.id.0,
                hex: u.pos,
            }];
            for need in unit_needs_for_view(view, u.kind) {
                *out.net.entry(need).or_default() -= 1;
                *out.freed.entry(need).or_default() += 1;
                out.entries.push((
                    need,
                    UsedEntry {
                        label: format!("Disbanding {name}"),
                        count: -1,
                        targets: target.clone(),
                        idle: None,
                    },
                ));
            }
            if industry {
                if legatum_core::industry::unit_steel_need(u.kind) {
                    out.steel_demand_delta -= 1;
                }
                if legatum_core::industry::unit_munitions_need(u.kind) {
                    out.munitions_delta -= 1;
                }
                if legatum_core::industry::unit_machines_need(u.kind) {
                    out.machines_delta -= 1;
                }
            }
            if u.siege && data::SIEGE_USES_IRON {
                if industry {
                    out.steel_demand_delta -= 1;
                } else {
                    *out.net.entry(Resource::Iron).or_default() -= 1;
                    *out.freed.entry(Resource::Iron).or_default() += 1;
                    out.entries.push((
                        Resource::Iron,
                        UsedEntry {
                            label: format!("Disbanding {name} (Siege)"),
                            count: -1,
                            targets: target,
                            idle: None,
                        },
                    ));
                }
            }
        } else if let Some(a) = view
            .aircraft
            .iter()
            .find(|a| a.id == unit_id && a.owner == view.me)
        {
            let needs = unit_needs_for_view(view, a.kind);
            if !needs.is_empty() {
                let hangar = view.cities.iter().find(|c| c.id == a.city);
                let name = unit_name(a.kind, faction);
                for need in needs {
                    *out.net.entry(need).or_default() -= 1;
                    *out.freed.entry(need).or_default() += 1;
                    out.entries.push((
                        need,
                        UsedEntry {
                            label: match hangar {
                                Some(h) => format!("Disbanding {name} in {}", h.name),
                                None => format!("Disbanding {name}"),
                            },
                            count: -1,
                            targets: hangar
                                .map(|h| {
                                    vec![SupplyTarget::Air {
                                        id: a.id.0,
                                        hex: h.pos,
                                    }]
                                })
                                .unwrap_or_default(),
                            idle: None,
                        },
                    ));
                }
            }
            if industry && legatum_core::industry::unit_munitions_need(a.kind) {
                out.munitions_delta -= 1;
            }
            if industry && legatum_core::industry::unit_machines_need(a.kind) {
                out.machines_delta -= 1;
            }
        }
    }

    // Removed Siege frees its Iron (or Steel in Industry mode).
    if data::SIEGE_USES_IRON {
        for (idx, order) in orders.iter().enumerate() {
            let Order::RemoveSiege { unit } = order else {
                continue;
            };
            let first = orders
                .iter()
                .position(|o| crate::plan::unit_action(o) == Some(*unit));
            if first != Some(idx) || rejected.contains(&idx) {
                continue;
            }
            let Some(u) = view
                .units
                .iter()
                .find(|u| u.id == *unit && u.owner == view.me && u.siege)
            else {
                continue;
            };
            if industry {
                out.steel_demand_delta -= 1;
            } else {
                *out.net.entry(Resource::Iron).or_default() -= 1;
                *out.freed.entry(Resource::Iron).or_default() += 1;
                out.entries.push((
                    Resource::Iron,
                    UsedEntry {
                        label: format!("Removing Siege from {}", unit_name(u.kind, faction)),
                        count: -1,
                        targets: vec![SupplyTarget::Unit {
                            id: u.id.0,
                            hex: u.pos,
                        }],
                        idle: None,
                    },
                ));
            }
        }
    }

    // 3. Apply valid affordable spend orders computed above.
    for (_, idx, order) in affordable_entries {
        match order {
            Order::UpgradeUnit { unit } => {
                let Some(u) = view
                    .units
                    .iter()
                    .find(|u| u.id == *unit && u.owner == view.me)
                else {
                    continue;
                };
                let plan = resolved_upgrades.get(&idx);
                let to = plan
                    .map(|p| p.to)
                    .or(u.upgrade_to)
                    .or(data::unit_stats(u.kind).upgrades_to);
                let u_name = unit_name(u.kind, faction);
                let label = match to {
                    Some(t) => format!("Upgrading {u_name} to {}", unit_name(t, faction)),
                    None => format!("Upgrading {u_name}"),
                };
                let target = vec![SupplyTarget::Unit {
                    id: u.id.0,
                    hex: u.pos,
                }];
                if let Some(p) = plan {
                    if industry {
                        let old_steel = legatum_core::industry::unit_steel_need(u.kind);
                        let new_steel = legatum_core::industry::unit_steel_need(p.to);
                        out.steel_demand_delta += i32::from(new_steel) - i32::from(old_steel);
                        let old_mun = legatum_core::industry::unit_munitions_need(u.kind);
                        let new_mun = legatum_core::industry::unit_munitions_need(p.to);
                        out.munitions_delta += i32::from(new_mun) - i32::from(old_mun);
                        let old_mach = legatum_core::industry::unit_machines_need(u.kind);
                        let new_mach = legatum_core::industry::unit_machines_need(p.to);
                        out.machines_delta += i32::from(new_mach) - i32::from(old_mach);
                    }
                    for &need in &p.added_needs {
                        *out.net.entry(need).or_default() += 1;
                        *out.queued.entry(need).or_default() += 1;
                        out.entries.push((
                            need,
                            UsedEntry {
                                label: label.clone(),
                                count: 1,
                                targets: target.clone(),
                                idle: None,
                            },
                        ));
                    }
                    for &old_need in &p.freed_needs {
                        *out.net.entry(old_need).or_default() -= 1;
                        *out.freed.entry(old_need).or_default() += 1;
                        out.entries.push((
                            old_need,
                            UsedEntry {
                                label: label.clone(),
                                count: -1,
                                targets: target.clone(),
                                idle: None,
                            },
                        ));
                    }
                } else if let Some(need) = u.upgrade_need {
                    *out.net.entry(need).or_default() += 1;
                    *out.queued.entry(need).or_default() += 1;
                    out.entries.push((
                        need,
                        UsedEntry {
                            label: label.clone(),
                            count: 1,
                            targets: target.clone(),
                            idle: None,
                        },
                    ));
                }
                if u.siege && data::SIEGE_USES_IRON && to.is_some_and(data::built_in_siege) {
                    if industry {
                        out.steel_demand_delta -= 1;
                    } else {
                        *out.net.entry(Resource::Iron).or_default() -= 1;
                        *out.freed.entry(Resource::Iron).or_default() += 1;
                        out.entries.push((
                            Resource::Iron,
                            UsedEntry {
                                label: format!("{label} (built-in Siege)"),
                                count: -1,
                                targets: target,
                                idle: None,
                            },
                        ));
                    }
                }
            }
            Order::UpgradeSiege { unit } => {
                if !data::SIEGE_USES_IRON {
                    continue;
                }
                if industry {
                    out.steel_demand_delta += 1;
                    continue;
                }
                let u = view
                    .units
                    .iter()
                    .find(|u| u.id == *unit && u.owner == view.me);
                let u_name = u
                    .map(|u| unit_name(u.kind, faction))
                    .unwrap_or_else(|| "Unit".into());
                *out.net.entry(Resource::Iron).or_default() += 1;
                *out.queued.entry(Resource::Iron).or_default() += 1;
                out.entries.push((
                    Resource::Iron,
                    UsedEntry {
                        label: format!("Equipping Siege on {u_name}"),
                        count: 1,
                        targets: u
                            .map(|u| {
                                vec![SupplyTarget::Unit {
                                    id: u.id.0,
                                    hex: u.pos,
                                }]
                            })
                            .unwrap_or_default(),
                        idle: None,
                    },
                ));
            }
            Order::BuyItem { city, item } => {
                let c = view
                    .cities
                    .iter()
                    .find(|c| c.id == *city && c.owner == view.me);
                if industry {
                    if legatum_core::industry::item_steel_need(*item) {
                        out.steel_demand_delta += 1;
                    }
                    if legatum_core::industry::item_munitions_need(*item) {
                        out.munitions_delta += 1;
                    }
                    if legatum_core::industry::item_machines_need(*item) {
                        out.machines_delta += 1;
                    }
                }
                if industry
                    && *item == FORGE_ITEM
                    && let Some(city_v) = c
                    && let Some(d) = &city_v.detail
                {
                    let already_forge = view
                        .industry
                        .as_ref()
                        .map(|iv| iv.forge_cities.contains(&city_v.id))
                        .unwrap_or_else(|| data::has_building(&d.buildings, BuildingKind::Forge));
                    let annexed = d.disposition == legatum_core::CityDisposition::Annexed;
                    if !already_forge && d.resistance == 0 && annexed {
                        out.bought_forge_cities.insert(city_v.id);
                    }
                }
                if industry
                    && *item == MUNITIONS_WORKS_ITEM
                    && let Some(city_v) = c
                    && let Some(d) = &city_v.detail
                {
                    let already_mw = view
                        .industry
                        .as_ref()
                        .map(|iv| iv.munitions_cities.contains(&city_v.id))
                        .unwrap_or_else(|| d.buildings.contains(&BuildingKind::MunitionsWorks));
                    let annexed = d.disposition == legatum_core::CityDisposition::Annexed;
                    if !already_mw && d.resistance == 0 && annexed {
                        out.bought_munitions_works_cities.insert(city_v.id);
                    }
                }
                if industry
                    && *item == FACTORY_ITEM
                    && let Some(city_v) = c
                    && let Some(d) = &city_v.detail
                {
                    let already_factory = view
                        .industry
                        .as_ref()
                        .map(|iv| iv.factory_cities.contains(&city_v.id))
                        .unwrap_or_else(|| d.buildings.contains(&BuildingKind::Factory));
                    let annexed = d.disposition == legatum_core::CityDisposition::Annexed;
                    if !already_factory && d.resistance == 0 && annexed {
                        out.bought_factory_cities.insert(city_v.id);
                    }
                }
                if industry
                    && *item == PLANT_ITEM
                    && let Some(city_v) = c
                {
                    out.bought_plant_cities.insert(city_v.id);
                }
                let option = c
                    .and_then(|city_v| city_v.detail.as_ref())
                    .and_then(|d| d.options.iter().find(|o| o.item == *item));
                let needs = option_needs_for_view(view, option, *item);
                if needs.is_empty() {
                    continue;
                }
                for need in needs {
                    *out.net.entry(need).or_default() += 1;
                    *out.queued.entry(need).or_default() += 1;
                    out.entries.push((
                        need,
                        UsedEntry {
                            label: match c {
                                Some(city_v) => {
                                    format!(
                                        "Buying {} in {}",
                                        item_name(item, faction),
                                        city_v.name
                                    )
                                }
                                None => format!("Buying {}", item_name(item, faction)),
                            },
                            count: 1,
                            targets: c
                                .map(|city_v| {
                                    vec![SupplyTarget::City {
                                        id: city_v.id.0,
                                        hex: city_v.pos,
                                    }]
                                })
                                .unwrap_or_default(),
                            idle: None,
                        },
                    ));
                }
            }
            Order::UpgradeAircraft { plane, to } => {
                let Some(a) = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == *plane && a.owner == view.me)
                else {
                    continue;
                };
                let option = a
                    .upgrade_options
                    .iter()
                    .find(|o| to.is_none_or(|v| o.via == v));
                if industry && let Some(opt) = option {
                    out.microchips_delta += i32::from(industry::unit_microchips_need(opt.to))
                        - i32::from(industry::unit_microchips_need(a.kind));
                    out.machines_delta += i32::from(industry::unit_machines_need(opt.to))
                        - i32::from(industry::unit_machines_need(a.kind));
                    out.munitions_delta +=
                        i32::from(legatum_core::industry::unit_munitions_need(opt.to))
                            - i32::from(legatum_core::industry::unit_munitions_need(a.kind));
                }
                let old_needs = unit_needs_for_view(view, a.kind);
                let new_needs = option
                    .map(|o| unit_needs_for_view(view, o.to))
                    .unwrap_or_default();
                let hangar = view.cities.iter().find(|c| c.id == a.city);
                let target = hangar
                    .map(|h| {
                        vec![SupplyTarget::Air {
                            id: a.id.0,
                            hex: h.pos,
                        }]
                    })
                    .unwrap_or_default();
                let p_name = unit_name(a.kind, faction);
                let label = match option {
                    Some(opt) => format!("Upgrading {p_name} to {}", unit_name(opt.to, faction)),
                    None => format!("Upgrading {p_name}"),
                };
                for need in &new_needs {
                    if !old_needs.contains(need) {
                        *out.net.entry(*need).or_default() += 1;
                        *out.queued.entry(*need).or_default() += 1;
                        out.entries.push((
                            *need,
                            UsedEntry {
                                label: label.clone(),
                                count: 1,
                                targets: target.clone(),
                                idle: None,
                            },
                        ));
                    }
                }
                for need in &old_needs {
                    if !new_needs.contains(need) {
                        *out.net.entry(*need).or_default() -= 1;
                        *out.freed.entry(*need).or_default() += 1;
                        out.entries.push((
                            *need,
                            UsedEntry {
                                label: label.clone(),
                                count: -1,
                                targets: target.clone(),
                                idle: None,
                            },
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(iv) = &view.industry {
        let batches = batch_delta(iv, out.microchips_delta);
        out.machines_delta += batches;
        if batches != 0 {
            for (resource, count) in [
                (Resource::Silicon, batches),
                (
                    Resource::Oil,
                    batches * industry::oil_per_batch(iv.nuclear_fission),
                ),
            ] {
                *out.net.entry(resource).or_default() += count;
                if count > 0 {
                    *out.queued.entry(resource).or_default() += count;
                } else {
                    *out.freed.entry(resource).or_default() -= count;
                }
                out.entries.push((
                    resource,
                    UsedEntry {
                        label: "Chip Fabs".into(),
                        count,
                        targets: vec![],
                        idle: None,
                    },
                ));
            }
        }
    }
    if industry {
        for c in &view.cities {
            if c.owner != view.me {
                continue;
            }
            let Some(d) = &c.detail else {
                continue;
            };
            let working_start = view
                .industry
                .as_ref()
                .map(|iv| iv.forge_cities.contains(&c.id))
                .unwrap_or_else(|| data::has_building(&d.buildings, BuildingKind::Forge));
            let working_end = working_start || out.bought_forge_cities.contains(&c.id);
            let has_built_plant = d.buildings.contains(&BuildingKind::HaberBoschPlant);
            let start_diverted = has_built_plant || d.producing == Some(PLANT_ITEM);
            let end_diverted = has_built_plant
                || out.bought_plant_cities.contains(&c.id)
                || out.effective_producing.get(&c.id).copied().flatten() == Some(PLANT_ITEM);
            let start_steel = if working_start && !start_diverted {
                legatum_core::industry::STEEL_PER_FORGE
            } else {
                0
            };
            let end_steel = if working_end && !end_diverted {
                legatum_core::industry::STEEL_PER_FORGE
            } else {
                0
            };
            out.steel_supply_delta += end_steel - start_steel;
        }
    }
    out
}

/// Mirror TS `whereToBuild.ts::blockerChip` + `SupplyChips.tsx::supplyChip`: return true only
/// when `blocker` actually attributes the refusal to `target` (never blame Oil for a Steel/Factory
/// bottleneck on Machines, and never blame a raw resource for a local "Needs a working Factory").
fn blocker_blames_resource(blocker: &str, need: Option<Resource>, target: Resource) -> bool {
    if let Some(rest) = blocker.strip_prefix("This city's ")
        && let Some((_, tail)) = rest.split_once(" is idle (no ")
        && let Some((res_name, _)) = tail.split_once(')')
    {
        return rname(target) == res_name;
    }
    if blocker.starts_with("Needs a working Factory") || blocker.contains("Microchip") {
        return false;
    }
    if blocker
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == "Machines")
    {
        return target == Resource::Oil && blocker.contains("Oil");
    }
    need == Some(target)
}

/// TS `supplyChip`.
pub fn supply_chip(view: &PlayerView, s: &SupplyView) -> SupplyChip {
    supply_chip_with_orders(view, s, &[], &[])
}

/// TS `supplyChip` accounting for pending orders queued this turn.
pub fn supply_chip_with_orders(
    view: &PlayerView,
    s: &SupplyView,
    orders: &[Order],
    errors: &[OrderError],
) -> SupplyChip {
    let pending = (!orders.is_empty()).then(|| pending_supply(view, orders, errors));
    let effective = pending
        .as_ref()
        .map_or_else(|| s.clone(), |p| p.effective_view(s));
    let delta = pending
        .as_ref()
        .and_then(|p| p.net.get(&s.resource).copied())
        .unwrap_or(0);
    let added = pending
        .as_ref()
        .and_then(|p| p.added_supply.get(&s.resource).copied())
        .unwrap_or(0);
    let queued = pending
        .as_ref()
        .and_then(|p| p.queued.get(&s.resource).copied())
        .unwrap_or(0);
    let freed = pending
        .as_ref()
        .and_then(|p| p.freed.get(&s.resource).copied())
        .unwrap_or(0);
    let industry = is_industry(view);
    let blocked_build = view.cities.iter().any(|c| {
        c.owner == view.me
            && c.detail.as_ref().is_some_and(|d| {
                d.options.iter().any(|o| {
                    let Some(p) = &pending else {
                        return o.resource_blocker.as_deref().is_some_and(|b| {
                            blocker_blames_resource(b, o.supply_need, s.resource)
                        });
                    };
                    let cur_item = p.effective_producing.get(&c.id).copied().flatten();
                    if cur_item == Some(o.item) {
                        return false;
                    }
                    if let Some(b) = &o.resource_blocker
                        && (b.starts_with("This city's ")
                            || b.starts_with("Needs a working Factory")
                            || b.contains("Combustion reveals Oil"))
                    {
                        return blocker_blames_resource(b, o.supply_need, s.resource);
                    }
                    let is_machines =
                        industry && legatum_core::industry::item_machines_need(o.item);
                    if is_machines && s.resource == Resource::Oil {
                        let start_machines = i32::from(
                            d.producing
                                .is_some_and(legatum_core::industry::item_machines_need),
                        );
                        let cur_machines = i32::from(
                            cur_item.is_some_and(legatum_core::industry::item_machines_need),
                        );
                        let has_built_plant = d.buildings.contains(&BuildingKind::HaberBoschPlant);
                        let start_steel_rel =
                            i32::from(d.producing == Some(PLANT_ITEM) && !has_built_plant);
                        let cur_steel_rel = i32::from(
                            cur_item == Some(PLANT_ITEM)
                                && !has_built_plant
                                && !p.bought_plant_cities.contains(&c.id),
                        );
                        if p.machines_delta == 0
                            && p.steel_supply_delta == 0
                            && delta == 0
                            && added == 0
                            && start_machines == cur_machines
                            && start_steel_rel == cur_steel_rel
                        {
                            return o.resource_blocker.as_deref().is_some_and(|b| {
                                blocker_blames_resource(b, o.supply_need, s.resource)
                            });
                        }
                        if let Some(iv) = &view.industry {
                            let avail_steel =
                                (iv.steel_supply + p.steel_supply_delta + cur_steel_rel).max(0)
                                    - (iv.machines_used + iv.machines_reserved + p.machines_delta)
                                    + cur_machines;
                            // Match core `industry::machines_shortage`: Steel is checked before Oil,
                            // so Oil is blamed only when Steel is spare and Oil is the binding limit.
                            if avail_steel <= 0 {
                                return false;
                            }
                        }
                        return effective.spare + cur_machines <= 0;
                    }
                    let needs = option_needs_for_view(view, Some(o), o.item);
                    if !needs.contains(&s.resource) {
                        return o.resource_blocker.as_deref().is_some_and(|b| {
                            blocker_blames_resource(b, o.supply_need, s.resource)
                        });
                    }
                    let start_own =
                        i32::from(item_needs_for_view(view, d.producing).contains(&s.resource));
                    let cur_own =
                        i32::from(item_needs_for_view(view, cur_item).contains(&s.resource));
                    if delta == 0 && added == 0 && start_own == cur_own {
                        return o.resource_blocker.as_deref().is_some_and(|b| {
                            blocker_blames_resource(b, o.supply_need, s.resource)
                        });
                    }
                    effective.spare + cur_own <= 0
                })
            })
    });
    let upgrade_short = if delta == 0 {
        blocked_upgrade(view, s.resource)
    } else {
        let busy: BTreeSet<UnitId> = orders
            .iter()
            .filter_map(|o| match o {
                Order::UpgradeUnit { unit } | Order::DisbandUnit { unit } => Some(*unit),
                _ => None,
            })
            .collect();
        view.units.iter().any(|u| {
            if u.owner != view.me || u.upgrade_need != Some(s.resource) || busy.contains(&u.id) {
                return false;
            }
            if effective.spare > 0 {
                return false;
            }
            let Some(to) = u.upgrade_to.or(data::unit_stats(u.kind).upgrades_to) else {
                return false;
            };
            data::unit_stats(to)
                .requires
                .is_none_or(|t| view.research.known.contains(&t))
        })
    };
    let is_short = !effective.idle.is_empty();
    let short = effective.used.total > effective.supplied.total
        || is_short
        || (effective.spare <= 0 && (blocked_build || upgrade_short));
    let missing = is_missing(view, &effective);
    SupplyChip {
        resource: s.resource,
        name: rname(s.resource).into(),
        short,
        missing,
        summary: if missing {
            missing_line(view, &effective)
        } else {
            format!(
                "{}.",
                supply_summary_with_pending(&effective, Some(view), queued, freed)
            )
        },
        idle: effective.idle.len(),
    }
}

/// Everything the supply tip shows (TS `SupplyTip` with the chip's arguments), as data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplyTip {
    pub chip: SupplyChip,
    pub at_work: i32,
    pub missing: Option<MissingNote>,
    pub users: Vec<UsedEntry>,
    pub held: Vec<UsedEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queued: Vec<UsedEntry>,
    pub idle: Vec<IdleEntry>,
    pub spare: i32,
    pub spare_text: String,
    pub deposits: Breakdown,
    pub signed: Vec<String>,
    pub no_deposit: Option<String>,
    pub rule: String,
}

/// TS `SupplyTip`'s content for one revealed supply.
pub fn supply_tip(view: &PlayerView, s: &SupplyView) -> SupplyTip {
    supply_tip_with_orders(view, s, &[], &[])
}

/// TS `SupplyTip`'s content for one revealed supply, accounting for pending orders this turn.
pub fn supply_tip_with_orders(
    view: &PlayerView,
    s: &SupplyView,
    orders: &[Order],
    errors: &[OrderError],
) -> SupplyTip {
    let pending = (!orders.is_empty()).then(|| pending_supply(view, orders, errors));
    let effective = pending
        .as_ref()
        .map_or_else(|| s.clone(), |p| p.effective_view(s));
    let faction = me_faction(view);
    let chip = supply_chip_with_orders(view, s, orders, errors);
    let raw_held = held_entries(view, &effective);
    let held = match &pending {
        Some(p) if !p.replaced_cities.is_empty() => raw_held
            .into_iter()
            .filter(|e| {
                !e.targets.iter().any(|t| match t {
                    SupplyTarget::City { id, .. } => p.replaced_cities.contains(&CityId(*id)),
                    _ => false,
                })
            })
            .collect(),
        _ => raw_held,
    };
    let queued = match &pending {
        Some(p) => p
            .entries
            .iter()
            .filter(|(r, _)| *r == s.resource)
            .map(|(_, e)| e.clone())
            .collect(),
        None => Vec::new(),
    };
    SupplyTip {
        no_deposit: no_deposit_text(&effective, chip.missing),
        missing: chip.missing.then(|| missing_note(view, &effective)),
        chip,
        at_work: supply_at_work(&effective),
        users: used_entries(view, &effective),
        held,
        queued,
        idle: idle_entries(view, &effective),
        spare: effective.spare.max(0),
        spare_text: spare_text_in(
            &effective,
            Some(view.research.era),
            faction,
            is_industry(view),
            Some(view),
        ),
        deposits: deposit_rows(&effective, view, faction),
        signed: signed_rows(&effective),
        rule: supply_rule_text(s.resource, faction),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_reads_with_or_and_a_count_comes_off() {
        assert_eq!(
            as_choice("Musketmen, Arquebusiers, Cuirassiers and Banks"),
            "Musketmen, Arquebusiers, Cuirassiers or Banks"
        );
        assert_eq!(
            as_choice("Banks and gunpowder units, from"),
            "Banks and gunpowder units, from"
        );
        assert_eq!(strip_count("Musketman ×3"), "Musketman");
        assert_eq!(strip_count("Spearman with Siege"), "Spearman with Siege");
    }

    #[test]
    fn the_fix_and_the_rule_name_the_works() {
        assert_eq!(
            fix_clause(Resource::Oil, true, None),
            "Bring another Oil deposit inside your borders, or build an Oil Well on one for +1 Oil."
        );
        assert_eq!(
            fix_clause(Resource::Oil, false, None),
            "Bring an Oil deposit inside your borders."
        );
        assert_eq!(
            supply_rule_text(Resource::Iron, Some(Faction::Germany)),
            "Each Iron deposit inside your borders supplies 4 Iron, 6 with a Mine."
        );
        let leased: SupplyView = serde_json::from_str(
            r#"{"resource":"Iron","revealed_by":null,"revealed":true,"supplied":{"total":0,"parts":[["Iron near Bern",2],["Exported to Rome (20 turns)",-2]]},"used":{"total":0,"parts":[]},"spare":0}"#,
        )
        .unwrap();
        assert_eq!(
            supply_summary(&leased, None),
            "Iron: all of it is leased out"
        );
        assert_eq!(
            spare_text(&leased, None, None, None),
            fix_clause(Resource::Iron, true, None)
        );
        assert_eq!(empire_holds(&["Mongols".into()]), "The Mongols hold");
        assert_eq!(empire_holds(&["Switzerland".into()]), "Switzerland holds");
    }

    #[test]
    fn pending_orders_adjust_spare_supply_and_breakdown() {
        let mut s = legatum_core::game::new_game(&legatum_core::GameSetup::standard(
            700_001,
            [Faction::India, Faction::Rome],
        ));
        let p0 = legatum_core::PlayerId(0);
        let settler = if s.cities_of(p0).next().is_none() {
            s.units_of(p0)
                .find(|u| u.kind == UnitKind::Settler)
                .map(|u| u.id)
        } else {
            None
        };
        if let Some(settler) = settler {
            let mut orders = BTreeMap::new();
            orders.insert(p0, vec![Order::FoundCity { unit: settler }]);
            s = legatum_core::rules::resolve_turn(&s, &orders).0;
        }
        s.player_mut(p0).gold = 1000;
        s.player_mut(p0).techs.insert(TechId::IronWorking);
        s.player_mut(p0).techs.insert(TechId::Gunpowder);
        let mut view = legatum_core::view::player_view(&s, p0);
        if let Some(niter) = view
            .supply
            .iter_mut()
            .find(|x| x.resource == Resource::Niter)
        {
            niter.revealed = true;
            niter.supplied = Breakdown {
                total: 2,
                parts: vec![("Niter near Capital".into(), 2)],
            };
            niter.used = Breakdown::default();
            niter.held.clear();
            niter.spare = 2;
        }
        let city_id = view
            .cities
            .iter()
            .find(|c| c.owner == p0)
            .map(|c| c.id)
            .unwrap();
        let musket = ProductionItem::Unit {
            unit: UnitKind::Musketman,
        };
        let orders = vec![
            Order::SetProductionQueue {
                city: city_id,
                queue: vec![musket],
            },
            Order::BuyItem {
                city: city_id,
                item: musket,
            },
        ];
        let niter_view = view
            .supply
            .iter()
            .find(|x| x.resource == Resource::Niter)
            .unwrap();
        let tip = supply_tip_with_orders(&view, niter_view, &orders, &[]);
        assert_eq!(tip.spare, 0);
        assert_eq!(tip.queued.len(), 2);
        assert!(tip.chip.summary.contains("2 queued this turn, 0 to spare"));
        // Rejecting the second order leaves 1 spare.
        let tip_err = supply_tip_with_orders(
            &view,
            niter_view,
            &orders,
            &[OrderError {
                index: 1,
                message: "No Niter to spare".into(),
            }],
        );
        assert_eq!(tip_err.spare, 1);
        assert_eq!(tip_err.queued.len(), 1);
    }

    #[test]
    fn upgrading_cavalry_can_move_its_steel_to_a_chip_fab() {
        use crate::tests::{city, game_with, hex, unit, view_of};
        use legatum_core::{PlayerId, diplomacy::RelationState, economy::install_building};
        let mut state = game_with(
            &[0, 1],
            &[Faction::India, Faction::Rome],
            RelationState::Peace,
        );
        state.setup.industry = true;
        state.setup.rule_experiments.industry = true;
        let me = PlayerId(0);
        state.player_mut(me).techs.extend(TechId::ALL);
        state.player_mut(me).gold = 5000;
        let home = city(&mut state, 0, hex(2, 2));
        city(&mut state, 1, hex(10, 8));
        let cavalry = unit(&mut state, 0, UnitKind::Cavalry, hex(2, 2));
        for building in [BuildingKind::Factory, BuildingKind::ChipFab] {
            install_building(state.cities.get_mut(&home).unwrap(), building);
        }
        for (x, r) in [
            (1, Resource::Iron),
            (2, Resource::Oil),
            (3, Resource::Silicon),
        ] {
            let tile = state.map.get_mut(hex(x, 3)).unwrap();
            tile.owner = Some(me);
            tile.city = Some(home);
            tile.resource = Some(r);
            tile.improved = true;
        }
        resources::update_supply(&mut state, &mut Vec::new());
        let view = view_of(state, 0);
        let unit = view.units.iter().find(|u| u.id == cavalry).unwrap();
        assert_eq!(unit.upgrade_to, Some(UnitKind::AutonomousArmour));
        assert_eq!(view.industry.as_ref().unwrap().steel_spare(), 0);
        let pending = pending_supply(&view, &[Order::UpgradeUnit { unit: cavalry }], &[]);
        assert_eq!(pending.steel_demand_delta, -1);
        assert_eq!(pending.microchips_delta, 1);
        assert_eq!(pending.machines_delta, 1);
    }

    #[test]
    fn pending_rockets_and_drones_share_a_batch_but_only_rockets_use_munitions() {
        use crate::tests::{city, game_with, hex, view_of};
        use legatum_core::diplomacy::RelationState;
        let mut state = game_with(
            &[0, 1],
            &[Faction::India, Faction::Rome],
            RelationState::Peace,
        );
        state.setup.industry = true;
        state.setup.rule_experiments.industry = true;
        let first = city(&mut state, 0, hex(2, 2));
        let other = city(&mut state, 0, hex(7, 4));
        city(&mut state, 1, hex(10, 8));
        let mut view = view_of(state, 0);
        let start = |city, unit| Order::SetProduction {
            city,
            item: ProductionItem::Unit { unit },
        };
        let orders = [
            start(first, UnitKind::RocketArtillery),
            start(other, UnitKind::CombatDrone),
        ];
        for nuclear in [false, true] {
            view.industry.as_mut().unwrap().nuclear_fission = nuclear;
            let pending = pending_supply(&view, &orders, &[]);
            assert_eq!(pending.microchips_delta, 2);
            assert_eq!(pending.machines_delta, 1);
            assert_eq!(pending.munitions_delta, 1);
            for r in [Resource::Silicon, Resource::Niter, Resource::Coal] {
                assert_eq!(pending.net[&r], 1);
            }
            assert_eq!(pending.net[&Resource::Oil], if nuclear { 1 } else { 2 });
        }
    }

    #[test]
    fn industry_mode_supply_rules_match_engine_for_university_forge_and_infantry() {
        for industry in [true, false] {
            let mut setup =
                legatum_core::GameSetup::standard(700_002, [Faction::India, Faction::Rome]);
            setup.industry = industry;
            setup.rule_experiments.industry = industry;
            let mut s = legatum_core::game::new_game(&setup);
            let p0 = legatum_core::PlayerId(0);
            // Ensure p0 has two cities, Library in city A, Workshop in city B, all techs, gold,
            // and exactly 1 spare Iron (one unimproved Iron deposit = 2 Iron, minus 1 Pikeman).
            let mut city_ids: Vec<CityId> = s.cities_of(p0).map(|c| c.id).collect();
            if city_ids.is_empty() {
                let settler = s
                    .units_of(p0)
                    .find(|u| u.kind == UnitKind::Settler)
                    .map(|u| u.id)
                    .unwrap();
                let mut orders = BTreeMap::new();
                orders.insert(p0, vec![Order::FoundCity { unit: settler }]);
                s = legatum_core::rules::resolve_turn(&s, &orders).0;
                city_ids = s.cities_of(p0).map(|c| c.id).collect();
            }
            let c1 = city_ids[0];
            let c1_pos = s.cities.get(&c1).unwrap().pos;
            let c2_pos = s
                .map
                .hexes()
                .find(|&h| {
                    h.distance(c1_pos) >= 6
                        && s.map.get(h).is_some_and(|t| {
                            t.terrain.is_land()
                                && t.terrain.move_cost().is_some()
                                && t.city.is_none()
                        })
                })
                .unwrap();
            let c2 = CityId(s.next_city_id);
            s.next_city_id += 1;
            let mut city2 = s.cities.get(&c1).unwrap().clone();
            city2.id = c2;
            city2.name = "City B".into();
            city2.pos = c2_pos;
            city2.is_capital = false;
            city2.population = 8;
            city2.producing = None;
            city2.buildings.clear();
            city2.buildings.insert(BuildingKind::Workshop);
            s.cities.insert(c2, city2);
            s.map.get_mut(c2_pos).unwrap().city = Some(c2);
            s.map.get_mut(c2_pos).unwrap().owner = Some(p0);
            for n in c2_pos.neighbors() {
                if let Some(t) = s.map.get_mut(n) {
                    t.owner = Some(p0);
                }
            }
            let city1 = s.cities.get_mut(&c1).unwrap();
            city1.population = 8;
            city1.buildings.clear();
            city1.buildings.insert(BuildingKind::Library);
            city1.producing = None;
            // Clear existing strategic resources & units for p0, then place exactly 1 unimproved Iron
            // deposit (+2 Iron) and consume 1 Iron (via an existing Forge in Industry mode, or a
            // Pikeman in Standard mode) so spare Iron == 1 in both modes.
            let all_hexes: Vec<Hex> = s.map.hexes().collect();
            for h in all_hexes {
                if let Some(t) = s.map.get_mut(h)
                    && t.owner == Some(p0)
                {
                    t.resource = None;
                    t.improved = false;
                }
            }
            let iron_hex = c1_pos
                .neighbors()
                .into_iter()
                .find(|&h| {
                    h != c1_pos
                        && s.map
                            .get(h)
                            .is_some_and(|t| t.terrain.is_land() && t.terrain.move_cost().is_some())
                })
                .unwrap();
            let iron_tile = s.map.get_mut(iron_hex).unwrap();
            iron_tile.owner = Some(p0);
            iron_tile.resource = Some(Resource::Iron);
            iron_tile.improved = false;
            s.units.retain(|_, u| u.owner != p0);
            if industry {
                s.cities
                    .get_mut(&c1)
                    .unwrap()
                    .buildings
                    .insert(BuildingKind::Forge);
            } else {
                legatum_core::game::spawn_unit(&mut s, p0, UnitKind::Pikeman, iron_hex);
            }
            let player = s.player_mut(p0);
            player.gold = 5000;
            for tech in TechId::ALL {
                player.techs.insert(tech);
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());

            let view = legatum_core::view::player_view(&s, p0);
            let iron = view
                .supply
                .iter()
                .find(|x| x.resource == Resource::Iron)
                .unwrap();
            assert_eq!(iron.spare, 1, "industry={industry}");

            let university = ProductionItem::Building {
                building: BuildingKind::University,
            };
            let forge = ProductionItem::Building {
                building: BuildingKind::Forge,
            };

            // 1. Queue University in c1 -> Forge in c2 (build and buy) vs core validation.
            let build_uni = vec![Order::SetProductionQueue {
                city: c1,
                queue: vec![university],
            }];
            let build_both = vec![
                Order::SetProductionQueue {
                    city: c1,
                    queue: vec![university],
                },
                Order::SetProductionQueue {
                    city: c2,
                    queue: vec![forge],
                },
            ];
            let buy_uni = vec![Order::BuyItem {
                city: c1,
                item: university,
            }];
            let buy_then_forge = vec![
                Order::BuyItem {
                    city: c1,
                    item: university,
                },
                Order::SetProductionQueue {
                    city: c2,
                    queue: vec![forge],
                },
            ];
            let build_errs = legatum_core::rules::validate_orders(&s, p0, &build_both);
            let buy_errs = legatum_core::rules::validate_orders(&s, p0, &buy_then_forge);
            let tip_build = supply_tip_with_orders(&view, iron, &build_uni, &[]);
            let tip_buy = supply_tip_with_orders(&view, iron, &buy_uni, &[]);

            if industry {
                assert!(
                    build_errs.is_empty(),
                    "Industry ON should allow University + Forge: {build_errs:?}"
                );
                assert!(
                    buy_errs.is_empty(),
                    "Industry ON should allow Buy University + Forge: {buy_errs:?}"
                );
                assert_eq!(tip_build.spare, 1);
                assert!(tip_build.queued.is_empty());
                assert_eq!(tip_buy.spare, 1);
                assert!(tip_buy.queued.is_empty());
            } else {
                assert!(
                    build_errs.iter().any(|e| e.index == 1),
                    "Industry OFF should reject Forge after University"
                );
                assert!(
                    buy_errs.iter().any(|e| e.index == 1),
                    "Industry OFF should reject Forge after Buy University"
                );
                assert_eq!(tip_build.spare, 0);
                assert_eq!(tip_build.queued.len(), 1);
                assert!(tip_build.chip.short);
                assert_eq!(tip_buy.spare, 0);
                assert_eq!(tip_buy.queued.len(), 1);
            }

            // 2. Under Industry #3691, TrenchInfantry uses Munitions (Niter + Coal), not Iron,
            //    and Oil in Standard mode — so queueing TrenchInfantry never reserves raw Iron.
            let trench = ProductionItem::Unit {
                unit: UnitKind::TrenchInfantry,
            };
            let queue_trench = vec![Order::SetProductionQueue {
                city: c1,
                queue: vec![trench],
            }];
            let tip_trench_iron = supply_tip_with_orders(&view, iron, &queue_trench, &[]);
            assert_eq!(tip_trench_iron.spare, 1);
            assert!(tip_trench_iron.queued.is_empty());

            if industry {
                // Both cities can draw on the same Works. Each order needs both inputs.
                s.cities
                    .get_mut(&c1)
                    .unwrap()
                    .buildings
                    .insert(BuildingKind::MunitionsWorks);
                for (pos, r) in [(c1_pos, Resource::Niter), (c2_pos, Resource::Coal)] {
                    s.map.get_mut(pos).unwrap().resource = Some(r);
                }
                resources::update_supply(&mut s, &mut Vec::new());
                let view = legatum_core::view::player_view(&s, p0);
                let guns =
                    [(c1, UnitKind::Musketman), (c2, UnitKind::FieldCannon)].map(|(city, unit)| {
                        Order::SetProductionQueue {
                            city,
                            queue: vec![ProductionItem::Unit { unit }],
                        }
                    });
                let errs = legatum_core::rules::validate_orders(&s, p0, &guns);
                assert!(errs.is_empty(), "{errs:?}");
                let pending = pending_supply(&view, &guns, &errs);
                assert_eq!(pending.munitions_delta, 2);
                assert_eq!(pending.steel_demand_delta, 0);
                for r in [Resource::Niter, Resource::Coal] {
                    assert_eq!(pending.net[&r], 2);
                }
            }
        }
    }

    #[test]
    fn inactive_deposit_advice_prefers_one_step_and_pairs_contested_city() {
        let lausanne_mine = Hex::new(-2, 10);
        let geneva_mine = Hex::new(9, 5);
        let two_contested: SupplyView = serde_json::from_str(
            r#"{"resource":"Iron","revealed_by":null,"revealed":true,"supplied":{"total":0,"parts":[["Iron",0],["Iron",0]]},"used":{"total":0,"parts":[]},"spare":0,"deposits":[{"hex":{"q":-2,"r":10},"city":2,"mined":true,"blocked":true,"unguarded_outpost":true,"supply":0},{"hex":{"q":9,"r":5},"city":3,"mined":true,"blocked":true,"unguarded_outpost":true,"supply":0}]}"#,
        )
        .unwrap();
        assert_eq!(
            inactive_deposit_advice(&two_contested, None),
            Some((
                "Clear the enemy from the Iron deposit and garrison your occupied outpost with one of your military units.".into(),
                lausanne_mine,
            ))
        );
        let one_step_blocked: SupplyView = serde_json::from_str(
            r#"{"resource":"Iron","revealed_by":null,"revealed":true,"supplied":{"total":0,"parts":[["Iron",0],["Iron",0]]},"used":{"total":0,"parts":[]},"spare":0,"deposits":[{"hex":{"q":9,"r":5},"city":3,"mined":true,"blocked":true,"unguarded_outpost":true,"supply":0},{"hex":{"q":-2,"r":10},"city":2,"mined":true,"blocked":true,"unguarded_outpost":false,"supply":0}]}"#,
        )
        .unwrap();
        assert_eq!(
            inactive_deposit_advice(&one_step_blocked, None),
            Some((
                "Clear the enemy from the Iron deposit to use its Iron.".into(),
                lausanne_mine,
            ))
        );
        let one_step_outpost: SupplyView = serde_json::from_str(
            r#"{"resource":"Iron","revealed_by":null,"revealed":true,"supplied":{"total":0,"parts":[["Iron",0],["Iron",0]]},"used":{"total":0,"parts":[]},"spare":0,"deposits":[{"hex":{"q":-2,"r":10},"city":2,"mined":true,"blocked":true,"unguarded_outpost":true,"supply":0},{"hex":{"q":9,"r":5},"city":3,"mined":true,"blocked":false,"unguarded_outpost":true,"supply":0}]}"#,
        )
        .unwrap();
        assert_eq!(
            inactive_deposit_advice(&one_step_outpost, None),
            Some((
                "Garrison your occupied outpost with one of your military units to use its Iron."
                    .into(),
                geneva_mine,
            ))
        );
    }

    #[test]
    fn industry_resource_users_and_used_entries_follow_industry_rules() {
        let oil_era5 = resource_users_this_era_in(Resource::Oil, 5, None, true);
        assert!(oil_era5.contains("Early Tanks and Biplanes"));
        assert!(!oil_era5.contains("Trench Infantry"));
        assert!(!oil_era5.contains("Howitzers"));
        assert!(!oil_era5.contains("Stock Exchanges"));

        let iron_era5 = resource_users_this_era_in(Resource::Iron, 5, None, true);
        assert!(iron_era5.contains("Forges"));
        assert!(!iron_era5.contains("Universities"));

        let coal_era4 = resource_users_this_era_in(Resource::Coal, 4, None, true);
        assert!(coal_era4.contains("Munitions Works"));
        assert!(!coal_era4.contains("Factories"));

        let niter_era3 = resource_users_this_era_in(Resource::Niter, 3, None, true);
        assert_eq!(niter_era3, coal_era4);
    }

    #[test]
    fn blocker_blames_resource_distinguishes_steel_and_oil_machines_bottlenecks() {
        assert!(!blocker_blames_resource(
            "No Machines to spare: build another working Factory.",
            Some(Resource::Oil),
            Resource::Oil,
        ));
        assert!(!blocker_blames_resource(
            "Needs 1 Machines: build a working Factory for Steel.",
            Some(Resource::Silicon),
            Resource::Silicon,
        ));
        assert!(!blocker_blames_resource(
            "Needs a working Factory",
            Some(Resource::Oil),
            Resource::Oil,
        ));
        assert!(!blocker_blames_resource(
            "Needs 1 Microchip: Machines need 1 Oil.",
            None,
            Resource::Oil,
        ));
        assert!(blocker_blames_resource(
            "No Machines to spare: all 2 of your Oil are in use.",
            Some(Resource::Oil),
            Resource::Oil,
        ));
        assert!(blocker_blames_resource(
            "Needs 1 Machines: you have no Oil yet.",
            Some(Resource::Oil),
            Resource::Oil,
        ));
        assert!(blocker_blames_resource(
            "This city's Forge is idle (no Iron). A Factory needs a working Forge",
            Some(Resource::Coal),
            Resource::Iron,
        ));
        assert!(!blocker_blames_resource(
            "This city's Forge is idle (no Iron). A Factory needs a working Forge",
            Some(Resource::Coal),
            Resource::Coal,
        ));
    }
}
