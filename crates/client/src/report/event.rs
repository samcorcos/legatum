//! One line per event (`formatEventLine` in `app/src/format.ts` and the goal lines it calls). The match has no
//! catch-all, so a new core event does not compile until it has a line or is said to have none.

use super::names::{
    age_name, building_item, cap, count, goal_name, list, lower, possessive_of, the_name,
    thousands, turns, unit_item, with_article,
};
use super::reasons::{city_production_failure, quarry_escaped, true_minus, victory_suffix};
use super::{Block, Category, Ctx, ReportLine, Step, Target, Tone, battle, line, literal_line};
use crate::diplomacy::{plural_name, plural_people, treaty_name, verb_for};
use crate::supply::fix_clause;
use legatum_core::data::{
    self, GERMANY_GOAL_CITIES, PROMOTION_STRENGTH_PERCENT, VP_HOLD_TURNS, building_name,
    is_great_work, tech_name_in, unit_name,
};
use legatum_core::diplomacy::pact::PactChange;
use legatum_core::diplomacy::{PeaceProposal, Relation, RelationState, TreatyKind, WarCall};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{
    Defender, FoodReward, PursuitOutcome, RuinReward, ShortageReason, TileContestRule,
};
use legatum_core::goals::{INCA_GRANARIES_NET_FOOD, SAKOKU_TURNS, SWISS_HOARD_GOLD, TOMB_TURNS};
use legatum_core::resources::{self, Resource};
use legatum_core::rules::movement::{
    CITY_HELD, ENEMIES_IN_THE_WAY, FRIEND_BLOCK_PREFIX, MOVE_STOPPED_PREFIX, OUTMATCHED_PREFIX,
    PEACE_BLOCK_PREFIX,
};
use legatum_core::rules::promotion::{perk_name, perk_summary};
use legatum_core::types::ExploreStopReason;
use legatum_core::{
    BuildingKind, CityId, Event, Faction, Hex, PlayerId, ProductionItem, TeamId, TechId, UnitKind,
    Yields,
};

fn building_of(item: &ProductionItem) -> Option<BuildingKind> {
    match item {
        ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
            Some(*building)
        }
        _ => None,
    }
}

/// The unit a core rule line names, one or several ("Spearman", "Spearmen", "Keshigs").
fn unit_by_word(word: &str) -> Option<UnitKind> {
    if word == "Keshigs" {
        return Some(UnitKind::Cataphract);
    }
    UnitKind::ALL.into_iter().find(|k| {
        let name = unit_name(*k);
        word == name || word == super::names::plural_unit(name)
    })
}

/// A unit's step: "moved 2 tiles, now at Bern", or the half of it the player saw.
pub fn step_line(ctx: &Ctx, s: &Step, steps: usize) -> ReportLine {
    let unit = ctx.unit(s.unit, s.owner, None);
    let text = match (s.from, s.to) {
        (Some(_), Some(to)) => {
            let n = count(steps, "tile", "tiles");
            format!("{unit} moved {n}, now {}", ctx.at(to))
        }
        (None, Some(to)) => format!("{unit} entered sight {}", ctx.at(to)),
        (Some(from), None) => format!("{unit} left sight {}", ctx.at(from)),
        (None, None) => format!("{unit} moved beyond sight"),
    };
    line(Category::Movement, text)
        .at(s.to.or(s.from))
        .players([s.owner])
}

/// What core names after `PEACE_BLOCK_PREFIX` when a city, not a unit, holds the tile.
const PEACE_CITY: &str = "foreign city occupied";

/// Core ends a stopped move's reason with map coordinates ("blocked at 32,18"): the tile by the nearest city instead,
/// or no place when no city is known.
fn name_tile(ctx: &Ctx, why: &str, toward: Option<Hex>) -> String {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match why.rsplit_once(" at ") {
        Some((start, tile))
            if tile
                .split_once(',')
                .is_some_and(|(c, r)| digits(c) && digits(r)) =>
        {
            match toward.filter(|h| ctx.place(*h).is_some()) {
                Some(h) => format!("{start} {}", ctx.at(h)),
                None => start.into(),
            }
        }
        _ => why.into(),
    }
}

/// A step that did not happen: news when the unit now needs orders, else routine movement.
pub fn blocked_line(ctx: &Ctx, b: &Block) -> ReportLine {
    let mine = ctx.mine(b.owner);
    let unit = ctx.unit(b.unit, b.owner, None);
    let make = |category, text: String, weight, tone| {
        line(category, text)
            .at(b.at)
            .players([b.owner])
            .weight(weight)
            .tone(tone)
    };
    let news = if mine { 2 } else { 0 };
    let bad = ctx.tone_for(b.owner, false);
    let orders = Category::Orders;
    if quarry_escaped(b.reason) {
        return make(orders, ctx.rename(b.reason), news, bad);
    }
    let stopped = b.reason.strip_prefix(MOVE_STOPPED_PREFIX);
    let friend = b.reason.strip_prefix(FRIEND_BLOCK_PREFIX);
    // Supported defence: a move into your own held city supports it when it is attacked, and stands by otherwise.
    if let Some(city) = b
        .toward
        .filter(|_| ctx.is_me(b.owner))
        .and_then(|h| ctx.own_city_at(h))
    {
        if b.reason == CITY_HELD {
            let text = format!("{unit} supported {city} from beside it");
            return make(Category::Combat, text, 1, Tone::Neutral);
        }
        if stopped.is_some() || friend.is_some() {
            let (next, weight) = if stopped.is_some() {
                (". Needs orders", 2)
            } else {
                ("", 1)
            };
            let text = format!("{unit} stayed beside {city}: nobody attacked it{next}");
            return make(orders, text, weight, Tone::Neutral);
        }
    }
    if let Some(why) = stopped {
        let why = name_tile(ctx, &ctx.rename(why), b.toward);
        return make(
            orders,
            format!("{unit} stopped and needs orders: {why}"),
            news,
            bad,
        );
    }
    let tile = || match b.toward {
        Some(h) => ctx.location(h),
        None => "the tile".into(),
    };
    if let Some(blocker) = b.reason.strip_prefix(PEACE_BLOCK_PREFIX).filter(|_| mine) {
        let who = if ctx.is_me(b.owner) {
            "you're"
        } else {
            "they're"
        };
        let why = if blocker == PEACE_CITY {
            format!("{who} at Peace with its owner")
        } else {
            format!("{} is there and {who} at Peace", ctx.rename(blocker))
        };
        let text = format!("{unit} couldn't enter {}: {why}", tile());
        return make(orders, text, 2, Tone::Neutral);
    }
    if let Some(why) = b.reason.strip_prefix(OUTMATCHED_PREFIX) {
        let why = true_minus(&ctx.rename(why));
        let text = format!("{unit} couldn't enter {}: {why}", tile());
        return make(orders, text, news, Tone::Neutral);
    }
    if b.reason == ENEMIES_IN_THE_WAY {
        let target = match b.toward.and_then(|h| ctx.place(h)) {
            None => "its target".into(),
            Some(p) if p.contains(" of ") => format!("its target, {p}"),
            Some(p) => p,
        };
        let text = format!("{unit} held: enemies block the way to {target}. Needs orders.");
        return make(orders, text, news, Tone::Neutral);
    }
    let place = b.at.map_or_else(|| "beyond sight".into(), |h| ctx.at(h));
    if let Some(friend) = friend.filter(|f| mine && f.contains(", which ")) {
        let text = format!("{unit} was blocked {place} by {}", ctx.rename(friend));
        return make(orders, text, 2, bad);
    }
    make(
        Category::Movement,
        format!("{unit} was blocked {place}"),
        u8::from(mine),
        Tone::Neutral,
    )
}

/// Names and small words the event lines share.
impl Ctx<'_> {
    fn faction_item(&self, building: BuildingKind, owner: PlayerId) -> String {
        building_item(building, self.faction(owner))
    }

    /// Good for the player when `gained` is its side, bad when `lost` is.
    fn swing(&self, gained: PlayerId, lost: PlayerId) -> Tone {
        if self.mine(gained) {
            Tone::Good
        } else {
            self.tone_for(lost, false)
        }
    }

    /// Bad for the player's side, good for its rivals.
    fn loss_tone(&self, p: PlayerId) -> Tone {
        if self.mine(p) { Tone::Bad } else { Tone::Good }
    }

    /// Your city by name, or "Sparta's city Argos".
    fn news_weight(&self, p: PlayerId) -> u8 {
        if self.mine(p) { 2 } else { 1 }
    }

    /// An Age's or era's name in this game, when it has one.
    fn era(&self, era: u8) -> Option<&str> {
        self.after
            .eras
            .iter()
            .find(|e| e.era == era)
            .map(|e| e.name.as_str())
    }

    fn era_or_default(&self, era: u8) -> String {
        match self.era(era) {
            Some(name) => name.into(),
            None => legatum_core::eras::ERA_NAMES
                .get(usize::from(era).wrapping_sub(1))
                .map_or_else(|| format!("Era {era}"), |n| (*n).into()),
        }
    }

    /// "the Classical Age", or "Age 2" in a game that does not name it.
    fn age(&self, era: u8) -> String {
        self.era(era)
            .map_or_else(|| format!("Age {era}"), |n| format!("the {}", age_name(n)))
    }

    /// A raw seat name, for matching the names core writes in a reason.
    fn seat_name(&self, p: PlayerId) -> String {
        let seat = self.after.players.iter().find(|q| q.id == p);
        match seat {
            Some(q) if !crate::diplomacy::unmet_team(self.after, q.team) => q.name.clone(),
            _ => super::names::UNKNOWN_EMPIRE.into(),
        }
    }

    /// "with Sparta", or "between Sparta and Athens".
    fn between(&self, a: TeamId, b: TeamId) -> String {
        if self.is_own_team(a) {
            format!("with {}", self.empire(b))
        } else if self.is_own_team(b) {
            format!("with {}", self.empire(a))
        } else {
            format!("between {}", both(&self.empire(a), &self.empire(b)))
        }
    }

    /// "You" wins, or "Your team" when the player has a teammate.
    fn own_subject(&self) -> &'static str {
        if self
            .own_team()
            .is_some_and(|t| self.team_players(t).len() > 1)
        {
            "Your team"
        } else {
            "You"
        }
    }

    /// What growing to this size unlocked: "Settler and University".
    fn growth_unlocks(&self, city: CityId, population: i32) -> Option<String> {
        let c = self.after.cities.iter().find(|c| c.id == city)?;
        let faction = self
            .after
            .players
            .iter()
            .find(|p| p.id == c.owner)
            .map(|p| p.faction);
        let names: Vec<String> = c
            .detail
            .as_ref()?
            .population_unlocks
            .iter()
            .filter(|u| u.population == population)
            .map(|u| crate::pickers::item_name(&u.item, faction))
            .collect();
        (!names.is_empty()).then(|| list(&names))
    }

    /// What the player's own technology unlocked, wonders first, then buildings, then units with the unit each
    /// comes from (TS `techCardUnlocks`, its effects left out).
    fn tech_unlocks(&self, tech: TechId) -> Vec<String> {
        let Some(me) = self.me() else {
            return Vec::new();
        };
        let faction = self.after.faction_of(me);
        let effects = data::tech_card_effects_in(self.after.rule_experiments, faction, tech);
        let upgrade_from = |unit: UnitKind| {
            // The short upgrade line ("Spearmen can upgrade to Pikemen") wins over one that adds rules.
            let mut from = None;
            for short in [false, true] {
                for text in &effects {
                    let Some((old, new)) = text.split_once(" can upgrade to ") else {
                        continue;
                    };
                    let new = match (short, new.split_once(": ")) {
                        (false, Some((new, _))) => new,
                        (true, None) => new,
                        _ => continue,
                    };
                    if unit_by_word(new) == Some(unit)
                        && let Some(old) = unit_by_word(old)
                    {
                        // The Keshig is the Mongols' Cataphract with a bow; its upgrade has none.
                        let bow =
                            short && faction == Faction::Mongols && old == UnitKind::Cataphract;
                        let bow = if bow { " (loses the bow)" } else { "" };
                        from = Some(format!("{}{bow}", unit_item(old, Some(faction))));
                    }
                }
            }
            from
        };
        let mut items: Vec<(u8, String)> = self
            .after
            .research
            .unlocks
            .iter()
            .filter(|u| u.tech == tech)
            .map(|u| match u.item {
                ProductionItem::Building { building } => {
                    let wonder = is_great_work(building) && u.locked_note.is_none();
                    (u8::from(!wonder), u.name.clone())
                }
                ProductionItem::Unit { unit } => match upgrade_from(unit) {
                    Some(from) => (2, format!("{} (from {from})", u.name)),
                    None => (2, u.name.clone()),
                },
                ProductionItem::Improvement { .. } => (3, u.name.clone()),
                _ => (4, u.name.clone()),
            })
            .collect();
        items.sort_by_key(|(rank, _)| *rank);
        items.into_iter().map(|(_, name)| name).collect()
    }

    /// Where one of the buildings or units idle for lack of `resource` is (TS `idleEntries`, the first placed).
    fn idle_at(&self, resource: Resource) -> Option<Hex> {
        let v = self.after;
        let supply = v.supply.iter().find(|s| s.resource == resource)?;
        let faction = Some(v.faction_of(v.me));
        let mut cities: Vec<_> = v.cities.iter().filter(|c| c.owner == v.me).collect();
        cities.sort_by_key(|c| std::cmp::Reverse(c.name.encode_utf16().count()));
        supply.idle.iter().find_map(|label| {
            let home = cities
                .iter()
                .find(|c| label.ends_with(&format!(" in {}", c.name)));
            if let Some(c) = home {
                return Some(c.pos);
            }
            let unit = v
                .units
                .iter()
                .filter(|u| u.owner == v.me && u.unsupplied == Some(resource))
                .filter(|u| unit_item(u.kind, faction) == *label)
                .max_by_key(|u| u.id);
            let plane = || {
                v.aircraft
                    .iter()
                    .filter(|a| a.owner == v.me && a.unsupplied == Some(resource))
                    .filter(|a| unit_item(a.kind, faction) == *label)
                    .max_by_key(|a| a.id)
                    .and_then(|a| cities.iter().find(|c| c.id == a.city))
                    .map(|c| c.pos)
            };
            unit.map(|u| u.pos).or_else(plane)
        })
    }

    /// "a Hills tile (+2 Production)", when the player knows the tile.
    fn claimed(&self, tile: Hex, owner: PlayerId) -> Option<String> {
        let terrain = format!("{:?}", self.after.tile(tile)?.terrain?);
        let faction = self.after.players.iter().find(|p| p.id == owner);
        let yields = faction
            .map(|p| signed_yields(crate::city::tile_yields(self.after, p.faction, tile)))
            .filter(|y| !y.is_empty())
            .map(|y| format!(" ({y})"))
            .unwrap_or_default();
        Some(format!("{} tile{yields}", with_article(&terrain)))
    }

    /// " in Bern" for a Food reward, when the player may know the city.
    fn food_gain(&self, food: &FoodReward) -> String {
        let place = food
            .city
            .map(|c| format!(" in {}", self.city(c)))
            .unwrap_or_default();
        format!("+{} Food{place}", food.food)
    }

    /// TS `ruinText`'s effect, and whether it is major news.
    fn ruin(&self, reward: &RuinReward, faction: Option<Faction>) -> (String, bool) {
        let (text, major) = match reward {
            RuinReward::Gold {
                amount, affordable, ..
            } => (format!("+{amount} Gold"), affordable.is_some()),
            RuinReward::Science { amount, research } => (
                format!("+{amount} stored Science"),
                research.as_ref().is_some_and(|r| r.completes),
            ),
            RuinReward::Population {
                city,
                amount,
                population,
                ..
            } => (
                format!(
                    "+{amount} population · {} reaches {population}",
                    self.city(*city)
                ),
                true,
            ),
            RuinReward::FreeScout { .. } => (
                format!(
                    "+1 free {} beside the ruin",
                    unit_item(UnitKind::Scout, faction)
                ),
                true,
            ),
        };
        if faction == Some(Faction::Athens) {
            (format!("{text} · +20 Science (Athens)"), major)
        } else {
            (text, major)
        }
    }
}

