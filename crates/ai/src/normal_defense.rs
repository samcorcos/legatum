//! Readiness from visible armies, including neighbours that can legally declare war.
//! Kept out of Ctx's shared constructor so versioned benchmark policies stay frozen.
use crate::{analysis::threat_power, scripted::Planner};
use legatum_core::rules::movement::can_step;
use legatum_core::{
    AiDifficulty, AlongsideAttack, AttackMode, Order, UnitId, UnitKind,
    view::{CityView, UnitView},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Earliest arrival after a possible declaration, through known terrain and legal
/// third-party borders. A fresh turn refills movement; the engine also permits one
/// expensive step when a unit still has its full allowance.
pub(crate) fn declaration_arrival_turns(
    v: &legatum_core::PlayerView,
    u: &UnitView,
    to: legatum_core::Hex,
    horizon: u32,
) -> Option<u32> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let dist = u.pos.distance(to);
    if dist > u.max_moves.max(1) * horizon as i32 {
        return None;
    }
    let start = v.index(u.pos)?;
    if dist == 0 {
        return Some(1);
    }
    let goal = v.index(to)?;
    let entry = v.entry_table(u.owner, u.kind);
    let mut enterable = [false; 256];
    for p in &v.players {
        enterable[p.id.0 as usize] = p.team == v.team || entry.can_enter(v, Some(p.id));
    }
    let bar = legatum_core::PlayerId::BARBARIAN.0 as usize;
    enterable[bar] = entry.can_enter(v, Some(legatum_core::PlayerId::BARBARIAN));
    let can_enter_tile = |owner: Option<legatum_core::PlayerId>| match owner {
        None => true,
        Some(o) => enterable[o.0 as usize],
    };
    if dist == 1 {
        let tile = &v.tiles[goal];
        let cost = if tile.terrain.is_none() {
            Some(1)
        } else {
            v.tile_move_cost_at_for(u.owner, goal)
        }?;
        if !can_enter_tile(tile.owner) || !can_step(u.max_moves, u.max_moves, cost) {
            return None;
        }
        return Some(1);
    }
    struct ArrivalScratch {
        epoch: u32,
        width: i32,
        height: i32,
        coords: Vec<legatum_core::Hex>,
        stamps: Vec<u32>,
        best: Vec<u64>,
        queue: BinaryHeap<Reverse<u64>>,
    }
    thread_local! {
        static SCRATCH: std::cell::RefCell<ArrivalScratch> = const {
            std::cell::RefCell::new(ArrivalScratch {
                epoch: 0,
                width: 0,
                height: 0,
                coords: Vec::new(),
                stamps: Vec::new(),
                best: Vec::new(),
                queue: BinaryHeap::new(),
            })
        };
    }
    let table = crate::analysis::neighbor_table(v.width, v.height);
    let (packed, _) = v.packed_tiles_for(u.owner);
    let w = v.width;
    let h = v.height;
    let n = v.tiles.len();
    let max_moves = u.max_moves;
    #[inline(always)]
    fn pack_key(turn: u32, max_moves: i32, moves: i32, idx: usize) -> u64 {
        let used = (max_moves - moves).max(0) as u64;
        ((turn as u64) << 40) | (used << 24) | (idx as u64)
    }
    SCRATCH.with(|cell| {
        let mut s = cell.borrow_mut();
        if s.width != w || s.height != h || s.coords.len() != n {
            s.width = w;
            s.height = h;
            s.coords.clear();
            s.coords.reserve(n);
            for r in 0..h {
                for c in 0..w {
                    s.coords.push(legatum_core::Hex::from_offset(c, r));
                }
            }
        }
        if s.stamps.len() < n {
            s.stamps.resize(n, 0);
            s.best.resize(n, u64::MAX);
        }
        s.epoch = s.epoch.wrapping_add(1);
        if s.epoch == 0 {
            s.stamps.fill(0);
            s.epoch = 1;
        }
        let epoch = s.epoch;
        s.queue.clear();
        let start_rank = pack_key(1, max_moves, max_moves, 0);
        s.stamps[start] = epoch;
        s.best[start] = start_rank;
        s.queue.push(Reverse(start_rank | (start as u64)));
        while let Some(Reverse(entry)) = s.queue.pop() {
            let index = (entry & 0xFF_FFFF) as usize;
            let rank = entry & !0xFF_FFFF;
            if s.best[index] != rank {
                continue;
            }
            if index == goal {
                return Some((rank >> 40) as u32);
            }
            let turn = (rank >> 40) as u32;
            let used = ((rank >> 24) & 0xFFFF) as i32;
            let moves = max_moves - used;
            for &ni in &table[index] {
                let i = ni as usize;
                if i == crate::analysis::OFF_MAP {
                    continue;
                }
                let cost = (packed[i] >> legatum_core::view::PACKED_COST_SHIFT) as i32;
                if cost == 0 {
                    continue;
                }
                if !can_enter_tile(v.tiles[i].owner) {
                    continue;
                }
                let next_turn = if can_step(moves, max_moves, cost) {
                    turn
                } else {
                    turn + 1
                };
                if next_turn > horizon {
                    continue;
                }
                let allowance = if next_turn == turn { moves } else { max_moves };
                let left = (allowance - cost).max(0);
                // Every step costs at least 1: from here it could no longer arrive in time.
                if s.coords[i].distance(to) > left + max_moves * (horizon - next_turn) as i32 {
                    continue;
                }
                let next_rank = pack_key(next_turn, max_moves, left, 0);
                if s.stamps[i] != epoch || next_rank < s.best[i] {
                    s.stamps[i] = epoch;
                    s.best[i] = next_rank;
                    s.queue.push(Reverse(next_rank | (i as u64)));
                }
            }
        }
        None
    })
}

// Ordinary Peace does not let our pathfinder cross the rival's border. Readiness
// instead asks where this visible unit could walk after a legal declaration,
// retaining known terrain and every third party's current border permissions.
#[cfg(test)]
fn declaration_routes(v: &legatum_core::PlayerView, u: &UnitView) -> BTreeSet<legatum_core::Hex> {
    let seen = declaration_reach(v, u, &v.entry_table(u.owner, u.kind));
    (0..seen.len())
        .filter(|i| seen[*i])
        .map(|i| {
            let w = v.width as usize;
            legatum_core::Hex::from_offset((i % w) as i32, (i / w) as i32)
        })
        .collect()
}

/// Tiles (by map index) a rival unit could step through within five moves if it declared war
/// now, using its owner's entry rule (`entry`).
fn declaration_reach(
    v: &legatum_core::PlayerView,
    u: &UnitView,
    entry: &legatum_core::view::EntryTable,
) -> Vec<bool> {
    let mine = v.team_of(v.me);
    let mut seen = vec![false; v.tiles.len()];
    if let Some(i) = v.index(u.pos) {
        seen[i] = true;
    }
    let mut queue = VecDeque::from([(u.pos, 0)]);
    while let Some((pos, steps)) = queue.pop_front() {
        if steps >= 5 {
            continue;
        }
        for h in pos.neighbors() {
            // Off-map neighbours never pass the tile test below, so only on-map ones are marked.
            let Some(i) = v.index(h) else { continue };
            if seen[i] {
                continue;
            }
            let t = &v.tiles[i];
            if v.tile_move_cost_at_for(u.owner, i).is_some()
                && (t.owner.is_some_and(|owner| v.team_of(owner) == mine)
                    || entry.can_enter(v, t.owner))
            {
                seen[i] = true;
                queue.push_back((h, steps + 1));
            }
        }
    }
    seen
}

/// Settlers this near an empty, pressed capital (`capital_pressed`) go home.
const CAPITAL_RECALL: i32 = 4;
/// Gene `escort_buy`: how near a Settler (or the city training one) a rival army must stand.
const SECOND_TROOP_RADIUS: i32 = 6;
/// Gene `escort_buy`: routine purchases wait for the second troop only this many turns of income.
const SECOND_TROOP_SAVE_TURNS: i32 = 5;

