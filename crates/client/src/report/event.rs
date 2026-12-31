//! One line per event (`formatEventLine` in `app/src/format.ts` and the goal lines it calls). The match has no
//! catch-all, so a new core event does not compile until it has a line or is said to have none.

use super::names::{
    age_name, building_item, cap, count, list, lower, possessive_of, the_name, turns, unit_item,
    with_article,
};
use super::reasons::{city_production_failure, quarry_escaped, true_minus, victory_suffix};
use super::{Block, Category, Ctx, ReportLine, Step, Target, Tone, battle, line, literal_line};
use crate::diplomacy::{plural_name, plural_people, treaty_name, verb_for};
use legatum_core::data::{
    self, PROMOTION_STRENGTH_PERCENT, VP_HOLD_TURNS, building_name, is_great_work, tech_name_in,
    unit_name,
};
use legatum_core::diplomacy::pact::PactChange;
use legatum_core::diplomacy::{PeaceProposal, Relation, RelationState, TreatyKind, WarCall};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::events::{
    BuyShort, Defender, FoodReward, GuardExit, PursuitOutcome, RuinReward, SellShort,
    TileContestRule,
};
use legatum_core::goals::TOMB_TURNS;
use legatum_core::industry;
use legatum_core::position::points_text;
use legatum_core::resources;
use legatum_core::rules::movement::{
    CITY_HELD, ENEMIES_IN_THE_WAY, FRIEND_BLOCK_PREFIX, MOVE_STOPPED_PREFIX, OUTMATCHED_PREFIX,
    PEACE_BLOCK_PREFIX,
};
use legatum_core::rules::promotion::{perk_name, perk_summary};
use legatum_core::stockpile::COST;
use legatum_core::types::ExploreStopReason;
use legatum_core::{
    BuildingKind, CityId, Event, Faction, Hex, PlayerId, ProductionItem, TeamId, TechId, UnitKind,
    Yields,
};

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

