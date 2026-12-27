//! Supply as the player reads it (TS `app/src/ui/SupplyChips.tsx` and `app/src/resources.ts`): each revealed
//! strategic resource's chip (short, missing, the one-line summary) and the whole sum behind it (what uses it, unit
//! by unit and building by building, with the map places to show; what builds in progress hold; what is idle; what
//! the spare can still pay for; and which deposits supply it). The numbers and the core's lines come from
//! `SupplyView`.

use legatum_core::data;
use legatum_core::improvements;
use legatum_core::resources::{self, ERA_RESOURCES, Resource, SupplyView};
use legatum_core::types::Breakdown;
use legatum_core::types::ProductionItem;
use legatum_core::view::PlayerView;
use legatum_core::{BuildingKind, Faction, Hex, UnitKind};
use serde::Serialize;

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

/// Rule-aware `resource_users` (Industry mode shifts foot infantry/artillery to Iron and frees civic buildings).
pub fn resource_users_in(r: Resource, faction: Option<Faction>, industry: bool) -> Option<String> {
    let users = if industry {
        match r {
            Resource::Iron => {
                "your Classical, Medieval, Machine Age, World War and Modern foot infantry and artillery units, and Forges"
            }
            Resource::Niter => "your gunpowder units and Fertilizer Works",
            Resource::Coal => "your Industrial units and Factories",
            Resource::Oil => "your armour and aircraft (paired with Steel for Machines)",
            Resource::Silicon => "your Future units",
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
            Resource::Iron => match era {
                1 => format!("Phalangites, Composite Archers, Cataphracts, {forges} and Siege"),
                2 => format!("Pikemen, Crossbowmen, Knights, {forges} and Siege"),
                5 => format!("Trench Infantry, Howitzers, {forges} and Siege"),
                6 => format!("Infantry, Artillery, {forges} and Siege"),
                7 => format!("Mechanised Infantry, Rocket Artillery, {forges} and Siege"),
                _ => format!("{forges}, Siege and Iron units from other eras"),
            },
            Resource::Niter if era == 3 => "Musketmen, Arquebusiers and Cuirassiers".into(),
            Resource::Niter => "Fertilizer Works and gunpowder units".into(),
            Resource::Coal if era == 4 => "Riflemen, Field Cannons, Cavalry and Factories".into(),
            Resource::Coal => "Factories and Industrial units from earlier eras".into(),
            Resource::Oil => match era {
                5 => "Early Tanks and Biplanes (with Steel for Machines)".into(),
                6 => "Tanks, Fighters and Bombers (with Steel for Machines)".into(),
                7 => "Main Battle Tanks, Jet Fighters and Jet Bombers (with Steel for Machines)"
                    .into(),
                8 => "Autonomous Armour and Stealth aircraft (with Steel for Machines)".into(),
                _ => "armour and aircraft (with Steel for Machines)".into(),
            },
            _ if ERA_RESOURCES[ERA_RESOURCES.len() - 1] == Some(r) => {
                "Hunter-Killers, Combat Drones, Autonomous Armour and Stealth aircraft".into()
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
    let mut rules = view.rule_experiments;
    if view.industry.is_some() {
        rules.industry = true;
    }
    resources::unit_need_in(rules, unit) == Some(resource)
        || (rules.industry
            && resource == Resource::Oil
            && legatum_core::industry::unit_machines_need(unit))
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

/// TS `levyUntil`: the turn a Levy in force stops taking this resource, while it takes some.
pub fn levy_until(view: &PlayerView, s: &SupplyView) -> Option<u32> {
    let levy = view
        .players
        .iter()
        .find(|p| p.id == view.me)?
        .levy
        .as_ref()?;
    (levy.resources.contains(&s.resource) && supplies_any(s)).then_some(levy.until + 1)
}

/// TS `levyClause`.
pub fn levy_clause(r: Resource, until: u32) -> String {
    format!("The Levy takes all your {} until turn {until}.", rname(r))
}

/// TS `suppliesAny`: some deposit or import gives supply, even if a lease or a Levy then takes all of it.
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
pub fn reveal_hint(r: Resource) -> String {
    let tech = resources::stats(r)
        .revealed_by
        .map_or("no technology", data::tech_name);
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
        data::unit_stats(to)
            .requires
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
pub fn supply_summary(s: &SupplyView, levy: Option<u32>, view: Option<&PlayerView>) -> String {
    let name = rname(s.resource);
    if !s.revealed {
        return reveal_hint(s.resource);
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
        return match levy {
            Some(t) => format!("{name}: the Levy takes all your {name} until turn {t}"),
            None if supplies_any(s) => format!("{name}: all of it is leased out"),
            None => match inactive_deposit_advice(s, view) {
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
            },
        };
    }
    format!(
        "{name}: {} of {} at work, {} to spare",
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
    levy: Option<u32>,
    view: Option<&PlayerView>,
) -> String {
    spare_text_in(s, era, faction, levy, view.is_some_and(is_industry), view)
}

pub fn spare_text_in(
    s: &SupplyView,
    era: Option<u8>,
    faction: Option<Faction>,
    levy: Option<u32>,
    industry: bool,
    view: Option<&PlayerView>,
) -> String {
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
    if let Some(t) = levy {
        return levy_clause(s.resource, t);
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

/// TS `takenText`: why a supply is 0 although a source gives some: a Levy or a lease takes it all.
/// `None` when nothing gives any.
fn taken_text(view: &PlayerView, s: &SupplyView) -> Option<String> {
    match levy_until(view, s) {
        Some(t) => Some(levy_clause(s.resource, t)),
        None => supplies_any(s).then(|| format!("All your {} is leased out.", rname(s.resource))),
    }
}

/// TS `missingNote`.
pub fn missing_note(view: &PlayerView, s: &SupplyView) -> MissingNote {
    let r = s.resource;
    let taken = taken_text(view, s);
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
    let tail = taken_text(view, s)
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
    if blocker.starts_with("Needs a working Factory") {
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
    let blocked_build = view.cities.iter().any(|c| {
        c.owner == view.me
            && c.detail.as_ref().is_some_and(|d| {
                d.options.iter().any(|o| {
                    o.resource_blocker
                        .as_deref()
                        .is_some_and(|b| blocker_blames_resource(b, o.supply_need, s.resource))
                })
            })
    });
    let upgrade_short = blocked_upgrade(view, s.resource);
    let is_short = !s.idle.is_empty();
    let short = s.used.total > s.supplied.total
        || is_short
        || (s.spare <= 0 && (blocked_build || upgrade_short));
    let missing = is_missing(view, s);
    SupplyChip {
        resource: s.resource,
        name: rname(s.resource).into(),
        short,
        missing,
        summary: if missing {
            missing_line(view, s)
        } else {
            format!("{}.", supply_summary(s, levy_until(view, s), Some(view)))
        },
        idle: s.idle.len(),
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
    let faction = me_faction(view);
    let levy = levy_until(view, s);
    let chip = supply_chip(view, s);
    SupplyTip {
        no_deposit: no_deposit_text(s, chip.missing),
        missing: chip.missing.then(|| missing_note(view, s)),
        chip,
        at_work: supply_at_work(s),
        users: used_entries(view, s),
        held: held_entries(view, s),
        idle: idle_entries(view, s),
        spare: s.spare.max(0),
        spare_text: spare_text_in(
            s,
            Some(view.research.era),
            faction,
            levy,
            is_industry(view),
            Some(view),
        ),
        deposits: deposit_rows(s, view, faction),
        signed: signed_rows(s),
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
            supply_summary(&leased, None, None),
            "Iron: all of it is leased out"
        );
        assert_eq!(
            spare_text(&leased, None, None, None, None),
            fix_clause(Resource::Iron, true, None)
        );
        assert_eq!(empire_holds(&["Mongols".into()]), "The Mongols hold");
        assert_eq!(empire_holds(&["Switzerland".into()]), "Switzerland holds");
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
        assert!(iron_era5.contains("Trench Infantry, Howitzers"));
        assert!(!iron_era5.contains("Universities"));

        let niter_era3 = resource_users_this_era_in(Resource::Niter, 3, None, true);
        assert!(!niter_era3.contains("Banks"));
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
