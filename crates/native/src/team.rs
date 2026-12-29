//! Your team on the native screens (`plans/native-client.md` Phase 2b, #2556): giving Gold to a teammate.
//!
//! A child module of `session` (declared there with `#[path]`), like `economy.rs`: its requests are their own enum
//! (`TeamRequest`), tried before the session's, and its part of the snapshot is `Snapshot::team`. The rules are the
//! core's and their words `legatum_client::diplomacy`'s (a port of the web's `GiveGold.tsx`); every order is validated before it is kept (`edit_plan`), by
//! the host in an online game.

use super::{ClientSession, Page};
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{
    GIFT_ARRIVES, can_gift_to, free_gold, gift_recipient, gift_teammates,
};
use legatum_client::founding::empire_of_player;
use legatum_client::report::with_the;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, PlayerId};
use serde::{Deserialize, Serialize};

/// This module's requests (`{"m": "give_gold_to", "to": 1, "amount": 50}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub(super) enum TeamRequest {
    /// A teammate's page, from the Rivals page's Your team.
    OpenTeammate { player: PlayerId },
    /// Give Gold to a teammate, or to a rival empire's member a gift can reach; a second gift to them adds to the
    /// first, so one order (and one row with its ×) stands for both.
    GiveGoldTo { to: PlayerId, amount: i32 },
    /// Drop this turn's gifts to `to` (its row in This turn).
    CancelGiftTo { to: PlayerId },
}

/// A living teammate's row on the Rivals page (Your team).
#[derive(Debug, Serialize)]
pub struct TeammateRow {
    pub player: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub gold: i32,
    /// "Giving 50 Gold" (the Gold that arrives), with its ×.
    pub queued: Option<String>,
    /// The ×'s VoiceOver label: "Cancel: Giving 50 Gold to the Mongols".
    pub cancel_label: Option<String>,
}

/// The teammates a gift can reach, as the Rivals page lists them.
pub fn teammate_rows(view: &PlayerView, orders: &[Order]) -> Vec<TeammateRow> {
    gift_teammates(view)
        .into_iter()
        .filter_map(|id| {
            let p = view.players.iter().find(|p| p.id == id)?;
            let queued = gift_queued(orders, id) > 0;
            let arrives = gift_words(view, orders, id);
            Some(TeammateRow {
                player: id,
                name: empire_of_player(view, id),
                faction: p.faction,
                gold: p.gold,
                queued: queued.then(|| format!("Giving {arrives} Gold")),
                cancel_label: queued.then(|| format!("Cancel: {}", gift_title(view, orders, id))),
            })
        })
        .collect()
}

/// A teammate's page: who they are, their numbers, and Give Gold.
#[derive(Debug, Serialize)]
pub struct TeammatePage {
    pub player: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub stats: crate::rivals::Stats,
    /// Gold you can still give this turn, after this turn's purchases (which the core pays first).
    pub free: i32,
    /// Their Gold before the gift: the page adds the amount chosen.
    pub their_gold: i32,
    /// Their name to start a sentence: "The Mongols" (… will have 650 Gold).
    pub them: String,
    /// Gold already queued to them, with what arrives when purchases come first.
    pub queued: i32,
    pub queued_line: Option<String>,
    /// Its ×'s VoiceOver label: "Cancel: Giving 4 Gold to Egypt".
    pub cancel_label: Option<String>,
    /// "It arrives next turn, after this turn's purchases." (shown while nothing is queued).
    pub rule: &'static str,
}

/// This module's part of the snapshot.
#[derive(Debug, Default, Serialize)]
pub struct TeamSnapshot {
    pub teammate: Option<TeammatePage>,
}

fn gift_queued(orders: &[Order], to: PlayerId) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::GiveGold { to: t, amount } if *t == to => *amount,
            _ => 0,
        })
        .sum()
}

/// A gift can go to `to`: a teammate, or the member of a rival team a gift reaches.
fn can_give(view: &PlayerView, to: PlayerId) -> bool {
    if gift_teammates(view).contains(&to) {
        return true;
    }
    let Some(team) = view.players.iter().find(|p| p.id == to).map(|p| p.team) else {
        return false;
    };
    can_gift_to(view, team) && gift_recipient(view, team) == Some(to)
}

/// The Gold a queued gift to `to` delivers: the core pays gifts in list order after this turn's purchases
/// and Buy a city, each capped at the Gold left then
/// (`gifts::apply_gifts`; TS `GiftControl`'s `arrives`).
pub(super) fn gift_arrives(view: &PlayerView, orders: &[Order], to: PlayerId) -> i32 {
    let promised = gift_queued(orders, to);
    let Some(first) = orders
        .iter()
        .position(|o| matches!(o, Order::GiveGold { to: t, .. } if *t == to))
    else {
        return 0;
    };
    let purchases: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::GiveGold { .. } | Order::BuyCity { .. }))
        .cloned()
        .collect();
    let spent = legatum_client::purchase::spent_elsewhere(view, &purchases, None);
    let before: Vec<Order> = orders
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            matches!(o, Order::BuyCity { .. })
                || (matches!(o, Order::GiveGold { .. }) && *i < first)
        })
        .map(|(_, o)| o.clone())
        .collect();
    let left = view.economy.gold - spent - legatum_client::diplomacy::promised_gold(view, &before);
    promised.min(left.max(0))
}