/// Core's short reasons for a blocked step, in a sentence that says why the unit stopped (TS `BLOCK_WORDS`).
fn block_words(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "confirmed route is blocked" => "the route you gave it is blocked",
        "no route to the destination" => "there is no route to its destination",
        "enemy in the way" => "an enemy is in the way",
        "tile occupied" => "the next tile is occupied",
        "cannot attack from closed foreign territory" => "it can't attack from closed borders",
        _ => return None,
    })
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
    let orders = Category::Orders;
    if quarry_escaped(b.reason) {
        return make(orders, ctx.rename(b.reason), news, Tone::Neutral);
    }
    let stopped = b.reason.strip_prefix(MOVE_STOPPED_PREFIX);
    let friend = b.reason.strip_prefix(FRIEND_BLOCK_PREFIX);
    // Supported defence: a melee or mounted unit's move into your own held city supports it when it is attacked, and
    // stands by otherwise. A ranged unit's or a civilian's is an ordinary blocked move.
    if let Some(city) = b
        .toward
        .filter(|_| {
            ctx.is_me(b.owner)
                && ctx.unit_kind(b.unit).is_none_or(|k| {
                    legatum_core::rules::is_military(k) && data::attacks_in_melee(k)
                })
        })
        .and_then(|h| ctx.own_city_at(h))
    {
        if b.reason == CITY_HELD {
            let text = format!("{unit} supported {city} from beside it");
            return make(Category::Combat, text, 1, Tone::Neutral);
        }
        if stopped.is_some() || friend.is_some() {
            // It asks for orders after a second quiet turn, or at once when it was sent on a confirmed route.
            let (next, weight) = if stopped.is_some() || ctx.needs_orders(b.unit) {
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
            Tone::Neutral,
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
    // A confirmed route that is blocked, or a route that is gone, asks for orders at once: news, not a wait.
    if ctx.is_me(b.owner) && (ctx.needs_orders(b.unit) || b.reason == "no route to the destination")
    {
        let place = b.at.map(|h| format!(" {}", ctx.at(h))).unwrap_or_default();
        let why = block_words(b.reason).map_or_else(
            || {
                let why = ctx.rename(b.reason);
                why.strip_suffix('.').unwrap_or(&why).to_owned()
            },
            str::to_owned,
        );
        let text = format!("{unit} stopped{place} and needs orders: {why}");
        return make(orders, text, 2, Tone::Neutral);
    }
    let place = b.at.map_or_else(|| "beyond sight".into(), |h| ctx.at(h));
    if let Some(friend) = friend.filter(|f| mine && f.contains(", which ")) {
        let text = format!("{unit} was blocked {place} by {}", ctx.rename(friend));
        return make(orders, text, 2, ctx.tone_for(b.owner, false));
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

    fn era_or_default(&self, era: u8) -> String {
        legatum_core::eras::ERA_NAMES
            .get(usize::from(era).wrapping_sub(1))
            .map_or_else(|| format!("Era {era}"), |n| (*n).into())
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

/// A trade at the world market. An order that was not filled comes first among its kind, with the reason and the next
/// step; the others are one quiet line.
fn market_line(ctx: &Ctx, e: &Event) -> Option<ReportLine> {
    let quiet = |p: &PlayerId, text| line(Category::Economy, text).players([*p]);
    let short = |p: &PlayerId, text| {
        quiet(p, text)
            .weight(if ctx.mine(*p) { 2 } else { 0 })
            .tone(ctx.tone_for(*p, false))
    };
    Some(match e {
        Event::MarketBought {
            player,
            kind,
            asked,
            filled,
            gold,
            max_gold,
            short: why,
            rivals,
            unmet_rivals,
        } => {
            let (name, who, me) = (kind.name(), ctx.who(*player), ctx.is_me(*player));
            let Some(why) = why else {
                return Some(quiet(
                    player,
                    format!("{who} bought {asked} {name} for {gold} Gold"),
                ));
            };
            let got = if *filled > 0 {
                format!("only {filled} of {asked} {name} for {gold} Gold")
            } else if *asked == 1 {
                format!("no {name}")
            } else {
                format!("none of the {asked} {name}")
            };
            let (met, unmet): (Vec<&PlayerId>, Vec<&PlayerId>) = rivals
                .iter()
                .partition(|p| ctx.empire_of(**p) != crate::report::UNKNOWN_EMPIRE);
            let mut others: Vec<String> = met.iter().map(|p| ctx.whom(**p)).collect();
            // Units that did not divide evenly always went to another buyer.
            let unnamed = others.is_empty() && matches!(why, BuyShort::Shared);
            if *unmet_rivals || !unmet.is_empty() || unnamed {
                others.push(if others.is_empty() {
                    "other empires".into()
                } else {
                    "others".into()
                });
            }
            // More than two names make the sentence too long to read.
            if others.len() > 2 {
                others.truncate(1);
                others.push("others".into());
            }
            let (joined, reason) = match why {
                BuyShort::Limit => {
                    let all = if *asked == 1 { "" } else { "all " };
                    let whose = if me { "your" } else { "the" };
                    let reason =
                        format!("{all}{asked} cost more than {whose} limit of {max_gold} Gold");
                    ("so", reason)
                }
                BuyShort::Treasury => ("and", format!("{} ran out of Gold", ctx.whom(*player))),
                BuyShort::Shared => ("and", "the last ones went to them".into()),
            };
            let reason = if others.is_empty() {
                reason
            } else {
                format!("{} bought too, {joined} {reason}", list(&others))
            };
            short(player, format!("{who} got {got}: {reason}."))
        }
        Event::MarketSold {
            player,
            kind,
            asked,
            filled,
            standing,
            gold,
            short: why,
        } => {
            let (name, who) = (kind.name(), ctx.who(*player));
            let sold = match (filled, why) {
                (0, _) if *asked == 1 => format!("no {name}"),
                (0, _) => format!("none of the {asked} {name}"),
                (_, None) => format!("{filled} {name} for {gold} Gold"),
                _ => format!("{filled} of {asked} {name} for {gold} Gold"),
            };
            let seller = if standing == filled && *filled > 0 {
                format!("{} every-turn sale", ctx.possessive(*player))
            } else {
                who.clone()
            };
            let part = if *standing > 0 && standing < filled {
                format!(
                    ". {} every-turn sale made up {standing} of them",
                    ctx.possessive(*player)
                )
            } else {
                String::new()
            };
            let text = format!("{seller} sold {sold}");
            match why {
                None if part.is_empty() => quiet(player, text),
                None => quiet(player, format!("{text}{part}.")),
                Some(SellShort::Stock) => {
                    let free = if *filled > 0 {
                        format!("only {filled}")
                    } else {
                        "none".into()
                    };
                    short(
                        player,
                        format!("{text}{part}. {who} had {free} free to sell."),
                    )
                }
                Some(SellShort::Price) => {
                    let left = asked - filled;
                    let price = if left == 1 {
                        "because it would have sold for less than 1 Gold"
                    } else {
                        "because they would have sold for less than 1 Gold each"
                    };
                    let each = if left == 1 { "" } else { " each" };
                    quiet(
                        player,
                        if *filled == 0 {
                            format!("{text}, {price}.")
                        } else {
                            format!(
                                "{text}. {who} kept {left}, which would have sold for less than 1 Gold{each}."
                            )
                        },
                    )
                }
            }
        }
        _ => return None,
    })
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
        Event::MarketBought { .. } | Event::MarketSold { .. } => return market_line(ctx, e),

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
        | Event::WarSettled { .. }
        | Event::WarWearied { .. }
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

        Event::MissionTarget { .. } => mission_target_line(ctx, e)?,
        Event::MissionCancelled { .. } | Event::MissionCutOff { .. } => {
            mission_trouble_line(ctx, e)?
        }
        Event::MissionBegun { .. } | Event::MissionCompleted { .. } | Event::MissionLost { .. } => {
            return mission_line(ctx, e);
        }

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
            let none = *population_lost == 0;
            let lost = if none {
                "no".into()
            } else {
                population_lost.to_string()
            };
            let left = if none {
                "ranged attacks can't kill the last one".into()
            } else {
                format!("{population_left} left")
            };
            let text = format!(
                "{} city {} lost {lost} population to {} {how}: {left}",
                cap(&ctx.whose(*owner)),
                ctx.city(*city),
                ctx.whose(*by),
            );
            line(Combat, text)
                .at(*at)
                .players([*by, *owner])
                .weight(ctx.news_weight(*owner))
                .tone(if none {
                    Tone::Neutral
                } else if mine(*owner) {
                    Tone::Bad
                } else {
                    ctx.tone_for(*by, true)
                })
        }
        Event::CityRazed {
            from,
            by,
            at,
            food,
            sack_gold,
            camp,
            ordered,
            occupied,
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
            let place = ctx.at(*at);
            if *ordered {
                let gold = sack_gold
                    .map(|g| format!(" and gained {g} Gold"))
                    .or_else(|| food.map(|f| format!(" and gained {f} Food")))
                    .unwrap_or_default();
                let whose = if *occupied {
                    format!("{} city ", ctx.whose(*from))
                } else {
                    String::new()
                };
                let lost = *occupied && mine(*from);
                return Some(
                    base(
                        if lost { Losses } else { Combat },
                        format!("{} razed {whose}{place}{gold}", who(*by)),
                    )
                    .weight(if lost { 2 } else { ctx.news_weight(*by) })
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
            let verb = if by.is_barbarian() {
                "burned"
            } else {
                "sacked"
            };
            let text = format!(
                "{} {verb} {} city {place}{took}",
                who(*by),
                ctx.whose(*from)
            );
            base(category, text).weight(if mine(*by) || mine(*from) { 2 } else { 1 })
        }
        Event::CityRazeTick {
            food,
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
            } else if let Some(f) = food {
                format!(" (+{f} Food)")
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
            let (category, text, at, weight, tone) = match outcome {
                PursuitOutcome::Followed => (
                    Orders,
                    format!(
                        "{prey} slipped away; {own} followed but couldn't reach it this turn. Needs orders."
                    ),
                    *at,
                    2,
                    Tone::Neutral,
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
                    Tone::Neutral,
                ),
                PursuitOutcome::ChasedOutOfSight => (
                    Orders,
                    format!(
                        "{} chased {prey} out of sight without catching it. Needs orders.",
                        cap(&own)
                    ),
                    *at,
                    2,
                    Tone::Neutral,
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
        Event::Bounce { units, tile } => {
            let text = format!(
                "{} units tried to enter {} at once, so all stayed where they were",
                units.len(),
                ctx.location(*tile)
            );
            // One of yours on a confirmed route asks for orders at once.
            let waiting: Vec<String> = units
                .iter()
                .filter(|u| ctx.needs_orders(**u))
                .filter_map(|u| Some(ctx.unit(*u, ctx.me()?, None)))
                .enumerate()
                .map(|(i, name)| if i == 0 { name } else { lower(name) })
                .collect();
            if waiting.is_empty() {
                line(Category::Movement, text).at(*tile)
            } else {
                let need = if waiting.len() > 1 { "need" } else { "needs" };
                let who = waiting.join(" and ");
                line(Orders, format!("{text}. {who} {need} orders."))
                    .at(*tile)
                    .weight(2)
            }
        }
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
        Event::CityLiberated {
            city,
            from,
            to,
            at,
            by,
        } => line(
            if mine(*from) { Losses } else { Combat },
            match by {
                Some(by) => format!(
                    "{} freed {} and returned it to {}",
                    who(*by),
                    ctx.city(*city),
                    ctx.whom(*to)
                ),
                None => format!("{} returned to {}", ctx.city(*city), ctx.whom(*to)),
            },
        )
        .at(Some(*at))
        .players(
            [Some(*from), Some(*to), *by]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>(),
        )
        .weight(2)
        .tone(ctx.swing(by.filter(|b| mine(*b)).unwrap_or(*to), *from)),
        Event::GuardLeft {
            unit,
            owner,
            unit_kind,
            city,
            city_owner,
            at,
            lost,
            why,
        } => {
            let guard = cap(&ctx.unit(*unit, *owner, Some(*unit_kind)));
            let city = ctx.city(*city);
            let text = match why {
                GuardExit::Relieved => format!(
                    "{guard} left {city}: {} soldier took its place",
                    ctx.whose(*city_owner)
                ),
                GuardExit::Attacked => format!(
                    "{guard} left {city}: it can't fight an attacker at Peace with {}",
                    ctx.whom(*owner)
                ),
                GuardExit::AllianceEnded => format!("{guard} left {city}: the Alliance ended"),
            };
            let end = if *lost {
                ". No tile was free, so it disbanded"
            } else {
                ""
            };
            line(Combat, format!("{text}{end}"))
                .at(Some(*at))
                .players([*owner, *city_owner])
                .weight(1)
                .tone(if *lost {
                    ctx.tone_for(*owner, false)
                } else {
                    Tone::Neutral
                })
        }
        Event::CityCaptured {
            city,
            from,
            to,
            food,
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
                .or_else(|| food.map(|f| format!(" and gained {f} Food")))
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
                    format!("{name}'s Walls fell. Build Walls again when the attack is over."),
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
                format!("Captured {name} from Athens: you gain one free technology. Choose it.")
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
            camps,
        } => {
            let more = match (cities.len(), camps) {
                (0, _) => String::new(),
                (1, true) => ": 1 other city became a barbarian camp".into(),
                (n, true) => format!(": {} became barbarian camps", count_other(n)),
                (1, false) => ": 1 other city was destroyed".into(),
                (n, false) => format!(": {} were destroyed", count_other(n)),
            };
            let fallen = if Some(*player) == ctx.me() {
                "your empire".into()
            } else {
                ctx.whom(*player)
            };
            line(
                Combat,
                format!(
                    "{} took {} and {fallen} fell{more}",
                    who(*captor),
                    ctx.city(*capital)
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
        Event::ProductionCompleted { city, owner, item } => {
            line(Cities, ctx.completed_text(item, *city, ctx.faction(*owner)))
                .at(ctx.city_pos(*city))
                .players([*owner])
                .weight(u8::from(mine(*owner)))
                .tone(ctx.tone_for(*owner, true))
        }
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
        Event::TechResearched { player, tech } => {
            let unlocks = if is_me(*player) {
                let mut unlocks = ctx.tech_unlocks(*tech);
                if ctx.after.rule_experiments.colonies
                    && matches!(*tech, legatum_core::colonies::OCEAN_TECH | TechId::Sailing)
                    && ctx.after.can_cross_ocean(*player)
                {
                    unlocks.push("Ocean travel and self-managing colonies".into());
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
        Event::RecursiveAiAgain { player, percent } => {
            let bonus = if ctx.faction(*player) == Some(Faction::Egypt) {
                format!("Food that builds now makes {percent}% more progress")
            } else {
                format!("cities now make {percent}% more Production")
            };
            line(
                Science,
                format!("{} researched Recursive AI again: {bonus}", who(*player)),
            )
            .players([*player])
            .weight(if mine(*player) { 2 } else { 0 })
            .tone(ctx.tone_for(*player, true))
        }
        Event::ResearchQueueAdvanced { player, next } => {
            let text = match next {
                Some(t) if is_me(*player) => {
                    format!(
                        "Next research: {}",
                        tech_name_in(ctx.after.rule_experiments, *t)
                    )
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
                .weight(if mine(*player) && next.is_none() {
                    2
                } else {
                    0
                })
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
            line(Economy, format!("{giver} gave {taker} {amount} Gold{deal}"))
                .players([*from, *to])
                .weight(2)
                .tone(if is_me(*to) {
                    Tone::Good
                } else {
                    Tone::Neutral
                })
        }
        Event::ConcessionDelivered { from, to, .. } => {
            let short = payment_missed(e);
            line(Economy, payment_text(ctx, e))
                .players([*from, *to])
                .weight(2)
                .tone(match (is_me(*to), short) {
                    (true, false) => Tone::Good,
                    (true, true) => Tone::Bad,
                    (false, true) if is_me(*from) => Tone::Bad,
                    _ => Tone::Neutral,
                })
        }
        Event::ConcessionCancelled {
            from,
            to,
            resource,
            fallen,
            ..
        } => {
            let name = resources::name(*resource);
            let text = match fallen {
                None if is_me(*from) || is_me(*to) => {
                    let other = if is_me(*from) { *to } else { *from };
                    format!("War with {} ended the {name} payments", who(other))
                }
                None => format!(
                    "War between {} ended the {name} payments",
                    both(&who(*to), &who(*from))
                ),
                Some(p) => {
                    let (link, other) = if p == from {
                        ("to", *to)
                    } else {
                        ("from", *from)
                    };
                    let were = if is_me(*p) || plural_people(&ctx.empire_of(*p)) {
                        "were"
                    } else {
                        "was"
                    };
                    let whose = if is_me(other) {
                        String::new()
                    } else {
                        format!(" {link} {}", who(other))
                    };
                    let fell = cap(&who(*p));
                    format!("{fell} {were} eliminated, so the {name} payments{whose} ended")
                }
            };
            line(Economy, text)
                .players([*from, *to])
                .weight(2)
                .tone(if is_me(*to) { Tone::Bad } else { Tone::Neutral })
        }
        Event::ConquestsCounted {
            team,
            conquest,
            total,
            ..
        } => line(
            Category::Diplomacy,
            format!(
                "{}: +{} points, now {} of {}",
                if ctx.is_own_team(*team) {
                    "Your conquests".into()
                } else {
                    format!("Conquests of {}", ctx.empire(*team))
                },
                points_text(conquest.points),
                points_text(*total),
                points_text(legatum_core::limited_wars::CONQUEST_TARGET),
            ),
        )
        .weight(1),
        Event::EraEntered { player, era, first } => {
            let first_word = if *first { " first" } else { "" };
            line(
                Victory,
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
                    "The {} began: {} entered the {name} era first.",
                    age_name(&name),
                    who(*first)
                ),
            )
            .weight(2)
            .tone(ctx.tone_for(*first, true))
        }
        Event::GreatWorkCompleted {
            player,
            building,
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
                    "{} {verb} {}",
                    who(*player),
                    the_name(building_name(*building))
                ),
            )
            .players([*player])
            .weight(2)
            .tone(ctx.tone_for(*player, true))
        }
        Event::GreatWorkLost {
            player, building, ..
        } => line(
            Victory,
            format!(
                "{} lost {}",
                who(*player),
                the_name(building_name(*building))
            ),
        )
        .players([*player])
        .weight(2)
        .tone(ctx.loss_tone(*player)),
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
                format!("You paused the {at}: your cities build and grow again. The count is kept")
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
                    "You shared learning: {gain} {techs_each} free technologies of their choice"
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
                    "{} built the Yam Relay Station: roads now link every city to {city}.",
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
                    "{} retired a {} with honour in {}: {retired} of {of} toward Honour the Veterans",
                    who(*player),
                    ctx.unit_name(*unit, *player, Some(*kind)),
                    ctx.city(*city),
                ),
            )
            .players([*player])
            .weight(if last { 2 } else { 1 })
            .tone(Tone::Good)
        }
        Event::WildCalled { player, camps } => {
            let one = *camps == 1;
            let stand = if one {
                "camp now stands"
            } else {
                "camps now stand"
            };
            let start = format!("{} called the warbands: {camps} wild {stand}", who(*player));
            let text = if mine(*player) {
                let place = if one { "your territory" } else { "your cities" };
                format!("{start} in {place}")
            } else {
                format!("{start} in its land. Clearing one pays the usual Gold")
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
                        "{name} found near {}: +{supply} {name} a turn",
                        ctx.city(*c)
                    ),
                )
                .weight(if mine(*player) { 2 } else { 0 }),
            }
            .players([*player])
            .tone(tone)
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
            let back = industry::siege_supply_kind(ctx.after.rule_experiments)
                .map(|kind| format!(": +{COST} {}", kind.name()))
                .unwrap_or_default();
            line(Economy, format!("{unit} removed Siege{back}")).players([*owner])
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
                "Barbarians from a camp to the {direction} are set to raid {}",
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
            city,
            name,
            at,
        } => line(
            Cities,
            format!(
                "{} formed a new province, {name}, at {}",
                who(*owner),
                ctx.city(*city)
            ),
        )
        .at(*at)
        .players([*owner])
        .weight(2)
        .tone(ctx.tone_for(*owner, true)),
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

fn count_other(n: usize) -> String {
    format!("{n} other {}", if n == 1 { "city" } else { "cities" })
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

/// Two sides of a war or treaty: a team of two ("the Mongols and Rome") takes a comma before the other side.
fn both(a: &str, b: &str) -> String {
    let comma = if a.contains(" and ") || b.contains(" and ") {
        ","
    } else {
        ""
    };
    format!("{a}{comma} and {b}")
}

/// Limited wars: whose each city is once a War is settled.
fn settled_line(
    ctx: &Ctx,
    ceded: &[legatum_core::limited_wars::SettledCity],
    returned: &[legatum_core::limited_wars::SettledCity],
    fallen: Option<PlayerId>,
) -> ReportLine {
    use legatum_core::limited_wars::SettledCity;
    let groups = |rows: &[SettledCity]| {
        let mut out: Vec<(PlayerId, Vec<String>)> = Vec::new();
        for r in rows {
            match out.iter_mut().find(|(p, _)| *p == r.to) {
                Some((_, names)) => names.push(r.name.clone()),
                None => out.push((r.to, vec![r.name.clone()])),
            }
        }
        out
    };
    let listed = |names: &[String]| match names {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => names.concat(),
    };
    let mut parts: Vec<String> = groups(ceded)
        .into_iter()
        .map(|(to, names)| {
            let verb = if names.len() == 1 {
                "belongs"
            } else {
                "belong"
            };
            format!("{} now {verb} to {}", listed(&names), ctx.whom(to))
        })
        .collect();
    parts.extend(groups(returned).into_iter().map(|(to, names)| {
        let verb = if names.len() == 1 { "goes" } else { "go" };
        format!("{} {verb} back to {}", listed(&names), ctx.whom(to))
    }));
    let won = ceded.iter().any(|r| ctx.mine(r.to)) || returned.iter().any(|r| ctx.mine(r.to));
    let lost =
        ceded.iter().any(|r| ctx.mine(r.legal)) || returned.iter().any(|r| ctx.mine(r.holder));
    let mut players: Vec<PlayerId> = Vec::new();
    for r in ceded.iter().chain(returned) {
        for p in [r.legal, r.holder, r.to] {
            if !players.contains(&p) {
                players.push(p);
            }
        }
    }
    // An empire that fell signed no Peace, and its teammates may still be at War.
    let why = match fallen {
        None => "War settled".into(),
        Some(p) if Some(p) == ctx.me() => "After your empire fell".into(),
        Some(p) => format!("After {} fell", ctx.whom(p)),
    };
    line(Category::Diplomacy, format!("{why}: {}", parts.join(" · ")))
        .at(ceded
            .first()
            .or(returned.first())
            .and_then(|r| ctx.city_pos(r.city)))
        .players(players)
        .weight(2)
        .tone(match (won, lost) {
            (true, false) => Tone::Good,
            (false, true) => Tone::Bad,
            _ => Tone::Neutral,
        })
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
        Event::WarSettled {
            ceded,
            returned,
            fallen,
            ..
        } => settled_line(ctx, ceded, returned, *fallen),
        Event::WarWearied {
            a,
            b,
            tired,
            ends_turn,
        } => {
            let who = if is_own(*tired) {
                "Your people are".into()
            } else {
                let name = ctx.empire(*tired);
                format!(
                    "{name} {}",
                    if plural_name(&ctx.empire_label(*tired)) {
                        "are"
                    } else {
                        "is"
                    }
                )
            };
            dip(
                &[*a, *b],
                format!(
                    "{who} tired of War: Peace {} comes at the end of turn {ends_turn}{}",
                    ctx.between(*a, *b),
                    imposing(ctx, *a, *b)
                ),
            )
            .weight(2)
        }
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
            proposal: p,
            effective_turn,
        } if p.settlement.as_ref().is_some_and(|s| s.imposed) => {
            let us = is_own(p.to);
            let name = |t: TeamId| {
                if is_own(t) {
                    "you".into()
                } else {
                    ctx.empire(t)
                }
            };
            dip(
                &offer_teams(p),
                format!(
                    "{} imposed Peace on {}{} · turn {effective_turn}",
                    name(p.from),
                    name(p.to),
                    if us {
                        ": all your cities were occupied, so you couldn’t refuse"
                    } else {
                        ""
                    }
                ),
            )
            .weight(2)
            .tone(bad_if(us))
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

/// Limited wars: who may impose the Peace of the viewer's War between `a` and `b` this turn.
fn imposing(ctx: &Ctx, a: TeamId, b: TeamId) -> &'static str {
    let enemy = match ctx.own_team() {
        Some(own) if own == a => b,
        Some(own) if own == b => a,
        _ => return "",
    };
    let limited = ctx.after.diplomacy.limited.iter();
    match limited.flat_map(|l| &l.wars).find(|w| w.enemy == enemy) {
        Some(w) if w.impose => " · you may impose it now",
        Some(w) if w.imposed_on => " · they may impose it now",
        _ => "",
    }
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

/// Mission trees: a mission names a rival city, or, for the empire that owns it, one of yours.
fn mission_target_line(ctx: &Ctx, e: &Event) -> Option<ReportLine> {
    let Event::MissionTarget {
        player,
        chapter,
        route,
        city,
        name,
        owner,
        old,
        why,
    } = e
    else {
        return None;
    };
    let title = mission_title(ctx, *player, *chapter, *route);
    let at = city.and_then(|c| ctx.city_pos(c));
    let players: Vec<_> = std::iter::once(*player).chain(*owner).collect();
    if !ctx.mine(*player) && !ctx.watching {
        let who = ctx.whom(*player);
        return Some(
            line(
                Category::Victory,
                format!("A mission of {who} names your city {name}: {title}"),
            )
            .at(at)
            .players(players)
            .weight(2)
            .tone(Tone::Bad),
        );
    }
    let named = if ctx.watching {
        format!("{} mission “{title}”", cap(&ctx.possessive(*player)))
    } else {
        format!("“{title}”")
    };
    let text = if let Some(old) = old {
        format!(
            "{named} no longer names {old}: {}",
            dropped(ctx, "it", *why)
        )
    } else {
        let whose = owner.map_or_else(String::new, |o| format!(", a city of {}", ctx.whom(o)));
        format!("{named} names {name}{whose}")
    };
    let out = line(Category::Victory, text).at(at).players(players);
    Some(if old.is_some() { out.weight(2) } else { out })
}

/// A mission's name, unless its empire was never met.
fn mission_title(ctx: &Ctx, player: PlayerId, chapter: u8, route: u8) -> &'static str {
    (ctx.after.players.iter())
        .find(|p| p.id == player)
        .filter(|p| !crate::diplomacy::unmet_team(ctx.after, p.team))
        .zip(legatum_core::missions::Slot::new(chapter, route))
        .map_or("a mission", |(p, slot)| slot.mission(p.faction).name)
}

/// Why a mission can no longer ask for the city `name`.
fn dropped(ctx: &Ctx, name: &str, why: legatum_core::missions::Retarget) -> String {
    use legatum_core::missions::Retarget::*;
    match why {
        Gone | Found => format!("{name} was destroyed"),
        Changed => format!("{name} belongs to another empire now"),
        Yours if ctx.watching => format!("{name} is theirs now"),
        Yours => format!("{name} is yours now"),
        Allied if ctx.watching => format!("{name} belongs to their ally now"),
        Allied => format!("{name} belongs to your ally now"),
        Missed => format!("{name} fell before the terms were met"),
        Victor => format!("the unit that held {name} was lost"),
        Fallen => format!("{name} has fallen"),
        Barren => format!("{name} has lost the deposits it was to pay from"),
    }
}

/// Mission trees: a mission that ended by itself because too few of its cities are left, or whose
/// cities no army can get to now.
fn mission_trouble_line(ctx: &Ctx, e: &Event) -> Option<ReportLine> {
    let (player, chapter, route, what) = match e {
        Event::MissionCancelled {
            player,
            chapter,
            route,
            lost,
            payer,
        } => {
            let mut why: Vec<String> = lost
                .iter()
                .map(|(name, why)| dropped(ctx, name, *why))
                .collect();
            why.extend(payer.map(|(payer, why)| match why {
                legatum_core::missions::Retarget::Allied if ctx.watching => {
                    format!("{} is their ally now", ctx.whom(payer))
                }
                legatum_core::missions::Retarget::Allied => {
                    format!("{} is your ally now", ctx.whom(payer))
                }
                why => dropped(ctx, &ctx.whom(payer), why),
            }));
            let colon = if why.is_empty() { "" } else { ": " };
            let what = format!("was cancelled{colon}{}", why.join(", "));
            (player, chapter, route, what)
        }
        Event::MissionCutOff {
            player,
            chapter,
            route,
        } => {
            let what = "goes on, but your army knows no way to its cities now".into();
            (player, chapter, route, what)
        }
        _ => return None,
    };
    let title = mission_title(ctx, *player, *chapter, *route);
    let named = if ctx.watching {
        format!("{} mission “{title}”", cap(&ctx.possessive(*player)))
    } else {
        format!("“{title}”")
    };
    let tone = if ctx.mine(*player) {
        Tone::Bad
    } else {
        Tone::Neutral
    };
    Some(
        line(Category::Victory, format!("{named} {what}"))
            .players(vec![*player])
            .weight(2)
            .tone(tone),
    )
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
        Event::MissionBegun { city, asks, .. } => {
            let begun = format!("{who} began a mission{place}{title}");
            let asked = |(payer, resource): (PlayerId, Option<legatum_core::concessions::Term>)| {
                let sum = resource.map_or_else(
                    || format!("{} Gold", legatum_core::missions::demand::GOLD),
                    |t| format!("{} {} a turn", t.amount, resources::name(t.resource)),
                );
                format!(". It asks {} for {sum} in a Peace", ctx.whom(payer))
            };
            let mut players = vec![*player];
            players.extend(asks.map(|(payer, _)| payer));
            let out = line(
                Category::Victory,
                begun + &asks.map(asked).unwrap_or_default(),
            )
            .at(at(city))
            .players(players);
            // Told to the empire that is to pay, too.
            if asks.is_some_and(|(payer, _)| ctx.mine(payer)) {
                out.weight(2).tone(Tone::Bad)
            } else {
                out
            }
        }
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

/// Whether less arrived than a Peace asked for. The last payment says what came in all instead.
fn payment_missed(e: &Event) -> bool {
    matches!(e, Event::ConcessionDelivered { gold, gold_due, due, paid, total: None, .. }
        if gold < gold_due || paid < due)
}

/// What a Peace promised and what came of it: the first payment, a short one, the first full one after
/// it, the last, or all of it at once.
fn payment_text(ctx: &Ctx, e: &Event) -> String {
    let Event::ConcessionDelivered {
        from,
        to,
        gold,
        gold_due,
        resource,
        due,
        paid,
        at_once,
        first,
        total,
        ..
    } = e
    else {
        return String::new();
    };
    let giver = cap(&ctx.who(*from));
    let taker = if ctx.is_me(*to) {
        String::new()
    } else {
        format!(" {}", ctx.who(*to))
    };
    let name = resource.map_or("", resources::name);
    if total.is_some() {
        let to = if taker.is_empty() { "" } else { " to" };
        return format!("{giver} made the last {name} payment{to}{taker}");
    }
    let amount = |paid: i32, due: i32, unit: &str| {
        if paid < due {
            format!("{paid} of {due} {unit}")
        } else {
            format!("{paid} {unit}")
        }
    };
    let goods = match (*at_once, *first, paid < due) {
        (true, ..) => amount(*paid, *due, name),
        (_, true, true) => format!("{paid} of the first {due} {name}"),
        (_, true, false) => format!("the first {due} {name}"),
        (_, _, true) => amount(*paid, *due, name),
        (_, _, false) => format!("the full {due} {name} again"),
    };
    let coins = (*gold > 0 || *gold_due > 0).then(|| amount(*gold, *gold_due, "Gold"));
    let parts: Vec<String> = coins
        .into_iter()
        .chain(resource.is_some().then_some(goods))
        .collect();
    let why = if *at_once { " for Peace" } else { "" };
    format!("{giver} paid{taker} {}{why}", parts.join(" and "))
}

#[cfg(test)]
mod tests {
    use super::super::format_events;
    use crate::tests::game_with;
    use legatum_core::diplomacy::RelationState;
    use legatum_core::view::player_view;
    use legatum_core::{Faction, PlayerId, TeamId};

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