impl Planner<'_> {
    fn defender_soak(
        &self,
        u: &UnitView,
        attackers: &[&UnitView],
        terrain: legatum_core::Terrain,
    ) -> i64 {
        let worst = attackers
            .iter()
            .map(|e| {
                let attack = crate::strength::attack_total(
                    self.view(),
                    self.view().faction_of(e.owner),
                    e,
                    e.hp,
                );
                let defense =
                    crate::strength::defense_total(self.view(), self.faction, u, u.hp, terrain, 0);
                let (bonus, against) = crate::tactics::fight_bonuses(e.kind, u.kind, false);
                legatum_core::combat::damage(attack + bonus, defense + against, 100)
            })
            .max()
            .unwrap_or(1);
        i64::from(u.hp) * 1000 / i64::from(worst.max(1))
    }

    /// Reserve every threatened centre before any city recruits optional guards.
    fn stage_supported_defence(&mut self, staging: &[(&CityView, Vec<&UnitView>)]) {
        if staging.is_empty() {
            return;
        }
        // Keep field orders that will fill a threatened centre this turn.
        // Reserve them together before ranking replacements for any city.
        let mut claimed = BTreeSet::new();
        let mut covered = BTreeSet::new();
        for (city, _) in staging {
            if self
                .ctx
                .own_units
                .iter()
                .any(|u| u.military && u.pos == city.pos)
            {
                continue;
            }
            for u in &self.ctx.own_units {
                if u.military
                    && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                    && self.orders.iter().any(|o| {
                        matches!(o,
                        Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                            if *unit == u.id && *to == city.pos)
                    })
                    && self.planned_arrival(u) == Some(city.pos)
                {
                    claimed.insert(u.id);
                    covered.insert(city.id);
                }
            }
        }
        for (city, attackers) in staging {
            if !covered.contains(&city.id) {
                self.stage_garrison(city, attackers, &mut claimed);
            }
        }
        // Optional ring duty must not pull a unit off a march to another
        // city, including support sent to a garrison under actual attack.
        for order in &self.orders {
            if let Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } = order
                && self.ctx.own_cities.iter().any(|c| c.pos == *to)
            {
                claimed.insert(*unit);
            }
        }
        let nearby: Vec<_> = staging.iter().map(|(city, _)| city.pos).collect();
        for (city, attackers) in staging {
            self.stage_city_ring(city, attackers, &mut claimed, &nearby);
        }
    }

    fn stage_garrison(
        &mut self,
        city: &CityView,
        attackers: &[&UnitView],
        claimed: &mut BTreeSet<UnitId>,
    ) {
        let terrain = self
            .view()
            .tile(city.pos)
            .and_then(|t| t.terrain)
            .unwrap_or(legatum_core::Terrain::Plains);
        let garrison = self
            .ctx
            .own_units
            .iter()
            .copied()
            .find(|u| u.military && u.pos == city.pos);

        if let Some(u) = garrison
            && self.orders.iter().any(|o| {
                legatum_core::rules::units::order_unit(o) == Some(u.id)
                    && matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
            })
        {
            let order = (u.ranged > 0)
                .then(|| self.best_shot_automatic(u, &BTreeMap::new()))
                .flatten()
                .map(|target| Order::RangedAttack { unit: u.id, target })
                .unwrap_or(Order::SkipUnit { unit: u.id });
            self.replace_supported_order(u.id, order);
        }
        if garrison.is_none() {
            let candidate = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    u.military
                        && !claimed.contains(&u.id)
                        && !self.allocation.protected_units.contains(&u.id)
                        && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                })
                // A stand staged against a neighbour's visible
                // units does not recall the veteran founding a city this turn (or walking
                // to its site); the site's own danger gates already priced them.
                .filter(|u| Some(u.id) != self.roman_founder)
                .filter(|u| !self.rome_founders_now.contains(&u.id))
                .filter(|u| self.support_path_this_turn(u, city.pos).is_some())
                .max_by_key(|u| {
                    (
                        u.ranged == 0,
                        self.defender_soak(u, attackers, terrain),
                        std::cmp::Reverse(u.id),
                    )
                });
            if let Some(u) = candidate {
                self.replace_supported_order(
                    u.id,
                    Order::MoveUnit {
                        unit: u.id,
                        to: city.pos,
                    },
                );
                claimed.insert(u.id);
            }
        }
    }

    fn stage_city_ring(
        &mut self,
        city: &CityView,
        attackers: &[&UnitView],
        claimed: &mut BTreeSet<UnitId>,
        nearby: &[legatum_core::Hex],
    ) {
        let terrain = self
            .view()
            .tile(city.pos)
            .and_then(|t| t.terrain)
            .unwrap_or(legatum_core::Terrain::Plains);
        // Gene `rome_opening_finish`: against a neighbour still at peace the garrison stays,
        // and the opening march is not recalled.
        if self.rome_finish()
            && self.rome_opening_active()
            && attackers
                .iter()
                .all(|e| !self.view().at_war(self.view().me, e.owner))
        {
            return;
        }
        // The city is reserved for its garrison. Respect rest's two purchase
        // spaces and moves already issued, including staging at earlier cities.
        // Count guards already staying here. An outward move may be an
        // escort, a campaign or a retreat. Never cancel it to hold this post.
        let guards = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                u.military
                    && u.ranged == 0
                    && u.kind != UnitKind::Scout
                    && u.pos.distance(city.pos) == 1
                    && !claimed.contains(&u.id)
                    && !self.orders.iter().any(|o| {
                        matches!(o,
                            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                                if *unit == u.id && to.distance(city.pos) != 1)
                    })
            })
            .take(2)
            .map(|u| u.id)
            .collect::<Vec<_>>();
        let filled = guards.len();
        claimed.extend(guards);
        for _ in filled..2 {
            let reserved = |h, except| {
                self.orders.iter().any(|o| {
                    matches!(o,
                        Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                            if Some(*unit) != except && *to == h)
                })
            };
            let room = self
                .free_spawn_tiles(city.pos)
                .filter(|h| *h != city.pos && !reserved(*h, None))
                .count();
            if room <= 2 {
                break;
            }
            let choice = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    u.military
                        && u.ranged == 0
                        && u.kind != UnitKind::Scout
                        && !self.allocation.protected_units.contains(&u.id)
                })
                .filter(|u| !claimed.contains(&u.id) && !self.mustering.contains(&u.id))
                .filter(|u| {
                    !self
                        .campaigns
                        .settler_escorts
                        .values()
                        .any(|id| *id == u.id)
                })
                // Reserve every threatened ring before the first city recruits.
                .filter(|u| nearby.iter().all(|pos| u.pos.distance(*pos) > 1))
                .filter(|u| Some(u.id) != self.roman_founder)
                .filter(|u| !self.rome_founders_now.contains(&u.id))
                .filter(|u| !self.ctx.own_cities.iter().any(|c| c.pos == u.pos))
                .filter(|u| u.pos.distance(city.pos) <= 5)
                .filter_map(|u| {
                    let dest = u
                        .pos
                        .within_iter(u.max_moves.max(1))
                        .filter(|h| h.distance(city.pos) < u.pos.distance(city.pos))
                        .filter(|h| h.distance(city.pos) >= 1)
                        .filter(|h| !reserved(*h, Some(u.id)))
                        .filter(|h| {
                            self.view()
                                .index(*h)
                                .is_some_and(|i| !self.ctx.occupied[i] && !self.ctx.hostile_at[i])
                        })
                        .filter(|h| self.support_path_this_turn(u, *h).is_some())
                        .min_by_key(|h| (h.distance(city.pos), self.exposure_at(*h), *h))?;
                    Some((u, dest))
                })
                .max_by_key(|(u, h)| {
                    (
                        u.pos.distance(city.pos) - h.distance(city.pos),
                        self.defender_soak(u, attackers, terrain),
                        std::cmp::Reverse(u.id),
                    )
                });
            let Some((u, dest)) = choice else { break };
            claimed.insert(u.id);
            self.replace_supported_order(
                u.id,
                Order::MoveUnit {
                    unit: u.id,
                    to: dest,
                },
            );
        }
    }

    /// Forecast the visible melee assault from our fogged view, with the opponent temporarily
    /// selected as the forecasting side. This changes no information in the view: the only
    /// units present are still the ones Normal can see. A distant reserve is placed at its last
    /// step before the city so the engine's adjacent-support forecast can price its arrival.
    pub(crate) fn supported_forecast(
        &self,
        city: &CityView,
        attackers: &[&UnitView],
        supporters: &[UnitId],
        swap: Option<(UnitId, UnitId)>,
    ) -> Option<legatum_core::CityAssaultForecast> {
        let first = *attackers.first()?;
        let mut view = self.view().clone();
        view.me = first.owner;
        view.team = view.team_of(first.owner);
        if let Some((old, new)) = swap {
            let from = view.units.iter().find(|u| u.id == new)?.pos;
            view.units.iter_mut().find(|u| u.id == old)?.pos = from;
            view.units.iter_mut().find(|u| u.id == new)?.pos = city.pos;
        }
        for id in supporters {
            let unit = self.ctx.own_units.iter().copied().find(|u| u.id == *id)?;
            if unit.pos.distance(city.pos) > 1 {
                let path = self.support_path_this_turn(unit, city.pos)?;
                let approach = *path.get(path.len().checked_sub(2)?)?;
                view.units.iter_mut().find(|u| u.id == *id)?.pos = approach;
            }
        }
        let alongside: Vec<_> = attackers
            .iter()
            .skip(1)
            .filter(|e| e.owner == first.owner)
            .map(|e| AlongsideAttack {
                unit: e.id,
                mode: AttackMode::Melee,
            })
            .collect();
        legatum_core::forecast::forecast_city_assault_supported(
            &view,
            first.id,
            city.pos,
            AttackMode::Melee,
            &alongside,
            supporters,
        )
    }

    pub(crate) fn supported_score(f: &legatum_core::CityAssaultForecast) -> i64 {
        i64::from(100 - f.capture_chance) * 100
            + i64::from(f.city_hp_after) * 2
            + i64::from(f.garrison.as_ref().map_or(0, |g| g.hp_after))
            + f.supporters
                .iter()
                .map(|s| i64::from(s.hp_after))
                .sum::<i64>()
            + i64::from(f.reply) * 3
    }

    /// A threatened city's current occupant stays unless a stronger adjacent defender can
    /// exchange places. Add up to two supporters only when the engine's shared-damage and pooled
    /// reply forecast gains more than the unit loses by leaving its field position.
    pub(crate) fn supported_defence_orders(&mut self) {
        if !self.normal_defense() || self.decisions.supported_defence == 0 {
            return;
        }
        let mut staging = Vec::new();
        for city in self.ctx.own_cities.clone() {
            let imminent: Vec<_> = self
                .view()
                .units
                .iter()
                .filter(|e| {
                    e.military
                        && e.ranged == 0
                        && !e.owner.is_barbarian()
                        && !self.view().same_team(self.view().me, e.owner)
                        && (self.view().at_war(self.view().me, e.owner)
                            || self.view().diplomacy.actions.iter().any(|a| {
                                a.order
                                    == Order::DeclareWar {
                                        against: self.view().team_of(e.owner),
                                        breach: false,
                                    }
                                    && a.blocked_reason.is_none()
                            }))
                        && declaration_arrival_turns(self.view(), e, city.pos, 2).is_some()
                })
                .collect();
            if imminent.is_empty() {
                continue;
            }
            let mut attackers: Vec<_> = self
                .ctx
                .threat_units
                .iter()
                .copied()
                .filter(|e| {
                    e.military
                        && e.ranged == 0
                        && self.view().at_war(self.view().me, e.owner)
                        && self.threat_reaches_this_turn(e, city.pos)
                })
                .collect();
            if attackers.is_empty() {
                if imminent
                    .iter()
                    .all(|e| !self.view().at_war(self.view().me, e.owner))
                    && self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|u| u.military && u.ranged == 0 && u.kind != UnitKind::Scout)
                        .take(2)
                        .count()
                        >= 2
                    // A lone Scout near the last city cannot recall a routed operation.
                    && !(matches!(
                        self.routed_plan().map(|p| &p.kind),
                        Some(
                            crate::plan::PlanKind::Campaign { .. }
                                | crate::plan::PlanKind::Contain { .. }
                        )
                    ) && (self.ctx.own_cities.len() > 1
                        || imminent.iter().all(|e| e.kind == UnitKind::Scout)))
                {
                    staging.push((city, imminent));
                }
                continue;
            }
            if attackers.len() < 3 {
                continue;
            }
            // Campaign and Contain already assigned these field troops; an immediate
            // last-city stand still outranks the operation.
            if self.ctx.own_cities.len() > 1
                && matches!(
                    self.routed_plan().map(|p| &p.kind),
                    Some(
                        crate::plan::PlanKind::Campaign { .. }
                            | crate::plan::PlanKind::Contain { .. }
                    )
                )
            {
                continue;
            }
            // A single opposing empire is the forecast's attacking side. The strongest visible
            // army gets the city's defence priority when several wars reach it at once.
            let owner = attackers
                .iter()
                .map(|e| e.owner)
                .max_by_key(|owner| {
                    (
                        attackers
                            .iter()
                            .filter(|e| e.owner == *owner)
                            .map(|e| {
                                crate::strength::attack_total(
                                    self.view(),
                                    self.view().faction_of(e.owner),
                                    e,
                                    e.hp,
                                )
                            })
                            .sum::<i32>(),
                        std::cmp::Reverse(*owner),
                    )
                })
                .unwrap();
            attackers.retain(|e| e.owner == owner);
            if attackers.len() < 3 {
                continue;
            }
            attackers.sort_by_key(|e| e.id);
            let Some(mut forecast) = self.supported_forecast(city, &attackers, &[], None) else {
                continue;
            };
            let mut garrison = self
                .ctx
                .own_units
                .iter()
                .copied()
                .find(|u| u.military && u.pos == city.pos);
            if garrison.is_some_and(|u| u.ranged > 0) {
                continue;
            }
            if let Some(g) = garrison {
                let leaves = self.orders.iter().any(|o| {
                    legatum_core::rules::units::order_unit(o) == Some(g.id)
                        && matches!(o, Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
                });
                if leaves {
                    let order = if g.ranged > 0 {
                        self.best_shot_automatic(g, &BTreeMap::new())
                            .map(|target| Order::RangedAttack { unit: g.id, target })
                    } else {
                        None
                    }
                    .unwrap_or(Order::SkipUnit { unit: g.id });
                    self.replace_supported_order(g.id, order);
                }
            }
            if garrison.is_none() {
                let melee_reaches = self.ctx.own_units.iter().any(|u| {
                    u.military
                        && u.ranged == 0
                        && self.support_path_this_turn(u, city.pos).is_some()
                });
                if !melee_reaches
                    && let Some(archer) = self
                        .ctx
                        .own_units
                        .iter()
                        .copied()
                        .filter(|u| {
                            u.military
                                && u.ranged > 0
                                && !self.allocation.protected_units.contains(&u.id)
                        })
                        .filter(|u| self.support_path_this_turn(u, city.pos).is_some())
                        .min_by_key(|u| (u.pos.distance(city.pos), u.id))
                {
                    self.replace_supported_order(
                        archer.id,
                        Order::MoveUnit {
                            unit: archer.id,
                            to: city.pos,
                        },
                    );
                }
            }
            let mut swap = None;
            // Backfill ranking uses the same HP / worst average hit as battle::soak. A better
            // defender arriving beside a mounted garrison can take its place before the strike.
            if let Some(old) = garrison {
                let terrain = self
                    .view()
                    .tile(city.pos)
                    .and_then(|t| t.terrain)
                    .unwrap_or(legatum_core::Terrain::Plains);
                let better = self
                    .ctx
                    .own_units
                    .iter()
                    .copied()
                    .filter(|u| {
                        u.military
                            && u.ranged == 0
                            && u.pos.distance(city.pos) == 1
                            && !self.allocation.protected_units.contains(&u.id)
                    })
                    .filter(|u| !self.ctx.own_cities.iter().any(|c| c.pos == u.pos))
                    .filter(|u| self.support_path_this_turn(u, city.pos).is_some())
                    .filter(|u| {
                        self.defender_soak(u, &attackers, terrain)
                            > self.defender_soak(old, &attackers, terrain)
                    })
                    .max_by_key(|u| {
                        (
                            self.defender_soak(u, &attackers, terrain),
                            std::cmp::Reverse(u.id),
                        )
                    });
                if let Some(new) = better {
                    self.replace_supported_order(
                        old.id,
                        Order::MoveUnit {
                            unit: old.id,
                            to: new.pos,
                        },
                    );
                    self.replace_supported_order(
                        new.id,
                        Order::MoveUnit {
                            unit: new.id,
                            to: city.pos,
                        },
                    );
                    garrison = Some(new);
                    swap = Some((old.id, new.id));
                }
            }
            if swap.is_some() {
                let Some(next) = self.supported_forecast(city, &attackers, &[], swap) else {
                    continue;
                };
                forecast = next;
            }
            let mut supporters = Vec::new();
            for _ in 0..2 {
                let chosen = self
                    .ctx
                    .own_units
                    .iter()
                    .copied()
                    .filter(|u| {
                        u.military
                            && u.ranged == 0
                            && u.pos != city.pos
                            && !self.allocation.protected_units.contains(&u.id)
                    })
                    .filter(|u| {
                        !supporters.contains(&u.id) && garrison.is_none_or(|g| g.id != u.id)
                    })
                    .filter(|u| !self.ctx.own_cities.iter().any(|c| c.pos == u.pos))
                    .filter(|u| {
                        u.pos.distance(city.pos)
                            <= attackers
                                .iter()
                                .map(|e| e.pos.distance(city.pos))
                                .min()
                                .unwrap_or(1)
                    })
                    .filter(|u| self.support_path_this_turn(u, city.pos).is_some())
                    .filter_map(|u| {
                        let mut proposed = supporters.clone();
                        proposed.push(u.id);
                        let next = self.supported_forecast(city, &attackers, &proposed, swap)?;
                        let outside = i64::from(self.incoming_at(u, u.pos, u.hp, None));
                        let forgone = self
                            .orders
                            .iter()
                            .find_map(|o| {
                                if legatum_core::rules::units::order_unit(o) != Some(u.id) {
                                    return None;
                                }
                                let to = match o {
                                    Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => {
                                        *to
                                    }
                                    _ => return None,
                                };
                                self.view()
                                    .units
                                    .iter()
                                    .any(|e| e.pos == to && self.view().at_war(u.owner, e.owner))
                                    .then(|| {
                                        legatum_core::forecast_attack_mode_quiet(
                                            self.view(),
                                            u.id,
                                            to,
                                            AttackMode::Melee,
                                        )
                                    })
                                    .flatten()
                                    .map(|f| i64::from(f.expected_damage_to_defender) * 2)
                            })
                            .unwrap_or(0);
                        let gain = Self::supported_score(&next)
                            - Self::supported_score(&forecast)
                            - i64::from(u.hp)
                            + outside
                            - forgone;
                        (gain > 0).then_some((u, gain, next))
                    })
                    .max_by_key(|(u, gain, _)| (*gain, std::cmp::Reverse(u.id)));
                let Some((unit, _, next)) = chosen else { break };
                supporters.push(unit.id);
                self.replace_supported_order(
                    unit.id,
                    Order::MoveUnit {
                        unit: unit.id,
                        to: city.pos,
                    },
                );
                forecast = next;
            }
        }
        self.stage_supported_defence(&staging);
    }

    /// The melee support pass misses a lone Archer. Give a doomed garrison
    /// one reachable replacement, keeping other city guards and commitments in place.
    pub(crate) fn protect_occupations(&mut self) {
        if !self.normal_defense() {
            return;
        }
        let v = self.view();
        let mut assigned = BTreeSet::new();
        for &city in &self.ctx.own_cities.clone() {
            let Some(guard) = self
                .ctx
                .own_units
                .iter()
                .copied()
                .find(|u| u.pos == city.pos && u.occupation_lock.is_some())
            else {
                continue;
            };
            if !legatum_core::forecast::visible_volley_kills(v, city, guard) {
                continue;
            }
            let relief = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    u.military
                        && u.occupation_lock.is_none()
                        && !assigned.contains(&u.id)
                        && !self.allocation.protected_units.contains(&u.id)
                        && !self.ctx.own_cities.iter().any(|c| c.pos == u.pos)
                        && self.support_path_this_turn(u, city.pos).is_some()
                        && self.orders.iter().all(|o| {
                            legatum_core::rules::units::order_unit(o) != Some(u.id)
                                || matches!(
                                    o,
                                    Order::MoveUnit { .. }
                                        | Order::MoveUnitPath { .. }
                                        | Order::SkipUnit { .. }
                                        | Order::SleepUnit { .. }
                                )
                        })
                })
                .min_by_key(|u| (u.pos.distance(city.pos), std::cmp::Reverse(u.hp), u.id));
            if let Some(u) = relief {
                assigned.insert(u.id);
                self.replace_supported_order(
                    u.id,
                    Order::MoveUnit {
                        unit: u.id,
                        to: city.pos,
                    },
                );
            }
        }

        // Check the final assault, including our queued fire. Waiting is pointless
        // if another unit can relieve the new guard or the capture ends the war.
        let mut wait = Vec::new();
        for (i, order) in self.orders.iter().enumerate() {
            let (Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }) = order
            else {
                continue;
            };
            let Some(city) = self
                .ctx
                .enemy_cities
                .iter()
                .copied()
                .find(|c| c.visible && c.pos == *to && c.occupation_lock.is_some())
            else {
                continue;
            };
            let Some(u) = self.ctx.own_units.iter().copied().find(|u| u.id == *unit) else {
                continue;
            };
            if !legatum_core::data::attacks_in_melee(u.kind)
                || self.planned_arrival(u) != Some(*to)
                || self.ctx.own_units.iter().any(|other| {
                    other.id != u.id
                        && other.military
                        && other.occupation_lock.is_none()
                        && !self.ctx.own_cities.iter().any(|c| c.pos == other.pos)
                        && self.support_path_this_turn(other, *to).is_some()
                })
            {
                continue;
            }
            let shots: Vec<_> = self
                .orders
                .iter()
                .filter_map(|o| match o {
                    Order::RangedAttack { unit, target }
                    | Order::AirStrike {
                        plane: unit,
                        target,
                    } if target == to => Some(AlongsideAttack {
                        unit: *unit,
                        mode: AttackMode::Ranged,
                    }),
                    _ => None,
                })
                .collect();
            if legatum_core::forecast_city_assault(v, u.id, city.pos, AttackMode::Melee, &shots)
                .is_some_and(|a| a.garrison_at_risk)
            {
                wait.push((i, u.id));
            }
        }
        for (i, unit) in wait {
            self.orders[i] = Order::SkipUnit { unit };
        }
    }

    pub(crate) fn replace_supported_order(&mut self, unit: legatum_core::UnitId, order: Order) {
        if self.allocation.protected_units.contains(&unit) {
            return;
        }
        if let Some(old) = self
            .orders
            .iter_mut()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(unit))
        {
            *old = order;
        } else {
            self.unit_order(unit, order);
        }
    }

    pub(crate) fn normal_defense(&self) -> bool {
        self.difficulty == AiDifficulty::Normal
    }

    pub(crate) fn prepare_normal_defense(&mut self) {
        if !self.normal_defense() {
            return;
        }
        let v = self.view();
        let front_ready = self
            .runaway_read()
            .is_some_and(|leader| self.busy_leader_front(leader.team));
        let rivals: Vec<_> = v
            .units
            .iter()
            .filter(|u| {
                u.military
                    && !v.same_team(v.me, u.owner)
                    && (v.at_war(v.me, u.owner)
                        || v.diplomacy.actions.iter().any(|a| {
                            a.order
                                == (Order::DeclareWar {
                                    against: v.team_of(u.owner),
                                    breach: false,
                                })
                                && a.blocked_reason.is_none()
                        }))
            })
            .collect();
        let mut entries: BTreeMap<
            (legatum_core::PlayerId, legatum_core::UnitKind),
            legatum_core::view::EntryTable,
        > = BTreeMap::new();
        // A rival's reach depends on its own entry rule and the map; a prospective planner
        // (our relation with one other team changed) shares the main planner's.
        let shared = self.shared_routes.unwrap_or(&self.declaration_routes);
        let routes: BTreeMap<_, _> = rivals
            .iter()
            .filter(|u| !v.at_war(v.me, u.owner))
            .map(|u| {
                if let Some(r) = shared.borrow().get(&u.id) {
                    return (u.id, r.clone());
                }
                let entry = *entries
                    .entry((u.owner, u.kind))
                    .or_insert_with(|| v.entry_table(u.owner, u.kind));
                let r = std::rc::Rc::new(declaration_reach(v, u, &entry));
                shared.borrow_mut().insert(u.id, r.clone());
                (u.id, r)
            })
            .collect();
        let reachable = |u: &UnitView, h| {
            routes.get(&u.id).map_or_else(
                || self.ctx.enemy_reachable(u, h),
                |r| v.index(h).is_some_and(|i| r[i]),
            )
        };
        let mut danger = self.ctx.settler_danger.clone();
        let mut threats = self.ctx.threat.clone();
        // A peaceful border is not a license to walk an unguarded settler through
        // another army. This is avoidance, never permission to attack a neutral unit.
        for u in &rivals {
            // The old policy ignored peaceful Scouts; the new prior includes them only
            // when a declaration is plausible enough to warrant an escort.
            if !v.at_war(v.me, u.owner)
                // Gene `snipe_read`: a known sniper's Scout takes a Settler like any troop.
                && !self.recent_surprise_war(u.owner)
                && u.kind == UnitKind::Scout
            {
                continue;
            }
            for h in u.pos.within_iter(u.max_moves.max(u.range)) {
                if let Some(i) = v.index(h)
                    && (u.ranged > 0 && u.pos.distance(h) <= u.range || reachable(u, h))
                {
                    danger[i] = true;
                }
            }
        }
        // An army threatens the city it stands nearest to (and any within the slack of it), so
        // a stack between two cities doesn't split their defenders.
        let slack = self.decisions.threat_aim_slack;
        let aimed = |u: &UnitView, c: legatum_core::Hex| {
            let nearest = self
                .ctx
                .own_cities
                .iter()
                .map(|o| u.pos.distance(o.pos))
                .min()
                .unwrap_or(0);
            u.pos.distance(c) <= nearest + slack
        };
        for (i, c) in self.ctx.own_cities.iter().enumerate() {
            threats[i] = self
                .ctx
                .enemy_units
                .iter()
                .filter(|u| {
                    u.military
                        && u.kind != UnitKind::Scout
                        && u.pos.distance(c.pos) <= crate::analysis::THREAT_RADIUS
                        && !(u.owner.is_barbarian() && self.view().barbarians_spare_me())
                        && (u.owner.is_barbarian() || aimed(u, c.pos))
                })
                .map(|u| threat_power(v, u))
                .sum();
        }
        for (i, c) in self.ctx.own_cities.iter().enumerate() {
            let approaching: Vec<_> = rivals
                .iter()
                .filter(|u| {
                    aimed(u, c.pos)
                        && !u.owner.is_barbarian()
                        && u.kind != UnitKind::Scout
                        && v.at_war(v.me, u.owner)
                        && u.pos.distance(c.pos) <= 5
                        && reachable(u, c.pos)
                })
                .collect();
            let pressure: i32 = approaching.iter().map(|u| threat_power(v, u)).sum();
            threats[i] = threats[i].max(pressure + self.ctx.barbarian_threat[i]).max(
                if front_ready && self.local_defense(c) > 0 {
                    0
                } else {
                    self.neighbour_fall_power(c) / 2
                },
            );
        }
        if self.decisions.relieve_radius > 0 {
            self.relief = self
                .ctx
                .own_cities
                .iter()
                .enumerate()
                .filter(|(i, _)| threats[*i] > self.ctx.barbarian_threat[*i])
                .map(|(_, c)| c.pos)
                .collect();
        }
        self.ctx.settler_danger = danger;
        let first = std::mem::replace(&mut self.ctx.threat, threats);
        self.first_threat.get_or_insert(first);
    }

    /// Do not send the city's only healthy melee guard chasing a shooter while a
    /// second attacker can take the vacated city. Other units still counterattack.
    pub(crate) fn reserve_front_guards(&mut self, army: &[&UnitView]) {
        if !self.normal_defense() {
            return;
        }
        for c in self.ctx.own_cities.clone() {
            let network_city = self.faction == legatum_core::Faction::India
                && self.decisions.india_network_guard > 0
                && self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|other| other.id != c.id && other.pos.distance(c.pos) <= 5);
            let attackers = self
                .ctx
                .enemy_units
                .iter()
                .filter(|u| {
                    u.military
                        && !u.owner.is_barbarian()
                        && u.kind != UnitKind::Scout
                        && u.pos.distance(c.pos) <= 4
                })
                .count();
            if attackers < if network_city { 1 } else { 2 } {
                continue;
            }
            if !self.ctx.enemy_units.iter().any(|u| {
                u.military
                    && crate::composition::charges(u.kind)
                    && !u.owner.is_barbarian()
                    && u.kind != UnitKind::Scout
                    && self.arrives(u, c.pos)
            }) {
                continue;
            }
            if let Some(u) = self.free(army).into_iter().find(|u| {
                u.pos == c.pos
                    && crate::composition::charges(u.kind)
                    && self.can_defend_at(u, c.pos)
            }) {
                self.hold_or_upgrade(u);
            }
        }
    }

    /// Where a unit's move order this turn leaves it, after its whole movement budget.
    fn planned_arrival(&self, s: &UnitView) -> Option<legatum_core::Hex> {
        let path = self.orders.iter().find_map(|o| match o {
            Order::MoveUnitPath { unit, path, .. } if *unit == s.id => Some(path.clone()),
            Order::MoveUnit { unit, to } if *unit == s.id => {
                self.view()
                    .movement_path(self.view().me, s.kind, s.pos, *to)
            }
            _ => None,
        })?;
        Some(self.path_stop(s, &path))
    }

    fn path_stop(&self, u: &UnitView, path: &[legatum_core::Hex]) -> legatum_core::Hex {
        let mut arrival = u.pos;
        let mut moves = self.view().next_turn_moves(u, arrival);
        for &h in path {
            let Some(cost) = self.view().unit_step_cost_from(u, arrival, h) else {
                break;
            };
            if !can_step(moves, u.max_moves, cost) {
                break;
            }
            arrival = h;
            moves = (moves - cost).max(0);
        }
        arrival
    }

    // Price the escort's route with the same turn-start bonuses and crossings as the Settler's.
    fn escort_reaches(&self, u: &UnitView, to: legatum_core::Hex) -> bool {
        let v = self.view();
        let budget = v.next_turn_moves(u, u.pos);
        if u.pos.distance(to) > budget {
            return false;
        }
        let Some(path) = v.movement_path(u.owner, u.kind, u.pos, to) else {
            return false;
        };
        let open = |i: usize| {
            !self.ctx.friendly_military_at[i]
                && !self.mil_dest.contains_index(i)
                && (self.ctx.hex_at(i) == to || !self.ctx.hostile_at[i])
        };
        if path.iter().all(|&h| v.index(h).is_some_and(open)) {
            return self.path_stop(u, &path) == to;
        }
        // These orders reserve the troop's tile against landings, but leave
        // the troop in place so the escort can cross it.
        let held = |h| {
            self.ctx.own_units.iter().any(|friend| {
                friend.pos == h
                    && friend.military
                    && self.orders.iter().any(|o| {
                        matches!(o,
                            Order::SkipUnit { unit }
                            | Order::UpgradeUnit { unit }
                            | Order::RangedAttack { unit, .. }
                            | Order::UpgradeSiege { unit }
                            if *unit == friend.id
                        )
                    })
            })
        };
        // A friend can be crossed, never used as the landing. The engine charges the
        // whole crossing at once, without the full-moves exception for a single step.
        if path.iter().all(|&h| {
            v.index(h).is_some_and(|i| {
                (!self.mil_dest.contains_index(i) || self.ctx.friendly_military_at[i] && held(h))
                    && !self.ctx.hostile_at[i]
                    && !self.ctx.neutral_at[i]
                    && (h != to || !self.ctx.friendly_military_at[i])
            })
        }) {
            let mut known = true;
            let turns = legatum_core::path::path_turns_by_step(
                &path,
                |a, b| {
                    v.unit_step_cost_from(u, a, b).unwrap_or_else(|| {
                        known = false;
                        0
                    })
                },
                (u.pos, budget, u.max_moves),
                |_| false, // Only this turn's budget matters.
                |h| v.index(h).is_some_and(|i| self.ctx.friendly_military_at[i]),
            );
            if known && turns == 1 {
                return true;
            }
        }
        // A blocked or unaffordable crossing can leave another route open.
        legatum_core::path::find_path_by_index_within(
            self.movement_map(),
            u.pos,
            to,
            budget,
            |a, b| {
                self.ctx.move_cost_at(b)?;
                if !open(b) {
                    return None;
                }
                v.unit_step_cost_from(u, self.ctx.hex_at(a), self.ctx.hex_at(b))
            },
        )
        .is_some_and(|path| self.path_stop(u, &path) == to)
    }

    /// Whether a rival that could attack a Settler could actually enter this tile during the
    /// current movement phase. `snipe_exposed` adds a step to warn about next-turn danger.
    pub(crate) fn settler_capturable_this_turn(&self, tile: legatum_core::Hex) -> bool {
        self.settler_captors(tile).next().is_some()
    }

    fn settler_captors(&self, tile: legatum_core::Hex) -> impl Iterator<Item = &UnitView> {
        let v = self.view();
        v.units.iter().filter(move |u| {
            u.military
                && !v.same_team(v.me, u.owner)
                && (u.owner.is_barbarian() && !v.barbarians_spare_me()
                    || !u.owner.is_barbarian()
                        && (v.at_war(v.me, u.owner)
                            || crate::opportunity::legal_declaration(v, v.team_of(u.owner))))
                && u.pos.distance(tile) <= u.max_moves
                && self.ctx.enemy_reachable(u, tile)
        })
    }

    /// Keep a local escort beside its civilian through the next movement phase.
    /// A distant founding destination is not the settler's actual position this turn.
    pub(crate) fn guard_exposed_settlers(&mut self, army: &[&UnitView]) {
        if self.normal_defense() {
            self.guard_exposed_settlers_duel(army);
        }
    }

    /// The existing two-player policy is the paired proxy7 control. Keep its
    /// escort timing while the broader safety policy is measured in multiplayer.
    /// Gene `settler_escort`: a garrison may leave a city to escort a threatened Settler
    /// when the city itself has nothing to fear this turn. The Settler is a city in waiting,
    /// worth more than an empty town that no enemy can reach (a city is taken only at 0 HP,
    /// never by a Scout walking in). No threat on the city (`ctx.threat`, visible military
    /// aimed at it) and no enemy at war in sight within the threat radius.
    fn garrison_can_escort(&self, city: usize) -> bool {
        self.decisions.settler_escort > 0 && self.quiet_city(city)
    }

    /// No visible military aimed at the city (`ctx.threat`) and no enemy at war in sight
    /// within the threat radius: its garrison may step out for a turn or two.
    pub(crate) fn quiet_city(&self, city: usize) -> bool {
        let v = self.view();
        self.ctx.threat[city] == 0
            && !self.ctx.enemy_units.iter().any(|e| {
                e.military
                    && (e.owner.is_barbarian() && !v.barbarians_spare_me()
                        || !e.owner.is_barbarian() && v.at_war(v.me, e.owner))
                    && e.pos.distance(self.ctx.own_cities[city].pos)
                        <= crate::analysis::THREAT_RADIUS
            })
    }

    /// Gene `settler_escort`: the route passes within two hexes of a city of a rival that can
    /// declare a surprise war. A city is where its troops stand, seen or not; the visible-unit
    /// risk alone let the 8.9.24 Mongol escort turn back when the Swiss Spearman stood in fog.
    fn settler_route_near_rival_city(
        &self,
        from: legatum_core::Hex,
        to: legatum_core::Hex,
    ) -> bool {
        if self.decisions.settler_escort < 2 {
            return false;
        }
        let v = self.view();
        let mut route = v
            .movement_path(v.me, UnitKind::Settler, from, to)
            .unwrap_or_default();
        route.push(from);
        v.cities.iter().any(|c| {
            !c.owner.is_barbarian()
                && !v.same_team(v.me, c.owner)
                && !v.allied(v.me, c.owner)
                && !v.at_war(v.me, c.owner)
                && crate::opportunity::legal_declaration(v, v.team_of(c.owner))
                && route.iter().any(|h| h.distance(c.pos) <= 2)
        })
    }

    /// While the capital is pressed (`capital_pressed`: under the capitals victory, rules 37,
    /// a known rival unit in reach of our original capital), its last troop stays home. A lone
    /// defender in it is held back from escorts. An empty capital calls its Settlers within
    /// `CAPITAL_RECALL` hexes home (their escorts walk back with them), and the nearest troop
    /// beside a Settler that gets home this turn goes home with it. Returns the troop held.
    fn hold_capital_guard<'u>(&mut self, army: &[&'u UnitView]) -> Option<&'u UnitView> {
        let city = self.ctx.capital()?;
        let capital = city.pos;
        if !self.capital_pressed(city) {
            return None;
        }
        let troop = |u: &UnitView| u.military && u.kind != UnitKind::Scout;
        let inside: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| troop(u) && u.pos == capital)
            .collect();
        if inside.len() > 1 {
            return None;
        }
        if let Some(&only) = inside.first() {
            return army.iter().copied().find(|u| u.id == only.id);
        }
        let cities: Vec<legatum_core::Hex> = self.ctx.own_cities.iter().map(|c| c.pos).collect();
        // A long trip from the empty capital would be recalled on the very next turn
        // under the same pressure (#1716). Keep short founding trips and moves to safety.
        let capital_settlers: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.kind == UnitKind::Settler
                    && u.pos == capital
                    && !self.unit_protected_by_allocation(u.id)
            })
            .collect();
        for s in capital_settlers {
            if self.planned_arrival(s).is_some_and(|stop| {
                stop.distance(capital) <= CAPITAL_RECALL && !cities.contains(&stop)
            }) && let Some(order) = self.orders.iter_mut().find(|o| {
                matches!(o, Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                    if *unit == s.id && to.distance(capital) > CAPITAL_RECALL && !cities.contains(to))
            }) {
                *order = Order::SkipUnit { unit: s.id };
            }
        }
        let settlers: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                u.kind == UnitKind::Settler
                    && !self.unit_protected_by_allocation(u.id)
                    && !cities.contains(&u.pos)
                    && u.pos.distance(capital) <= CAPITAL_RECALL
                    && !self
                        .orders
                        .iter()
                        .any(|o| matches!(o, Order::FoundCity { unit } if *unit == u.id))
            })
            .collect();
        for s in &settlers {
            let home = Order::MoveUnit {
                unit: s.id,
                to: capital,
            };
            if let Some(existing) = self
                .orders
                .iter_mut()
                .find(|o| legatum_core::rules::units::order_unit(o) == Some(s.id))
            {
                *existing = home;
            } else {
                self.unit_order(s.id, home);
            }
        }
        let guard = self
            .free(army)
            .into_iter()
            .filter(|u| {
                crate::composition::charges(u.kind)
                    && u.hp >= self.decisions.recover_hp
                    && self.reaches_this_turn(u, capital)
                    && settlers
                        .iter()
                        .any(|s| s.pos.distance(u.pos) <= 2 && self.reaches_this_turn(s, capital))
            })
            .min_by_key(|u| (u.pos.distance(capital), u.id))?;
        self.go_to(guard, capital);
        Some(guard)
    }

    /// A threatened Settler whose escort holds the capital stays in, or
    /// goes back to, the nearest city it reaches this turn instead of travelling alone.
    fn keep_settler_home(&mut self, s: &UnitView) -> bool {
        let Some(home) = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| c.pos == s.pos || self.reaches_this_turn(s, c.pos))
            .min_by_key(|c| (c.pos.distance(s.pos), c.id))
            .map(|c| c.pos)
        else {
            return false;
        };
        let order = if home == s.pos {
            Order::SkipUnit { unit: s.id }
        } else {
            Order::MoveUnit {
                unit: s.id,
                to: home,
            }
        };
        if let Some(existing) = self
            .orders
            .iter_mut()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(s.id))
        {
            *existing = order;
            true
        } else {
            self.unit_order(s.id, order)
        }
    }

    /// Gene `snipe_read`: rival troops other than Scouts that could stand on `tile` after
    /// their next move. One escort holds a Settler's tile against one attacker for a turn;
    /// two or more break it (8.9.25 India T16-T17: two Spearmen killed Germany's escort and
    /// took the Settler).
    fn troops_in_reach(&self, tile: legatum_core::Hex) -> usize {
        let v = self.view();
        v.units
            .iter()
            .filter(|u| {
                u.military
                    && u.kind != UnitKind::Scout
                    && !v.same_team(v.me, u.owner)
                    && !v.allied(v.me, u.owner)
                    && if u.owner.is_barbarian() {
                        !v.barbarians_spare_me()
                    } else {
                        v.at_war(v.me, u.owner)
                            || crate::opportunity::legal_declaration(v, v.team_of(u.owner))
                    }
                    && u.pos.distance(tile) <= self.turn_moves(u) + 1
                    && self.ctx.enemy_reachable(u, tile)
            })
            .count()
    }

    /// Gene `escort_buy` (8.9.25 India: Germany bought a Pasture and a Mine with its 140
    /// Gold of ruin and wonder rewards at T2-T4 and sent its first Settler out with its only
    /// Spearman, which then had to choose between the Settler and the capital): while we have
    /// at most one troop, a Settler is out or in production, and a rival army (a troop other
    /// than a Scout of an empire at war, a raiding barbarian or a rival at Peace that can
    /// declare) stands within `SECOND_TROOP_RADIUS` of it or of the city training it, a second
    /// troop is worth the Settler's own quote times the gene's percent (the chance a visible
    /// army takes a Settler nobody guards). `plan_buy` buys a melee troop that is
    /// worth that, before any routine purchase, from the city nearest the Settler; when it is
    /// not yet affordable but will be within `SECOND_TROOP_SAVE_TURNS` turns of income,
    /// routine purchases keep its price back (`Err`, the Gold to leave).
    pub(crate) fn second_troop_buy(
        &self,
    ) -> Option<Result<(legatum_core::CityId, legatum_core::ProductionItem, i32), i32>> {
        if self.decisions.escort_buy == 0 || self.difficulty != AiDifficulty::Normal {
            return None;
        }
        let v = self.view();
        let troops = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout)
            .count();
        if troops >= 2
            || self.orders.iter().any(|o| {
                matches!(o, Order::BuyItem { item, .. } if crate::production::is_military_unit(*item))
            })
        {
            return None;
        }
        let settler = legatum_core::ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let anchors: Vec<legatum_core::Hex> = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.kind == UnitKind::Settler)
            .map(|u| u.pos)
            .chain(
                self.ctx
                    .own_cities
                    .iter()
                    .filter(|c| {
                        c.detail
                            .as_ref()
                            .is_some_and(|d| d.producing == Some(settler))
                    })
                    .map(|c| c.pos),
            )
            .collect();
        let army_near = v.units.iter().any(|u| {
            u.military
                && u.kind != UnitKind::Scout
                && !v.same_team(v.me, u.owner)
                && !v.allied(v.me, u.owner)
                && if u.owner.is_barbarian() {
                    !v.barbarians_spare_me()
                } else {
                    v.at_war(v.me, u.owner)
                        || crate::opportunity::legal_declaration(v, v.team_of(u.owner))
                }
                && anchors.iter().any(|a| {
                    a.distance(u.pos) <= SECOND_TROOP_RADIUS && self.ctx.enemy_reachable(u, *a)
                })
        });
        if !army_near {
            return None;
        }
        let anchor = anchors[0];
        let city = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail.as_ref().is_some_and(|d| d.resistance == 0)
                    && !self
                        .orders
                        .iter()
                        .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == c.id))
            })
            .min_by_key(|c| (c.pos.distance(anchor), c.id))?;
        let d = city.detail.as_ref()?;
        let settler_quote = d
            .options
            .iter()
            .find(|o| o.item == settler)
            .and_then(|o| o.buy_cost.or(Some(2 * o.cost)))
            .unwrap_or(2 * legatum_core::data::unit_stats(UnitKind::Settler).cost);
        let worth = settler_quote * self.decisions.escort_buy / 100;
        let choices: Vec<_> = d
            .options
            .iter()
            .filter_map(|o| {
                let legatum_core::ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if !crate::composition::charges(unit)
                    || unit == UnitKind::Scout
                    || !crate::production::is_military_unit(o.item)
                    || o.buy_block.is_some_and(|b| {
                        !matches!(b, legatum_core::economy::BuyBlock::NotEnoughGold)
                    })
                {
                    return None;
                }
                let cost = o.buy_cost.filter(|c| *c > 0)?;
                Some((o.item, cost, o.buy_block.is_none()))
            })
            .filter(|(_, cost, _)| *cost <= worth)
            .collect();
        let (item, cost, now) = choices.into_iter().max_by_key(|(item, cost, _)| {
            let legatum_core::ProductionItem::Unit { unit } = item else {
                unreachable!()
            };
            (self.military_purchase_score(*unit, *cost, city.pos), -*cost)
        })?;
        if self.military_upgrade_hold(city) {
            return None;
        }
        if let legatum_core::ProductionItem::Unit { unit } = item
            && !self.military_purchase_viable(city, unit, cost)
        {
            return None;
        }
        let keep = self.ordinary_gold_reserve();
        if now && self.gold_left - cost >= keep {
            return Some(Ok((city.id, item, cost)));
        }
        let income = v.economy.gold_per_turn.total;
        let gap = keep + cost - self.gold_left;
        (income > 0 && gap <= income * SECOND_TROOP_SAVE_TURNS).then_some(Err(keep + cost))
    }

    /// A troop that may walk with Settler `s` on plain Normal's escort path.
    fn duel_can_escort(&self, u: &UnitView, s: &UnitView, held_home: Option<&UnitView>) -> bool {
        crate::composition::charges(u.kind)
            && held_home.is_none_or(|g| g.id != u.id)
            && u.hp >= self.decisions.recover_hp
            && self
                .ctx
                .own_cities
                .iter()
                .position(|c| c.pos == u.pos)
                .is_none_or(|i| self.garrison_can_escort(i))
            && self.free_tile_for(u, s.pos)
    }

    /// A Settler held back for an unseen threat (fog, a rival's border) may wait only in one of
    /// our cities or on its escort's tile; on open ground it goes back to the nearest city
    /// instead (8.9.40 Byzantium T16: the Settler waited two tiles from Piraeus for an escort
    /// while his Horseman stood three tiles off in fog). False when it is already in a city.
    fn fog_wait_home(&mut self, s: &UnitView) -> bool {
        if self.ctx.own_cities.iter().any(|c| c.pos == s.pos) {
            return false;
        }
        let Some(home) = self.ctx.nearest_own_city(s.pos).map(|c| c.pos) else {
            return false;
        };
        let order = Order::MoveUnit {
            unit: s.id,
            to: home,
        };
        if let Some(existing) = self
            .orders
            .iter_mut()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(s.id))
        {
            *existing = order;
            true
        } else {
            self.unit_order(s.id, order)
        }
    }

    /// Units beside a Settler on `tile` that can step onto it this turn. That takes a lone
    /// Settler whatever move it was ordered; from further off it usually leaves first.
    /// Barbarian Scouts only wander.
    fn settler_pinners(&self, tile: legatum_core::Hex) -> impl Iterator<Item = &UnitView> {
        self.settler_captors(tile).filter(move |u| {
            u.pos.distance(tile) == 1 && !(u.owner.is_barbarian() && u.kind == UnitKind::Scout)
        })
    }

    /// Beside an enemy at war the Settler holds, and an escort that reaches it steps onto its
    /// tile. One escort holds a tile against one attacker, not two (`troops_in_reach`).
    fn cover_settler(
        &mut self,
        s: &UnitView,
        army: &[&UnitView],
        held_home: Option<&UnitView>,
    ) -> bool {
        let v = self.view();
        let at_war = self
            .settler_pinners(s.pos)
            .any(|u| u.owner.is_barbarian() || v.at_war(v.me, u.owner));
        if !at_war
            || self.troops_in_reach(s.pos) >= 2
            || self.ctx.own_cities.iter().any(|c| c.pos == s.pos)
            || army.iter().any(|u| u.pos == s.pos)
        {
            return false;
        }
        let Some(u) = self
            .free(army)
            .into_iter()
            .filter(|u| self.duel_can_escort(u, s, held_home) && self.escort_reaches(u, s.pos))
            .min_by_key(|u| (u.pos.distance(s.pos), u.id))
        else {
            return false;
        };
        let Some(order) = self
            .orders
            .iter_mut()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(s.id))
        else {
            return false;
        };
        *order = Order::SkipUnit { unit: s.id };
        self.go_to(u, s.pos);
        self.campaigns.settler_escorts.insert(s.id, u.id);
        true
    }

    /// A Settler beside a unit that can take it, with no escort that reaches it this turn,
    /// meets one on a tile both reach this turn, the nearest such tile to its destination.
    fn meet_escort(
        &mut self,
        s: &UnitView,
        destination: Option<legatum_core::Hex>,
        army: &[&UnitView],
        held_home: Option<&UnitView>,
    ) -> bool {
        let Some(destination) = destination else {
            return false;
        };
        let arrival = self.planned_arrival(s).unwrap_or(s.pos);
        if self.ctx.own_cities.iter().any(|c| c.pos == arrival)
            || !self.snipe_exposed(arrival)
            || self.settler_pinners(s.pos).next().is_none()
        {
            return false;
        }
        let escorts: Vec<&UnitView> = self
            .free(army)
            .into_iter()
            .filter(|u| self.duel_can_escort(u, s, held_home))
            .collect();
        let Some((_, _, tile, id)) = s
            .pos
            .within_iter(self.view().next_turn_moves(s, s.pos))
            .filter(|h| *h != s.pos && self.safe_campaign_tile(*h) && !self.enemy_war_tile(*h))
            .filter(|h| {
                self.view()
                    .index(*h)
                    .is_some_and(|i| !self.ctx.neutral_at[i] && !self.ctx.hostile_at[i])
                    && !self
                        .view()
                        .units
                        .iter()
                        .any(|u| u.id != s.id && !u.military && u.pos == *h)
                    && self
                        .view()
                        .movement_path(s.owner, s.kind, s.pos, *h)
                        .is_some_and(|path| self.path_stop(s, &path) == *h)
            })
            .flat_map(|h| escorts.iter().map(move |u| (h, *u)))
            .filter(|(h, u)| self.free_tile_for(u, *h) && self.escort_reaches(u, *h))
            .map(|(h, u)| (h.distance(destination), u.pos.distance(h), h, u.id))
            .min()
        else {
            return false;
        };
        let Some(order) = self
            .orders
            .iter_mut()
            .find(|o| legatum_core::rules::units::order_unit(o) == Some(s.id))
        else {
            return false;
        };
        *order = Order::MoveUnit {
            unit: s.id,
            to: tile,
        };
        let escort = escorts.iter().find(|u| u.id == id).expect("chosen above");
        self.go_to(escort, tile);
        self.campaigns.settler_escorts.insert(s.id, id);
        true
    }

    fn guard_exposed_settlers_duel(&mut self, army: &[&UnitView]) {
        let held_home = self.hold_capital_guard(army);
        // An escort stays with its Settler until the city is founded or the Settler is back in
        // a city (8.9.40 Byzantium T89: the Horseman called to the Settler was released the
        // turn the threat read fell to 0). Pairs whose Settler or escort is gone end here.
        let alive: std::collections::BTreeSet<legatum_core::UnitId> =
            self.ctx.own_units.iter().map(|u| u.id).collect();
        self.campaigns
            .settler_escorts
            .retain(|settler, escort| alive.contains(settler) && alive.contains(escort));
        let settlers: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Settler && !self.unit_protected_by_allocation(u.id))
            .collect();
        for s in settlers {
            let found = self
                .orders
                .iter()
                .any(|o| matches!(o, Order::FoundCity { unit } if *unit == s.id));
            let destination = self.orders.iter().find_map(|o| match o {
                Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                    if *unit == s.id =>
                {
                    Some(*to)
                }
                _ => None,
            });
            if !found && destination.is_none() {
                self.campaigns.settler_escorts.remove(&s.id);
                continue;
            }
            if !found && self.cover_settler(s, army, held_home) {
                continue;
            }
            let fog = self.snipe_fog_risk(s.pos, destination.unwrap_or(s.pos));
            let near_rival_city =
                self.settler_route_near_rival_city(s.pos, destination.unwrap_or(s.pos));
            let threatened = self.settler_trip_risk(s.pos, destination.unwrap_or(s.pos))
                >= self.decisions.settler_risk_escort
                || near_rival_city
                || fog >= self.decisions.settler_risk_escort;
            // The threat comes from what we cannot see (fog, a rival's border): the wait tile
            // cannot be judged safe by the units in sight.
            let fog_driven = near_rival_city || fog >= self.decisions.settler_risk_escort;
            let paired = self
                .campaigns
                .settler_escorts
                .get(&s.id)
                .copied()
                .and_then(|id| self.free(army).into_iter().find(|u| u.id == id))
                .filter(|u| self.duel_can_escort(u, s, held_home));
            // Gene `snipe_read`: a Settler falling back into one of our cities keeps its
            // escort beside it even from a tile a rival could strike (8.9.25 India T15: the
            // German Settler turned home beside an Indian Spearman and its escort stood still).
            let heading_home = self
                .ctx
                .own_cities
                .iter()
                .any(|c| Some(c.pos) == destination);
            let retreat_escort = self.decisions.snipe_read > 0 && heading_home;
            if !threatened && paired.is_none()
                || !self.safe_campaign_tile(s.pos) && !retreat_escort && paired.is_none()
            {
                continue;
            }
            let escort = paired
                .filter(|u| self.reaches_this_turn(u, s.pos))
                .or_else(|| {
                    self.free(army)
                        .into_iter()
                        .filter(|u| {
                            self.duel_can_escort(u, s, held_home)
                                && self.reaches_this_turn(u, s.pos)
                        })
                        .min_by_key(|u| (u.pos.distance(s.pos), u.id))
                });
            // No threat now and the escort is not beside it: the escort walks to the Settler.
            if !threatened && escort.is_none() {
                if let Some(u) = paired {
                    self.go_to(u, s.pos);
                }
                continue;
            }
            // The troop that would walk with it is holding the capital.
            if escort.is_none() && held_home.is_some() && !found && self.keep_settler_home(s) {
                continue;
            }
            // Gene `settler_escort`: no escort reaches it this turn, but one reaches it next
            // turn. The Settler waits where nobody can take it this turn and the escort comes
            // (8.9.24: the Mongol Settler walked on alone from the escort that turned back,
            // two hexes past Thun, and was taken). A turn's wait costs less than the city.
            if escort.is_none()
                && self.decisions.settler_escort >= 2
                && !found
                // A Settler already falling back into one of our cities keeps going.
                && !self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|c| Some(c.pos) == destination)
                && !self.settler_capturable_this_turn(s.pos)
                && let Some(target) = self.view().index(s.pos)
                && let Some(u) = self
                    .free(army)
                    .into_iter()
                    .filter(|u| self.duel_can_escort(u, s, held_home))
                    .map(|u| (self.ctx.distance_field(u.pos, false)[target], u))
                    .filter(|(cost, u)| *cost <= 2 * self.turn_moves(u))
                    .min_by_key(|(cost, u)| (*cost, u.id))
                    .map(|(_, u)| u)
            {
                if fog_driven && self.fog_wait_home(s) {
                    continue;
                }
                if let Some(order) = self.orders.iter_mut().find(|o| {
                    matches!(o, Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. }
                        if *unit == s.id)
                }) {
                    *order = Order::SkipUnit { unit: s.id };
                }
                self.go_to(u, s.pos);
                self.campaigns.settler_escorts.insert(s.id, u.id);
                continue;
            }
            if escort.is_none() && !found && self.meet_escort(s, destination, army, held_home) {
                continue;
            }
            let Some(u) = escort else {
                let unsafe_next = self
                    .planned_arrival(s)
                    .is_some_and(|a| self.snipe_exposed(a));
                if !found
                    && !self.settler_capturable_this_turn(s.pos)
                    && unsafe_next
                    && fog_driven
                    && self.fog_wait_home(s)
                {
                    continue;
                }
                if !found
                    && !self.settler_capturable_this_turn(s.pos)
                    && unsafe_next
                    && let Some(order) = self.orders.iter_mut().find(|o| {
                        matches!(o, Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. }
                            if *unit == s.id)
                    })
                {
                    *order = Order::SkipUnit { unit: s.id };
                    // The wait needs an end: a troop too far for the two-turn rendezvous
                    // above still walks to the Settler, and the escort steps with it next
                    // turn (8.9.37: a Settler one step from its site skipped 11 turns while
                    // its Spearman stood three turns away). Any free troop that can reach it is
                    // called, nearest first, however far (8.9.40 Byzantium T92: the nearest
                    // troop stood seven hexes off, past `escort_search_distance`).
                    if let Some(u) = self
                        .free(army)
                        .into_iter()
                        .filter(|u| {
                            self.duel_can_escort(u, s, held_home)
                                && self.ctx.reachable(u.pos, s.pos)
                        })
                        .min_by_key(|u| (u.pos.distance(s.pos), u.id))
                    {
                        self.go_to(u, s.pos);
                        self.campaigns.settler_escorts.insert(s.id, u.id);
                    }
                }
                continue;
            };
            if found {
                self.go_to(u, s.pos);
                self.campaigns.settler_escorts.remove(&s.id);
                continue;
            }
            self.campaigns.settler_escorts.insert(s.id, u.id);
            // An escort kept from an earlier threat follows the Settler wherever it stops.
            let keeps_pair = !threatened || paired.is_some_and(|p| p.id == u.id);
            let arrival = self.planned_arrival(s).unwrap_or(s.pos);
            // Gene `snipe_read`: one escort cannot hold the arrival against two or more troops
            // in reach of it; the Settler goes back to a city it reaches this turn instead.
            if self.decisions.snipe_read > 0
                && arrival != s.pos
                && self.troops_in_reach(arrival) >= 2
                && !self.ctx.own_cities.iter().any(|c| c.pos == arrival)
                && self.keep_settler_home(s)
            {
                self.go_to(u, s.pos);
                continue;
            }
            let reaches = self.escort_reaches(u, arrival);
            if arrival != s.pos
                && self.free_tile_for(u, arrival)
                && reaches
                && (retreat_escort
                    || keeps_pair
                    || self.safe_campaign_tile(arrival)
                        && self
                            .view()
                            .index(arrival)
                            .is_some_and(|i| !self.ctx.settler_danger[i]))
            {
                self.go_to(u, arrival);
            } else {
                // Gene `snipe_read`: the escort is too far behind to reach where the Settler
                // would stop, and something could take it there (an unseen sniper's unit, or a
                // rival in reach next turn): the Settler waits for its escort this turn rather
                // than walk on alone (a Settler two hexes ahead of its escort is taken before
                // the escort arrives). A tile merely occupied keeps the Settler moving.
                if self.decisions.snipe_read > 0
                    && !heading_home
                    && arrival != s.pos
                    && !reaches
                    && (fog >= self.decisions.settler_risk_escort || self.snipe_exposed(arrival))
                    && !self.ctx.own_cities.iter().any(|c| c.pos == arrival)
                    && (!self.settler_capturable_this_turn(s.pos)
                        || self.settler_pinners(s.pos).next().is_some())
                    && let Some(order) = self.orders.iter_mut().find(|o| {
                        matches!(o, Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. }
                            if *unit == s.id)
                    })
                {
                    *order = Order::SkipUnit { unit: s.id };
                } else if keeps_pair
                    && arrival != s.pos
                    && let Some(order) = self.orders.iter_mut().find(|o| {
                        matches!(o, Order::MoveUnit { unit, .. } | Order::MoveUnitPath { unit, .. }
                            if *unit == s.id)
                    })
                {
                    // The pair moves together or not at all.
                    *order = Order::SkipUnit { unit: s.id };
                }
                self.go_to(u, s.pos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder},
    };
    use legatum_core::{Hex, PlayerView, diplomacy::DiplomaticAction};

    fn planner(v: &PlayerView) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 1);
        p.difficulty = AiDifficulty::Normal;
        p
    }

    #[test]
    fn forecast_matches_resolved_river_and_railway_stops() {
        use legatum_core::{
            Faction, GameSetup, TechId, Terrain,
            game::{new_game, spawn_unit},
            player_view, resolve_turn,
        };
        for railway in [false, true] {
            let mut state = new_game(&GameSetup::standard(1, [Faction::Germany, Faction::India]));
            let start = Hex::new(12, 24);
            let path: Vec<_> = (1..=4).map(|i| Hex::new(start.q + i, start.r)).collect();
            for h in std::iter::once(&start).chain(&path) {
                let i = state.map.index(*h).unwrap();
                state.player_mut(ME).explored.set(i);
                let tile = state.map.get_mut(*h).unwrap();
                tile.terrain = Terrain::Plains;
                tile.river = 0;
                tile.road = 0;
            }
            if railway {
                state.player_mut(ME).techs.insert(TechId::Railways);
                state.map.get_mut(start).unwrap().road = legatum_core::roads::NODE;
            } else {
                let dir = path[0].direction_to(path[1]).unwrap();
                state.map.get_mut(path[0]).unwrap().river = 1 << dir;
                state.map.get_mut(path[1]).unwrap().river = 1 << ((dir + 3) % 6);
            }
            let unit = spawn_unit(&mut state, ME, UnitKind::Settler, start);
            let v = player_view(&state, ME);
            let mut p = planner(&v);
            let to = path[3];
            p.orders.push(Order::MoveUnitPath {
                unit,
                to,
                path,
                stop_on_block: true,
            });
            let expected = p.planned_arrival(v.units.iter().find(|u| u.id == unit).unwrap());
            let (after, _) = resolve_turn(&state, &BTreeMap::from([(ME, p.orders)]));
            let stop = after.units[&unit].pos;
            assert_eq!(stop, if railway { to } else { Hex::new(13, 24) });
            assert_eq!(expected, Some(stop));
        }
    }

    #[test]
    fn forecast_sends_the_escort_to_the_near_bank() {
        use crate::fixture::off;
        let mut v = ViewBuilder::new(12, 10)
            .unit(1, ME, UnitKind::Settler, off(4, 4))
            .unit(2, ME, UnitKind::Spearman, off(3, 4))
            .build();
        let bank = off(5, 4);
        let across = off(6, 4);
        let i = v.index(bank).unwrap();
        v.tiles[i].river = 1 << bank.direction_to(across).unwrap();
        let mut p = planner(&v);
        p.orders.push(Order::MoveUnitPath {
            unit: UnitId(1),
            to: across,
            path: vec![bank, across],
            stop_on_block: true,
        });
        p.campaigns.settler_escorts.insert(UnitId(1), UnitId(2));
        p.guard_exposed_settlers_duel(&[&v.units[1]]);
        for u in &v.units {
            assert_eq!(p.planned_arrival(u), Some(bank));
        }
    }

    fn escort_position() -> (legatum_core::GameState, UnitId, UnitId, Hex, Hex) {
        use legatum_core::{
            Faction, GameSetup, Terrain,
            game::{new_game, spawn_unit},
        };
        let start = Hex::new(12, 24);
        let middle = Hex::new(13, 24);
        let to = Hex::new(14, 24);
        let mut state = new_game(&GameSetup::standard(1, [Faction::Germany, Faction::India]));
        for h in [start, middle, to] {
            let i = state.map.index(h).unwrap();
            state.player_mut(ME).explored.set(i);
            let tile = state.map.get_mut(h).unwrap();
            tile.terrain = Terrain::Plains;
            tile.river = 0;
            tile.road = 0;
        }
        let settler = spawn_unit(&mut state, ME, UnitKind::Settler, start);
        let escort = spawn_unit(&mut state, ME, UnitKind::Spearman, start);
        (state, settler, escort, middle, to)
    }

    #[test]
    fn forecast_escort_passes_through_a_parked_friend() {
        use legatum_core::{game::spawn_unit, player_view, resolve_turn};
        let (mut state, settler, escort, middle, to) = escort_position();
        let friend = spawn_unit(&mut state, ME, UnitKind::Spearman, middle);
        let v = player_view(&state, ME);
        let troop = |id| v.units.iter().find(|u| u.id == id).unwrap();
        for held in [false, true] {
            let mut p = planner(&v);
            if held {
                p.hold_or_upgrade(troop(friend));
            }
            p.orders.push(Order::MoveUnit { unit: settler, to });
            p.campaigns.settler_escorts.insert(settler, escort);
            p.guard_exposed_settlers_duel(&[troop(escort)]);
            let (after, _) = resolve_turn(&state, &BTreeMap::from([(ME, p.orders)]));
            assert_eq!(after.units[&settler].pos, to);
            assert_eq!(after.units[&escort].pos, to);
            assert_eq!(after.units[&friend].pos, middle);
        }
    }

    #[test]
    fn forecast_escort_crosses_a_shooter_or_siege_buyer() {
        use legatum_core::{
            Event, PlayerId, TechId, Terrain, game::spawn_unit, industry, player_view, resolve_turn,
        };
        let (mut state, settler, escort, middle, to) = escort_position();
        let target = Hex::new(13, 22);
        for h in [Hex::new(13, 23), target] {
            state.map.get_mut(h).unwrap().terrain = Terrain::Plains;
        }
        let friend = spawn_unit(&mut state, ME, UnitKind::Archer, middle);
        spawn_unit(&mut state, PlayerId::BARBARIAN, UnitKind::Spearman, target);
        state.map.get_mut(middle).unwrap().owner = Some(ME);
        state.player_mut(ME).techs.insert(TechId::Mathematics);
        if let Some(cost) = industry::siege_cost(state.setup.rule_experiments) {
            state.player_mut(ME).stock.insert(cost.kind, cost.amount);
        }
        let v = player_view(&state, ME);
        let troop = |id| v.units.iter().find(|u| u.id == id).unwrap();
        for fire in [false, true] {
            let mut p = planner(&v);
            p.mil_dest.insert(middle);
            let order = if fire {
                Order::RangedAttack {
                    unit: friend,
                    target,
                }
            } else {
                Order::UpgradeSiege { unit: friend }
            };
            p.unit_order(friend, order);
            p.orders.push(Order::MoveUnit { unit: settler, to });
            p.campaigns.settler_escorts.insert(settler, escort);
            p.guard_exposed_settlers_duel(&[troop(escort)]);
            let (after, events) = resolve_turn(&state, &BTreeMap::from([(ME, p.orders)]));
            if fire {
                assert!(
                    events.iter().any(
                        |e| matches!(e, Event::Battle { ranged: true, at, .. } if *at == target)
                    )
                );
            } else {
                assert!(after.units[&friend].siege);
            }
            assert_eq!(after.units[&friend].pos, middle);
            assert_eq!(after.units[&settler].pos, to);
            assert_eq!(after.units[&escort].pos, to);
        }
    }

    #[test]
    fn forecast_escort_cannot_stop_on_a_parked_friend() {
        let start = Hex::new(4, 4);
        let to = Hex::new(6, 4);
        let v = ViewBuilder::new(14, 10)
            .unit(1, ME, UnitKind::Settler, start)
            .unit(2, ME, UnitKind::Spearman, start)
            .unit(3, ME, UnitKind::Spearman, to)
            .build();
        let mut p = planner(&v);
        p.orders.push(Order::MoveUnit {
            unit: UnitId(1),
            to,
        });
        p.campaigns.settler_escorts.insert(UnitId(1), UnitId(2));
        p.guard_exposed_settlers_duel(&[&v.units[1]]);
        assert!(!p.escort_reaches(&v.units[1], to));
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o, Order::SkipUnit { unit: UnitId(1) }))
        );
    }

    #[test]
    fn forecast_escort_respects_reservations_and_the_whole_crossing_cost() {
        let start = Hex::new(4, 4);
        let parked = Hex::new(5, 4);
        let to = Hex::new(6, 4);
        let mut v = ViewBuilder::new(14, 10)
            .unit(1, ME, UnitKind::Spearman, start)
            .unit(2, ME, UnitKind::Spearman, parked)
            .build();
        let mut p = planner(&v);
        p.go_to(&v.units[1], Hex::new(5, 3));
        p.mil_dest.insert(parked);
        assert!(!p.escort_reaches(&v.units[0], to));

        let i = v.index(parked).unwrap();
        v.tiles[i].river = 1 << parked.direction_to(to).unwrap();
        assert!(!planner(&v).escort_reaches(&v.units[0], to));
    }

    #[test]
    fn forecast_escort_can_go_around_a_parked_friend() {
        let start = Hex::new(4, 4);
        let to = Hex::new(5, 5);
        for parked in [Hex::new(5, 4), Hex::new(4, 5)] {
            let v = ViewBuilder::new(14, 10)
                .unit(1, ME, UnitKind::Settler, start)
                .unit(2, ME, UnitKind::Spearman, start)
                .unit(3, ME, UnitKind::Spearman, parked)
                .build();
            let mut p = planner(&v);
            p.orders.push(Order::MoveUnit {
                unit: UnitId(1),
                to,
            });
            p.campaigns.settler_escorts.insert(UnitId(1), UnitId(2));
            p.guard_exposed_settlers_duel(&[&v.units[1]]);
            for u in &v.units[..2] {
                assert_eq!(p.planned_arrival(u), Some(to));
            }
        }
    }

    #[test]
    fn forecast_river_blocks_only_the_trailing_escort() {
        let from = Hex::new(4, 4);
        let bank = Hex::new(5, 4);
        let to = Hex::new(6, 4);
        let mut v = ViewBuilder::new(14, 10)
            .unit(1, ME, UnitKind::Settler, bank)
            .unit(2, ME, UnitKind::Spearman, from)
            .build();
        let i = v.index(bank).unwrap();
        v.tiles[i].river = 1 << bank.direction_to(to).unwrap();
        let mut p = planner(&v);
        p.orders.push(Order::MoveUnit {
            unit: UnitId(1),
            to,
        });
        assert_eq!(p.planned_arrival(&v.units[0]), Some(to));
        p.campaigns.settler_escorts.insert(UnitId(1), UnitId(2));
        p.guard_exposed_settlers_duel(&[&v.units[1]]);
        assert!(p.orders.contains(&Order::SkipUnit { unit: UnitId(1) }));
        assert_eq!(p.planned_arrival(&v.units[1]), Some(bank));
    }

    #[test]
    fn forecast_paired_escort_keeps_up_on_roads_and_coast() {
        use crate::fixture::off;
        for coast in [false, true] {
            for x in [3, 6] {
                let from = off(x, 4);
                let to = off(10, 4);
                let mut v = ViewBuilder::new(14, 10)
                    .known_techs(&[legatum_core::data::EMBARK_TECH])
                    .unit(1, ME, UnitKind::Settler, from)
                    .unit(2, ME, UnitKind::Spearman, from)
                    .build();
                for tile in v.tiles.iter_mut() {
                    if coast {
                        tile.terrain = Some(legatum_core::Terrain::Coast);
                    } else {
                        tile.road = legatum_core::roads::NODE;
                    }
                }
                let mut p = planner(&v);
                p.orders.push(Order::MoveUnit {
                    unit: UnitId(1),
                    to,
                });
                p.campaigns.settler_escorts.insert(UnitId(1), UnitId(2));
                p.guard_exposed_settlers_duel(&[&v.units[1]]);
                assert_eq!(p.planned_arrival(&v.units[0]), Some(off(x + 3, 4)));
                assert_eq!(p.planned_arrival(&v.units[1]), Some(off(x + 3, 4)));
            }
        }
    }

    #[test]
    fn forecast_city_arrivals_use_the_road_bonus_and_pay_for_rivers() {
        use crate::fixture::off;
        for owner in [ME, ENEMY] {
            let from = off(3, 4);
            let to = off(6, 4);
            let mut v = ViewBuilder::new(12, 10)
                .city(1, owner, to, 3)
                .unit(1, ME, UnitKind::Spearman, from)
                .build();
            let start = v.index(from).unwrap();
            v.tiles[start].road = legatum_core::roads::NODE;
            for river in [false, true] {
                if river {
                    let i = v.index(off(4, 4)).unwrap();
                    v.tiles[i].river = 1 << off(4, 4).direction_to(off(5, 4)).unwrap();
                }
                let mut p = planner(&v);
                p.orders.push(Order::MoveUnitPath {
                    unit: UnitId(1),
                    to,
                    path: vec![off(4, 4), off(5, 4), to],
                    stop_on_block: true,
                });
                assert_eq!(p.planned_arrival(&v.units[0]) == Some(to), !river);
            }
        }
    }

    #[test]
    fn occupation_relief_and_capture_use_visible_lethal_fire() {
        let at = Hex::from_offset(4, 4);
        let mut v = ViewBuilder::new(10, 10)
            .city(1, ME, at, 2)
            .unit(1, ME, UnitKind::Archer, at)
            .unit(2, ME, UnitKind::Spearman, at.neighbor(0))
            .unit(3, ENEMY, UnitKind::Archer, at.neighbor(3))
            .build();
        v.cities[0].hp = 0;
        v.cities[0].occupation_lock = Some(ENEMY);
        v.units[0].occupation_lock = Some(ENEMY);
        v.units[0].hp = 1;
        let mut p = planner(&v);
        p.protect_occupations();
        assert!(
            p.orders.contains(&Order::MoveUnit {
                unit: UnitId(2),
                to: at
            }),
            "{:?}",
            p.orders
        );

        let mut v = ViewBuilder::new(10, 10)
            .city(1, ENEMY, at, 2)
            .city(2, ENEMY, Hex::from_offset(8, 8), 2)
            .unit(2, ME, UnitKind::Spearman, at.neighbor(0))
            .unit(3, ENEMY, UnitKind::Archer, at.neighbor(3))
            .build();
        v.cities[0].hp = 0;
        v.units[0].hp = 1;
        let charge = Order::MoveUnit {
            unit: UnitId(2),
            to: at,
        };
        let mut p = planner(&v);
        p.orders.push(charge.clone());
        p.protect_occupations();
        assert_eq!(p.orders, vec![Order::SkipUnit { unit: UnitId(2) }]);
        v.units.pop();
        let mut p = planner(&v);
        p.orders.push(charge.clone());
        p.protect_occupations();
        assert_eq!(p.orders, vec![charge]);
    }

    #[test]
    fn supported_forecast_only_models_melee_even_at_one_population() {
        let at = Hex::from_offset(4, 4);
        let mut v = ViewBuilder::new(10, 10)
            .city(1, ME, at, 1)
            .unit(2, ENEMY, UnitKind::Spearman, at.neighbor(1))
            .unit(3, ENEMY, UnitKind::Spearman, at.neighbor(2))
            .build();
        v.cities[0].hp = 0;
        let p = planner(&v);
        let f = p
            .supported_forecast(&v.cities[0], &p.ctx.enemy_units, &[], None)
            .unwrap();
        assert_eq!(f.capture_chance, 100);
    }

    #[test]
    fn alpine_rival_threatens_a_city_across_a_ridge() {
        use crate::fixture::off;
        use legatum_core::{Faction, Terrain};
        let city = off(3, 5);
        let mut b = ViewBuilder::new(12, 10)
            .faction(Faction::Rome)
            .city(1, ME, city, 3)
            .unit(5, ENEMY, UnitKind::Horseman, off(7, 5));
        for row in 0..10 {
            b = b.terrain(off(5, row), Terrain::Mountains);
        }
        let mut v = b.build();
        for faction in [Faction::Switzerland, Faction::Rome] {
            v.players[ENEMY.0 as usize].faction = faction;
            let mut p = planner(&v);
            let e = p.ctx.enemy_units[0];
            let mut near = e.clone();
            near.pos = off(6, 5);
            near.max_moves = 4;
            assert_eq!(
                crate::purchase_defense::can_arrive(&v, &near, city),
                faction == Faction::Switzerland
            );
            assert!(!p.ctx.reachable(e.pos, city));
            assert_eq!(
                declaration_arrival_turns(&v, e, city, 3).is_some(),
                faction == Faction::Switzerland
            );
            p.prepare_normal_defense();
            assert_eq!(p.ctx.threat[0] > 0, faction == Faction::Switzerland);
        }
    }

    #[test]
    fn visible_approach_reserves_defense_before_the_army_reaches_firing_range() {
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(6, 6), 3)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(10, 6))
            .build();
        let mut p = planner(&v);
        assert_eq!(p.ctx.threat[0], 0);
        p.prepare_normal_defense();
        assert!(p.ctx.threat[0] > 0);
        // The shared context does not gain this Normal-only policy.
        assert_eq!(crate::analysis::Ctx::new(&v).threat[0], 0);
    }

    fn allow_declaration(v: &mut PlayerView) {
        v.diplomacy.legacy = false;
        let against = v.team_of(ENEMY);
        v.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against,
                breach: false,
            },
            effective_turn: v.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
    }

    #[test]
    fn peaceful_staging_keeps_two_distinct_posts_until_the_threat_leaves() {
        let city = Hex::new(6, 6);
        let homes = [Hex::new(4, 6), Hex::new(4, 7)];
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city)
            .unit(2, ME, UnitKind::Spearman, homes[0])
            .unit(3, ME, UnitKind::Spearman, homes[1])
            .unit(4, ENEMY, UnitKind::Spearman, Hex::new(9, 6))
            .build();
        allow_declaration(&mut v);
        let mut posts = None;
        for turn in 0..6 {
            if turn == 5 {
                v.units[3].pos = Hex::new(15, 6);
            }
            let mut p = planner(&v);
            p.decisions.supported_defence = 1;
            // Resting troops hold until the field plan sends them away.
            for (u, to) in v.units[1..3].iter().zip(homes) {
                p.orders.push(if turn < 5 {
                    Order::SkipUnit { unit: u.id }
                } else {
                    Order::MoveUnit { unit: u.id, to }
                });
            }
            p.supported_defence_orders();
            for order in p.orders {
                if let Order::MoveUnit { unit, to } = order {
                    v.units.iter_mut().find(|u| u.id == unit).unwrap().pos = to;
                }
            }
            let now = [v.units[1].pos, v.units[2].pos];
            assert_eq!(v.units[0].pos, city);
            if turn < 5 {
                assert_ne!(now[0], now[1]);
                assert!(now.iter().all(|h| h.distance(city) == 1), "{now:?}");
                assert_eq!(now, *posts.get_or_insert(now));
            } else {
                assert_eq!(now, homes);
            }
            v.turn += 1;
        }
    }

    #[test]
    fn optional_guards_do_not_interrupt_a_march_to_another_city() {
        let west = Hex::new(6, 6);
        let east = Hex::new(13, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, west, 3)
            .city(2, ME, east, 3)
            .unit(1, ME, UnitKind::Spearman, west)
            .unit(2, ME, UnitKind::Spearman, Hex::new(8, 6))
            .unit(3, ENEMY, UnitKind::Spearman, Hex::new(6, 8))
            .build();
        let mut p = planner(&v);
        let march = Order::MoveUnit {
            unit: UnitId(2),
            to: east,
        };
        p.orders.push(march.clone());
        p.stage_supported_defence(&[(&v.cities[0], vec![&v.units[2]])]);
        assert_eq!(p.orders, [march]);
    }

    #[test]
    fn both_empty_cities_keep_their_incoming_horsemen_in_every_id_order() {
        use crate::Brain;
        let west = Hex::new(6, 6);
        let east = Hex::new(8, 9);
        for (west_id, east_id) in [(1, 2), (2, 1)] {
            for (first, second) in [(1, 2), (2, 1)] {
                let mut v = ViewBuilder::new(24, 16)
                    .city(west_id, ME, west, 3)
                    .city(east_id, ME, east, 3)
                    .unit(first, ME, UnitKind::Horseman, Hex::new(6, 8))
                    .unit(second, ME, UnitKind::Horseman, Hex::new(9, 9))
                    .unit(3, ENEMY, UnitKind::Spearman, Hex::new(7, 8))
                    .build();
                allow_declaration(&mut v);
                let orders = crate::fixture::brain(&v, 7, AiDifficulty::Normal).plan(&v);
                crate::fixture::assert_valid(&v, &orders);
                for (id, dest) in [(first, west), (second, east)] {
                    assert!(
                        orders.iter().any(|o| matches!(o,
                        Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. }
                            if *unit == UnitId(id) && *to == dest)),
                        "{orders:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn empty_city_gets_the_only_reinforcement_before_either_ring() {
        use crate::Brain;
        let west = Hex::new(6, 6);
        let east = Hex::new(10, 6);
        for (west_id, east_id) in [(1, 2), (2, 1)] {
            for kind in [UnitKind::Spearman, UnitKind::Horseman] {
                let mut v = ViewBuilder::new(24, 16)
                    .city(west_id, ME, west, 3)
                    .city(east_id, ME, east, 3)
                    .unit(1, ME, UnitKind::Spearman, west)
                    .unit(2, ME, kind, Hex::new(8, 6))
                    .unit(3, ENEMY, UnitKind::Spearman, Hex::new(8, 8))
                    .build();
                allow_declaration(&mut v);
                let orders = crate::fixture::brain(&v, 7, AiDifficulty::Normal).plan(&v);
                crate::fixture::assert_valid(&v, &orders);
                assert!(orders.iter().any(|o| matches!(o,
                    Order::MoveUnit { unit: UnitId(2), to } | Order::MoveUnitPath { unit: UnitId(2), to, .. } if *to == east)), "{orders:?}");
                for turn in 0..4 {
                    let mut p = planner(&v);
                    if turn == 0 {
                        p.orders.push(Order::MoveUnit {
                            unit: UnitId(2),
                            to: east,
                        });
                    }
                    p.supported_defence_orders();
                    for order in p.orders {
                        if let Order::MoveUnit {
                            unit: UnitId(2),
                            to,
                        } = order
                        {
                            v.units[1].pos = to;
                        }
                    }
                    assert_eq!(v.units[1].pos, east);
                    v.turn += 1;
                }
            }
        }
    }

    #[test]
    fn two_threatened_cities_keep_their_guards_in_either_order() {
        let west = Hex::new(6, 6);
        let east = Hex::new(10, 6);
        for (west_id, east_id) in [(1, 2), (2, 1)] {
            let mut v = ViewBuilder::new(24, 16)
                .city(west_id, ME, west, 3)
                .city(east_id, ME, east, 3)
                .unit(1, ME, UnitKind::Spearman, west)
                .unit(2, ME, UnitKind::Spearman, east)
                .unit(3, ME, UnitKind::Spearman, Hex::new(7, 6))
                .unit(4, ME, UnitKind::Spearman, Hex::new(9, 6))
                .unit(5, ME, UnitKind::Spearman, Hex::new(3, 6))
                .unit(6, ENEMY, UnitKind::Spearman, Hex::new(8, 8))
                .build();
            allow_declaration(&mut v);
            for turn in 0..6 {
                let mut p = planner(&v);
                p.supported_defence_orders();
                for order in p.orders {
                    if let Order::MoveUnit { unit, to } = order {
                        assert_eq!(unit, UnitId(5));
                        assert_eq!(turn, 0);
                        v.units[4].pos = to;
                    }
                }
                assert_eq!(v.units[4].pos.distance(west), 1);
                assert_ne!(v.units[4].pos, v.units[2].pos);
                v.turn += 1;
            }
        }
    }

    #[test]
    fn peaceful_staging_leaves_muster_and_escort_orders_intact() {
        let city = Hex::new(6, 6);
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city)
            .unit(2, ME, UnitKind::Spearman, Hex::new(5, 6))
            .unit(3, ME, UnitKind::Spearman, Hex::new(6, 5))
            .unit(4, ME, UnitKind::Spearman, Hex::new(6, 7))
            .unit(5, ME, UnitKind::Settler, Hex::new(6, 8))
            .unit(6, ENEMY, UnitKind::Spearman, Hex::new(9, 6))
            .build();
        allow_declaration(&mut v);
        for _ in 0..6 {
            let mut p = planner(&v);
            for (u, to) in
                v.units[1..4]
                    .iter()
                    .zip([Hex::new(4, 6), Hex::new(6, 3), Hex::new(6, 8)])
            {
                p.go_to(u, to);
            }
            p.mustering.extend([UnitId(2), UnitId(3)]);
            p.campaigns.settler_escorts.insert(UnitId(5), UnitId(4));
            let prior = p.orders.clone();
            p.supported_defence_orders();
            assert_eq!(p.orders, prior);
            for order in p.orders {
                if let Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } = order {
                    v.units.iter_mut().find(|u| u.id == unit).unwrap().pos = to;
                }
            }
            v.turn += 1;
        }
    }

    #[test]
    fn peaceful_staging_respects_other_destinations_and_scout_orders() {
        let city = Hex::new(6, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city)
            .unit(2, ME, UnitKind::Spearman, Hex::new(4, 6))
            .unit(3, ME, UnitKind::Scout, Hex::new(6, 4))
            .unit(4, ENEMY, UnitKind::Spearman, Hex::new(9, 6))
            .unit(5, ME, UnitKind::Archer, Hex::new(5, 5))
            .build();
        let reserved = Hex::new(5, 6);
        let mut p = planner(&v);
        let scout = Order::SkipUnit { unit: UnitId(3) };
        p.orders.push(scout.clone());
        p.orders.push(Order::MoveUnit {
            unit: UnitId(5),
            to: reserved,
        });
        p.stage_supported_defence(&[(&v.cities[0], vec![&v.units[3]])]);
        assert!(p.orders.contains(&scout));
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit: UnitId(2), to }
            if *to != reserved && to.distance(city) == 1))
        );
    }

    #[test]
    fn peaceful_staging_reserves_spawn_room_but_fills_an_empty_city() {
        let city = Hex::new(6, 6);
        let mut b = ViewBuilder::new(24, 16)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Spearman, city)
            .unit(2, ME, UnitKind::Spearman, Hex::new(4, 6))
            .unit(3, ME, UnitKind::Scout, Hex::new(6, 4))
            .unit(4, ENEMY, UnitKind::Spearman, Hex::new(9, 6));
        for h in city.neighbors().into_iter().cycle().skip(4).take(4) {
            b = b.terrain(h, legatum_core::Terrain::Mountains);
        }
        let mut v = b.build();
        let mut p = planner(&v);
        p.stage_supported_defence(&[(&v.cities[0], vec![&v.units[3]])]);
        assert!(p.orders.is_empty(), "{:?}", p.orders);
        v.units.remove(0);
        let mut p = planner(&v);
        p.stage_supported_defence(&[(&v.cities[0], vec![&v.units[2]])]);
        assert_eq!(
            p.orders,
            [Order::MoveUnit {
                unit: UnitId(2),
                to: city
            }]
        );
    }

    #[test]
    fn peaceful_raider_changes_settler_safety_only_when_war_is_legal() {
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(6, 6), 3)
            .owner(Hex::new(10, 6), ENEMY)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(10, 6))
            .build();
        allow_declaration(&mut v);
        let at = v.index(Hex::new(9, 6)).unwrap();
        let mut p = planner(&v);
        assert!(!p.ctx.settler_danger[at]);
        p.prepare_normal_defense();
        assert!(p.ctx.settler_danger[at]);
        assert!(
            p.ctx.enemy_units.is_empty(),
            "a neutral is not an attack target"
        );
        assert_eq!(p.ctx.threat[0], 0, "a soldier at Peace is no city threat");
        v.diplomacy.actions[0].blocked_reason = Some("Protected treaty".into());
        let mut p = planner(&v);
        p.prepare_normal_defense();
        assert!(!p.ctx.settler_danger[at]);
    }

    #[test]
    fn a_peaceful_scout_endangers_settlers_only_by_capture_risk() {
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(6, 6), 3)
            .owner(Hex::new(10, 6), ENEMY)
            .unit(5, ENEMY, UnitKind::Scout, Hex::new(10, 6))
            .build();
        v.diplomacy.legacy = false;
        let at = v.index(Hex::new(8, 6)).unwrap();
        let against = v.team_of(ENEMY);
        v.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against,
                breach: false,
            },
            effective_turn: v.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
        let danger = |v: &PlayerView| {
            let mut p = planner(v);
            p.prepare_normal_defense();
            p.ctx.settler_danger[at]
        };
        assert!(!danger(&v), "an unarmed Scout at Peace is no danger");
        // An armed rival at Peace still counts.
        let armed = ViewBuilder { view: v.clone() }
            .unit(6, ENEMY, UnitKind::Spearman, Hex::new(10, 5))
            .build();
        assert!(danger(&armed));
    }

    #[test]
    fn an_army_threatens_the_city_it_stands_nearest() {
        let (near, far) = (Hex::new(6, 6), Hex::new(11, 6));
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, near, 3)
            .city(2, ME, far, 3)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(7, 6))
            .unit(6, ENEMY, UnitKind::Archer, Hex::new(7, 7))
            .build();
        let threat = |slack: i32, city: Hex| {
            let mut p = planner(&v);
            p.decisions.threat_aim_slack = slack;
            p.prepare_normal_defense();
            let i = p.ctx.own_cities.iter().position(|c| c.pos == city).unwrap();
            p.ctx.threat[i]
        };
        assert!(threat(1, near) > 0);
        assert_eq!(threat(1, far), 0, "the next city over keeps its defenders");
        assert!(threat(5, far) > 0, "slack 5 counts every city in reach");
    }

    #[test]
    fn defenders_close_in_on_an_attacked_city_when_no_safe_tile_is_left() {
        let home = Hex::new(6, 6);
        let reserve = Hex::new(11, 6);
        let mut b = ViewBuilder::new(24, 16)
            .city(1, ME, home, 3)
            .unit(1, ME, UnitKind::Spearman, home)
            .unit(2, ME, UnitKind::Spearman, reserve);
        for (i, h) in home.neighbors().into_iter().enumerate() {
            b = b.unit(10 + i as u32, ENEMY, UnitKind::Spearman, h);
        }
        let v = b.build();
        let order = |radius: i32| {
            let mut p = planner(&v);
            p.decisions.relieve_radius = radius;
            p.prepare_normal_defense();
            p.plan_military();
            p.orders
                .iter()
                .find(|o| {
                    matches!(o, Order::MoveUnit { unit, .. } | Order::SkipUnit { unit }
                        if *unit == legatum_core::UnitId(2))
                })
                .cloned()
        };
        assert!(
            matches!(order(3), Some(Order::MoveUnit { to, .. }) if to.distance(home) < reserve.distance(home)),
            "{:?}",
            order(3)
        );
        assert!(
            !matches!(order(0), Some(Order::MoveUnit { to, .. }) if to.distance(home) < reserve.distance(home)),
            "without relief the reserve keeps out of reach: {:?}",
            order(0)
        );
    }

    #[test]
    fn free_units_go_for_an_unguarded_enemy_city_at_war() {
        let (home, theirs) = (Hex::new(4, 6), Hex::new(10, 6));
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, home, 3)
            .city(2, ENEMY, theirs, 3)
            .unit(1, ME, UnitKind::Spearman, home)
            .unit(2, ME, UnitKind::Spearman, Hex::new(7, 6))
            .unit(3, ME, UnitKind::Spearman, Hex::new(7, 7))
            .build();
        let closes_in = |radius: i32| {
            let mut p = planner(&v);
            p.decisions.open_city_radius = radius;
            p.prepare_normal_defense();
            let army = p.ctx.own_units.clone();
            p.seize_open_city(&army);
            p.orders.iter().any(|o| {
                matches!(o, Order::MoveUnit { unit, to }
                    if *unit == legatum_core::UnitId(2) && to.distance(theirs) <= 1)
            })
        };
        assert!(closes_in(6));
        assert!(
            !closes_in(0),
            "without the opening the field units stay home"
        );
    }

    #[test]
    fn units_defending_an_attacked_city_are_marked_for_upkeep() {
        let home = Hex::new(6, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, home, 3)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(8, 6))
            .build();
        let mut p = planner(&v);
        assert!(p.defending(Hex::new(10, 6)));
        assert!(
            !p.defending(Hex::new(14, 6)),
            "too far from the attacked city"
        );
        p.difficulty = legatum_core::AiDifficulty::Easy;
        assert!(!p.defending(Hex::new(10, 6)));
    }

    #[test]
    fn a_rush_capable_neighbour_triggers_border_defence_before_it_attacks() {
        use crate::fixture::off;
        let view = |faction: legatum_core::Faction| {
            let mut v = ViewBuilder::new(18, 8)
                .city(0, ME, off(2, 3), 3)
                .city(1, ENEMY, off(9, 3), 3)
                .build();
            v.players
                .iter_mut()
                .find(|p| p.id == ENEMY)
                .unwrap()
                .faction = faction;
            v
        };
        let threat = |faction| {
            let v = view(faction);
            let mut model = crate::opponents::OpponentAssessments::default();
            model.update(&v);
            let mut p = planner(&v);
            p.opponents = Some(&model);
            p.assessed_border_threat(off(2, 3))
        };
        assert!(threat(legatum_core::Faction::Sparta));
        assert!(threat(legatum_core::Faction::Mongols));
        assert!(
            !threat(legatum_core::Faction::Germany),
            "a slow neighbour at peace leaves us economic"
        );
    }

    #[test]
    fn a_rush_capable_rival_within_reach_brings_walls_first() {
        use crate::fixture::off;
        let threat = |faction: legatum_core::Faction, difficulty, far: bool| {
            let mut v = ViewBuilder::new(30, 8)
                .city(0, ME, off(2, 3), 3)
                .city(1, ENEMY, off(if far { 28 } else { 9 }, 3), 3)
                .build();
            v.players
                .iter_mut()
                .find(|p| p.id == ENEMY)
                .unwrap()
                .faction = faction;
            let mut p = planner(&v);
            p.difficulty = difficulty;
            p.rush_walls_threat(off(2, 3))
        };
        use legatum_core::AiDifficulty::{Easy, Normal};
        assert!(threat(legatum_core::Faction::Mongols, Normal, false));
        assert!(!threat(legatum_core::Faction::Mongols, Easy, false));
        assert!(
            !threat(legatum_core::Faction::Mongols, Normal, true),
            "beyond 12 hexes"
        );
        assert!(!threat(legatum_core::Faction::Germany, Normal, false));
    }

    #[test]
    fn an_unplaced_rusher_guards_the_capital_in_a_big_lobby_through_the_window() {
        use crate::fixture::off;
        let threat = |faction: legatum_core::Faction, turn: u32, window: i32| {
            let mut v = ViewBuilder::new(30, 8).city(0, ME, off(2, 3), 3).build();
            // Six empires; the enemy's cities are not yet seen.
            for id in [4u8, 5] {
                let mut extra = v.players[3].clone();
                extra.id = legatum_core::PlayerId(id);
                extra.team = legatum_core::TeamId(id);
                v.players.push(extra);
            }
            v.players
                .iter_mut()
                .find(|p| p.id == ENEMY)
                .unwrap()
                .faction = faction;
            v.turn = turn;
            let mut p = planner(&v);
            p.decisions.rush_prior_turn = window;
            p.rush_walls_threat(off(2, 3))
        };
        use legatum_core::Faction::{Germany, Sparta};
        assert!(threat(Sparta, 20, 45));
        assert!(!threat(Sparta, 20, 0), "off: small lobbies only");
        assert!(!threat(Sparta, 45, 45), "the window has closed");
        assert!(!threat(Germany, 20, 45));
    }

    #[test]
    fn an_unmet_empire_guards_the_capital_by_chance_not_by_its_people() {
        use crate::fixture::off;
        let lobby = |faction: legatum_core::Faction, unmet: bool| {
            let mut v = ViewBuilder::new(30, 8).city(0, ME, off(2, 3), 3).build();
            for p in v.players.iter_mut().filter(|p| p.id != ME) {
                p.faction = faction;
                p.unmet = unmet;
            }
            v.turn = 20;
            v
        };
        let threat = |v: &legatum_core::PlayerView, percent: i32| {
            let mut p = planner(v);
            p.decisions.rush_prior_percent = percent;
            p.rush_walls_threat(off(2, 3))
        };
        use legatum_core::Faction::{Germany, Sparta};
        for percent in [0, 50, 101] {
            assert_eq!(
                threat(&lobby(Sparta, true), percent),
                threat(&lobby(Germany, true), percent),
                "the hidden people changed the answer at {percent}"
            );
        }
        assert!(threat(&lobby(Germany, true), 50));
        assert!(!threat(&lobby(Sparta, true), 101));
        // Once everyone is met there is nothing left to guess.
        assert_eq!(
            crate::opponents::unmet_rusher_percent(&lobby(Germany, false)),
            0
        );
        assert!(!threat(&lobby(Germany, false), 50));
        assert!(threat(&lobby(Sparta, false), 101));
    }

    #[test]
    fn threatened_garrison_stays_while_field_army_remains_available() {
        let home = Hex::new(6, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, home, 3)
            .unit(1, ME, UnitKind::Pikeman, home)
            .unit(2, ME, UnitKind::Pikeman, Hex::new(5, 6))
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(8, 6))
            .unit(6, ENEMY, UnitKind::Archer, Hex::new(9, 6))
            .build();
        let mut p = planner(&v);
        let army = p.ctx.own_units.clone();
        p.reserve_front_guards(&army);
        assert!(p.orders.contains(&Order::SkipUnit {
            unit: legatum_core::UnitId(1)
        }));
        assert_eq!(p.free(&army).len(), 1);
    }

    #[test]
    fn india_keeps_a_linked_city_guard_against_one_arriving_attacker() {
        let home = Hex::new(6, 6);
        let v = ViewBuilder::new(24, 16)
            .faction(legatum_core::Faction::India)
            .city(1, ME, home, 3)
            .city(2, ME, Hex::new(9, 6), 3)
            .unit(1, ME, UnitKind::Pikeman, home)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(8, 6))
            .build();
        let mut off = planner(&v);
        off.decisions.india_network_guard = 0;
        let army = off.ctx.own_units.clone();
        off.reserve_front_guards(&army);
        assert!(off.orders.is_empty());

        let mut on = planner(&v);
        on.decisions.india_network_guard = 1;
        let army = on.ctx.own_units.clone();
        on.reserve_front_guards(&army);
        assert!(on.orders.contains(&Order::SkipUnit {
            unit: legatum_core::UnitId(1)
        }));
    }

    #[test]
    fn distant_melee_does_not_reserve_a_guard_before_its_counterattack() {
        let home = Hex::new(6, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, home, 3)
            .unit(1, ME, UnitKind::Pikeman, home)
            .unit(5, ENEMY, UnitKind::Spearman, Hex::new(10, 6))
            .unit(6, ENEMY, UnitKind::Archer, Hex::new(9, 6))
            .build();
        let mut p = planner(&v);
        let army = p.ctx.own_units.clone();
        p.reserve_front_guards(&army);
        assert!(
            p.orders.is_empty(),
            "distant infantry cannot exploit a sortie this turn"
        );
    }

    #[test]
    fn hypothetical_declaration_still_respects_known_impassable_terrain() {
        let pos = Hex::new(10, 6);
        let mut v = ViewBuilder::new(24, 16)
            .unit(5, ENEMY, UnitKind::Spearman, pos)
            .build();
        for h in pos.neighbors() {
            let i = v.index(h).unwrap();
            v.tiles[i].terrain = Some(legatum_core::Terrain::Mountains);
        }
        assert!(declaration_routes(&v, &v.units[0]).len() > 1);
        v.players[ENEMY.0 as usize].faction = legatum_core::Faction::Rome;
        assert_eq!(declaration_routes(&v, &v.units[0]), BTreeSet::from([pos]));
    }

    #[test]
    fn pressed_capital_does_not_send_a_recalled_settler_straight_back_out() {
        let home = Hex::new(8, 6);
        let field = Hex::new(10, 6);
        let site = Hex::new(16, 6);
        let refuge = Hex::new(9, 12);
        let unit = legatum_core::UnitId(1);
        let plan = |from, enemy, garrison, to| {
            let mut b = ViewBuilder::new(30, 16)
                .city(1, ME, home, 3)
                .city(2, ENEMY, Hex::new(21, 6), 3)
                .city(3, ME, refuge, 3)
                .unit(1, ME, UnitKind::Settler, from)
                .unit(50, ENEMY, UnitKind::Spearman, enemy);
            if garrison {
                b = b.unit(2, ME, UnitKind::Spearman, home);
            }
            let v = b.build();
            let mut p = planner(&v);
            p.decisions.capitals = 1;
            let s = v.units.iter().find(|u| u.id == unit).unwrap();
            assert!(!p.snipe_exposed(s.pos));
            p.move_settler(s, to);
            let outbound = p.orders[0].clone();
            p.guard_exposed_settlers(&[]);
            (outbound, p.orders[0].clone())
        };

        let rival = Hex::new(2, 6);
        // The same site is still attractive next turn, but the same recall would undo the trip.
        assert_eq!(
            plan(field, rival, false, site).1,
            Order::MoveUnit { unit, to: home }
        );
        let (outbound, guarded) = plan(home, rival, false, site);
        assert!(matches!(
            outbound,
            Order::MoveUnitPath { .. } | Order::MoveUnit { .. }
        ));
        assert_eq!(guarded, Order::SkipUnit { unit });
        for to in [Hex::new(12, 6), refuge] {
            let (outbound, guarded) = plan(home, rival, false, to);
            assert_eq!(guarded, outbound);
        }
        for (enemy, defended) in [(Hex::new(1, 6), false), (rival, true)] {
            let (outbound, guarded) = plan(home, enemy, defended, site);
            assert_eq!(guarded, outbound);
        }
    }

    #[test]
    fn settler_founds_before_a_distant_scout_can_capture_it() {
        let from = Hex::new(7, 6);
        let mut v = ViewBuilder::new(28, 20)
            .city(1, ME, Hex::new(4, 6), 3)
            .unit(1, ME, UnitKind::Settler, from)
            .unit(50, ENEMY, UnitKind::Scout, Hex::new(11, 6))
            .build();
        v.diplomacy.legacy = false;
        let enemy_team = v.team_of(ENEMY);
        v.diplomacy.actions.push(DiplomaticAction {
            new_wars: Vec::new(),
            calls: Vec::new(),
            also_agree: Vec::new(),
            order: Order::DeclareWar {
                against: enemy_team,
                breach: false,
            },
            effective_turn: v.turn,
            cost: 0,
            blocked_reason: None,
            upkeep: 0,
            betrayal: false,
            betrayed_teams: Vec::new(),
        });
        let mut p = planner(&v);
        p.unit_order(
            legatum_core::UnitId(1),
            Order::FoundCity {
                unit: legatum_core::UnitId(1),
            },
        );
        assert!(!p.settler_capturable_this_turn(from));
        assert!(p.snipe_exposed(from));
        p.guard_exposed_settlers(&[]);
        assert!(p.orders.contains(&Order::FoundCity {
            unit: legatum_core::UnitId(1),
        }));
    }

    #[test]
    fn settler_advances_safely_then_replans_before_a_distant_scout() {
        let from = Hex::new(4, 6);
        let to = Hex::new(14, 6);
        let v = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(2, 6), 3)
            .unit(1, ME, UnitKind::Settler, from)
            .unit(50, ENEMY, UnitKind::Scout, Hex::new(9, 8))
            .build();
        let mut p = planner(&v);
        let settler = p.ctx.own_units[0];
        p.move_settler(settler, to);
        let path = p
            .orders
            .iter()
            .find_map(|o| match o {
                Order::MoveUnitPath { unit, path, .. } if *unit == settler.id => Some(path.clone()),
                Order::MoveUnit { unit, to } if *unit == settler.id => {
                    v.movement_path(ME, settler.kind, from, *to)
                }
                _ => None,
            })
            .expect("detour remains reachable");
        let mut moves = p.turn_moves(settler);
        for h in &path {
            let cost = p.ctx.move_cost(*h).unwrap();
            if !can_step(moves, p.turn_moves(settler), cost) {
                break;
            }
            assert!(!p.snipe_exposed(*h), "{:?}", p.orders);
            moves -= cost;
        }
        assert!(path.iter().any(|h| p.snipe_exposed(*h)));
    }

    /// 8.9.40 Byzantium T96: he took Athens's Settler on T17 and Athens forgot after 20 turns.
    /// A rival that took one of our Settlers stays a known sniper, read from our own view only.
    #[test]
    fn a_rival_that_took_our_settler_stays_a_known_sniper() {
        let base = |turn: u32| {
            let mut v = ViewBuilder::new(28, 20)
                .city(1, ME, Hex::new(6, 6), 3)
                .unit(1, ME, UnitKind::Settler, Hex::new(8, 6))
                .build();
            v.turn = turn;
            v
        };
        let mut assessments = crate::opponents::OpponentAssessments::default();
        assessments.update(&base(16));
        let mut taken = base(17);
        taken.units[0].owner = ENEMY;
        assessments.update(&taken);
        let mut late = base(120);
        late.units.clear();
        let p = Planner::new(
            &late,
            Knobs::for_faction(late.faction_of(ME)),
            late.faction_of(ME),
            1,
        );
        assert!(!p.recent_surprise_war(ENEMY));
        let mut p = p;
        p.opponents = Some(&assessments);
        assert!(p.recent_surprise_war(ENEMY));
        assert!(!p.recent_surprise_war(legatum_core::PlayerId(3)));
    }

    /// The peace-time supported-defence stand does not recall the
    /// Roman veteran founding a city this turn (rome-founders trace, seed 930027 T44: staging
    /// replaced its FoundCity with a step back beside the capital).
    #[test]
    fn speculative_defence_leaves_a_roman_foundation_alone() {
        let site = Hex::new(10, 8);
        let mut v = ViewBuilder::new(28, 16)
            .faction(legatum_core::Faction::Rome)
            .city(1, ME, Hex::new(6, 8), 3)
            .unit(1, ME, UnitKind::Spearman, site)
            .unit(2, ME, UnitKind::Spearman, Hex::new(6, 8))
            .unit(3, ENEMY, UnitKind::Spearman, Hex::new(24, 8))
            .gold(0)
            .build();
        v.units[0].level = 1;
        let city = v.cities[0].clone();
        let enemy = v.units[2].clone();
        let run = |founder_known: bool| {
            let mut p = planner(&v);
            // `rome_found_now` also exempts founders from this recall; off, to test `roman_founder` alone.
            p.decisions.rome_found_now = 0;
            p.decisions.settler_min_site_score = 1000;
            p.plan_settlers();
            assert!(
                p.orders.contains(&Order::FoundCity { unit: UnitId(1) }),
                "{:?}",
                p.orders
            );
            if !founder_known {
                p.roman_founder = None;
            }
            p.stage_supported_defence(&[(&city, vec![&enemy])]);
            p.orders.contains(&Order::FoundCity { unit: UnitId(1) })
        };
        assert!(!run(false), "without the exemption the stand recalls it");
        assert!(run(true));
    }
}