/// The Gold a queued gift delivers, in words: "50", or "0 of 120" when nothing of it is left to arrive.
fn gift_words(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    let arrives = gift_arrives(view, orders, to);
    if arrives == 0 {
        format!("0 of {}", thousands(gift_queued(orders, to)))
    } else {
        thousands(arrives)
    }
}

/// A queued gift in words, in the present tense until the turn ends: "Giving 50 Gold to the Mongols" (the Gold that
/// arrives; "Giving 0 of 120 Gold …" when none does), the title of its row in This turn and of its ×.
pub(super) fn gift_title(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    format!(
        "Giving {} Gold to {}",
        gift_words(view, orders, to),
        with_the(&empire_of_player(view, to))
    )
}

/// A queued gift's cost, its strip row's second line: "−50 Gold", or, when none of it arrives, why: "Purchases are
/// paid first".
pub(super) fn gift_cost(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    match gift_arrives(view, orders, to) {
        0 => "Purchases are paid first".into(),
        n => format!("\u{2212}{} Gold", thousands(n)),
    }
}

/// A gift queued on a page (a teammate's or a rival's): "Giving 80 Gold to the Mongols.", or, when this turn's
/// purchases leave less, "Giving 80 of 120 Gold to the Mongols: your purchases are paid first."; none when nothing is queued to them.
pub fn gift_line(view: &PlayerView, orders: &[Order], to: PlayerId) -> Option<String> {
    let queued = gift_queued(orders, to);
    (queued > 0).then(|| {
        let arrives = gift_arrives(view, orders, to);
        let them = with_the(&empire_of_player(view, to));
        if arrives < queued {
            format!(
                "Giving {} of {} Gold to {them}: your purchases are paid first.",
                thousands(arrives),
                thousands(queued)
            )
        } else {
            format!("Giving {} Gold to {them}.", thousands(queued))
        }
    })
}

fn teammate_page(view: &PlayerView, orders: &[Order], player: PlayerId) -> Option<TeammatePage> {
    gift_teammates(view).contains(&player).then_some(())?;
    let p = view.players.iter().find(|p| p.id == player)?;
    let mine: i32 = view
        .players
        .iter()
        .filter(|x| x.id == view.me)
        .map(|x| x.army)
        .sum();
    let queued = gift_queued(orders, player);
    let name = empire_of_player(view, player);
    let them = cap(&with_the(&name));
    Some(TeammatePage {
        player,
        name,
        faction: p.faction,
        stats: crate::rivals::Stats {
            gold: Some(p.gold),
            army: p.army,
            strong: p.army > 0 && p.army * 2 >= mine * 3,
            cities: p.cities,
            science: p.science,
        },
        free: free_gold(view, orders).max(0),
        their_gold: p.gold,
        them,
        queued,
        queued_line: gift_line(view, orders, player),
        cancel_label: (queued > 0).then(|| format!("Cancel: {}", gift_title(view, orders, player))),
        rule: GIFT_ARRIVES,
    })
}