/// "+2 Food, +1 Production".
fn signed_yields(y: Yields) -> String {
    let parts: Vec<String> = [
        (y.food, "Food"),
        (y.production, "Production"),
        (y.gold, "Gold"),
        (y.science, "Science"),
    ]
    .into_iter()
    .filter(|(n, _)| *n != 0)
    .map(|(n, name)| format!("{}{} {name}", if n > 0 { "+" } else { "−" }, n.abs()))
    .collect();
    parts.join(", ")
}

/// The line one event reads as; none for an event the report leaves out. `i` is its place in the turn.
pub fn event_line(ctx: &Ctx, i: usize, e: &Event) -> Option<ReportLine> {
    use Category::{Cities, Combat, Discoveries, Economy, Losses, Orders, Science, Victory};
    let is_me = |p: PlayerId| ctx.is_me(p);
    let mine = |p: PlayerId| ctx.mine(p);
    let who = |p: PlayerId| ctx.who(p);
    Some(match e {
        // Read from the turn's battles and steps before this (`format_events`).
        Event::Battle { .. } | Event::UnitMoved { .. } | Event::MoveBlocked { .. } => return None,

        Event::TreatyActivated { .. }
        | Event::TreatyEnded { .. }
        | Event::BordersOpened { .. }
        | Event::BordersClosed { .. }
        | Event::TreatyBreached { .. }
        | Event::Coalition { .. }
        | Event::AllianceBetrayed { .. }
        | Event::WarDeclared { .. }
        | Event::WarJoined { .. }
        | Event::PeaceEstablished { .. }
        | Event::CallToArms { .. }
        | Event::CallAnswered { .. }
        | Event::CallLapsed { .. }
        | Event::ProposalCreated { .. }
        | Event::ProposalAccepted { .. }
        | Event::ProposalRejected { .. }
        | Event::ProposalWithdrawn { .. }
        | Event::ProposalExpired { .. }
        | Event::ProposalInvalidated { .. }
        | Event::OrderSuperseded { .. } => return diplomacy_line(ctx, e),

        Event::FactionGoalCompleted {
            player,
            faction,
            vp,
            again,
        } => goal_line(ctx, *player, *faction, *vp, Some(*again)),
        Event::FactionGoalLost {
            player,
            faction,
            vp,
        } => goal_line(ctx, *player, *faction, *vp, None),

        Event::MissionBegun { .. }
        | Event::MissionCompleted { .. }
        | Event::MissionLost { .. } => return mission_line(ctx, e),

        Event::CityBombarded {
            city,
            owner,
            by,
            at,
            population_lost,
            population_left,
            overkill,
        } => {
            let how = bombard_how(*overkill, *population_lost);
            let text = format!(
                "{} city {} lost {population_lost} population to {} {how}: {population_left} left",
                cap(&ctx.whose(*owner)),
                ctx.city(*city),
                ctx.whose(*by),
            );
            line(Combat, text)
                .at(*at)
                .players([*by, *owner])
                .weight(ctx.news_weight(*owner))
                .tone(if mine(*owner) {
                    Tone::Bad
                } else {
                    ctx.tone_for(*by, true)
                })
        }
        Event::CityRazed {
            city,
            from,
            by,
            at,
            sack_gold,
            camp,
            ordered,
            bombed,
            ..
        } => {
            let category = if mine(*from) && !mine(*by) {
                Losses
            } else {
                Combat
            };
            let tone = if mine(*from) {
                Tone::Bad
            } else {
                ctx.tone_for(*by, true)
            };
            let base = |category, text: String| {
                line(category, text)
                    .at(*at)
                    .players([*by, *from])
                    .weight(2)
                    .tone(tone)
            };
            if *bombed {
                let shot = ctx.complete().find_map(|x| match x {
                    Event::CityBombarded {
                        city: c,
                        population_lost,
                        overkill,
                        ..
                    } if c == city => Some((*population_lost, *overkill)),
                    _ => None,
                });
                let why = match shot {
                    None => "its last population was killed".into(),
                    Some((lost, over)) => {
                        let last = if lost > 1 {
                            format!("its last {lost} population")
                        } else {
                            "its last population".into()
                        };
                        format!("{last} killed by {}", bombard_how(over, lost))
                    }
                };
                let text = format!(
                    "{} destroyed {} city {}: {why}",
                    who(*by),
                    ctx.whose(*from),
                    ctx.city_or_place(*city, *at)
                );
                return Some(base(category, text));
            }
            let place = ctx.at(*at);
            if *ordered {
                let gold = sack_gold
                    .map(|g| format!(" and gained {g} Gold"))
                    .unwrap_or_default();
                return Some(
                    base(Combat, format!("{} razed {place}{gold}", who(*by)))
                        .weight(ctx.news_weight(*by))
                        .tone(if mine(*by) { Tone::Neutral } else { Tone::Bad }),
                );
            }
            let took: Vec<String> = sack_gold
                .map(|g| format!("carried off {g} Gold"))
                .into_iter()
                .chain(camp.map(|_| "raised a warband camp near the ruins".into()))
                .collect();
            let took = if took.is_empty() {
                String::new()
            } else {
                format!(" and {}", list(&took))
            };
            let verb = if by.is_barbarian() { "burned" } else { "sacked" };
            let text = format!(
                "{} {verb} {} city {place}{took}",
                who(*by),
                ctx.whose(*from)
            );
            base(category, text).weight(if mine(*by) || mine(*from) { 2 } else { 1 })
        }
        Event::CityRazeTick {
            city,
            owner,
            from,
            at,
            population_left,
            gold,
        } => {
            let subject = if is_me(*owner) {
                "You are".into()
            } else {
                let are = if plural_name(&ctx.empire_of(*owner)) {
                    "are"
                } else {
                    "is"
                };
                format!("{} {are}", who(*owner))
            };
            let left = turns_left(*population_left);
            let gold = if *gold > 0 {
                format!(" (+{gold} Gold)")
            } else {
                String::new()
            };
            let text = format!(
                "{subject} razing {}: −1 population ({population_left} left, {left}){gold}",
                ctx.city_or_place(*city, *at)
            );
            line(Combat, text)
                .at(*at)
                .players([*owner, *from])
                .weight(if mine(*owner) || mine(*from) { 2 } else { 1 })
                .tone(if mine(*owner) {
                    Tone::Neutral
                } else {
                    Tone::Bad
                })
        }
        Event::TreatyPayment {
            player,
            gold,
            cause,
            ..
        } => {
            let paid = if is_me(*player) {
                "Paid".into()
            } else {
                format!("{} paid", who(*player))
            };
            line(Economy, format!("{paid} {gold} Gold: {cause}"))
                .players([*player])
                .weight(1)
                .tone(ctx.tone_for(*player, false))
        }
        Event::AttackPursuit {
            unit,
            owner,
            at,
            target,
            target_owner,
            target_kind,
            target_at,
            outcome,
        } => {
            let prey = ctx.unit(*target, *target_owner, Some(*target_kind));
            let own = lower(ctx.unit(*unit, *owner, None));
            let place = target_at
                .map(|h| format!(" {}", ctx.at(h)))
                .unwrap_or_default();
            let bad = ctx.tone_for(*owner, false);
            let (category, text, at, weight, tone) = match outcome {
                PursuitOutcome::Followed => (
                    Orders,
                    format!(
                        "{prey} slipped away; {own} followed but couldn't reach it this turn. Needs orders."
                    ),
                    *at,
                    2,
                    bad,
                ),
                PursuitOutcome::OutOfReach => (
                    Orders,
                    format!(
                        "{} couldn't reach {prey}{place} this turn. Needs orders.",
                        cap(&own)
                    ),
                    *at,
                    2,
                    Tone::Neutral,
                ),
                PursuitOutcome::Attacked => (
                    Combat,
                    format!("{prey} slipped away; {own} followed and attacked it{place}"),
                    target_at.unwrap_or(*at),
                    1,
                    Tone::Neutral,
                ),
                PursuitOutcome::LostSight => (
                    Orders,
                    format!("{prey} slipped away; {own} lost sight of it and needs orders"),
                    *at,
                    2,
                    bad,
                ),
                PursuitOutcome::AwaitingWar => (
                    Combat,
                    format!(
                        "{} will attack {prey}{place} when War starts next turn",
                        cap(&own)
                    ),
                    target_at.unwrap_or(*at),
                    1,
                    Tone::Neutral,
                ),
                // The core never sends it: the target's own loss is the news.
                PursuitOutcome::TargetGone => return None,
            };
            line(category, text)
                .at(at)
                .players([*owner, *target_owner])
                .weight(weight)
                .tone(tone)
        }
        Event::CityReinforced {
            unit,
            owner,
            unit_kind,
            city,
            at,
        } => {
            let lost = ctx
                .complete()
                .any(|x| matches!(x, Event::UnitDestroyed { unit: u, .. } if u == unit));
            let fell = ctx.captured(*city);
            let end = if fell {
                "first and fought as its garrison, but the city fell"
            } else if lost {
                "first and fought as its garrison until it was destroyed"
            } else {
                "first and held it"
            };
            let text = format!(
                "{} reached {} {end}",
                cap(&ctx.unit(*unit, *owner, Some(*unit_kind))),
                ctx.city(*city)
            );
            line(Combat, text)
                .at(*at)
                .players([*owner])
                .weight(ctx.news_weight(*owner))
                .tone(ctx.tone_for(*owner, !fell && !lost))
        }
        Event::Bounce { units, tile } => line(
            Category::Movement,
            format!(
                "{} units tried to enter {} at once, so all stayed where they were",
                units.len(),
                ctx.location(*tile)
            ),
        )
        .at(*tile),
        Event::UnitDestroyed {
            unit,
            owner,
            unit_kind,
            at,
            unit_name,
        } => {
            // Who did it and from where, when the player saw the battle.
            let fight = ctx.battles.iter().find(|b| {
                (b.target() == Target::Unit(*unit) && b.defender_hp_after <= 0)
                    || (b.attacker.unit() == Some(*unit) && b.attacker_hp_after <= 0)
            });
            let attacked = fight.is_some_and(|b| b.attacker.unit() == Some(*unit));
            let by = fight
                .filter(|_| !attacked)
                .map(|b| battle::killer(ctx, b))
                .unwrap_or_default();
            let other = fight.map(|b| {
                if attacked {
                    b.defender_owner()
                } else {
                    b.attacker_owner
                }
            });
            let label = ctx.unit(*unit, *owner, Some(*unit_kind));
            let subject = match unit_name {
                Some(name) => format!("{name} ({})", lower(label)),
                None => label,
            };
            // The battle's tile, so its line and this one give the same place.
            let at = fight.map_or(*at, |b| b.at);
            let tone = if mine(*owner) {
                Tone::Bad
            } else if other.is_some_and(mine) {
                Tone::Good
            } else {
                Tone::Neutral
            };
            let category = if mine(*owner) { Losses } else { Combat };
            let text = format!("{subject} was destroyed {}{by}", ctx.at(at));
            let row = if unit_name.is_some() {
                literal_line(category, text)
            } else {
                line(category, text)
            };
            row.at(at)
                .players([*owner])
                .weight(ctx.news_weight(*owner))
                .tone(tone)
                .whole(unit_name.is_some())
        }
        Event::UnitAwakened {
            unit,
            owner,
            unit_kind,
            at,
        } => line(
            Orders,
            format!(
                "{} woke: enemy military in sight within movement range. Needs orders.",
                ctx.unit(*unit, *owner, Some(*unit_kind))
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(2),
        Event::UnitHealed {
            unit,
            owner,
            unit_kind,
            at,
        } => line(
            Orders,
            format!(
                "{} healed to full. Needs orders.",
                ctx.unit(*unit, *owner, Some(*unit_kind))
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(1)
        .tone(Tone::Good),
        Event::HealStopped {
            unit,
            owner,
            unit_kind,
            at,
        } => line(
            Orders,
            format!(
                "{} stopped healing: closed foreign territory. Needs orders.",
                ctx.unit(*unit, *owner, Some(*unit_kind))
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(2),
        Event::AutomationStopped {
            unit,
            owner,
            at,
            reason,
        } => {
            let why = match reason {
                ExploreStopReason::Complete => "nothing reachable left to explore",
                ExploreStopReason::Threatened => "an enemy unit you can see could attack it",
                ExploreStopReason::Damaged => "health below 60",
                ExploreStopReason::Blocked => "the planned route was blocked",
            };
            let unit = ctx.unit(*unit, *owner, None);
            line(
                Orders,
                format!("{unit} stopped auto-explore: {why}. Needs orders."),
            )
            .at(*at)
            .players([*owner])
            .weight(2)
        }
        Event::UnitDisbanded {
            unit,
            owner,
            reason,
        } => line(
            Orders,
            match reason.as_str() {
                "Disbanded by order" => format!("{} was disbanded", ctx.unit(*unit, *owner, None)),
                _ => format!("{} was disbanded: {reason}", ctx.unit(*unit, *owner, None)),
            },
        )
        .players([*owner])
        .tone(ctx.tone_for(*owner, false)),
        Event::SettlerCaptured { from, to, at, .. } => {
            let place = ctx.at(*at);
            if from.is_barbarian() {
                line(
                    Combat,
                    format!(
                        "{} freed a captive Settler from the barbarians {place}",
                        who(*to)
                    ),
                )
                .at(*at)
                .players([*to])
                .weight(2)
                .tone(ctx.tone_for(*to, true))
            } else {
                line(
                    Combat,
                    format!("{} captured {} Settler {place}", who(*to), ctx.whose(*from)),
                )
                .at(*at)
                .players([*from, *to])
                .weight(2)
                .tone(ctx.swing(*to, *from))
            }
        }
        Event::CityFounded {
            owner, name, at, ..
        } => line(Cities, format!("{} founded {name}", who(*owner)))
            .at(*at)
            .players([*owner])
            .weight(ctx.news_weight(*owner))
            .tone(ctx.tone_for(*owner, true)),
        Event::FlowerWars {
            city,
            owner,
            population,
        } => line(
            Cities,
            format!(
                "Flower Wars: {} gains 1 population (now {population})",
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(1)
        .tone(ctx.tone_for(*owner, true)),
        Event::CityGrew {
            city,
            owner,
            population,
        } => {
            let unlocked = ctx
                .growth_unlocks(*city, *population)
                .filter(|_| mine(*owner));
            let unlocks = unlocked
                .as_ref()
                .map(|u| format!(" · unlocks {u}"))
                .unwrap_or_default();
            line(
                Cities,
                format!(
                    "{} grew to {population} population{unlocks}",
                    ctx.city(*city)
                ),
            )
            .at(ctx.city_pos(*city))
            .players([*owner])
            .weight(if unlocked.is_some() { 2 } else { 0 })
            .tone(ctx.tone_for(*owner, true))
        }
        Event::CityStarved {
            city,
            owner,
            population,
        } => line(
            Cities,
            format!(
                "{} is starving: population fell to {population}",
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(1)
        .tone(ctx.tone_for(*owner, false)),
        Event::CityCaptured {
            city,
            from,
            to,
            bounty,
            ..
        } => {
            let assaults = battle::combined_assaults(ctx);
            let assault = battle::group(&assaults, Target::City(*city));
            let pos = ctx.city_pos(*city);
            let garrison_lost = ctx.complete().any(|x| {
                matches!(x, Event::UnitDestroyed { owner, at, .. }
                    if owner == from && Some(*at) == pos)
            });
            let bounty = bounty
                .filter(|g| *g != 0)
                .map(|g| format!(" and seized {g} Gold"))
                .unwrap_or_default();
            // A city coming home to its founder keeps all its population.
            let home = ctx
                .views()
                .find_map(|v| v.cities.iter().find(|c| c.id == *city))
                .is_some_and(|c| c.founder == Some(*to));
            let name = ctx.city(*city);
            let text = match assault {
                Some(fights) => format!(
                    "{name} fell to a combined assault by {}; {}{bounty}{}. The attackers shared its counterattack: {}",
                    battle::force(ctx, fights),
                    if garrison_lost {
                        "its garrison was destroyed and the city captured"
                    } else {
                        "the city was captured"
                    },
                    if home {
                        ". The city came home with its full population"
                    } else {
                        ""
                    },
                    battle::counter_split(fights)
                ),
                None if home => format!(
                    "{} retook {name} from {} with its full population{bounty}",
                    who(*to),
                    ctx.whom(*from)
                ),
                None => format!(
                    "{} captured {name} from {}{bounty}",
                    who(*to),
                    ctx.whom(*from)
                ),
            };
            let lost = mine(*from) && !mine(*to);
            line(if lost { Losses } else { Combat }, text)
                .at(pos)
                .players([*from, *to])
                .weight(2)
                .tone(ctx.swing(*to, *from))
        }
        Event::WallsBreached { city, owner, by } => {
            let name = ctx.city(*city);
            let ours = by.is_some_and(mine);
            let (text, tone) = if mine(*owner) {
                (
                    format!(
                        "{name}'s Walls fell. Build Walls again when the attack is over."
                    ),
                    Tone::Bad,
                )
            } else if ours {
                (
                    format!("You broke {name}'s Walls. {name} can no longer fire."),
                    Tone::Good,
                )
            } else {
                (format!("{name}'s Walls fell."), Tone::Neutral)
            };
            let players: Vec<PlayerId> = std::iter::once(*owner).chain(*by).collect();
            line(Combat, text)
                .at(ctx.city_pos(*city))
                .players(players)
                .weight(2)
                .tone(tone)
        }
        Event::AthensCityCaptured { city, from, to } => {
            let name = ctx.city(*city);
            let text = if mine(*to) {
                format!(
                    "Captured {name} from Athens: you gain one free technology. Choose it."
                )
            } else {
                format!(
                    "{} captured {name} from Athens: one free technology",
                    who(*to)
                )
            };
            line(Science, text)
                .at(ctx.city_pos(*city))
                .players([*from, *to])
                .weight(2)
                .tone(ctx.swing(*to, *from))
        }
        Event::SpartaConquest { city, player, .. } => line(
            Combat,
            format!(
                "Spartan units healed by the conquest of {}",
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*player])
        .weight(2)
        .tone(ctx.tone_for(*player, true)),
        Event::BuildingDismantled {
            city,
            owner,
            building,
            reason,
        } => line(
            Cities,
            format!(
                "The {} in {} was dismantled: {reason}",
                ctx.faction_item(*building, *owner),
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(1)
        .tone(ctx.tone_for(*owner, false)),
        Event::CityBought {
            city,
            buyer,
            seller,
            paid,
        } => {
            let deal = format!(
                "{} bought {} from {}",
                who(*buyer),
                ctx.city(*city),
                ctx.whom(*seller)
            );
            let text = if mine(*seller) && !mine(*buyer) {
                let gets = if is_me(*seller) {
                    "you get".into()
                } else {
                    let get = verb_for(&ctx.empire_of(*seller), "get");
                    format!("{} {get}", who(*seller))
                };
                format!("{deal}: {gets} {paid} Gold")
            } else {
                format!("{deal} for {paid} Gold")
            };
            line(Cities, text)
                .at(ctx.city_pos(*city))
                .players([*buyer, *seller])
                .weight(2)
                .tone(ctx.swing(*buyer, *seller))
        }
        Event::CapitalFell {
            player,
            captor,
            capital,
            cities,
        } => {
            let more = if cities.is_empty() {
                String::new()
            } else {
                format!(": {}", count_more(cities.len()))
            };
            line(
                Combat,
                format!(
                    "{} took {} and with it every city of {}{more}",
                    who(*captor),
                    ctx.city(*capital),
                    ctx.whom(*player)
                ),
            )
            .at(ctx.city_pos(*capital))
            .players([*player, *captor])
            .weight(2)
            .tone(ctx.swing(*captor, *player))
        }
        Event::ItemBought {
            city,
            owner,
            item,
            gold,
        } => line(
            Economy,
            format!(
                "{} bought {} for {gold} Gold",
                ctx.city(*city),
                ctx.built_name(item, *city, ctx.faction(*owner))
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner]),
        Event::ProductionCompleted { city, owner, item } => line(
            Cities,
            ctx.completed_text(item, *city, ctx.faction(*owner)),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(u8::from(mine(*owner)))
        .tone(ctx.tone_for(*owner, true)),
        Event::MegaprojectStarted {
            city,
            owner,
            building,
        } => line(
            Victory,
            format!(
                "{} began {} in {}",
                who(*owner),
                the_name(&ctx.faction_item(*building, *owner)),
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(2),
        Event::WonderRaceLost {
            city,
            owner,
            winner,
            building,
            production,
            gold,
            active,
        } => {
            let name = ctx.city(*city);
            let first = format!(
                "{} completed {} first",
                who(*winner),
                the_name(building_name(*building))
            );
            let mut text = if *active {
                format!("{first}: {name} stopped building it.")
            } else {
                format!("{first}, so it was taken out of {name}'s queue.")
            };
            // TS `format.ts` twin: "You got ..." for your own city; a teammate's city, and every city
            // in a watcher's view (`observer_view` or `watching = true`), names the empire.
            let recipient = who(*owner);
            if let Some(refund) = super::wonder_lost_refund_for(
                *production,
                *gold,
                &name,
                ctx.faction(*owner),
                Some(&recipient),
            ) {
                text += &format!(" {refund}");
            }
            line(Cities, text)
                .at(ctx.city_pos(*city))
                .players([*owner])
                .weight(2)
                .tone(ctx.loss_tone(*owner))
        }
        Event::TechResearched { player, tech } => {
            let unlocks = if is_me(*player) {
                let mut unlocks = ctx.tech_unlocks(*tech);
                if ctx.after.rule_experiments.colonies
                    && matches!(*tech, legatum_core::colonies::OCEAN_TECH | TechId::Sailing)
                    && ctx.after.can_cross_ocean(*player)
                {
                    unlocks.push("Ocean travel. Explore east to found self-managing colonies".into());
                }
                unlocks
            } else {
                Vec::new()
            };
            let unlocks = if unlocks.is_empty() {
                String::new()
            } else {
                format!(" · unlocks {}", unlocks.join(", "))
            };
            line(
                Science,
                format!(
                    "{} researched {}{unlocks}",
                    who(*player),
                    tech_name_in(ctx.after.rule_experiments, *tech)
                ),
            )
            .players([*player])
            .weight(u8::from(mine(*player)))
            .tone(ctx.tone_for(*player, true))
        }
        Event::ResearchQueueAdvanced { player, next } => {
            let text = match next {
                Some(t) if is_me(*player) => {
                    format!("Next research: {}", tech_name_in(ctx.after.rule_experiments, *t))
                }
                Some(t) => format!(
                    "{}: next research is {}",
                    who(*player),
                    tech_name_in(ctx.after.rule_experiments, *t)
                ),
                None => {
                    let whose = if mine(*player) {
                        String::new()
                    } else {
                        format!("{}: ", who(*player))
                    };
                    format!("{whose}Research queue finished: choose next")
                }
            };
            line(Science, text)
                .players([*player])
                .weight(if mine(*player) && next.is_none() { 2 } else { 0 })
        }
        Event::AircraftRebased {
            owner,
            kind,
            from,
            to,
            ..
        } => {
            let whose = if mine(*owner) {
                "Your".into()
            } else {
                ctx.possessive(*owner)
            };
            line(
                Orders,
                format!(
                    "{whose} {} rebased from {} to {}",
                    unit_name(*kind),
                    ctx.city(*from),
                    ctx.city(*to)
                ),
            )
            .players([*owner])
        }
        Event::TileBought {
            city,
            owner,
            tile,
            gold,
        } => {
            let name = ctx.city(*city);
            let buyer = if mine(*owner) {
                name
            } else {
                format!("{} city {name}", ctx.possessive(*owner))
            };
            line(Economy, format!("{buyer} bought a tile for {gold} Gold"))
                .at(*tile)
                .players([*owner])
        }
        Event::CityLooted {
            city,
            owner,
            at,
            gold,
            population_lost,
        } => {
            let mut lost = Vec::new();
            if *gold > 0 {
                lost.push(format!("−{gold} Gold"));
            }
            if *population_lost > 0 {
                lost.push(format!("−{population_lost} population"));
            }
            let lost = if lost.is_empty() {
                String::new()
            } else {
                format!(": {}", lost.join(", "))
            };
            line(
                Combat,
                format!(
                    "Barbarians looted {} city {}{lost}",
                    ctx.whose(*owner),
                    ctx.city(*city)
                ),
            )
            .at(*at)
            .players([*owner])
            .weight(ctx.news_weight(*owner))
            .tone(ctx.tone_for(*owner, false))
        }
        Event::TilePillaged {
            raider,
            unit,
            unit_kind,
            owner,
            city,
            at,
            improvement,
            gold,
            healed,
            food,
        } => {
            let gain = if *healed > 0 {
                format!(" (+{healed} health)")
            } else if *gold > 0 {
                format!(" (+{gold} Gold)")
            } else {
                food.as_ref()
                    .map(|f| format!(" ({})", ctx.food_gain(f)))
                    .unwrap_or_default()
            };
            let place = match city {
                Some(c) => format!("near {}", ctx.city(*c)),
                None => ctx.at(*at),
            };
            let whose = if mine(*owner) {
                "your".into()
            } else {
                ctx.possessive(*owner)
            };
            line(
                Combat,
                format!(
                    "{} pillaged {whose} {} {place}{gain}",
                    ctx.unit(*unit, *raider, Some(*unit_kind)),
                    legatum_core::improvements::name(*improvement, false)
                ),
            )
            .at(*at)
            .players([*raider, *owner])
            .weight(ctx.news_weight(*owner))
            .tone(ctx.swing(*raider, *owner))
        }
        Event::TileClaimed { city, owner, tile } => {
            let what = ctx
                .claimed(*tile, *owner)
                .unwrap_or_else(|| format!("a tile {}", ctx.at(*tile)));
            line(Cities, format!("{} claimed {what}", ctx.city(*city)))
                .at(*tile)
                .players([*owner])
                .tone(ctx.tone_for(*owner, true))
        }
        Event::TileBuyLost {
            city,
            owner,
            tile,
            winner,
            rule,
            ..
        } => {
            let whose = if is_me(*winner) { "your" } else { "its" };
            let why = match rule {
                TileContestRule::Closer => format!("{whose} city is closer"),
                TileContestRule::Larger => format!("{whose} city is just as close but larger"),
                TileContestRule::Older => {
                    format!("{whose} city is just as close and as large, but older")
                }
                TileContestRule::PaidMore => format!("{whose} city paid a higher price"),
                TileContestRule::Draw => "a random draw broke an exact tie".into(),
            };
            line(
                Economy,
                format!(
                    "{} tile purchase near {} failed: {} bought it the same turn, and {why}.",
                    ctx.possessive(*owner),
                    ctx.city(*city),
                    ctx.whom(*winner)
                ),
            )
            .at(*tile)
            .players([*owner])
            .weight(if is_me(*owner) { 2 } else { 0 })
            .tone(ctx.tone_for(*owner, false))
        }
        Event::TileReleased { city, owner, tile } => line(
            Cities,
            format!(
                "{} gave up a tile {} as its population fell",
                ctx.city(*city),
                ctx.at(*tile)
            ),
        )
        .at(*tile)
        .players([*owner])
        .tone(ctx.tone_for(*owner, false)),
        Event::TilesReassigned {
            from,
            to,
            owner,
            tiles,
        } => {
            let it = if tiles.len() == 1 { "it" } else { "them" };
            line(
                Cities,
                format!(
                    "{} took over {} from {} so it can work {it}",
                    ctx.city(*to),
                    count(tiles.len(), "tile", "tiles"),
                    ctx.city(*from)
                ),
            )
            .at(tiles.first().copied())
            .players([*owner])
            .tone(ctx.tone_for(*owner, true))
        }
        Event::RuinExplored {
            unit,
            owner,
            at,
            reward,
        } => {
            let (effect, major) = ctx.ruin(reward, ctx.faction(*owner));
            line(
                Discoveries,
                format!(
                    "{} explored an ancient ruin: {effect}",
                    ctx.unit(*unit, *owner, None)
                ),
            )
            .at(*at)
            .players([*owner])
            .weight(if major { 2 } else { 1 })
            .tone(ctx.tone_for(*owner, true))
        }
        Event::WonderDiscovered {
            owner,
            at,
            wonder,
            gold,
            science,
        } => {
            let reward = if *gold != 0 {
                format!("+{gold} Gold")
            } else {
                format!("+{science} Science")
            };
            line(
                Discoveries,
                format!("{} discovered {}: {reward}", who(*owner), wonder.name()),
            )
            .at(*at)
            .players([*owner])
            .weight(2)
            .tone(ctx.tone_for(*owner, true))
        }
        Event::CapitalTaken {
            captor,
            capital,
            name,
        } => line(
            Victory,
            format!(
                "{} took the original capital {name}: +1 VP while holding it",
                who(*captor)
            ),
        )
        .at(ctx.city_pos(*capital))
        .players([*captor])
        .weight(2)
        .tone(ctx.tone_for(*captor, true)),
        Event::CapitalLost {
            player,
            capital,
            name,
        } => {
            let hold = if is_me(*player) {
                "hold".into()
            } else {
                verb_for(&ctx.empire_of(*player), "hold")
            };
            line(
                Victory,
                format!(
                    "{} no longer {hold} the original capital {name}: −1 VP",
                    who(*player)
                ),
            )
            .at(ctx.city_pos(*capital))
            .players([*player])
            .weight(2)
            .tone(if is_me(*player) {
                Tone::Bad
            } else {
                Tone::Neutral
            })
        }
        Event::GoldGiven { from, to, amount } => {
            // A payment follows the accepted offer it pays for ("40 Gold for Peace").
            let deal = match i.checked_sub(1).map(|n| &ctx.events[n]) {
                Some(VisibleEvent::Complete(Event::ProposalAccepted { proposal, .. }))
                    if proposal.gold != 0 =>
                {
                    match proposal.kind {
                        TreatyKind::Peace => " for Peace",
                        TreatyKind::Alliance => " for an Alliance",
                        TreatyKind::OpenBorders => " for Open Borders",
                        TreatyKind::Trade => " for a Trade deal",
                    }
                }
                _ => "",
            };
            let giver = if is_me(*from) {
                "You".into()
            } else {
                cap(&who(*from))
            };
            let taker = ctx.whom(*to);
            line(
                Economy,
                format!("{giver} gave {taker} {amount} Gold{deal}"),
            )
            .players([*from, *to])
            .weight(2)
            .tone(if is_me(*to) { Tone::Good } else { Tone::Neutral })
        }
        Event::EraEntered { player, era, first } => {
            let category = if ctx.era(*era).is_some() {
                Victory
            } else {
                Science
            };
            let first_word = if *first { " first" } else { "" };
            line(
                category,
                format!(
                    "{} entered the {} era{first_word}",
                    who(*player),
                    ctx.era_or_default(*era)
                ),
            )
            .players([*player])
            .weight(if *first || mine(*player) { 2 } else { 1 })
            .tone(ctx.tone_for(*player, true))
        }
        Event::AgeBegan { era, first } => {
            let name = ctx.era_or_default(*era);
            line(
                Victory,
                format!(
                    "The {} began: {} entered the {name} era first.{}",
                    age_name(&name),
                    who(*first),
                    // Mission trees: an Age has no card.
                    if ctx.after.rule_experiments.missions {
                        ""
                    } else {
                        " Its card is open to every empire."
                    }
                ),
            )
            .weight(2)
            .tone(ctx.tone_for(*first, true))
        }
        Event::EraObjectiveScored {
            player,
            era,
            slot,
            objective,
            vp,
            how,
        } => {
            let known = ctx
                .after
                .eras
                .iter()
                .find(|x| x.era == *era)
                .is_some_and(|x| x.objectives.iter().any(|o| o.slot == *slot));
            let card = if known {
                objective.split(':').next().unwrap_or(objective)
            } else {
                objective
            };
            let how = if is_me(*player) {
                its_to_your(how)
            } else {
                how.clone()
            };
            let mut letters = how.chars();
            let how = letters
                .next()
                .map(|c| format!(" ({}{})", c.to_lowercase(), letters.as_str()))
                .unwrap_or_default();
            line(
                Victory,
                format!(
                    "{} scored {} with {card}: +{vp} VP{how}",
                    who(*player),
                    ctx.age(*era)
                ),
            )
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::TreatiseBegun {
            player,
            era,
            price,
            paid,
        } => line(
            Victory,
            format!(
                "{} began the Treatise of {}: {} of {} Science paid. {} research waits until the rest is paid.",
                who(*player),
                ctx.age(*era),
                thousands(*paid as i32),
                thousands(*price as i32),
                if is_me(*player) { "Your" } else { "Its" }
            ),
        )
        .players([*player])
        .weight(1),
        Event::TributeBegun { player, era, price } => line(
            Victory,
            format!(
                "{} began paying the Tribute of {}: {} Food. {} cities don't grow until it is paid.",
                who(*player),
                ctx.age(*era),
                thousands(*price as i32),
                if is_me(*player) { "Your" } else { "Its" }
            ),
        )
        .players([*player])
        .weight(1),
        Event::LevyEnded { player } => {
            let (whose, its) = if is_me(*player) {
                ("Your".into(), "Your strategic resources supply your units")
            } else {
                (
                    ctx.possessive(*player),
                    "Its strategic resources supply its units",
                )
            };
            line(Victory, format!("{whose} Levy ended. {its} again."))
                .players([*player])
                .weight(1)
                .tone(ctx.tone_for(*player, true))
        }
        Event::GreatWorkCompleted {
            player,
            building,
            vp,
            again,
            ..
        } => {
            let verb = match (again, is_me(*player)) {
                (true, _) => "retook".into(),
                (_, true) => "hold".into(),
                _ => verb_for(&ctx.empire_of(*player), "hold"),
            };
            line(
                Victory,
                format!(
                    "{} {verb} {}{}",
                    who(*player),
                    the_name(building_name(*building)),
                    worth('+', *vp)
                ),
            )
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::GreatWorkLost {
            player,
            building,
            vp,
            ..
        } => line(
            Victory,
            format!(
                "{} lost {}{}",
                who(*player),
                the_name(building_name(*building)),
                worth('−', *vp)
            ),
        )
        .players([*player])
        .weight(2)
        .tone(ctx.loss_tone(*player)),
        Event::SwarmUnleashed { player, cities } => {
            let lost: i32 = cities.iter().map(|c| c.lost).sum();
            let tiles: u32 = cities.iter().map(|c| c.tiles).sum();
            let end = if mine(*player) {
                " (+2 VP, kept for good)"
            } else {
                ": its cities are thin"
            };
            line(
                Victory,
                format!(
                    "{} kindled the New Fire: {lost} population sacrificed across {}, {} released{end}",
                    who(*player),
                    count(cities.len(), "city", "cities"),
                    count(tiles as usize, "tile", "tiles")
                ),
            )
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::ScorchedEarth {
            player,
            improvements_destroyed,
            strategic_destroyed,
        } => {
            let supply = match *strategic_destroyed as usize {
                0 => String::new(),
                n => format!(
                    " ({} lost until rebuilt)",
                    count(n, "strategic supply bonus", "strategic supply bonuses")
                ),
            };
            let end = if mine(*player) {
                " (+2 VP, kept for good)"
            } else {
                ": its countryside lies bare"
            };
            let improvements = count(
                *improvements_destroyed as usize,
                "tile improvement",
                "tile improvements",
            );
            line(
                Victory,
                format!(
                    "{} enacted Scorched Earth: {improvements} destroyed{supply}{end}",
                    who(*player)
                ),
            )
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::TombStarted { player, turns: n } => {
            let left = turns(TOMB_TURNS.saturating_sub(*n));
            let text = if is_me(*player) {
                format!(
                    "You {} the Royal Tomb: your cities don't build or grow for {left}.",
                    if *n > 0 { "resumed" } else { "started" }
                )
            } else {
                format!(
                    "{} is building its Royal Tomb: its cities do not build or grow. {left} of work left",
                    who(*player)
                )
            };
            line(Victory, text).players([*player]).weight(2)
        }
        Event::TombPaused { player, turns: n } => {
            let at = format!("Royal Tomb at {n} of {TOMB_TURNS} turns");
            let text = if is_me(*player) {
                format!(
                    "You paused the {at}: your cities build and grow again. The count is kept"
                )
            } else {
                format!(
                    "{} paused its {at}: its cities build and grow again",
                    who(*player)
                )
            };
            line(Victory, text).players([*player]).weight(2)
        }
        Event::TombRaised {
            player, name, at, ..
        } => {
            let text = if is_me(*player) {
                format!("The Royal Tomb stands in {name}: your cities build and grow again")
            } else {
                format!("{} Royal Tomb stands in {name}", ctx.whose(*player))
            };
            line(Victory, text)
                .at(*at)
                .players([*player])
                .weight(2)
                .tone(ctx.tone_for(*player, true))
        }
        Event::SakokuClosed { player } => {
            let text = if mine(*player) {
                format!(
                    "You closed the country (Sakoku): no war, no Alliances, no tech diffusion, and nobody may cross your land at Peace. After {SAKOKU_TURNS} turns closed, you hold +2 VP"
                )
            } else {
                format!(
                    "{} closed the country (Sakoku): it can't declare war or ally, learns nothing from abroad, and nobody may cross its land at Peace. After {SAKOKU_TURNS} turns closed it holds 2 VP",
                    who(*player)
                )
            };
            line(Victory, text).players([*player]).weight(2)
        }
        Event::SakokuReopened { player, turns: n } => {
            let closed = turns(*n);
            let text = if mine(*player) {
                format!(
                    "You reopened the country after {closed} closed: Sakoku and its VP are lost, and the count restarts"
                )
            } else {
                format!(
                    "{} reopened the country after {closed} closed: its Sakoku VP is gone, and it can declare war and ally again",
                    who(*player)
                )
            };
            line(Victory, text)
                .players([*player])
                .weight(2)
                .tone(if mine(*player) {
                    Tone::Neutral
                } else {
                    Tone::Good
                })
        }
        Event::SignalBroadcast {
            from,
            receivers,
            techs_each,
        } => {
            let names: Vec<String> = receivers.iter().map(|r| who(*r)).collect();
            let gain = if names.is_empty() {
                "nobody gains".into()
            } else {
                format!("{} each gain", names.join(", "))
            };
            let received = ctx.me().is_some_and(|m| receivers.contains(&m));
            let text = if is_me(*from) {
                format!(
                    "You shared learning: {gain} {techs_each} free technologies of their choice (+2 VP, kept for good)"
                )
            } else if received {
                format!(
                    "{} shared learning: you gain {techs_each} free technologies of your choice. Choose them.",
                    who(*from)
                )
            } else {
                format!(
                    "{} shared learning: {gain} {techs_each} free technologies",
                    who(*from)
                )
            };
            let players: Vec<PlayerId> = std::iter::once(*from)
                .chain(receivers.iter().copied())
                .collect();
            line(Victory, text)
                .players(players)
                .weight(2)
                .tone(if mine(*from) || received {
                    Tone::Good
                } else {
                    Tone::Neutral
                })
        }
        Event::RoadsLaid {
            owner, city, at, ..
        } => {
            let city = ctx.city(*city);
            let text = if mine(*owner) {
                format!("The Yam Network: roads now link every city to {city}")
            } else {
                format!(
                    "{} built the Yam Relay Station: roads now link every city to {city}. Capture it for its 2 VP.",
                    who(*owner)
                )
            };
            line(Victory, text)
                .at(*at)
                .players([*owner])
                .weight(2)
                .tone(ctx.tone_for(*owner, true))
        }
        Event::VeteranRetired {
            player,
            unit,
            kind,
            city,
            retired,
            of,
        } => {
            let last = retired >= of;
            line(
                Victory,
                format!(
                    "{} retired a {} with honour in {}: {retired} of {of} toward {}{}",
                    who(*player),
                    ctx.unit_name(*unit, *player, Some(*kind)),
                    ctx.city(*city),
                    goal_name(Faction::Sparta),
                    if last { " (+2 VP, kept for good)" } else { "" }
                ),
            )
            .players([*player])
            .weight(if last { 2 } else { 1 })
            .tone(Tone::Good)
        }
        Event::WildCalled { player, camps } => {
            let one = *camps == 1;
            let stand = if one { "camp now stands" } else { "camps now stand" };
            let start = format!("{} called the warbands: {camps} wild {stand}", who(*player));
            let text = if mine(*player) {
                let place = if one { "your territory" } else { "your cities" };
                format!("{start} in {place}")
            } else {
                format!(
                    "{start} in its land. Clearing one takes its VP away, and pays the usual Gold"
                )
            };
            line(Victory, text)
                .players([*player])
                .weight(2)
                .tone(ctx.tone_for(*player, true))
        }
        Event::FreeTechsChosen {
            player,
            from,
            techs,
        } => {
            let names: Vec<&str> = techs
                .iter()
                .map(|t| tech_name_in(ctx.after.rule_experiments, *t))
                .collect();
            let source = from
                .map(|p| format!(" (from {} broadcast)", possessive_of(&who(p))))
                .unwrap_or_default();
            line(
                Science,
                format!(
                    "{} chose {} free {}: {}{source}",
                    who(*player),
                    techs.len(),
                    if techs.len() == 1 {
                        "technology"
                    } else {
                        "technologies"
                    },
                    names.join(", ")
                ),
            )
            .players([*player])
            .weight(1)
            .tone(ctx.tone_for(*player, true))
        }
        Event::UnitPromoted {
            unit,
            owner,
            unit_kind,
            level,
            healed,
            at,
        } => {
            let heal = if *healed > 0 {
                format!(", +{healed} health")
            } else {
                String::new()
            };
            line(
                Combat,
                format!(
                    "{} was promoted to level {level} (+{}% strength{heal})",
                    ctx.unit(*unit, *owner, Some(*unit_kind)),
                    i32::from(*level) * PROMOTION_STRENGTH_PERCENT
                ),
            )
            .at(*at)
            .players([*owner])
            .weight(1)
            .tone(ctx.tone_for(*owner, true))
        }
        Event::UnitNamed {
            unit,
            owner,
            unit_kind,
            name,
            at,
            ..
        } => line(
            Combat,
            format!(
                "{} earned its name: {name}",
                ctx.unit(*unit, *owner, Some(*unit_kind))
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(2)
        .tone(ctx.tone_for(*owner, true)),
        Event::UnitSpecialized {
            unit,
            owner,
            unit_kind,
            perk,
            at,
        } => line(
            Orders,
            format!(
                "{} specialized in {} ({})",
                ctx.unit(*unit, *owner, Some(*unit_kind)),
                perk_name(*perk),
                perk_summary(*perk)
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(1)
        .tone(ctx.tone_for(*owner, true)),
        Event::ResourcesRevealed {
            player,
            resource,
            city,
            supply,
            ..
        } => {
            let name = resources::name(*resource);
            let tone = ctx.tone_for(*player, true);
            match city {
                None => {
                    let tech = resources::revealed_by(ctx.after.rule_experiments, *resource)
                        .map_or("Research", |t| tech_name_in(ctx.after.rule_experiments, t));
                    let text = if ctx.after.rule_experiments.industry
                        && *resource == resources::Resource::Oil
                    {
                        format!(
                            "{tech} reveals Oil: you have no Oil deposit inside your borders yet. Without Oil, your Factories cannot make Machines for armour or aircraft. Trade for Oil or claim a deposit."
                        )
                    } else {
                        format!(
                            "{tech} reveals {name}: you have no {name} deposit inside your borders yet. Bring one inside to get {name}."
                        )
                    };
                    line(Discoveries, text).weight(u8::from(mine(*player)))
                }
                Some(c) => line(
                    Economy,
                    format!(
                        "{name} found near {}: +{supply} {name} supply",
                        ctx.city(*c)
                    ),
                )
                .weight(if mine(*player) { 2 } else { 0 }),
            }
            .players([*player])
            .tone(tone)
        }
        Event::SupplyShortage {
            reason,
            player,
            resource,
            idle,
            supplied,
            used,
        } => shortage_line(ctx, *player, *resource, *idle, *supplied, *used, *reason),
        Event::SteelShortage {
            player,
            idle,
            used,
            ..
        } => {
            if *idle == 0 && *used == 0 {
                line(Economy, "No unit uses Steel any more")
                    .players([*player])
                    .weight(0)
                    .tone(Tone::Neutral)
            } else if *idle == 0 {
                line(Economy, "Steel supply restored")
                    .players([*player])
                    .weight(if mine(*player) { 2 } else { 0 })
                    .tone(ctx.tone_for(*player, true))
            } else {
                line(
                    Economy,
                    "Short of Steel. Build or restore a Forge for +1 Steel.",
                )
                .players([*player])
                .weight(if mine(*player) { 2 } else { 0 })
                .tone(ctx.tone_for(*player, false))
            }
        }
        Event::MunitionsShortage {
            player,
            idle,
            used,
            ..
        } => {
            if *idle == 0 && *used == 0 {
                line(Economy, "No unit uses Munitions any more")
                    .players([*player])
                    .weight(0)
                    .tone(Tone::Neutral)
            } else if *idle == 0 {
                line(Economy, "Munitions supply restored")
                    .players([*player])
                    .weight(if mine(*player) { 2 } else { 0 })
                    .tone(ctx.tone_for(*player, true))
            } else {
                line(
                    Economy,
                    "Short of Munitions. Build a Munitions Works and secure Niter and Coal.",
                )
                .players([*player])
                .weight(if mine(*player) { 2 } else { 0 })
                .tone(ctx.tone_for(*player, false))
            }
        }
        Event::MachinesShortage {
            player,
            idle,
            used,
            ..
        } => {
            if *idle == 0 && *used == 0 {
                line(Economy, "No unit uses Machines any more")
                    .players([*player])
                    .weight(0)
                    .tone(Tone::Neutral)
            } else if *idle == 0 {
                line(Economy, "Machines supply restored")
                    .players([*player])
                    .weight(if mine(*player) { 2 } else { 0 })
                    .tone(ctx.tone_for(*player, true))
            } else {
                line(
                    Economy,
                    "Short of Machines. Build a working Factory and secure Steel and Oil.",
                )
                .players([*player])
                .weight(if mine(*player) { 2 } else { 0 })
                .tone(ctx.tone_for(*player, false))
            }
        }
        Event::ResourceLeaseExpiring {
            player,
            from,
            resource,
            amount,
            turns_left,
        } => {
            let rname = resources::name(*resource);
            let turn_word = if *turns_left == 1 { "turn" } else { "turns" };
            let supplier = who(*from);
            let text = if is_me(*player) {
                format!(
                    "Your {amount} {rname} lease from {supplier} ends in {turns_left} {turn_word}. Renew it to keep your supply."
                )
            } else {
                format!(
                    "{} {amount} {rname} lease from {supplier} ends in {turns_left} {turn_word}.",
                    cap(&ctx.possessive(*player))
                )
            };
            line(Economy, text)
                .players([*player, *from])
                .weight(if mine(*player) { 2 } else { 0 })
                .tone(ctx.tone_for(*player, false))
        }
        Event::SiegeBought { unit, owner, gold } => {
            let unit = ctx.unit(*unit, *owner, None);
            let text = if *gold > 0 {
                format!("{unit} bought Siege for {gold} Gold: full damage to Walls")
            } else {
                format!("{unit} equipped Siege: full damage to Walls")
            };
            line(Economy, text).players([*owner])
        }
        Event::SiegeRemoved { unit, owner } => {
            let unit = ctx.unit(*unit, *owner, None);
            let freed = if ctx.after.rule_experiments.industry {
                "Steel"
            } else {
                "Iron"
            };
            line(Economy, format!("{unit} removed Siege, freeing 1 {freed}")).players([*owner])
        }
        Event::UnitUpgraded {
            unit,
            owner,
            to,
            gold,
        } => {
            // The view after shows the new kind; with no earlier one the line names no source.
            let to = unit_item(*to, ctx.faction(*owner));
            let source = ctx
                .unit_kind_before(*unit)
                .filter(|k| ctx.unit_name(*unit, *owner, Some(*k)) != to);
            let subject = match source {
                Some(k) => ctx.unit(*unit, *owner, Some(k)),
                None => format!("{} unit", ctx.possessive(*owner)),
            };
            line(
                Economy,
                format!("{subject} upgraded to {to} for {gold} Gold"),
            )
            .players([*owner])
        }
        Event::OrderFailed { player, reason } => {
            let (category, text, at) = match city_production_failure(reason) {
                Some((city, text)) => {
                    let text = if is_me(*player) {
                        text
                    } else {
                        format!("{}: {text}", who(*player))
                    };
                    (Cities, text, ctx.city_named(city))
                }
                None => (Orders, ctx.order_failed(*player, reason), None),
            };
            line(category, text)
                .at(at)
                .players([*player])
                .weight(u8::from(mine(*player)))
                .tone(ctx.tone_for(*player, false))
        }
        Event::PlayerEliminated { player, rebels } => {
            let name = who(*player);
            let (text, their) = if is_me(*player) {
                ("You have been eliminated".into(), "your")
            } else if plural_people(&ctx.empire_of(*player)) {
                (format!("{name} have been eliminated"), "their")
            } else {
                (format!("{name} has been eliminated"), "its")
            };
            let rose = match rebels {
                0 => String::new(),
                1 => format!(" and 1 of {their} units became a barbarian rebel"),
                n => format!(" and {n} of {their} units became barbarian rebels"),
            };
            line(Victory, format!("{text}{rose}"))
                .players([*player])
                .weight(2)
                .tone(ctx.tone_for(*player, false))
        }
        Event::VictoryHoldStarted {
            team,
            target,
            turns_needed,
            ..
        } => {
            let own = ctx.is_own_team(*team);
            let subject = if own {
                ctx.own_subject().into()
            } else {
                cap(&ctx.empire(*team))
            };
            line(
                Victory,
                format!(
                    "{subject} reached {target} VP and must hold it for {} to win",
                    turns(*turns_needed)
                ),
            )
            .weight(2)
            .tone(if own {
                Tone::Good
            } else if ctx.allied(*team) {
                Tone::Neutral
            } else {
                Tone::Bad
            })
        }
        Event::VictoryHoldBroken {
            team,
            turns_held,
            target,
            ..
        } => {
            let own = ctx.is_own_team(*team);
            let whose = if own {
                "Your".into()
            } else {
                cap(&possessive_of(&ctx.empire(*team)))
            };
            line(
                Victory,
                format!(
                    "{whose} hold on {target} VP was broken after {turns_held} of {VP_HOLD_TURNS} turns"
                ),
            )
            .weight(2)
            .tone(if own || ctx.allied(*team) {
                Tone::Bad
            } else {
                Tone::Good
            })
        }
        Event::GameWon { team, reason } => {
            let own = ctx.is_own_team(*team);
            let subject = match (own, ctx.own_subject()) {
                (true, "You") => "You win".into(),
                (true, team) => format!("{team} wins"),
                (false, _) => {
                    let verb = verb_for(&ctx.empire_label(*team), "win");
                    format!("{} {verb}", cap(&ctx.empire(*team)))
                }
            };
            line(Victory, format!("{subject}{}", victory_suffix(reason)))
                .weight(2)
                .tone(if own { Tone::Good } else { Tone::Bad })
        }
        Event::GameDrawn { reason } => {
            line(Victory, format!("The game ends in a draw: {reason}")).weight(2)
        }
        Event::BarbarianCampSpawned { at, .. } => {
            line(Combat, format!("A barbarian camp appeared {}", ctx.at(*at))).at(*at)
        }
        Event::BarbarianCampDiscovered { at, .. } => line(
            Discoveries,
            format!("Barbarian camp sighted {}", ctx.at(*at)),
        )
        .at(*at)
        .players(
            ctx.own_team()
                .map_or_else(Vec::new, |t| ctx.team_players(t)),
        )
        .weight(1),
        Event::BarbarianScoutSpotted {
            unit,
            city,
            owner,
            at,
        } => {
            let start = format!("A barbarian scout spotted {}", ctx.city(*city));
            let dead = ctx
                .complete()
                .any(|x| matches!(x, Event::UnitDestroyed { unit: u, .. } if u == unit));
            let l = if dead {
                line(
                    Combat,
                    format!("{start} but was destroyed before it got home."),
                )
                .weight(1)
            } else {
                line(
                    Combat,
                    format!(
                        "{start} and is heading home. Kill it before it reaches its camp, or raiders will follow."
                    ),
                )
                .weight(2)
                .tone(ctx.tone_for(*owner, false))
            };
            l.at(*at).players([*owner])
        }
        Event::BarbarianRaidLaunched {
            city,
            owner,
            direction,
            ..
        } => line(
            Combat,
            format!(
                "Barbarian raiders are gathering to raid {} from a camp to the {direction}",
                ctx.city(*city)
            ),
        )
        .at(ctx.city_pos(*city))
        .players([*owner])
        .weight(2)
        .tone(ctx.tone_for(*owner, false)),
        Event::BarbarianCampCleared {
            at,
            by,
            unit,
            gold,
            bombed,
            food,
            ..
        } => {
            let place = ctx.at(*at);
            let (text, weight) = match unit {
                None => (
                    format!(
                        "{} borders dispersed a barbarian camp {place}",
                        ctx.possessive(*by)
                    ),
                    1,
                ),
                Some(u) => {
                    let unit = ctx.unit(*u, *by, None);
                    let gains = match food {
                        Some(f) => ctx.food_gain(f),
                        None if *gold == 0 => {
                            "+0 Gold (no Gold for a camp your own rite raised)".into()
                        }
                        None => format!("+{gold} Gold"),
                    };
                    let text = if *bombed {
                        format!("{unit} destroyed an empty barbarian camp {place} (no Gold)")
                    } else {
                        format!("{unit} cleared a barbarian camp {place}: {gains}")
                    };
                    (text, 2)
                }
            };
            line(Combat, text)
                .at(*at)
                .players([*by])
                .weight(weight)
                .tone(ctx.tone_for(*by, true))
        }
        Event::ProvinceFormed {
            owner,
            seat: _,
            name,
            at,
        } => line(
            Cities,
            format!("{} formed a province seated at {name}", who(*owner)),
        )
        .at(*at)
        .players([*owner])
        .weight(2)
        .tone(ctx.tone_for(*owner, true)),
        Event::CityDispositionSet {
            owner,
            city,
            disposition,
        } => {
            let verb = match disposition {
                legatum_core::CityDispositionChoice::Annex => "annexed",
                legatum_core::CityDispositionChoice::Occupy => "occupied",
                legatum_core::CityDispositionChoice::Raze => "began razing",
            };
            line(
                Cities,
                format!("{} {verb} {}", who(*owner), ctx.city(*city)),
            )
            .at(ctx.city_pos(*city))
            .players([*owner])
            .weight(2)
            .tone(ctx.tone_for(*owner, true))
        }
    })
}

/// How bombardment killed a city's population: air strikes past a dead garrison, or plain fire.
fn bombard_how(overkill: i32, lost: i32) -> &'static str {
    if overkill > 0 && overkill == lost {
        "air strikes spilling past its garrison"
    } else {
        "bombardment"
    }
}

fn turns_left(n: i32) -> String {
    format!("{n} {} left", if n == 1 { "turn" } else { "turns" })
}

fn count_more(n: usize) -> String {
    format!("{n} more {}", if n == 1 { "city" } else { "cities" })
}

/// "Paid with its Gold" as "Paid with your Gold": the word "its" on its own.
fn its_to_your(text: &str) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("its") {
        let (before, after) = (&rest[..at], &rest[at + 3..]);
        let inside = before.ends_with(word) || (before.is_empty() && out.ends_with(word));
        out.push_str(before);
        out.push_str(if inside || after.starts_with(word) {
            "its"
        } else {
            "your"
        });
        rest = after;
    }
    out + rest
}

impl Ctx<'_> {
    /// A city by name, or by its place when the player never knew it.
    fn city_or_place(&self, city: CityId, at: Hex) -> String {
        if self.city_pos(city).is_some() {
            self.city(city)
        } else {
            self.at(at)
        }
    }

    /// A known city's tile by its name, for a reason that names the city.
    fn city_named(&self, name: &str) -> Option<Hex> {
        self.before
            .into_iter()
            .chain([self.after])
            .flat_map(|v| &v.cities)
            .find(|c| self.city(c.id) == name)
            .and_then(|c| self.city_pos(c.id))
    }
}

fn shortage_line(
    ctx: &Ctx,
    player: PlayerId,
    resource: Resource,
    idle: u32,
    supplied: i32,
    used: u32,
    reason: Option<ShortageReason>,
) -> ReportLine {
    let name = resources::name(resource);
    let news = if ctx.mine(player) { 2 } else { 0 };
    let base = |text: String| line(Category::Economy, text).players([player]);
    if idle == 0 && used == 0 {
        // The last user was lost, so supply did not come back.
        return base(format!("No building or unit uses {name} any more"));
    }
    if idle == 0 {
        return base(format!("{name} supply restored"))
            .weight(news)
            .tone(ctx.tone_for(player, true));
    }
    let names: &[String] = ctx
        .after
        .supply
        .iter()
        .find(|s| s.resource == resource && ctx.mine(player))
        .map_or(&[], |s| &s.idle);
    let users = if names.is_empty() {
        String::new()
    } else {
        let more = if names.len() > 3 {
            format!(", and {} more", names.len() - 3)
        } else {
            String::new()
        };
        let first = names[..names.len().min(3)].join(", ");
        format!(" Idle: {first}{more}.")
    };
    let short = if idle == 1 {
        format!("Short of {name}: 1 building or unit is idle")
    } else {
        format!("Short of {name}: {idle} buildings or units are idle")
    };
    let text = match reason {
        Some(ShortageReason::Levy { free_turn }) => format!(
            "{short}, because the Levy takes all your {name} until turn {free_turn}.{users}"
        ),
        Some(ShortageReason::Undelivered) => {
            format!("{short} ({used} needed).{users} Your delivery did not arrive.")
        }
        Some(ShortageReason::LeasedOut) => {
            format!("{short} ({used} needed).{users} All your {name} is leased out.")
        }
        Some(ShortageReason::InactiveDeposits) => {
            format!("{short} ({used} needed).{users} Your {name} deposits give no supply now.")
        }
        None if supplied == 0 => format!("{short}.{users} 0 {name} available, {used} needed."),
        Some(ShortageReason::NoDeposit) | None => {
            let have = if supplied > 0 {
                format!("{supplied} {name}")
            } else {
                format!("no {name}")
            };
            let fix = fix_clause(resource, supplied > 0, ctx.faction(player));
            format!("{short}.{users} You have {have} and need {used}. {fix}")
        }
    };
    base(text)
        .at(ctx.idle_at(resource))
        .weight(news)
        .tone(ctx.tone_for(player, false))
}

/// Two sides of a war or treaty: a team of two ("the Mongols and Rome") takes a comma before the other side.
fn both(a: &str, b: &str) -> String {
    let comma = if a.contains(" and ") || b.contains(" and ") {
        ","
    } else {
        ""
    };
    format!("{a}{comma} and {b}")
}

/// A diplomacy event: treaties and offers are named by the empires involved, never by their ids.
fn diplomacy_line(ctx: &Ctx, e: &Event) -> Option<ReportLine> {
    let is_own = |t: TeamId| ctx.is_own_team(t);
    let dip = |teams: &[TeamId], text: String| {
        let players: Vec<PlayerId> = teams.iter().flat_map(|t| ctx.team_players(*t)).collect();
        line(Category::Diplomacy, cap(&text)).players(players)
    };
    let bad_if = |bad: bool| if bad { Tone::Bad } else { Tone::Neutral };
    Some(match e {
        Event::TreatyActivated { relation: r } => dip(
            &[r.a, r.b],
            format!(
                "Alliance {} signed · begins turn {}",
                ctx.between(r.a, r.b),
                r.effective_turn
            ),
        )
        .weight(2),
        Event::BordersOpened { a, b, .. } => dip(
            &[*a, *b],
            format!("Open Borders {} begin.", ctx.between(*a, *b)),
        )
        .weight(2),
        Event::BordersClosed { a, b, reason, .. } => {
            let closed = reason.ends_with("closed the borders");
            let why = if closed {
                format!("{}.", ctx.rename(reason))
            } else if reason == "They went to War" {
                "War.".into()
            } else if reason.starts_with("They signed an Alliance") {
                "the Alliance includes them.".into()
            } else {
                "an empire fell.".into()
            };
            let text = if closed && (is_own(*a) || is_own(*b)) {
                why
            } else {
                format!("Open Borders {} end: {why}", ctx.between(*a, *b))
            };
            dip(&[*a, *b], text).weight(2)
        }
        Event::TreatyEnded {
            treaty_id,
            a,
            b,
            effective_turn,
            reason,
        } => {
            let leaver = reason.strip_suffix(" left the Alliance").and_then(|label| {
                [*a, *b].into_iter().find(|t| {
                    let names: Vec<String> = ctx
                        .team_players(*t)
                        .into_iter()
                        .map(|p| ctx.seat_name(p))
                        .collect();
                    names.join(" & ") == label
                })
            });
            match leaver {
                Some(leaver) => {
                    let stayer = if leaver == *a { *b } else { *a };
                    dip(
                        &[*a, *b],
                        format!(
                            "{} left the Alliance with {} · turn {effective_turn}",
                            cap(&ctx.side(leaver)),
                            ctx.side(stayer)
                        ),
                    )
                    .weight(2)
                    .tone(bad_if(is_own(stayer)))
                }
                None => {
                    let reason = ctx.rename(reason);
                    let why = if reason == "Alliance ended" || reason == "Alliance broken" {
                        String::new()
                    } else {
                        format!(": {reason}")
                    };
                    let known = ctx.views().any(|v| {
                        v.diplomacy.relations.iter().any(|r| {
                            r.state == RelationState::Alliance
                                && r.security.as_ref().is_some_and(|s| s.id == *treaty_id)
                        })
                    });
                    let treaty = if known { "Alliance" } else { "Treaty" };
                    dip(
                        &[*a, *b],
                        format!(
                            "{treaty} {} ended turn {effective_turn}{why}",
                            ctx.between(*a, *b)
                        ),
                    )
                    .weight(2)
                }
            }
        }
        Event::TreatyBreached {
            by,
            with,
            player,
            cost,
            effective_turn,
            ..
        } => {
            // Broken against you, it is "with you": `between` would name the breaker itself.
            let pair = if is_own(*with) {
                "with you".into()
            } else {
                ctx.between(*by, *with)
            };
            dip(
                &[*by, *with],
                format!(
                    "{} broke the Alliance {pair} early · {cost} Gold · turn {effective_turn}",
                    ctx.who(*player)
                ),
            )
            .weight(2)
            .tone(bad_if(is_own(*with) || ctx.mine(*player)))
        }
        Event::AllianceBetrayed { betrayal: b } => {
            let them = if is_own(b.by) { "you" } else { "them" };
            let against = ctx.side(b.against);
            dip(
                &[b.by, b.against],
                format!(
                    "{} betrayed {against}: {against} won't ally with {them} until turn {}",
                    cap(&ctx.side(b.by)),
                    b.until
                ),
            )
            .weight(2)
            .tone(bad_if(is_own(b.against) || is_own(b.by)))
        }
        Event::Coalition {
            target,
            team,
            change,
        } => {
            let against = ctx.side(*target);
            let member = team.map(|t| cap(&ctx.side(t))).unwrap_or_default();
            let (text, good) = match change {
                PactChange::Joined => (
                    format!("{member} joined the coalition against {against}"),
                    false,
                ),
                PactChange::Left => (
                    format!("{member} left the coalition against {against}"),
                    true,
                ),
                PactChange::Launched { .. } => (
                    format!("The coalition against {against} declared War"),
                    false,
                ),
                PactChange::Dissolved => {
                    (format!("The coalition against {against} broke up"), true)
                }
            };
            let major = matches!(change, PactChange::Launched { .. })
                || team.is_some_and(is_own)
                || is_own(*target);
            let teams: Vec<TeamId> = team.iter().copied().chain([*target]).collect();
            dip(&teams, text)
                .weight(if major { 2 } else { 1 })
                .tone(bad_if(is_own(*target) && !good))
        }
        Event::WarDeclared { relation: r } => {
            let (text, tone) = war_text(ctx, r);
            dip(&[r.a, r.b], text).weight(2).tone(tone)
        }
        Event::WarJoined {
            relation: r,
            team,
            ally,
        } => {
            // `team` went to war with the relation's other side for its ally: it defended the ally the enemy
            // attacked, or answered its call to arms.
            let enemy = if r.a == *team { r.b } else { r.a };
            let (joiner, friend, foe) = (ctx.empire(*team), ctx.empire(*ally), ctx.empire(enemy));
            let new_ally = ctx.complete().any(|x| {
                matches!(x, Event::TreatyActivated { relation: t }
                    if t.state == RelationState::Alliance && t.between(*team, *ally))
            });
            if new_ally && is_own(enemy) {
                let their = if plural_name(&ctx.empire_label(*ally)) {
                    "their"
                } else {
                    "its"
                };
                return Some(
                    dip(
                        &[r.a, r.b],
                        format!("{joiner} allied with {friend} and joined {their} war against you"),
                    )
                    .weight(2)
                    .tone(Tone::Bad),
                );
            }
            let subject = if is_own(*team) { "You".into() } else { joiner };
            let ours = !is_own(*team) && !is_own(enemy) && is_own(*ally);
            let foe = if !is_own(*team) && is_own(enemy) {
                "you".into()
            } else {
                foe
            };
            let text = if r.declarers.contains(&enemy) {
                let friend = if ours {
                    "your defence".into()
                } else {
                    format!("the defence of {friend}")
                };
                format!("{subject} came to {friend} against {foe}")
            } else {
                let friend = if ours {
                    "your".into()
                } else {
                    possessive_of(&friend)
                };
                format!("{subject} joined {friend} war on {foe}")
            };
            dip(
                &[r.a, r.b],
                format!("{text} · started turn {}", r.effective_turn),
            )
            .weight(2)
            .tone(if is_own(enemy) {
                Tone::Bad
            } else if is_own(*ally) {
                Tone::Good
            } else {
                Tone::Neutral
            })
        }
        Event::CallToArms { call } => {
            let (ally, team, target) = call_names(ctx, call);
            let text = if is_own(call.team) {
                format!(
                    "{ally} {} you to arms against {target}",
                    verb_for(&ctx.empire_label(call.ally), "call")
                )
            } else if is_own(call.ally) {
                format!("You called {team} to arms against {target}")
            } else {
                format!("{ally} called {team} to arms against {target}")
            };
            dip(
                &[call.ally, call.team],
                format!("{text} · answer by turn {}", call.respond_by),
            )
            .weight(if is_own(call.team) { 2 } else { 1 })
        }
        Event::CallAnswered {
            call,
            joined,
            effective_turn,
        } => {
            let (ally, team, target) = call_names(ctx, call);
            let who = if is_own(call.team) {
                "You".into()
            } else {
                team
            };
            let whose = if is_own(call.ally) {
                "your".into()
            } else {
                possessive_of(&ally)
            };
            let text = if *joined {
                format!("{who} joined {whose} war on {target}")
            } else {
                format!("{who} declined {whose} call to arms against {target}")
            };
            dip(
                &[call.ally, call.team],
                format!("{text} · turn {effective_turn}"),
            )
            .weight(1)
            .tone(match (is_own(call.ally), joined) {
                (true, true) => Tone::Good,
                (true, false) => Tone::Bad,
                _ => Tone::Neutral,
            })
        }
        Event::CallLapsed { call, reason, .. } => {
            let (ally, team, target) = call_names(ctx, call);
            let text = if is_own(call.team) {
                format!("The call to arms from {ally} against {target} ended")
            } else if is_own(call.ally) {
                format!("Your call to arms to {team} against {target} ended")
            } else {
                format!("The call to arms from {ally} to {team} against {target} ended")
            };
            dip(
                &[call.ally, call.team],
                format!("{text}: {}", ctx.rename(reason)),
            )
            .weight(1)
        }
        Event::PeaceEstablished { relation: r } => dip(
            &[r.a, r.b],
            format!(
                "Peace: {} · begins turn {}",
                both(&ctx.side(r.a), &ctx.side(r.b)),
                r.effective_turn
            ),
        )
        .weight(2),
        Event::ProposalCreated { proposal: p } => {
            let ours = is_own(p.from);
            // Between two other empires "they" could be either one, so the sender is named.
            let from = if ours {
                "you".into()
            } else if is_own(p.to) {
                "they".into()
            } else {
                ctx.empire(p.from)
            };
            let s = if ours || is_own(p.to) || plural_name(&ctx.empire_label(p.from)) {
                ""
            } else {
                "s"
            };
            let gold = match p.gold {
                0 => String::new(),
                g => format!(
                    " · {from} {}{s} {} Gold",
                    if g > 0 { "offer" } else { "ask" },
                    g.abs()
                ),
            };
            let answer = if is_own(p.to) {
                "answer"
            } else if ours {
                "they answer"
            } else {
                "answer due"
            };
            dip(
                &offer_teams(p),
                format!(
                    "{}{gold} · {answer} by turn {}",
                    offer_from(ctx, p),
                    p.respond_by
                ),
            )
            .weight(1)
        }
        Event::ProposalAccepted {
            proposal,
            effective_turn,
        } => {
            let ended = peace_war(ctx, proposal)
                .map(|w| format!(" · ended {w}"))
                .unwrap_or_default();
            answered(ctx, proposal, &format!("accepted{ended}"), *effective_turn)
        }
        Event::ProposalRejected {
            proposal,
            effective_turn,
        } => answered(ctx, proposal, "declined", *effective_turn),
        Event::ProposalWithdrawn {
            proposal,
            effective_turn,
        } => answered(ctx, proposal, "withdrawn", *effective_turn),
        Event::ProposalExpired {
            proposal,
            effective_turn,
        } => answered(ctx, proposal, "expired", *effective_turn),
        Event::ProposalInvalidated {
            proposal, reason, ..
        } => dip(
            &offer_teams(proposal),
            if reason == legatum_core::diplomacy::COUNTERED {
                format!(
                    "{} answered with a counter-offer",
                    offer_from(ctx, proposal)
                )
            } else {
                format!("{} ended: {}", offer(ctx, proposal), ctx.rename(reason))
            },
        )
        .weight(1),
        Event::OrderSuperseded { decision: d } => line(
            Category::Diplomacy,
            format!(
                "{} diplomatic order was dropped; {} gave the order that was used",
                ctx.possessive(d.player),
                ctx.whom(d.winner)
            ),
        )
        .players([d.player, d.winner])
        .weight(1),
        _ => return None,
    })
}

fn call_names(ctx: &Ctx, call: &WarCall) -> (String, String, String) {
    (
        ctx.empire(call.ally),
        ctx.empire(call.team),
        ctx.empire(call.target),
    )
}

/// The teams an offer concerns: every team a Peace needs, or its two sides.
fn offer_teams(p: &PeaceProposal) -> Vec<TeamId> {
    if p.required_teams.is_empty() {
        vec![p.from, p.to]
    } else {
        p.required_teams.clone()
    }
}

/// "Peace with Sparta", "Alliance offer from Sparta".
fn offer(ctx: &Ctx, p: &PeaceProposal) -> String {
    if p.kind == TreatyKind::Peace
        && let Some(own) = ctx.own_team()
        && [p.from, p.to].contains(&own)
    {
        let other = if p.from == own { p.to } else { p.from };
        return format!("Peace with {}", ctx.empire(other));
    }
    offer_from(ctx, p)
}

/// An offer still waiting for its answer: "Peace offer from the Mongols".
fn offer_from(ctx: &Ctx, p: &PeaceProposal) -> String {
    let sides = if ctx.is_own_team(p.to) {
        format!("from {}", ctx.empire(p.from))
    } else if ctx.is_own_team(p.from) {
        format!("to {}", ctx.empire(p.to))
    } else {
        format!("from {} to {}", ctx.empire(p.from), ctx.empire(p.to))
    };
    format!("{} offer {sides}", treaty_name(p.kind))
}

/// The war a Peace offer ends, when it says which teams must agree.
fn peace_war(ctx: &Ctx, p: &PeaceProposal) -> Option<String> {
    if p.kind != TreatyKind::Peace || p.required_teams.is_empty() {
        return None;
    }
    Some(if ctx.is_own_team(p.from) {
        format!("your war with {}", ctx.empire(p.to))
    } else if ctx.is_own_team(p.to) {
        format!("your war with {}", ctx.empire(p.from))
    } else {
        format!(
            "the war between {}",
            both(&ctx.empire(p.from), &ctx.empire(p.to))
        )
    })
}

fn answered(ctx: &Ctx, p: &PeaceProposal, answer: &str, turn: u32) -> ReportLine {
    let players: Vec<PlayerId> = offer_teams(p)
        .into_iter()
        .flat_map(|t| ctx.team_players(t))
        .collect();
    line(
        Category::Diplomacy,
        format!("{} {answer} · turn {turn}", offer(ctx, p)),
    )
    .players(players)
    .weight(1)
}

/// A declaration of War: one that took effect this turn (a surprise war) says what it hit.
fn war_text(ctx: &Ctx, r: &Relation) -> (String, Tone) {
    let on_us = ctx
        .own_team()
        .is_some_and(|own| [r.a, r.b].contains(&own) && !r.declarers.contains(&own));
    let turn = ctx
        .before
        .map_or(ctx.after.turn.wrapping_sub(1), |v| v.turn);
    let sides = format!("War: {}", both(&ctx.side(r.a), &ctx.side(r.b)));
    if r.effective_turn != turn {
        let tone = if on_us { Tone::Bad } else { Tone::Neutral };
        return (format!("{sides} · begins turn {}", r.effective_turn), tone);
    }
    let Some(by) = r.declarers.first().filter(|_| on_us) else {
        return (format!("{sides} · started this turn"), Tone::Neutral);
    };
    let theirs = |p: &PlayerId| r.declarers.iter().any(|t| ctx.team_players(*t).contains(p));
    let hit = ctx.complete().find_map(|x| match x {
        Event::Battle {
            attacker_owner,
            defender:
                Defender::Unit {
                    unit,
                    owner,
                    unit_kind,
                },
            at,
            ..
        } if theirs(attacker_owner) && ctx.mine(*owner) => Some(format!(
            "attacked {} {}",
            lower(ctx.unit(*unit, *owner, Some(*unit_kind))),
            ctx.at(*at)
        )),
        Event::SettlerCaptured { from, to, at, .. } if theirs(to) && ctx.mine(*from) => {
            Some(format!("captured your Settler {}", ctx.at(*at)))
        }
        _ => None,
    });
    let what = match hit {
        Some(hit) => format!("and {hit}"),
        None => "on you".into(),
    };
    (
        format!("{} declared war {what}", ctx.empire(*by)),
        Tone::Bad,
    )
}

/// What an empire's goal gained or lost says; `again` is none when it was lost.
/// What a world wonder is worth, after its name. Nothing in a missions game, where it scores nothing.
fn worth(sign: char, vp: u32) -> String {
    if vp == 0 {
        String::new()
    } else {
        format!(" ({sign}{vp} VP)")
    }
}

/// Mission trees: one line for a mission begun, done or lost.
fn mission_line(ctx: &Ctx, e: &Event) -> Option<ReportLine> {
    let (Event::MissionBegun {
        player,
        chapter,
        route,
        name,
        ..
    }
    | Event::MissionCompleted {
        player,
        chapter,
        route,
        name,
        ..
    }
    | Event::MissionLost {
        player,
        chapter,
        route,
        name,
        ..
    }) = e
    else {
        return None;
    };
    // An empire not met: neither the mission nor its city is named, since both tell which people it is.
    let owner = ctx
        .after
        .players
        .iter()
        .find(|p| p.id == *player)
        .filter(|p| !crate::diplomacy::unmet_team(ctx.after, p.team));
    let title = owner
        .zip(legatum_core::missions::Slot::new(*chapter, *route))
        .map(|(p, slot)| format!(": {}", slot.mission(p.faction).name))
        .unwrap_or_default();
    // Its city has no name here until you know the city (`event_visibility`).
    let known = owner.filter(|_| !name.is_empty());
    let place = known.map(|_| format!(" in {name}")).unwrap_or_default();
    let lost = if known.is_some() {
        name.as_str()
    } else {
        "a city"
    };
    let at = |city: &CityId| owner.and_then(|_| ctx.city_pos(*city));
    let who = ctx.who(*player);
    Some(match e {
        Event::MissionBegun { city, .. } => line(
            Category::Victory,
            format!("{who} began a mission{place}{title}"),
        )
        .at(at(city))
        .players([*player]),
        Event::MissionCompleted {
            city,
            vp,
            again,
            prize,
            ..
        } => {
            let gave = owner
                .zip(*prize)
                .map(|(p, prize)| {
                    let name = legatum_core::missions::text::prize(p.faction, prize);
                    format!(" and {name}")
                })
                .unwrap_or_default();
            let did = if *again {
                "scored a mission again"
            } else {
                "completed a mission"
            };
            line(
                Category::Victory,
                format!("{who} {did}{place}{title} (+{vp} VP{gave})"),
            )
            .at(at(city))
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::MissionLost { vp, .. } => {
            let text = if *vp == 0 {
                format!("{who} lost {lost}, so the mission there ended{title}")
            } else {
                format!("{who} lost {lost} and its mission{title} (−{vp} VP)")
            };
            line(Category::Victory, text)
                .players([*player])
                .weight(2)
                .tone(ctx.loss_tone(*player))
        }
        _ => return None,
    })
}

fn goal_line(
    ctx: &Ctx,
    player: PlayerId,
    faction: Faction,
    vp: u32,
    again: Option<bool>,
) -> ReportLine {
    match faction {
        Faction::Rome | Faction::Egypt => {
            return goal_city_line(ctx, player, faction, vp, again.is_none());
        }
        Faction::Mongols => return relay_line(ctx, player, vp, again.is_none()),
        _ => {}
    }
    let mine = ctx.mine(player);
    let who = ctx.who(player);
    let name = goal_name(faction);
    let text = match (faction, again) {
        (Faction::Byzantium, None) => format!(
            "{who} lost the Walls of Constantinople (−{vp} VP): they were destroyed when the city fell{}",
            if mine {
                ". Retake it and rebuild them to score again"
            } else {
                ""
            }
        ),
        (Faction::Byzantium, Some(again)) => format!(
            "{who} {} the Walls of Constantinople (+{vp} VP while they stand)",
            if again { "rebuilt" } else { "built" }
        ),
        (Faction::India, None) => {
            format!("{who} lost the Imperial Diwan (−{vp} VP): retake its city to score again")
        }
        (Faction::India, Some(_)) => {
            let taken = taken_city(ctx, player).map(|(city, _)| city);
            let city = taken.or_else(|| {
                built_city(ctx, player, |item| {
                    matches!(
                        item,
                        ProductionItem::Building {
                            building: BuildingKind::ImperialDiwan
                        }
                    )
                })
            });
            let place = city
                .map(|c| format!(" in {}", ctx.city(c)))
                .unwrap_or_default();
            format!(
                "{who} {} the Imperial Diwan{place} (+{vp} VP while holding its city)",
                if taken.is_some() { "took" } else { "built" }
            )
        }
        (Faction::Celts, None) => format!(
            "{who} lost {name} (−{vp} VP): a city has no wild camp left{}",
            if mine {
                ". Raise the Warbands again to raise one in every city"
            } else {
                ""
            }
        ),
        (_, None) => {
            let they = if ctx.is_me(player) { "you" } else { "they" };
            let until = match faction {
                Faction::Switzerland => {
                    format!("{they} hold {} Gold again", thousands(SWISS_HOARD_GOLD))
                }
                Faction::Germany => {
                    format!(
                        "{they} have a Ruhr Foundry in every city again (at least {GERMANY_GOAL_CITIES} cities)"
                    )
                }
                Faction::Inca => {
                    format!(
                        "{they} make at least {INCA_GRANARIES_NET_FOOD} surplus Food a turn again"
                    )
                }
                _ => "its condition holds again".into(),
            };
            format!("{who} lost {name} (−{vp} VP) until {until}")
        }
        (_, Some(again)) => format!(
            "{who} {} {name} (+{vp} VP)",
            if again { "regained" } else { "completed" }
        ),
    };
    line(Category::Victory, text)
        .players([player])
        .weight(2)
        .tone(match again {
            Some(_) => ctx.tone_for(player, true),
            None => ctx.loss_tone(player),
        })
}

/// The first city `player` captured this turn, and from whom.
fn taken_city(ctx: &Ctx, player: PlayerId) -> Option<(CityId, PlayerId)> {
    ctx.complete().find_map(|x| match x {
        Event::CityCaptured { city, from, to, .. } if *to == player => Some((*city, *from)),
        _ => None,
    })
}

fn built_city(ctx: &Ctx, player: PlayerId, is: impl Fn(&ProductionItem) -> bool) -> Option<CityId> {
    ctx.complete().find_map(|x| match x {
        Event::ProductionCompleted { city, owner, item } if *owner == player && is(item) => {
            Some(*city)
        }
        _ => None,
    })
}

/// The first city of `player` razed this turn.
fn razed_city(ctx: &Ctx, player: PlayerId) -> Option<(CityId, Hex)> {
    ctx.complete().find_map(|x| match x {
        Event::CityRazed { city, from, at, .. } if *from == player => Some((*city, *at)),
        _ => None,
    })
}

/// The Mongols' held goal: the Yam Relay Station. A capture is one line from the new holder's gain; a loss with no
/// new holder is its city sacked, or taken by barbarians.
fn relay_line(ctx: &Ctx, player: PlayerId, vp: u32, lost: bool) -> ReportLine {
    let mine = ctx.mine(player);
    let who = ctx.who(player);
    let base = |text: String, tone| {
        line(Category::Victory, text)
            .players([player])
            .weight(2)
            .tone(tone)
    };
    if lost {
        let razed = razed_city(ctx, player);
        let text = match razed {
            Some(_) => format!(
                "{} Yam Relay Station is gone: its city was sacked{}",
                cap(&ctx.whose(player)),
                if mine {
                    ", and the open road with it. It can be built again"
                } else {
                    ""
                }
            ),
            None => {
                format!("{who} lost the Yam Relay Station: nobody scores until its city is retaken")
            }
        };
        let points = if mine {
            format!(" (−{vp} VP)")
        } else {
            String::new()
        };
        return base(format!("{text}{points}"), ctx.tone_for(player, false))
            .at(razed.map(|(_, at)| at));
    }
    let gain = if mine {
        format!(" (+{vp} VP)")
    } else {
        String::new()
    };
    let taken = taken_city(ctx, player);
    let city = taken.map(|(c, _)| c).or_else(|| {
        built_city(ctx, player, |item| {
            building_of(item) == Some(BuildingKind::YamRelayStation)
        })
    });
    let place = city
        .map(|c| format!(" in {}", ctx.city(c)))
        .unwrap_or_default();
    let at = city.and_then(|c| ctx.city_pos(c));
    let good = ctx.tone_for(player, true);
    let Some((_, from)) = taken else {
        let text = if ctx.is_me(player) {
            format!(
                "You built the Yam Relay Station{place}: every empire may cross your land at Peace now{gain}"
            )
        } else {
            format!(
                "{who} built the Yam Relay Station{place}: their land is open to every empire at Peace"
            )
        };
        return base(text, good).at(at);
    };
    let (text, tone) = if from.is_barbarian() {
        (
            format!("{who} took the Yam Relay Station back from the barbarians{place}{gain}"),
            good,
        )
    } else if mine {
        let (yours, your) = if ctx.is_me(player) {
            ("yours", "your")
        } else {
            ("your team’s", "its")
        };
        (
            format!(
                "{who} took the Yam Relay Station{place} from {}: the open road is {yours} now, and every empire crosses {your} land at Peace{gain}",
                ctx.whom(from)
            ),
            Tone::Good,
        )
    } else if ctx.mine(from) {
        let points = if ctx.is_me(from) {
            format!(" (−{vp} VP)")
        } else {
            String::new()
        };
        (
            format!(
                "{who} took the Yam Relay Station{place} from {}: the open road and the points went with the city. Retake it to get them back{points}",
                ctx.whom(from)
            ),
            Tone::Bad,
        )
    } else {
        (
            format!(
                "{who} took the Yam Relay Station{place}: every empire may now cross {} land at Peace",
                possessive_of(&who)
            ),
            Tone::Neutral,
        )
    };
    base(text, tone).at(at).players([player, from])
}

/// Rome's Colonia Victrix and Egypt's Royal Tomb: goals held with a city. A capture is one line from the new
/// holder's gain; a loss with no new holder is its city razed.
fn goal_city_line(
    ctx: &Ctx,
    player: PlayerId,
    faction: Faction,
    vp: u32,
    lost: bool,
) -> ReportLine {
    let colonia = faction == Faction::Rome;
    let title = if colonia {
        "Colonia Victrix"
    } else {
        "Royal Tomb"
    };
    let (me, mine) = (ctx.me(), ctx.mine(player));
    let who = ctx.who(player);
    let ours = me.and_then(|m| ctx.faction(m)) == Some(faction);
    let unmet = !ours && ctx.unmet_faction(faction);
    let people = if colonia { "Rome" } else { "Egypt" };
    // "your Colonia Victrix" for Rome itself, "Rome's Colonia Victrix" for everyone else, "the Colonia Victrix"
    // before you have met Rome.
    let whose = match (ours, unmet) {
        (true, _) => format!("your {title}"),
        (_, true) => format!("the {title}"),
        _ => format!("{people}'s {title}"),
    };
    let base = |text: String, tone| {
        line(Category::Victory, text)
            .players([player])
            .weight(2)
            .tone(tone)
    };
    if lost {
        let razed = razed_city(ctx, player);
        let text = match razed {
            Some((city, _)) => {
                let verb = if colonia { "found" } else { "build" };
                let again = match (ours, unmet) {
                    (true, _) => format!("{} another", cap(verb)),
                    (_, true) => format!("Its empire may {verb} another"),
                    _ => format!("{people} may {verb} another"),
                };
                let city = ctx.city(city);
                format!("{} is gone: {city} was razed. {again}", cap(&whose))
            }
            None => format!("{who} lost {whose}: nobody scores until its city is retaken"),
        };
        let points = if mine {
            format!(" (−{vp} VP)")
        } else {
            String::new()
        };
        return base(format!("{text}{points}"), ctx.tone_for(player, false))
            .at(razed.map(|(_, at)| at));
    }
    let gain = if mine {
        format!(" (+{vp} VP while you hold it)")
    } else {
        String::new()
    };
    let Some((city, from)) = taken_city(ctx, player) else {
        let stands = ctx.complete().find_map(|x| match x {
            Event::CityFounded {
                owner, name, at, ..
            } if colonia && *owner == player => Some((name.as_str(), *at)),
            Event::TombRaised {
                player: p,
                name,
                at,
                ..
            } if !colonia && *p == player => Some((name.as_str(), *at)),
            _ => None,
        });
        let name = stands.map(|(name, _)| name);
        let named = |word: &str| name.map(|n| format!(" {word} {n}")).unwrap_or_default();
        let text = match (colonia, ctx.is_me(player)) {
            (true, true) => format!(
                "You founded {}: it is your Colonia Victrix{gain}",
                name.unwrap_or("a city")
            ),
            (true, false) => format!(
                "{who} founded its Colonia Victrix{}: {vp} VP to whoever holds it",
                named("at")
            ),
            (false, true) => format!(
                "The Royal Tomb stands in {}: your cities build and grow again{gain}",
                name.unwrap_or("your capital")
            ),
            (false, false) => format!(
                "{} Royal Tomb stands{}: {vp} VP to whoever holds it",
                possessive_of(&who),
                named("in")
            ),
        };
        return base(text, ctx.tone_for(player, true)).at(stands.map(|(_, at)| at));
    };
    let name = ctx.city(city);
    let from_whom = ctx.whom(from);
    let (text, tone) = if mine && ours && ctx.is_me(player) {
        (format!("You retook your {title}, {name}{gain}"), Tone::Good)
    } else if mine {
        (
            format!("{who} took {whose}, {name}, from {from_whom}{gain}"),
            Tone::Good,
        )
    } else if ctx.mine(from) {
        let points = if ctx.is_me(from) {
            format!(" (−{vp} VP)")
        } else {
            String::new()
        };
        (
            format!("{who} took {whose}, {name}: retake the city to score again{points}"),
            Tone::Bad,
        )
    } else {
        (
            format!("{who} took {whose}, {name}, from {from_whom}: {who} now scores the {vp} VP"),
            Tone::Neutral,
        )
    };
    base(text, tone)
        .at(ctx.city_pos(city))
        .players([player, from])
}

#[cfg(test)]
mod tests {
    use super::super::format_events;
    use crate::tests::game_with;
    use legatum_core::diplomacy::RelationState;
    use legatum_core::view::player_view;
    use legatum_core::{Faction, PlayerId, TeamId};

    /// Before you have met Egypt, the Royal Tomb's lines don't name it; after, they do (TS `goalCityGoalLine`).
    #[test]
    fn a_goal_city_names_its_people_only_once_met() {
        let state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Egypt],
            RelationState::Peace,
        );
        let mut view = player_view(&state, PlayerId(0));
        let events = serde_json::from_value::<Vec<_>>(serde_json::json!([
            { "type": "FactionGoalLost", "player": 1, "faction": "Egypt", "vp": 2 },
            { "type": "CityRazed", "city": 900, "from": 1, "by": 1, "at": { "q": 1, "r": 1 } },
        ]))
        .unwrap();
        let mut told = |met: Vec<TeamId>| {
            view.diplomacy.met = met;
            let lines = format_events(None, &view, &events);
            lines
                .into_iter()
                .map(|l| l.text)
                .find(|t| t.contains("Royal Tomb"))
                .expect("the goal's line")
        };
        let unmet = told(vec![]);
        assert!(unmet.starts_with("The Royal Tomb is gone: "), "{unmet}");
        assert!(unmet.ends_with("Its empire may build another"), "{unmet}");
        let met = told(vec![TeamId(1)]);
        assert!(met.starts_with("Egypt's Royal Tomb is gone: "), "{met}");
        assert!(met.ends_with("Egypt may build another"), "{met}");
    }

    #[test]
    fn a_team_of_two_is_kept_apart_from_the_other_side() {
        assert_eq!(super::both("you", "the Celts"), "you and the Celts");
        assert_eq!(
            super::both("the Mongols and Rome", "Sparta"),
            "the Mongols and Rome, and Sparta"
        );
    }

    /// "the Celts" inside a sentence, "The Celts" at its start, and the verb still plural (TS `formatEventLine`).
    #[test]
    fn diplomacy_and_victory_lines_say_the_before_a_people() {
        let state = game_with(
            &[0, 1, 2],
            &[Faction::Switzerland, Faction::Celts, Faction::Inca],
            RelationState::Peace,
        );
        let mut view = player_view(&state, PlayerId(0));
        view.diplomacy.met = vec![TeamId(1), TeamId(2)];
        let line = |event: serde_json::Value| {
            let events = serde_json::from_value::<Vec<_>>(serde_json::json!([event])).unwrap();
            format_events(None, &view, &events).remove(0).text
        };
        let war = serde_json::json!({
            "a": 0, "b": 1, "state": "War", "effective_turn": 90, "guarantee_until": 0,
            "version": 1, "security": null, "war_id": 1, "declarers": [1]
        });
        assert_eq!(
            line(serde_json::json!({ "type": "WarDeclared", "relation": war })),
            "War: you and the Celts · begins turn 90"
        );
        let hold = serde_json::json!({
            "type": "VictoryHoldBroken", "team": 2, "vp": 9, "target": 10, "turns_held": 1
        });
        assert!(line(hold).starts_with("The Inca's hold on 10 VP"));
        let won = line(serde_json::json!({ "type": "GameWon", "team": 1, "reason": "" }));
        assert!(won.starts_with("The Celts win"), "{won}");
    }

    /// The same in lines about one player's cities and units.
    #[test]
    fn lines_about_a_player_say_the_before_a_people() {
        let state = game_with(
            &[0, 1, 2],
            &[Faction::Switzerland, Faction::Mongols, Faction::Rome],
            RelationState::Peace,
        );
        let mut view = player_view(&state, PlayerId(0));
        view.diplomacy.met = vec![TeamId(1), TeamId(2)];
        let line = |event: serde_json::Value| {
            let events = serde_json::from_value::<Vec<_>>(serde_json::json!([event])).unwrap();
            format_events(None, &view, &events).remove(0).text
        };
        let razing = |owner: u32| {
            serde_json::json!({
                "type": "CityRazeTick", "city": 900, "owner": owner, "from": 0,
                "at": { "q": 1, "r": 1 }, "population_left": 2, "gold": 0
            })
        };
        assert!(line(razing(1)).starts_with("The Mongols are razing"));
        assert!(line(razing(2)).starts_with("Rome is razing"));
        let lost = serde_json::json!({
            "type": "CapitalLost", "player": 1, "capital": 900, "name": "Karakorum"
        });
        assert_eq!(
            line(lost),
            "The Mongols no longer hold the original capital Karakorum: −1 VP"
        );
    }

    /// Spectator/observer views (`observer_view`, `observer_view_for`, explicit
    /// `format_events_watching(..., true)`, and unseated views) name the losing empire in a
    /// `WonderRaceLost` refund line — including when the anchor seat itself lost the race — while
    /// seated views keep "You got ...".
    #[test]
    fn wonder_race_lost_spectator_names_losing_empire_in_refund() {
        use super::super::{Tone, format_events_watching};
        use legatum_core::CityId;
        use legatum_core::view::{observer_view, observer_view_for};

        let mut state = game_with(
            &[0, 1, 2, 3],
            &[
                Faction::Switzerland,
                Faction::Mongols,
                Faction::Inca,
                Faction::Rome,
            ],
            RelationState::Peace,
        );
        let swiss_city = crate::tests::city(&mut state, 0, crate::tests::hex(0, 2));
        state.cities.get_mut(&swiss_city).unwrap().name = "Bern".into();
        let mongol_city = crate::tests::city(&mut state, 1, crate::tests::hex(2, 2));
        state.cities.get_mut(&mongol_city).unwrap().name = "Tithe Station".into();
        let inca_city = crate::tests::city(&mut state, 2, crate::tests::hex(4, 2));
        state.cities.get_mut(&inca_city).unwrap().name = "Cusco".into();
        // Place a viewer unit nearby so Tithe Station is visible in `player_view`.
        crate::tests::unit(
            &mut state,
            0,
            legatum_core::UnitKind::Scout,
            crate::tests::hex(2, 3),
        );
        let mut seated = player_view(&state, PlayerId(0));
        seated.diplomacy.met = vec![TeamId(0), TeamId(1), TeamId(2), TeamId(3)];

        let lost_event = |city: CityId, owner: u32, winner: u32, production: i32, gold: i32| {
            serde_json::from_value::<Vec<_>>(serde_json::json!([{
                "type": "WonderRaceLost",
                "city": city.0,
                "owner": owner,
                "winner": winner,
                "building": "GreatLibrary",
                "production": production,
                "gold": gold,
                "active": true
            }]))
            .unwrap()
        };

        // Seated player's own loss preserves "You got ..." wording and bad tone.
        let own = format_events(None, &seated, &lost_event(swiss_city, 0, 3, 30, 15));
        assert_eq!(
            own[0].text,
            "Rome completed the Library of Alexandria first: Bern stopped building it. You got 15 Gold back, half the 30 Production Bern had put into it."
        );
        assert_eq!(own[0].tone, Tone::Bad);

        // A teammate's lost race: the Gold went to their empire, not to the reader.
        let mut allied = state.clone();
        allied.players[1].team = allied.players[0].team;
        let mut mate = player_view(&allied, PlayerId(0));
        mate.diplomacy.met = seated.diplomacy.met.clone();
        let theirs = format_events(None, &mate, &lost_event(mongol_city, 1, 3, 30, 15));
        assert!(
            theirs[0].text.ends_with(
                ". The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."
            ),
            "{}",
            theirs[0].text
        );

        // Real `observer_view()` (anchored on seat 0) names every empire in third person,
        // including when seat 0 itself loses or wins, with neutral tone.
        let obs = observer_view(&state);
        assert!(obs.observer);
        assert_eq!(obs.me, PlayerId(0));

        let obs_mongols = format_events(None, &obs, &lost_event(mongol_city, 1, 3, 30, 15));
        assert_eq!(
            obs_mongols[0].text,
            "Rome completed the Library of Alexandria first: Tithe Station stopped building it. The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."
        );
        assert_eq!(obs_mongols[0].tone, Tone::Neutral);

        let obs_anchor_lost = format_events(None, &obs, &lost_event(swiss_city, 0, 3, 30, 15));
        assert_eq!(
            obs_anchor_lost[0].text,
            "Rome completed the Library of Alexandria first: Bern stopped building it. Switzerland got 15 Gold back, half the 30 Production Bern had put into it."
        );
        assert_eq!(obs_anchor_lost[0].tone, Tone::Neutral);

        let obs_anchor_won = format_events(None, &obs, &lost_event(mongol_city, 1, 0, 30, 15));
        assert_eq!(
            obs_anchor_won[0].text,
            "Switzerland completed the Library of Alexandria first: Tithe Station stopped building it. The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."
        );
        assert_eq!(obs_anchor_won[0].tone, Tone::Neutral);

        // Real `observer_view_for(seat_0)` and `observer_view_for(seat_1)` behave identically.
        for anchor in [PlayerId(0), PlayerId(1)] {
            let obs_for = observer_view_for(&state, anchor);
            assert!(obs_for.observer);
            assert_eq!(obs_for.me, anchor);

            let anchor_swiss = format_events(None, &obs_for, &lost_event(swiss_city, 0, 3, 30, 15));
            assert!(
                anchor_swiss[0].text.contains(
                    ". Switzerland got 15 Gold back, half the 30 Production Bern had put into it."
                ),
                "anchor={anchor:?}: {}",
                anchor_swiss[0].text
            );
            assert_eq!(anchor_swiss[0].tone, Tone::Neutral);

            let anchor_mongols =
                format_events(None, &obs_for, &lost_event(mongol_city, 1, 3, 30, 15));
            assert!(
                anchor_mongols[0].text.contains(
                    ". The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."
                ),
                "anchor={anchor:?}: {}",
                anchor_mongols[0].text
            );
            assert_eq!(anchor_mongols[0].tone, Tone::Neutral);

            // Zero-gold refund (Inca) stays third-person for observer views too.
            let inca_lost = format_events(None, &obs_for, &lost_event(inca_city, 2, 3, 30, 0));
            assert!(
                inca_lost[0]
                    .text
                    .ends_with(". The 30 Production Cusco had put into it is lost."),
                "anchor={anchor:?}: {}",
                inca_lost[0].text
            );
            assert_eq!(inca_lost[0].tone, Tone::Neutral);
        }

        // Explicit `format_events_watching(..., true)` on a regular seated view also uses
        // third-person spectator wording for both the anchor seat and rivals.
        let explicit_self =
            format_events_watching(None, &seated, &lost_event(swiss_city, 0, 3, 30, 15), true);
        assert!(
            explicit_self[0].text.contains(
                ". Switzerland got 15 Gold back, half the 30 Production Bern had put into it."
            ),
            "{}",
            explicit_self[0].text
        );
        assert_eq!(explicit_self[0].tone, Tone::Neutral);

        let explicit_rival =
            format_events_watching(None, &seated, &lost_event(mongol_city, 1, 3, 30, 15), true);
        assert!(
            explicit_rival[0].text.contains(
                ". The Mongols got 15 Gold back, half the 30 Production Tithe Station had put into it."
            ),
            "{}",
            explicit_rival[0].text
        );
        assert_eq!(explicit_rival[0].tone, Tone::Neutral);
    }

    /// A player-authored veteran name starting with "an unknown empire" or "the Mongols" must not
    /// be capitalized by `line()` (TS `format.ts` `opts.literalPrefix`, `format.test.ts`).
    #[test]
    fn veteran_literal_prefix_is_not_capitalized() {
        let state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Mongols],
            RelationState::War,
        );
        let mut view = player_view(&state, PlayerId(0));
        view.diplomacy.met = vec![TeamId(0)];
        view.diplomacy.relations.clear();

        let destroyed = |owner: u32, unit_name: Option<&str>| {
            let mut ev = serde_json::json!({
                "type": "UnitDestroyed",
                "unit": 8,
                "owner": owner,
                "unit_kind": "Spearman",
                "at": { "q": 1, "r": 1 }
            });
            if let Some(name) = unit_name {
                ev["unit_name"] = serde_json::Value::String(name.into());
            }
            let events = serde_json::from_value::<Vec<_>>(serde_json::json!([ev])).unwrap();
            format_events(None, &view, &events).remove(0).text
        };

        // Player-authored lowercase prefixes stay exactly as written.
        let literal_unknown = destroyed(0, Some("an unknown empire guard"));
        assert!(
            literal_unknown.starts_with("an unknown empire guard (your Spearman)"),
            "{literal_unknown}"
        );
        let literal_plural = destroyed(0, Some("the Mongols' bane"));
        assert!(
            literal_plural.starts_with("the Mongols' bane (your Spearman)"),
            "{literal_plural}"
        );

        // An unnamed unmet rival's unit STILL capitalizes "An unknown empire".
        let unmet = destroyed(1, None);
        assert!(unmet.starts_with("An unknown empire's Spearman"), "{unmet}");

        // Combined assault killing a named veteran also preserves literal prefix (TS `format.ts:2497`).
        let b = serde_json::json!({ "total": 20, "parts": [] });
        let assault = serde_json::from_value::<Vec<_>>(serde_json::json!([
            {
                "type": "Battle", "attacker": 10, "attacker_owner": 1,
                "defender": { "kind": "Unit", "unit": 8, "owner": 0, "unit_kind": "Spearman" },
                "at": { "q": 1, "r": 1 }, "attacker_strength": b, "defender_strength": b,
                "damage_to_attacker": 5, "damage_to_defender": 50,
                "attacker_roll": 100, "defender_roll": 100,
                "attacker_hp_after": 95, "defender_hp_after": 50, "ranged": false, "meeting": false
            },
            {
                "type": "Battle", "attacker": 11, "attacker_owner": 1,
                "defender": { "kind": "Unit", "unit": 8, "owner": 0, "unit_kind": "Spearman" },
                "at": { "q": 1, "r": 1 }, "attacker_strength": b, "defender_strength": b,
                "damage_to_attacker": 5, "damage_to_defender": 50,
                "attacker_roll": 100, "defender_roll": 100,
                "attacker_hp_after": 95, "defender_hp_after": 0, "ranged": false, "meeting": false
            },
            {
                "type": "UnitDestroyed", "unit": 8, "owner": 0, "unit_kind": "Spearman",
                "at": { "q": 1, "r": 1 }, "unit_name": "an unknown empire guard"
            }
        ]))
        .unwrap();
        let combined = format_events(None, &view, &assault).remove(0).text;
        assert!(
            combined.starts_with("an unknown empire guard (your Spearman) was destroyed"),
            "{combined}"
        );
    }
}