/// Queue `amount` Gold to `to`, added to a gift already queued to them so one order (one row, one ×) stands for it.
pub(super) fn add_gift(orders: &mut Vec<Order>, to: PlayerId, amount: i32) {
    for o in orders.iter_mut() {
        if let Order::GiveGold { to: t, amount: a } = o
            && *t == to
        {
            *a += amount;
            return;
        }
    }
    orders.push(Order::GiveGold { to, amount });
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

impl ClientSession {
    /// Answer a team request; false when `request` is not one.
    pub(super) fn team_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<TeamRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        self.team_request(request)?;
        Ok(true)
    }

    fn team_request(&mut self, request: TeamRequest) -> Result<(), String> {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return Ok(());
        }
        match request {
            TeamRequest::OpenTeammate { player } => {
                if gift_teammates(&self.view).contains(&player) {
                    self.close_page();
                    self.page = Some(Page::Teammate(player));
                    self.picker = None;
                    self.tap = None;
                } else {
                    self.notice = Some("They are not on your team.".into());
                }
            }
            TeamRequest::GiveGoldTo { to, amount } => {
                if !can_give(&self.view, to) {
                    self.notice = Some("You can't give Gold to them now.".into());
                } else if amount < 1 {
                    self.notice = Some("Choose how much Gold to give.".into());
                } else if amount > free_gold(&self.view, &self.plan.orders) {
                    self.notice = Some("You don't have that much Gold to give.".into());
                } else {
                    self.edit_plan(|plan, _| add_gift(&mut plan.orders, to, amount))?;
                }
            }
            TeamRequest::CancelGiftTo { to } => {
                self.plan
                    .orders
                    .retain(|o| !matches!(o, Order::GiveGold { to: t, .. } if *t == to));
            }
        }
        Ok(())
    }

    pub(super) fn team_snapshot(&self) -> TeamSnapshot {
        let view = &self.view;
        let orders = &self.plan.orders;
        TeamSnapshot {
            teammate: match self.page {
                Some(Page::Teammate(p)) => teammate_page(view, orders, p),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ClientSession, Snapshot, solo_setup};
    use legatum_core::{Faction, GameState, Order, PlayerId};
    use serde_json::{Value, json};

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    /// `s`'s game with its state edited, reloaded.
    fn edited(s: &mut ClientSession, edit: impl FnOnce(&mut GameState)) -> ClientSession {
        let mut save: Value = serde_json::from_str(&s.game_save().unwrap()).unwrap();
        let fields = save.as_object_mut().unwrap();
        fields.remove("archive");
        fields.remove("ai_opponent_memory");
        let mut state: GameState = legatum_wasm::json::state_from_value(save, true).unwrap();
        edit(&mut state);
        let text = legatum_wasm::json::state_to_value(&state).to_string();
        let mut s = ClientSession::load(&text).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    /// You (Rome) and an AI teammate (Egypt, player 1) with `gold` in your treasury; your capital builds a unit.
    fn team_game(
        gold: i32,
    ) -> (
        ClientSession,
        legatum_core::CityId,
        legatum_core::ProductionItem,
    ) {
        let mut setup = solo_setup(11, Faction::Rome);
        setup.players[1].faction = Faction::Egypt;
        setup.players[1].team = legatum_core::TeamId(0);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        let mut s = edited(&mut s, |st| st.players[0].gold = gold);
        let city = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .id;
        let snap = call(&mut s, json!({ "m": "open_production", "city": city }));
        let Some(super::super::production_page::ProductionPage { rows, .. }) = snap.production_page
        else {
            panic!("the production picker");
        };
        let item = rows
            .iter()
            .find(|r| {
                r.blocked.is_none() && matches!(r.item, legatum_core::ProductionItem::Unit { .. })
            })
            .expect("a unit to build")
            .item;
        call(&mut s, json!({ "m": "build", "city": city, "item": item }));
        call(&mut s, json!({ "m": "close_picker" }));
        (s, city, item)
    }

    /// A queued gift changes `place`, so taps that give or take back an order wait: a quick second tap on Give must not
    /// take the Gold back (`TapGuard.swift`).
    #[test]
    fn a_queued_gift_changes_the_place() {
        let (mut s, _, _) = team_game(500);
        let open = call(&mut s, json!({ "m": "open_teammate", "player": 1 })).place;
        let give = json!({ "m": "give_gold_to", "to": 1, "amount": 10 });
        let given = call(&mut s, give);
        assert_eq!(super::gift_queued(&given.orders, PlayerId(1)), 10);
        assert_ne!(given.place, open);
        let back = call(&mut s, json!({ "m": "cancel_gift_to", "to": 1 })).place;
        assert_eq!(back, open);
    }

    /// Purchases are paid before gifts (`gifts::apply_gifts`): with a purchase queued, the teammate's page offers
    /// only the Gold left after it and refuses more, and a gift queued first says how much of it arrives, on the page
    /// and in This turn.
    #[test]
    fn a_teammates_page_counts_the_purchases_paid_first() {
        let mate = PlayerId(1);
        // The build's price, from a rich treasury.
        let (mut rich, city, item) = team_game(5_000);
        let snap = call(
            &mut rich,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        let price = legatum_client::purchase::spent_elsewhere(&rich.view, &snap.orders, None);
        assert!(price > 10, "a unit costs Gold: {price}");

        // Enough for the purchase and 4 more: a gift of 10 first, then the purchase.
        let (mut s, city, item) = team_game(price + 4);
        call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 10 }),
        );
        let snap = call(
            &mut s,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        assert!(
            snap.orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. })),
            "{:?} {:?}",
            snap.notice,
            snap.orders
        );
        let snap = call(&mut s, json!({ "m": "open_teammate", "player": mate }));
        let page = snap.team.teammate.expect("the teammate's page");
        assert_eq!(page.free, 0, "nothing left to give: {page:?}");
        assert_eq!(page.queued, 10);
        assert_eq!(
            page.queued_line.as_deref(),
            Some("Giving 4 of 10 Gold to Egypt: your purchases are paid first.")
        );
        assert!(
            s.queued_traces()
                .iter()
                .any(|r| r.title == "Giving 4 Gold to Egypt"),
            "the strip shows what arrives: {:?}",
            s.queued_traces()
        );
        let refused = call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 1 }),
        );
        assert_eq!(
            refused.notice.as_deref(),
            Some("You don't have that much Gold to give.")
        );
        assert_eq!(
            refused
                .orders
                .iter()
                .filter(|o| matches!(o, Order::GiveGold { .. }))
                .count(),
            1
        );
    }
}
