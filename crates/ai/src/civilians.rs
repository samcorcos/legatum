//! Settlers (pick and found the best site) and scouts (explore the frontier and ruins).

use crate::analysis::{THREAT_RADIUS, UNREACHABLE};
use crate::scripted::{Planner, tag};
use legatum_core::path::find_path;
use legatum_core::rules::movement::can_step;
use legatum_core::settlement::{settlement_candidates_with, settlement_candidates_with_risky};
use legatum_core::view::UnitView;
use legatum_core::{Faction, Hex, Order, UnitClass, UnitId, UnitKind};

/// Gene `snipe_read`: how long a surprise war marks its declarer as a Settler sniper.
const SNIPE_RECORD_TURNS: u32 = 20;
/// Gene `snipe_read`: a sniper whose known cities and units all lie farther than this from a
/// Settler's route cannot have an unseen unit beside it.
const SNIPE_FOG_RANGE: i32 = 12;

/// A traced Settler, the optional probe tile and the notes recorded for it.
type SettlerTrace = (UnitId, Option<Hex>, Vec<String>);

thread_local! {
    /// Diagnostics only (`ScriptedBrain::settler_diagnosis`): the Settler whose planning is
    /// being explained, and the notes recorded for it. `None` in every live call.
    /// The optional probe is a second tile (such as where a human founded with this Settler)
    /// whose verdict in the site search is recorded too.
    static SETTLER_TRACE: std::cell::RefCell<Option<SettlerTrace>> =
        const { std::cell::RefCell::new(None) };
}

/// Records a note for `unit` when its planning is being traced; free otherwise.
pub(crate) fn settler_note(unit: UnitId, note: impl FnOnce() -> String) {
    SETTLER_TRACE.with(|t| {
        if let Some((id, _, notes)) = t.borrow_mut().as_mut()
            && *id == unit
        {
            notes.push(note());
        }
    });
}

/// The probe tile of `unit`'s trace, if its planning is being traced with one.
fn settler_probe(unit: UnitId) -> Option<Hex> {
    SETTLER_TRACE.with(|t| {
        t.borrow()
            .as_ref()
            .filter(|(id, _, _)| *id == unit)
            .and_then(|(_, probe, _)| *probe)
    })
}

/// Runs `f` with `unit`'s Settler planning traced (and `probe`'s verdict in the site search
/// recorded as "probe tile ...") and returns its notes.
pub(crate) fn trace_settler<R>(
    unit: UnitId,
    probe: Option<Hex>,
    f: impl FnOnce() -> R,
) -> (R, Vec<String>) {
    SETTLER_TRACE.with(|t| *t.borrow_mut() = Some((unit, probe, Vec::new())));
    let r = f();
    let notes = SETTLER_TRACE
        .with(|t| t.borrow_mut().take())
        .map(|(_, _, n)| n)
        .unwrap_or_default();
    (r, notes)
}

/// Gene `border_explained`: `settlement::border_city_risks`, except that a visible foreign
/// tile within a known city's work radius of a city of the same owner is explained by that city
/// and implies no unseen one (as `remembered_border_risks` treats remembered borders). Visible
/// empty land, impassable known terrain and spacing from known cities still rule centers out.
pub(crate) fn unexplained_border_risks(view: &legatum_core::PlayerView) -> Vec<bool> {
    use legatum_core::data::CITY_WORK_RADIUS;
    let n = view.tiles.len();
    let has_foreign = view
        .tiles
        .iter()
        .any(|t| t.visible && t.owner.is_some_and(|o| o != view.me));
    if !has_foreign {
        return vec![false; n];
    }
    let gap = view.rule_experiments.min_city_gap(view.faction_of(view.me));
    let hex_at = |i: usize| Hex::from_offset(i as i32 % view.width, i as i32 / view.width);
    let mut near_city = vec![false; n];
    for c in &view.cities {
        for h in c.pos.within_iter(gap) {
            if let Some(j) = view.index(h) {
                near_city[j] = true;
            }
        }
    }
    let mut centers = vec![false; n];
    let mut any_center = false;
    for (i, tile) in view.tiles.iter().enumerate() {
        let Some(owner) = tile.owner.filter(|&o| tile.visible && o != view.me) else {
            continue;
        };
        let pos = hex_at(i);
        if view.cities.iter().any(|c| {
            c.owner == owner
                && c.pos.distance(pos) <= legatum_core::capital_supply::reach_in_view(view, c)
        }) {
            continue;
        }
        for center in pos.within_iter(CITY_WORK_RADIUS) {
            let Some(j) = view.index(center) else {
                continue;
            };
            if centers[j] || near_city[j] {
                continue;
            }
            let possible = &view.tiles[j];
            if !possible.visible
                && possible
                    .terrain
                    .is_none_or(|t| t.is_land() && t.move_cost().is_some())
            {
                centers[j] = true;
                any_center = true;
            }
        }
    }
    let mut risks = vec![false; n];
    if !any_center {
        return risks;
    }
    for (i, possible) in centers.into_iter().enumerate() {
        if possible {
            for site in hex_at(i).within_iter(gap) {
                if let Some(j) = view.index(site) {
                    risks[j] = true;
                }
            }
        }
    }
    risks
}

impl Planner<'_> {
    /// Core refreshes one extra move for any unit starting a turn on a road. The view's
    /// max_moves field contains its faction stats but not this current-tile bonus.
    pub(crate) fn turn_moves(&self, u: &UnitView) -> i32 {
        u.max_moves.max(1) + i32::from(self.view().tile(u.pos).is_some_and(|tile| tile.road > 0))
    }

    pub(crate) fn at_war(&self) -> bool {
        self.view()
            .players
            .iter()
            .any(|p| p.id != self.ctx.me && self.view().at_war(self.ctx.me, p.id))
    }

    /// A wartime settler may not cross land owned by the team it is fighting, even though
    /// ordinary military movement can enter that land during a war.
    pub(crate) fn enemy_war_tile(&self, h: Hex) -> bool {
        self.view().tile(h).is_some_and(|tile| {
            tile.owner
                .is_some_and(|owner| self.view().at_war(self.ctx.me, owner))
        })
    }

    /// True when `h` sits within 4 hexes of a known barbarian camp that has active raiding
    /// evidence (non-Scout off-camp barbarian units not standing on any camp, recent non-Scout
    /// off-camp sightings, or recent raid leads near that camp). Dormant camps do not block sites.
    pub(crate) fn active_raiding_camp_near(&self, h: Hex) -> bool {
        let v = self.view();
        if v.barbarians_spare_me() {
            return false;
        }
        let on_any_camp = |pos: Hex| v.barbarian_camps.iter().any(|c| c.pos == pos);
        v.barbarian_camps
            .iter()
            .filter(|camp| camp.pos.distance(h) <= 4)
            .any(|camp| {
                v.units.iter().any(|u| {
                    u.owner.is_barbarian()
                        && u.military
                        && u.kind != UnitKind::Scout
                        && !on_any_camp(u.pos)
                        && u.pos.distance(camp.pos) <= 6
                }) || v.observed_threats.iter().any(|o| {
                    o.owner.is_barbarian()
                        && o.kind != UnitKind::Scout
                        && !on_any_camp(o.pos)
                        && v.turn.saturating_sub(o.seen_turn) <= 10
                        && o.pos.distance(camp.pos) <= 6
                }) || self
                    .campaigns
                    .barbarian_raid_leads
                    .iter()
                    .any(|&(_, threat, t)| {
                        !on_any_camp(threat)
                            && v.turn.saturating_sub(t) <= 12
                            && threat.distance(camp.pos) <= 6
                    })
            })
    }

    /// Count distinct non-overlapping founding sites (up to `cap`) that a Settler trained at
    /// `from` could actually reach and accept under `choose_site_scored`'s legality, border,
    /// danger, camp, and remaining-turn gates.
    pub(crate) fn reachable_valid_settler_sites(&self, from: Hex, cap: i32) -> i32 {
        if cap <= 0 {
            return 0;
        }
        let ctx = &self.ctx;
        let v = self.view();
        let at_war = self.at_war();
        let field = if at_war {
            let mut blocked = ctx.settler_danger.clone();
            for (i, blocked) in blocked.iter_mut().enumerate() {
                *blocked |= self.enemy_war_tile(ctx.hex_at(i));
            }
            ctx.distance_field_avoiding(from, true, Some(&blocked))
        } else {
            ctx.settler_distance_field(from)
        };
        let remembered_risk = self.remembered_border_risks();
        let max_dist = self.expedition_range();
        let min_score = self.decisions.settler_min_site_score;
        let min_gap = v.rule_experiments.min_city_gap(v.faction_of(ctx.me));
        let settler_moves = v
            .rule_experiments
            .unit_stats_for(self.faction, UnitKind::Settler)
            .moves
            .max(1);
        let first_city = ctx.own_cities.is_empty();
        let w = v.width;
        let h_dim = v.height;
        let mut visited = vec![false; v.tiles.len()];
        let mut candidates: Vec<(i32, Hex)> = Vec::new();
        for home in &ctx.own_cities {
            let Some(hi) = v.index(home.pos) else {
                continue;
            };
            legatum_core::settlement::for_each_within(w, h_dim, hi, max_dist, |i| {
                if visited[i] || field[i] == UNREACHABLE {
                    return;
                }
                visited[i] = true;
                let h = ctx.hex_at(i);
                let Some(raw) = ctx.site_score.get(i) else {
                    return;
                };
                let val = self.india_site_value(h, raw);
                if val < min_score {
                    return;
                }
                let turns = (field[i] + settler_moves - 1) / settler_moves;
                if self.enemy_war_tile(h)
                    || self.enemy_army_near(h)
                    || remembered_risk[i]
                    || ctx.in_danger(h)
                    || ctx.settler_danger[i]
                    || (!first_city && self.active_raiding_camp_near(h))
                    || (!first_city && turns + 8 >= self.turns_remaining())
                {
                    return;
                }
                candidates.push((val, h));
            });
        }
        candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut picked: Vec<Hex> = Vec::new();
        for (_, h) in candidates {
            if picked.iter().all(|p| p.distance(h) > min_gap) {
                picked.push(h);
                if picked.len() as i32 >= cap {
                    break;
                }
            }
        }
        picked.len() as i32
    }

    /// Keep settlement sites outside the visible enemy army's threat radius. The shared
    /// settler danger map covers attack reach; THREAT_RADIUS adds the established city-threat
    /// buffer so a site cannot be selected just beyond that immediate reach.
    pub(crate) fn enemy_army_near(&self, h: Hex) -> bool {
        self.ctx
            .threat_units
            .iter()
            .any(|u| u.military && u.pos.distance(h) <= THREAT_RADIUS)
    }

    /// A visible army at Peace is a possible future attack on a new city, not a
    /// wartime threat. Price the two-sided loss of a colony by the local force
    /// ratio and public reasons for a declaration. This reads only this PlayerView.
    fn peace_army_site_risk(&self, site: Hex) -> i32 {
        if self.difficulty != legatum_core::AiDifficulty::Normal
            || !self
                .ctx
                .peace_armies
                .iter()
                .any(|u| u.pos.distance(site) <= 8)
        {
            return 0;
        }
        let v = self.view();
        let near_power = |u: &UnitView| -> i32 {
            let weight = match u.pos.distance(site) {
                0..=2 => 100,
                3 => 75,
                4 => 50,
                5 => 35,
                6 => 25,
                7 => 20,
                8 => 10,
                _ => return 0,
            };
            crate::analysis::threat_power(v, u) * weight / 100
        };
        let our_power: i32 = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout)
            .map(|u| near_power(u))
            .sum();
        let our_army: i32 = v
            .players
            .iter()
            .filter(|p| v.same_team(p.id, v.me))
            .map(|p| p.army)
            .sum();
        let site_idx = v.index(site);
        let mut risk = 0;
        let mut seen_teams = [0u64; 4];
        for rival in v
            .players
            .iter()
            .filter(|p| !p.id.is_barbarian() && !v.same_team(v.me, p.id) && !v.allied(v.me, p.id))
        {
            let rival_team = v.team_of(rival.id);
            let word = (rival_team.0 >> 6) as usize;
            let bit = 1u64 << (rival_team.0 & 63);
            if (seen_teams[word] & bit) != 0 {
                continue;
            }
            seen_teams[word] |= bit;
            let mut has_visible = false;
            let mut seen_force = 0;
            for u in &self.ctx.peace_armies {
                if v.same_team(u.owner, rival.id) && u.pos.distance(site) <= 8 {
                    has_visible = true;
                    seen_force += near_power(u);
                }
            }
            if !has_visible {
                continue;
            }
            let rival_army: i32 = v
                .players
                .iter()
                .filter(|p| v.same_team(p.id, rival.id))
                .map(|p| p.army)
                .sum();
            let stronger = if rival_army >= our_army.saturating_mul(2) {
                25
            } else if rival_army > our_army {
                10
            } else {
                0
            };
            let mut border_contact = false;
            if let Some(si) = site_idx {
                legatum_core::settlement::for_each_within(v.width, v.height, si, 2, |j| {
                    if !border_contact
                        && let Some(owner) = v.tiles[j].owner
                        && v.same_team(owner, rival.id)
                    {
                        border_contact = true;
                    }
                });
            } else {
                border_contact = site.within_iter(2).any(|h| {
                    v.tile(h)
                        .and_then(|t| t.owner)
                        .is_some_and(|owner| v.same_team(owner, rival.id))
                });
            }
            let contact = border_contact
                || v.cities
                    .iter()
                    .any(|c| v.same_team(c.owner, rival.id) && c.pos.distance(site) <= 7);
            let other_war = v.players.iter().any(|p| {
                p.alive
                    && !v.same_team(p.id, rival.id)
                    && !v.same_team(p.id, v.me)
                    && v.at_war(rival.id, p.id)
            });
            // A seen patrol beside a known rival city is evidence of a border
            // force, even when most of that empire's public army is just beyond
            // our sight. Count only a sixth of that public strength as deployable.
            let force = seen_force + if contact { rival_army / 6 } else { 0 };
            let chance = (15 + stronger + if contact { 25 } else { 0 }
                - if other_war { 20 } else { 0 })
            .clamp(5, 75);
            // Fifteen is the new city's own defence: a single patrol has a
            // price, while a massed army outweighs the city's opening guard.
            let superiority = force.saturating_mul(100) / (force + our_power + 15);
            risk += chance * superiority / 100;
        }
        risk.min(45)
    }

    fn peace_army_site_score(&self, site: Hex, score: i32) -> i32 {
        score - score.max(0) * 2 * self.peace_army_site_risk(site) / 100
    }

    fn wartime_border_near_route(&self, path: &[Hex]) -> bool {
        path.iter().any(|step| {
            step.within_iter(THREAT_RADIUS)
                .any(|near| self.enemy_war_tile(near))
        })
    }

    /// Percent chance that a rival at Peace treats a free Settler as worth a surprise war: 10,
    /// or a known sniper's `snipe_read` if higher.
    pub(crate) fn peace_settler_capture_chance(&self, owner: legatum_core::PlayerId) -> i32 {
        let v = self.view();
        if v.same_team(v.me, owner) || v.allied(v.me, owner) {
            return 0;
        }
        if owner.is_barbarian() && v.barbarians_spare_me() {
            return 0;
        }
        if owner.is_barbarian() || v.at_war(v.me, owner) {
            return 100;
        }
        if !crate::opportunity::legal_declaration(v, v.team_of(owner)) {
            return 0;
        }
        // Gene `snipe_read`: an empire that has just started a war from Peace has shown the
        // whole recipe in public; its units near a Settler are a near-certain capture.
        let record = if self.recent_surprise_war(owner) {
            self.decisions.snipe_read
        } else {
            0
        };
        record.max(10)
    }

    /// Gene `snipe_read`: `owner` is a known Settler sniper. Either its team alone declared a war
    /// that is still running and took effect within the last `SNIPE_RECORD_TURNS` turns (public
    /// relations; every declaration is made from Peace, a mutual war or a war an ally joined does
    /// not count), or it has taken one of our Settlers, which it stays for the rest of the game.
    pub(crate) fn recent_surprise_war(&self, owner: legatum_core::PlayerId) -> bool {
        let v = self.view();
        self.decisions.snipe_read > 0
            && !owner.is_barbarian()
            && (self
                .opponents
                .is_some_and(|o| o.threats.settler_snipers.contains(&owner))
                || v.diplomacy.relations.iter().any(|r| {
                    r.state == legatum_core::diplomacy::RelationState::War
                        && r.declarers == [v.team_of(owner)]
                        && r.effective_turn + SNIPE_RECORD_TURNS >= v.turn
                }))
    }

    /// Gene `snipe_read`: the chance an unseen unit of a rival with a recent surprise war
    /// (`recent_surprise_war`) intercepts this trip. Its units are not in sight, so any tile
    /// of the route with an unseen tile within two hexes could hide one; a rival whose known
    /// cities and units all lie more than `SNIPE_FOG_RANGE` hexes from the route is too far
    /// to matter, and one we have never seen could be anywhere (8.9.25 India T17: the Celts
    /// met India only when its Scout took their Settler). Only public relations and our own
    /// map are read.
    pub(crate) fn snipe_fog_risk(&self, from: Hex, to: Hex) -> i32 {
        if self.decisions.snipe_read == 0 {
            return 0;
        }
        let v = self.view();
        let mut route = v
            .movement_path(v.me, UnitKind::Settler, from, to)
            .unwrap_or_default();
        route.push(from);
        if !route.iter().any(|step| {
            step.within_iter(2)
                .any(|near| v.tile(near).is_some_and(|t| !t.visible))
        }) {
            return 0;
        }
        let near_route = |h: Hex| route.iter().any(|step| step.distance(h) <= SNIPE_FOG_RANGE);
        v.players
            .iter()
            .filter(|p| {
                p.alive
                    && !v.same_team(v.me, p.id)
                    && !v.allied(v.me, p.id)
                    && !v.at_war(v.me, p.id)
                    && crate::opportunity::legal_declaration(v, p.team)
                    && self.recent_surprise_war(p.id)
            })
            .filter(|p| {
                let mut known = v
                    .cities
                    .iter()
                    .filter(|c| c.owner == p.id)
                    .map(|c| c.pos)
                    .chain(v.units.iter().filter(|u| u.owner == p.id).map(|u| u.pos))
                    .peekable();
                known.peek().is_none() || known.any(near_route)
            })
            .map(|_| self.decisions.snipe_read)
            .max()
            .unwrap_or(0)
    }

    /// Exposure along the route: an enemy at war or a barbarian in reach weighs 100, a rival
    /// able to declare a surprise war 50, a remembered threat or a camp near the route 50.
    pub(crate) fn settler_trip_risk(&self, from: Hex, to: Hex) -> i32 {
        let v = self.view();
        let near = |pos: Hex, reach: i32| {
            pos.distance(from) + pos.distance(to) <= from.distance(to) + 2 * reach
        };
        let mut risk = 0;
        for u in v
            .units
            .iter()
            .filter(|u| u.military && !v.same_team(v.me, u.owner))
        {
            let hostile = if u.owner.is_barbarian() {
                !v.barbarians_spare_me()
            } else {
                v.at_war(v.me, u.owner)
            };
            let weight = if hostile {
                100
            } else if crate::opportunity::legal_declaration(v, v.team_of(u.owner)) {
                50
            } else {
                0
            };
            let reach = if hostile {
                u.max_moves.max(u.range) + 2
            } else {
                u.max_moves.max(1) + 1
            };
            if weight > 0 && near(u.pos, reach) {
                risk += weight;
            }
        }
        for o in &self.ctx.remembered_threats {
            let moves = legatum_core::data::unit_stats(o.kind).moves;
            if near(o.pos, moves.max(1) + 1) {
                risk += 50;
            }
        }
        for camp in v
            .barbarian_camps
            .iter()
            .filter(|_| !v.barbarians_spare_me())
        {
            if near(camp.pos, 3) {
                risk += 50;
            }
        }
        risk
    }

    /// A rival could stand beside this tile after its next move and take a Settler left on
    /// it (an enemy at war or a barbarian can attack it directly).
    pub(crate) fn snipe_exposed(&self, tile: Hex) -> bool {
        let v = self.view();
        v.units.iter().any(|u| {
            u.military
                && !v.same_team(v.me, u.owner)
                && (u.owner.is_barbarian() && !v.barbarians_spare_me()
                    || !u.owner.is_barbarian()
                        && (v.at_war(v.me, u.owner)
                            || crate::opportunity::legal_declaration(v, v.team_of(u.owner))))
                && u.pos.distance(tile) <= u.max_moves.max(1) + 1
        })
    }

    pub fn plan_settlers(&mut self) {
        if self.found_now() {
            let turn = self.view().turn;
            self.campaigns
                .found_tried
                .retain(|&(_, _, t)| t + 1 >= turn);
        }
        let settlers: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Settler && !self.unit_protected_by_allocation(u.id))
            .collect();
        for s in settlers {
            self.plan_settler(s);
        }
        // Gene `rome_found_now`: no six-city cap and no wait for the opening march.
        let found_now = self.rome_found_now();
        let wants_ordinary = if found_now {
            self.rome_wants_more_cities()
        } else {
            self.ctx.own_cities.len() < 6
        };
        let colonia_actionable = found_now
            && legatum_core::goals::known_colonia_open(self.view())
            && self
                .ctx
                .own_units
                .iter()
                .any(|u| legatum_core::goals::known_colonia_founder(self.view(), u))
            && (0..self.view().tiles.len()).any(|i| {
                let h = self.ctx.hex_at(i);
                legatum_core::settlement::known_legal_site(self.view(), h)
                    && legatum_core::goals::known_colonia_site(self.view(), h)
                    && !self.enemy_war_tile(h)
            });
        if self.faction == Faction::Rome
            && (found_now || !self.rome_opening_active())
            && (wants_ordinary || colonia_actionable)
        {
            // A siege whose capture still forecasts keeps its
            // committed units; a captured city is worth more than a founded one.
            let siege = self.roman_live_siege();
            // Gene `rome_found_now`: a wounded veteran fights on only where
            // `rome_wounded_fights_on` says so. When ordinary founding stops (6 cities for
            // disabled `rome_found_now`, or 10+ cities under `found_now`), only a qualified
            // Level-3+ Colonia founder with a legal Colonia site on the map still heals.
            let v = self.view();
            let wounded = |u: &UnitView| {
                u.level >= 1
                    && (wants_ordinary
                        || (colonia_actionable && legatum_core::goals::known_colonia_founder(v, u)))
                    && u.hp < legatum_core::data::UNIT_HP
            };
            let kept: Vec<UnitId> = if found_now {
                self.ctx
                    .own_units
                    .iter()
                    .filter(|u| wounded(u) && self.rome_wounded_fights_on(u))
                    .map(|u| u.id)
                    .collect()
            } else {
                Vec::new()
            };
            let in_siege = |u: &UnitView| {
                if found_now {
                    kept.contains(&u.id)
                } else {
                    siege.as_ref().is_some_and(|(_, ids)| ids.contains(&u.id))
                }
            };
            // Before safe wounded veterans spend the turn resting (`SkipUnit`), let any
            // veteran standing in an own Castrum (`Walls`) take an affordable upgrade for the
            // instant +50 HP Castrum heal.
            if found_now {
                self.rome_castrum_upgrade_heals();
            }
            // A veteran cannot retire while wounded. Let a safe one recover before
            // ordinary military assignments spend another turn of its health.
            let healing: Vec<_> = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    wounded(u)
                        && legatum_core::data::unit_class(u.kind) == Some(UnitClass::Melee)
                        && !self.has_acted(u.id)
                        && !self.unit_protected_by_allocation(u.id)
                        && self.exposure_at(u.pos) == 0
                        && !self.defending(u.pos)
                        && !in_siege(u)
                })
                .collect();
            for u in healing {
                self.unit_order(u.id, Order::SkipUnit { unit: u.id });
            }
            // A wounded veteran is a city waiting on its health.
            // Under threat it steps out of reach rather than fighting on at low HP, unless it
            // is the last defender a threatened city has.
            let exposed: Vec<_> = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    wounded(u)
                        && legatum_core::data::unit_class(u.kind) == Some(UnitClass::Melee)
                        && !self.has_acted(u.id)
                        && !self.unit_protected_by_allocation(u.id)
                        && self.exposure_at(u.pos) > 0
                        && self.roman_unit_can_leave(u)
                        && !in_siege(u)
                })
                .collect();
            for u in exposed {
                self.retreat(u);
            }
        }
        if found_now {
            self.plan_rome_found_now();
            return;
        }
        if self.faction == Faction::Rome
            && !self.rome_opening_active()
            && self.ctx.own_cities.len() < 6
            && self
                .ctx
                .own_units
                .iter()
                .filter(|u| u.military && u.kind != UnitKind::Scout)
                .count()
                > self.ctx.own_cities.len()
        {
            // A veteran the live siege still needs stays in it; a
            // spare one (the capture forecasts without it) may found.
            let siege = self.roman_live_siege();
            let mut founders: Vec<_> = self
                .ctx
                .own_units
                .iter()
                .copied()
                .filter(|u| {
                    u.hp == legatum_core::data::UNIT_HP
                        && u.level >= 1
                        && legatum_core::data::unit_class(u.kind) == Some(UnitClass::Melee)
                        && !self.has_acted(u.id)
                        && !self.unit_protected_by_allocation(u.id)
                        && self.roman_unit_can_leave(u)
                        && siege.as_ref().is_none_or(|(city, ids)| {
                            !ids.contains(&u.id) || {
                                let rest: Vec<UnitId> =
                                    ids.iter().copied().filter(|id| *id != u.id).collect();
                                self.roman_capture_holds(city, &rest)
                            }
                        })
                })
                .collect();
            founders.sort_by_key(|u| (self.unit_keep_value(u), u.id));
            if let Some(founder) = founders.first() {
                self.roman_founder = Some(founder.id);
                self.plan_settler(founder);
            }
        }
    }

    /// Gene `roman_promotion_value`: the first promotions a siege of `attack_turns` turns
    /// should give Rome's melee units in `force`. Each attacks the city once a turn
    /// (`XP_CITY_ATTACK`), and the most experienced also takes the capture
    /// (`XP_CITY_DEFEATED`). Every one that reaches level 1 can found a city.
    pub(crate) fn roman_siege_promotions(
        &self,
        force: &[legatum_core::UnitId],
        attack_turns: i32,
    ) -> i32 {
        if self.faction != Faction::Rome
            || !self.normal_defense()
            || self.decisions.roman_promotion_value == 0
        {
            return 0;
        }
        let mut xp: Vec<i32> = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                force.contains(&u.id)
                    && u.level == 0
                    && legatum_core::data::unit_class(u.kind) == Some(UnitClass::Melee)
            })
            .map(|u| u.xp.unwrap_or(0) as i32)
            .collect();
        xp.sort_unstable_by(|a, b| b.cmp(a));
        let attacks = attack_turns.max(1) * legatum_core::data::XP_CITY_ATTACK;
        xp.iter()
            .enumerate()
            .filter(|(i, x)| {
                let capture = if *i == 0 {
                    legatum_core::data::XP_CITY_DEFEATED
                } else {
                    0
                };
                **x + attacks + capture >= legatum_core::data::PROMOTION_XP[0]
            })
            .count() as i32
    }

    /// The target and committed units of Rome's campaign while its
    /// capture forecast holds on that force.
    pub(crate) fn roman_live_siege(&self) -> Option<(legatum_core::view::CityView, Vec<UnitId>)> {
        if self.faction != Faction::Rome {
            return None;
        }
        let active = self.campaigns.active.as_ref()?;
        let v = self.view();
        let city = v.cities.iter().find(|c| c.id == active.target)?;
        (v.at_war(v.me, city.owner)
            && !v.same_team(v.me, city.owner)
            && self.roman_capture_holds(city, &active.committed))
        .then(|| (city.clone(), active.committed.clone()))
    }

    /// Whether `force` still forecasts the capture of `city` (the campaign's own tests). A
    /// visible city shot down to 0 HP falls to the first melee unit that walks in; the siege
    /// forecasts stop pricing it there, which is exactly when the veterans must stay.
    pub(crate) fn roman_capture_holds(
        &self,
        city: &legatum_core::view::CityView,
        force: &[UnitId],
    ) -> bool {
        (city.visible
            && city.hp <= 0
            && force.iter().any(|id| {
                self.ctx
                    .own_units
                    .iter()
                    .any(|u| u.id == *id && crate::composition::charges(u.kind))
            }))
            || self.campaign_can_take(city, force)
            || self.grind_forecast(city, force).is_some()
    }

    /// A Roman military founder routes and is priced as a soldier.
    pub(crate) fn roman_soldier_founder(&self, s: &UnitView) -> bool {
        s.military && self.faction == Faction::Rome
    }

    /// A veteran is worth a new city only after the threatened city's last field defender
    /// has another unit to cover it. Both promotion hunting and founding use this price.
    pub(crate) fn roman_unit_can_leave(&self, u: &UnitView) -> bool {
        !self.last_garrison_under_attack(u)
            && self.ctx.own_cities.iter().enumerate().all(|(i, city)| {
                if u.pos.distance(city.pos) > 2 || self.ctx.threat[i] == 0 {
                    return true;
                }
                let unit_power = crate::analysis::defense_power(self.view(), u)
                    .max(crate::analysis::attack_power(self.view(), u));
                self.local_defense(city) - unit_power >= self.ctx.threat[i]
            })
            && !self.ctx.own_cities.iter().any(|city| {
                self.exposed_city(city)
                    && u.pos.distance(city.pos) <= 3
                    && self
                        .ctx
                        .own_units
                        .iter()
                        .filter(|guard| {
                            guard.military
                                && guard.kind != UnitKind::Scout
                                && guard.pos.distance(city.pos) <= 3
                        })
                        .count()
                        <= 1
            })
    }

    fn plan_settler(&mut self, s: &UnitView) {
        if self.has_acted(s.id) {
            settler_note(s.id, || "already ordered before plan_settlers".into());
            return;
        }
        if self.unit_exposure_key(s, s.pos).0 > 0 {
            // Gene `found_now`: founding ends the exposure.
            if self.found_here_value(s).is_some() {
                self.found_here(s);
                return;
            }
            settler_note(s.id, || format!("exposed at {:?}: retreat", s.pos));
            if !self.retreat(s) {
                match self.ctx.nearest_own_city(s.pos).map(|c| c.pos) {
                    // As in `move_settler`: holding inside an enemy's reach loses it.
                    Some(home) if self.normal_defense() && home != s.pos => {
                        self.move_or_hold(s, home);
                    }
                    _ => {
                        self.unit_order(s.id, Order::SkipUnit { unit: s.id });
                    }
                }
            }
            return;
        }
        // A Roman veteran has already paid the combat and unit opportunity cost.
        // Once it stands on a safe, legal site, take the city now instead of
        // chasing a newly revealed higher-scoring site across the map.
        if self.faction == Faction::Rome
            && self.ctx.own_cities.len() < 6
            && self.found_here_value(s).is_some()
        {
            self.found_here(s);
            return;
        }
        let scored = self.choose_site_scored(s);
        settler_note(s.id, || format!("chosen {scored:?} from {:?}", s.pos));
        // Gene `found_now`: the search chose another tile, home or nothing; founding here
        // now is worth at least as much.
        let here = if scored.is_none_or(|(_, site)| site != s.pos) {
            self.found_here_value(s)
        } else {
            None
        };
        // Gene `found_now`: the search's site is worth only what is left once its land may be
        // gone before the Settler founds there.
        if let Some(here) = here
            && scored.is_none_or(|(value, site)| here >= self.found_now_alternative(s, value, site))
        {
            self.found_here(s);
            if let Some(trace) = &self.decision_trace {
                for row in trace.borrow_mut().iter_mut().filter(|r| {
                    r.domain == "settler_site"
                        && r.option.starts_with(&format!("unit={:?} site=", s.id))
                        && r.outcome == "selected"
                }) {
                    row.outcome = "selected_not_executed";
                    row.displaced_by = Some("found_here override".into());
                }
            }
            return;
        }
        let chosen = scored.map(|(_, h)| h);
        match chosen {
            Some(site) if site == s.pos => {
                if self.rescout_founding_site(s) {
                    settler_note(s.id, || "rescout founding site".into());
                    return;
                }
                self.settle_targets.push(site);
                // Full moves and no goto after turn 1 means it stood here last turn: most
                // likely its found order clashed with a settler we can't see (found orders
                // within 3 of each other all fail). Flip a coin so the two stop mirroring.
                let idle = s.goto.is_none() && s.moves_left >= s.max_moves;
                let wait = !self.settlement_timed_out(s)
                    && self.view().turn > 1
                    && idle
                    && self.jitter(tag::SETTLE, s.id.0 as u64, 1) == 0;
                if wait {
                    settler_note(s.id, || "coin-flip wait at site".into());
                    self.unit_order(s.id, Order::SkipUnit { unit: s.id });
                } else {
                    self.unit_order(s.id, Order::FoundCity { unit: s.id });
                }
            }
            Some(site) => {
                self.settle_targets.push(site);
                self.escort_sites.push(site);
                if self.settlement_timed_out(s)
                    && let Some((_, path)) = self.nearby_settler_route(s, site)
                {
                    self.unit_order(
                        s.id,
                        Order::MoveUnitPath {
                            unit: s.id,
                            to: site,
                            path,
                            // The route avoids settler danger: stop if blocked rather than repath into it.
                            stop_on_block: true,
                        },
                    );
                } else {
                    self.move_settler(s, site);
                }
            }
            None => {
                if let Some((ruin, path)) = self.idle_settler_ruin(s) {
                    self.unit_order(
                        s.id,
                        Order::MoveUnitPath {
                            unit: s.id,
                            to: ruin,
                            path,
                            stop_on_block: true,
                        },
                    );
                } else if let Some(home) = self.ctx.nearest_own_city(s.pos).map(|c| c.pos) {
                    self.move_settler(s, home);
                } else {
                    self.unit_order(s.id, Order::SkipUnit { unit: s.id });
                }
            }
        }
        if let Some(trace) = &self.decision_trace {
            let selected_order = self
                .orders
                .iter()
                .rev()
                .find(|order| legatum_core::rules::units::order_unit(order) == Some(s.id))
                .cloned();
            for row in trace.borrow_mut().iter_mut().filter(|r| {
                r.domain == "settler_site"
                    && r.option.starts_with(&format!("unit={:?} site=", s.id))
                    && r.outcome == "selected"
            }) {
                row.selected_order = selected_order.clone();
            }
        }
    }

    /// Gene `found_now`: the value of founding on the Settler's own tile this turn, or None
    /// when the tile is not a legal, preferred site. The site search leaves a tile out for
    /// hazards to a Settler on a trip (an enemy army within the threat radius, danger, its trip
    /// risk, exposure) and for a foreign border that could hide a city within spacing. A Settler
    /// that founds where it stands takes no trip: only the chance it is captured before the
    /// found order resolves matters (founding resolves after movement), priced per unit
    /// (`found_now_capture_percent`), and the tile must pass the site search's border verdicts
    /// (`found_now_border_risk`). What stays is the fresh city's own risk from empires at war
    /// (an ordinary camp raids only a city its scout has reported), charged on both sides of the
    /// swing (we lose it, the captor gains it).
    fn found_here_value(&self, s: &UnitView) -> Option<i32> {
        if !self.found_now() {
            return None;
        }
        let v = self.view();
        let h = s.pos;
        let gap = v.rule_experiments.min_city_gap(v.faction_of(self.ctx.me));
        let blocked = if self.enemy_war_tile(h) {
            Some("enemy war tile")
        } else if self.turns_remaining() <= 8 {
            Some("too late in the game")
        } else if self.found_now_border_risk(h) {
            Some("border risk")
        } else if !self.ctx.own_cities.is_empty() && self.active_raiding_camp_near(h) {
            Some("active barbarian camp near")
        } else if self.settle_targets.iter().any(|t| t.distance(h) <= gap) {
            Some("another settler's target")
        } else {
            // A Settler already on `h` founds this turn (turn 0), so no foreign Settler can beat
            // it to the site; any same-turn founding conflict falls through to `found_tried` next
            // turn.
            None
        };
        if let Some(why) = blocked {
            settler_note(s.id, || format!("found here: {why}"));
            return None;
        }
        // A found order here last turn failed: leave the tile to the search (and its rescout).
        if self
            .campaigns
            .found_tried
            .iter()
            .any(|&(unit, at, turn)| unit == s.id && at == h && turn + 1 == v.turn)
        {
            settler_note(s.id, || "found here: failed last turn".into());
            return None;
        }
        let Some(site) = legatum_core::settlement::settlement_site_with_basics(
            v,
            self.ctx.site_score.basics(),
            s,
            h,
            false,
        ) else {
            settler_note(s.id, || "found here: not a known legal site".into());
            return None;
        };
        // Founding resolves after movement and combat: a Settler an enemy can reach this
        // turn may be captured before it founds.
        let capture = self.found_now_capture_percent(h);
        if capture >= 100 {
            settler_note(s.id, || "found here: capturable this turn".into());
            return None;
        }
        let quality_floor = self.decisions.settler_min_site_score;
        let roman_site = self.faction == Faction::Rome && site.quality > 0;
        let site_quality = self.india_site_value(h, site.quality);
        let preferred = roman_site
            || (site_quality >= quality_floor
                && site
                    .nearest_city
                    .is_none_or(|home| home <= self.expedition_range()));
        if !preferred {
            settler_note(s.id, || {
                format!("found here: not preferred (quality {})", site.quality)
            });
            return None;
        }
        // As in `choose_site`: the Iron and Coal the site claims, and its first ring.
        let score = self.india_site_value(h, site.score)
            + 3 * crate::supply_value::site_gain_cached(v, &self.supply_demand, h)
                * self.decisions.supply_value_percent
                / 100;
        let score = self.peace_army_site_score(h, score);
        let value = score * self.settlement_productivity(h) / 100;
        let loss = self.fresh_city_loss(h);
        // Captured before it founds, or founded and then lost: either way both sides swing.
        let lost = capture + (100 - capture) * loss / 100;
        let net = value - value.max(0) * 2 * lost / 100;
        settler_note(s.id, || {
            format!("found here: value {value} capture {capture}% loss {loss}% net {net}")
        });
        (net > 0).then_some(net)
    }

    /// Percent chance a city founded at `h` this turn falls to the visible attack: the at-war
    /// military of empires that can reach it by next turn against a new city's defence.
    /// Barbarians are left out: an ordinary camp raids only a city its scout has reported.
    pub(crate) fn fresh_city_loss(&self, h: Hex) -> i32 {
        let v = self.view();
        let pressure: i32 = self
            .ctx
            .threat_units
            .iter()
            .filter(|e| {
                e.military
                    && e.kind != UnitKind::Scout
                    && !e.owner.is_barbarian()
                    && v.at_war(self.ctx.me, e.owner)
                    && e.pos.distance(h) <= e.max_moves.max(1) + e.range.max(1)
            })
            .map(|e| crate::analysis::offense_power(v, e))
            .sum();
        if pressure <= 0 {
            return 0;
        }
        let defense = legatum_core::combat::city_defense_for_rules(
            v.rule_experiments,
            v.faction_of(self.ctx.me),
            1,
            false,
            0,
            legatum_core::data::CITY_HP,
            v.era_of(self.ctx.me),
        )
        .total
        .max(0)
            * legatum_core::data::CITY_HP
            / legatum_core::data::UNIT_HP;
        ((pressure - defense).max(0) * 100 / pressure).min(100)
    }

    /// Gene `found_now` is on for this (Normal) planner.
    fn found_now(&self) -> bool {
        self.decisions.found_now > 0 && self.normal_defense()
    }

    /// Gene `found_now`: percent chance a Settler founding on `h` this turn is captured first
    /// (founding resolves after movement), the highest over the foreign military that can
    /// reach `h` this turn. Read from the public rules (`rules/barbarians.rs`): a barbarian
    /// raider takes a lone civilian within its moves, a camp's Scout only wanders and reports
    /// (its random wander could still end on the tile), and its guard holds the camp tile.
    fn found_now_capture_percent(&self, h: Hex) -> i32 {
        /// A barbarian Scout's random wander ending on the Settler's tile.
        const BARBARIAN_SCOUT_CAPTURE: i32 = 5;
        let v = self.view();
        v.units
            .iter()
            .filter(|u| {
                u.military
                    && !v.same_team(v.me, u.owner)
                    && !v.allied(v.me, u.owner)
                    && u.pos.distance(h) <= self.turn_moves(u)
                    && self.ctx.reachable(u.pos, h)
            })
            .map(|u| {
                if u.owner.is_barbarian() {
                    if v.barbarians_spare_me() || v.barbarian_camps.iter().any(|c| c.pos == u.pos) {
                        0
                    } else if u.kind == UnitKind::Scout {
                        BARBARIAN_SCOUT_CAPTURE
                    } else {
                        100
                    }
                } else if v.at_war(v.me, u.owner) {
                    100
                } else if crate::opportunity::legal_declaration(v, v.team_of(u.owner)) {
                    self.peace_settler_capture_chance(u.owner)
                } else {
                    0
                }
            })
            .max()
            .unwrap_or(0)
    }

    /// Gene `found_now`: the site search's border verdicts on `h` (the 8.9.24 Swiss T145
    /// rejection): a remembered foreign border no known city explains, or a visible one
    /// that could hide a city within spacing (only an unexplained one with `border_explained`).
    fn found_now_border_risk(&self, h: Hex) -> bool {
        let Some(i) = self.view().index(h) else {
            return true;
        };
        let visible = if self.decisions.border_explained > 0 {
            self.unexplained_border_risks
                .get_or_init(|| unexplained_border_risks(self.view()))[i]
        } else {
            legatum_core::settlement::border_city_risks(self.view())[i]
        };
        visible || self.remembered_border_risks()[i]
    }

    /// Gene `found_now`: the value of the search's choice `site`, worth `value`, less the chance
    /// its land is gone before the Settler founds there (`site_claim_percent`).
    fn found_now_alternative(&self, s: &UnitView, value: i32, site: Hex) -> i32 {
        if !self.found_now() || site == s.pos {
            return value;
        }
        let moves = s.max_moves.max(1);
        let turns = (s.pos.distance(site) + moves - 1) / moves;
        let claim = self.site_claim_percent(site, turns);
        let left = value - value.max(0) * claim / 100;
        settler_note(s.id, || {
            format!("found now: {site:?} in {turns} turns claim {claim}% value {value} -> {left}")
        });
        left
    }

    /// Gene `found_now`: percent chance the land at `site` is taken before a Settler arriving in
    /// `turns` turns founds there: 50 for a visible foreign Settler that can get within its
    /// city gap of the site by then, and for every other empire whose nearest known city lies
    /// within a Settler's reach of it (twice its city gap plus 2), the
    /// gene's percent a turn times `(reach + 1 - d) / reach`, over `turns + 1` turns.
    /// Only units and cities in our view count.
    pub(crate) fn site_claim_percent(&self, site: Hex, turns: i32) -> i32 {
        let v = self.view();
        let window = turns.max(0) + 1;
        let settler = v.units.iter().any(|u| {
            u.kind == UnitKind::Settler
                && !v.same_team(v.me, u.owner)
                && u.pos.distance(site)
                    <= self.turn_moves(u) * window
                        + v.rule_experiments.min_city_gap(v.faction_of(u.owner))
        });
        let mut nearest: std::collections::BTreeMap<legatum_core::PlayerId, i32> =
            std::collections::BTreeMap::new();
        for c in v
            .cities
            .iter()
            .filter(|c| !c.owner.is_barbarian() && !v.same_team(v.me, c.owner))
        {
            let d = c.pos.distance(site);
            nearest
                .entry(c.owner)
                .and_modify(|n| *n = (*n).min(d))
                .or_insert(d);
        }
        let per_turn: i32 = nearest
            .iter()
            .map(|(&owner, &d)| {
                let reach = 2 * v.rule_experiments.min_city_gap(v.faction_of(owner)) + 2;
                if d > reach {
                    0
                } else {
                    self.decisions.found_now * (reach + 1 - d) / reach
                }
            })
            .sum();
        (i32::from(settler) * 50 + per_turn * window).min(100)
    }

    /// Gene `found_now`: found on the Settler's own tile now, remembering the order so a
    /// failed found (an unseen city within spacing) is not repeated next turn.
    fn found_here(&mut self, s: &UnitView) {
        settler_note(s.id, || "found here".into());
        let turn = self.view().turn;
        self.campaigns
            .found_tried
            .retain(|&(unit, _, t)| unit != s.id && t + 1 >= turn);
        self.campaigns.found_tried.push((s.id, s.pos, turn));
        self.settle_targets.push(s.pos);
        self.unit_order(s.id, Order::FoundCity { unit: s.id });
    }

    /// Founding a city is worth more than a one-off reward. If no site is available, however,
    /// a Settler can collect an uncontested ruin instead of waiting at home. The route is the
    /// same two-turn, danger-free one we require for a short founding trip.
    fn idle_settler_ruin(&self, s: &UnitView) -> Option<(Hex, Vec<Hex>)> {
        self.ctx
            .frontier
            .iter()
            .copied()
            .filter(|h| {
                self.view()
                    .tile(*h)
                    .is_some_and(|t| t.ruin && t.owner == Some(self.view().me))
            })
            .filter_map(|h| {
                let (turns, path) = self.nearby_settler_route(s, h)?;
                let value = self.decisions.ruin_bonus - 15 * turns - 5;
                (value > 0).then_some((value, h, path))
            })
            .max_by_key(|(value, h, _)| (*value, std::cmp::Reverse(*h)))
            .map(|(_, h, path)| (h, path))
    }

    pub(crate) fn settlement_timed_out(&self, s: &UnitView) -> bool {
        s.created_turn.is_some_and(|created| {
            self.view().turn.saturating_sub(created) >= self.decisions.settle_patience as u32
        })
    }

    /// A known, safe route arriving within two movement phases. Sum elapsed turns,
    /// not just path costs: a 1/2/1-cost route takes three turns at two moves/turn.
    fn nearby_settler_route(&self, s: &UnitView, to: Hex) -> Option<(i32, Vec<Hex>)> {
        if s.pos.distance(to) > 2 * s.max_moves.max(1) {
            return None;
        }
        // find_path reads only the map's geometry.
        let path = find_path(self.movement_map(), s.pos, to, |h| {
            let i = self.view().index(h)?;
            self.ctx.move_cost_light(h).filter(|_| {
                !self.enemy_war_tile(h)
                    && !self.ctx.settler_danger[i]
                    && !self.ctx.hostile_at[i]
                    && !self.ctx.neutral_at[i]
                    && !self
                        .view()
                        .units
                        .iter()
                        .any(|u| u.id != s.id && !u.military && u.pos == h)
            })
        })?;
        let mut turns = i32::from(!path.is_empty());
        let mut moves = s.max_moves;
        for h in &path {
            let cost = self.ctx.move_cost_light(*h)?;
            if !can_step(moves, s.max_moves, cost) {
                turns += 1;
                moves = s.max_moves;
            }
            if turns > 2 || !can_step(moves, s.max_moves, cost) {
                return None;
            }
            moves = (moves - cost).max(0);
        }
        Some((turns, path))
    }

    /// Do not cut a commitment short for land that will be rejected again as soon
    /// as this route brings a remembered foreign border back into sight. Reuse the
    /// shared border inference, limited to known borders along this short route;
    /// distant remembered claims must not rule out a safe nearby fallback.
    fn route_reveals_settlement_risk(&self, site: Hex, path: &[Hex]) -> bool {
        use legatum_core::data::CITY_WORK_RADIUS as BORDER_RADIUS;
        let v = self.view();
        let gap = v.rule_experiments.min_city_gap(v.faction_of(self.ctx.me));
        path.iter().any(|step| {
            step.within_iter(legatum_core::data::UNIT_SIGHT)
                .filter(|border| {
                    v.tile(*border).is_some_and(|tile| {
                        tile.explored && tile.owner.is_some_and(|owner| owner != self.ctx.me)
                    })
                })
                .any(|border| {
                    border.within_iter(BORDER_RADIUS).any(|center| {
                        center.distance(site) <= gap
                            && v.tile(center).is_some_and(|tile| {
                                !tile.visible
                                    && tile
                                        .terrain
                                        .is_none_or(|t| t.is_land() && t.move_cost().is_some())
                            })
                            && v.cities.iter().all(|c| c.pos.distance(center) > gap)
                    })
                })
        })
    }

    /// Keep land-only route searches optimistic under fog, including Swiss passes.
    fn settler_land_cost(&self, s: &UnitView, h: Hex) -> Option<i32> {
        let view = self.view();
        if let Some(tile) = view.tile(h)
            && !view.passage_allowed(s.owner, s.kind, tile.owner)
        {
            return None;
        }
        let map = self.movement_map();
        if map.get(h)?.terrain == legatum_core::Terrain::Mountains
            || (view.can_cross_ocean(s.owner) && !map.get(h)?.terrain.is_land())
        {
            view.tile_move_cost_for(s.owner, h)
        } else {
            map.move_cost(h)
        }
    }

    /// Only issue a destination-only order when its ordinary route is safe. Confirm
    /// detours with stop-on-block so core retains the goal without unsafe rerouting.
    pub(crate) fn move_settler(&mut self, s: &UnitView, to: Hex) {
        let map = self.movement_map();
        let otherwise_safe = |h| {
            self.view().index(h).is_some_and(|i| {
                !self.enemy_war_tile(h)
                    && !self.ctx.settler_danger[i]
                    && !self.ctx.hostile_at[i]
                    && !self.ctx.neutral_at[i]
                    && self.ctx.move_cost_light(h).is_some()
                    && !self
                        .view()
                        .units
                        .iter()
                        .any(|u| u.id != s.id && !u.military && u.pos == h)
            })
        };
        let safe = otherwise_safe;
        // The movement map reads an unexplored tile as Grassland, but core refuses a route over
        // land the empire has not explored, so a Settler's route stays on known tiles.
        let ordinary = find_path(map, s.pos, to, |h| {
            self.settler_land_cost(s, h).filter(|_| {
                self.view().index(h).is_some_and(|i| {
                    !self.enemy_war_tile(h)
                        && !self.ctx.hostile_at[i]
                        && self.view().tiles[i].terrain.is_some()
                })
            })
        });
        let danger_nearby = s.pos.within_iter(s.max_moves).any(|h| {
            self.view()
                .index(h)
                .is_some_and(|i| self.ctx.settler_danger[i])
        });
        if !danger_nearby && let Some(path) = ordinary.filter(|path| path.iter().all(|h| safe(*h)))
        {
            if self.at_war() && self.wartime_border_near_route(&path) {
                self.unit_order(
                    s.id,
                    Order::MoveUnitPath {
                        unit: s.id,
                        to,
                        path,
                        stop_on_block: true,
                    },
                );
                return;
            }
            // A no-route failure clears goto without spending movement. The route can
            // still look open in remembered territory, so repeating a destination-only
            // order may never take even its first safe step. Confirm the known route:
            // the engine checks each step as it arrives, letting us reconnoitre the
            // obstruction. Keep the settlement goal as `to`, not a temporary waypoint.
            // All evidence is in PlayerView, so recovery also works with a fresh brain.
            let stationary = s.goto.is_none() && s.moves_left >= s.max_moves;
            let remembered_route = path
                .iter()
                .any(|h| self.view().tile(*h).is_some_and(|tile| !tile.visible));
            if s.max_moves > 0 && (stationary || !s.path.is_empty()) && remembered_route {
                self.unit_order(
                    s.id,
                    Order::MoveUnitPath {
                        unit: s.id,
                        to,
                        path,
                        stop_on_block: false,
                    },
                );
            } else {
                self.move_or_hold(s, to);
            }
        } else if let Some(path) = find_path(map, s.pos, to, |h| {
            self.ctx
                .move_cost_light(h)
                .filter(|_| safe(h) && self.view().tile(h).is_some_and(|t| t.terrain.is_some()))
        })
        .filter(|path| !path.is_empty())
        {
            // Adjacent waypoints clear goto on arrival, losing choose_site's commitment
            // bonus. Competing sites can then send a settler around the same circuit
            // forever. Keep the destination while committing every safe detour step,
            // and require a new planning decision if that constrained route is blocked.
            self.unit_order(
                s.id,
                Order::MoveUnitPath {
                    unit: s.id,
                    to,
                    path,
                    stop_on_block: true,
                },
            );
        } else if self.normal_defense()
            && self.snipe_exposed(s.pos)
            && let Some(home) = self
                .ctx
                .nearest_own_city(s.pos)
                .map(|c| c.pos)
                .filter(|h| *h != s.pos && self.ctx.reachable(s.pos, *h))
        {
            // Normal avoids every tile a rival could reach, so a Settler caught inside that
            // reach finds no safe route and would hold there, beside the army that can take
            // it, turn after turn. Standing still is the worst choice: head home.
            self.move_or_hold(s, home);
        } else {
            self.unit_order(s.id, Order::SkipUnit { unit: s.id });
        }
    }

    /// Retreat from an immediate threat while still keeping the route out of known enemy land.
    /// Unlike an expansion trip, an escape may cross the ordinary settler danger map.
    pub(crate) fn retreat_settler(&mut self, s: &UnitView, to: Hex) {
        let map = self.movement_map();
        let enterable = |h| {
            self.settler_land_cost(s, h).filter(|_| {
                self.view().index(h).is_some_and(|i| {
                    !self.enemy_war_tile(h)
                        && !self.ctx.hostile_at[i]
                        && !self.ctx.neutral_at[i]
                        && self.view().tiles[i].terrain.is_some()
                })
            })
        };
        let route = find_path(map, s.pos, to, enterable);
        let engine_route = find_path(map, s.pos, to, |h| {
            self.settler_land_cost(s, h).filter(|_| {
                self.view()
                    .index(h)
                    .is_some_and(|i| !self.ctx.hostile_at[i] && !self.ctx.neutral_at[i])
            })
        });
        if engine_route
            .as_ref()
            .is_some_and(|path| path.iter().all(|h| !self.enemy_war_tile(*h)))
        {
            if self.at_war()
                && engine_route
                    .as_ref()
                    .is_some_and(|path| self.wartime_border_near_route(path))
            {
                if let Some(path) = engine_route.filter(|path| !path.is_empty()) {
                    self.unit_order(
                        s.id,
                        Order::MoveUnitPath {
                            unit: s.id,
                            to,
                            path,
                            stop_on_block: true,
                        },
                    );
                } else {
                    self.unit_order(s.id, Order::SkipUnit { unit: s.id });
                }
            } else {
                self.move_or_hold(s, to);
            }
        } else if let Some(path) = route.filter(|path| !path.is_empty()) {
            self.unit_order(
                s.id,
                Order::MoveUnitPath {
                    unit: s.id,
                    to,
                    path,
                    stop_on_block: true,
                },
            );
        } else {
            self.unit_order(s.id, Order::SkipUnit { unit: s.id });
        }
    }

    /// A stationary settler may have tried founding beside a city just outside its sight
    /// radius (city spacing is three, sight is two). Check that border from one step closer
    /// instead of repeating the same failed order forever. This uses only observed borders
    /// and fog, never the actual hidden city or the engine's private rejection reason.
    fn rescout_founding_site(&mut self, s: &UnitView) -> bool {
        if self.ctx.own_cities.is_empty() || s.goto.is_some() || s.moves_left < s.max_moves {
            return false;
        }
        let borders: Vec<_> = s
            .pos
            .within_iter(2)
            .filter(|h| {
                self.view()
                    .tile(*h)
                    .is_some_and(|t| t.owner.is_some_and(|o| o != self.ctx.me))
            })
            .collect();
        let gap = self
            .view()
            .rule_experiments
            .min_city_gap(self.view().faction_of(self.ctx.me));
        let unseen: Vec<_> = s
            .pos
            .ring(gap)
            .into_iter()
            .filter(|h| {
                // The target need not be explored or passable: only the step toward it
                // below must be known land. Unexplored tiles can hide the blocking city.
                self.view().tile(*h).is_some_and(|t| !t.visible)
                    && borders.iter().any(|b| b.distance(*h) == 1)
            })
            .collect();
        let step = s
            .pos
            .neighbors()
            .into_iter()
            .filter(|h| {
                self.ctx.move_cost_light(*h).is_some()
                    && !self.enemy_war_tile(*h)
                    && !self.ctx.settler_danger[self.view().index(*h).expect("known tile")]
                    && !self.ctx.hostile_at[self.view().index(*h).expect("known tile")]
            })
            .filter_map(|h| {
                let reveals = unseen
                    .iter()
                    .filter(|u| u.distance(h) <= legatum_core::data::UNIT_SIGHT)
                    .count();
                (reveals > 0).then_some((std::cmp::Reverse(reveals), h))
            })
            .min()
            .map(|(_, h)| h);
        if let Some(to) = step {
            self.move_or_hold(s, to);
            true
        } else {
            false
        }
    }

    /// Whether a visible foreign Settler `u` can legally found a city on its current tile.
    fn foreign_settler_can_found_here(&self, u: &UnitView, their_gap: i32) -> bool {
        let v = self.view();
        let Some(t) = v.tile(u.pos) else {
            return false;
        };
        if !t.explored || t.wonder.is_some() {
            return false;
        }
        let Some(terrain) = t.terrain else {
            return false;
        };
        let our_gap = v.rule_experiments.min_city_gap(v.faction_of(self.ctx.me));
        if their_gap >= our_gap && v.city_gap_blocked.contains(&u.pos) {
            return false;
        }
        legatum_core::settlement::legal_site(
            u.owner,
            their_gap,
            terrain,
            t.owner,
            u.pos,
            v.cities.iter().map(|c| c.pos),
        )
    }

    /// Minimum turns for a visible foreign Settler `u` to reach `target` through known passable
    /// terrain (bounded by `max_turns`), or `None` if known barriers make `target` unreachable
    /// within `max_turns`.
    ///
    /// Explored impassable tiles (e.g. Mountains, unembarked Water) and closed borders block the
    /// path; unexplored tiles are treated optimistically as 1-cost land so fog never hides a
    /// rival approach. If `u` is already embarked on water, water tiles remain passable for it.
    fn foreign_settler_travel_turns(
        &self,
        u: &UnitView,
        target: Hex,
        max_turns: i32,
    ) -> Option<i32> {
        if u.pos == target {
            return Some(0);
        }
        if max_turns <= 0 {
            return None;
        }
        let v = self.view();
        let moves = self.turn_moves(u).max(1);
        let limit = max_turns.saturating_mul(moves);
        let embarked = v
            .tile(u.pos)
            .and_then(|t| t.terrain)
            .is_some_and(|t| !t.is_land());
        let mut dist: std::collections::BTreeMap<Hex, i32> = std::collections::BTreeMap::new();
        let mut open = std::collections::BinaryHeap::new();
        dist.insert(u.pos, 0);
        open.push(std::cmp::Reverse((0i32, u.pos)));
        while let Some(std::cmp::Reverse((d, pos))) = open.pop() {
            if pos == target {
                return Some((d + moves - 1) / moves);
            }
            if d > dist[&pos] {
                continue;
            }
            for next_pos in pos.neighbors() {
                let Some(t) = v.tile(next_pos) else {
                    continue;
                };
                if t.explored && !v.passage_allowed(u.owner, u.kind, t.owner) {
                    continue;
                }
                let step_cost = if !t.explored {
                    1
                } else if let Some(cost) = v.tile_move_cost_for(u.owner, next_pos) {
                    cost
                } else if embarked && t.terrain.is_some_and(|ter| !ter.is_land()) {
                    1
                } else {
                    continue;
                };
                let step_cost = step_cost.min(moves);
                let remaining = moves - d % moves;
                let next_d = d + if step_cost > remaining {
                    remaining + step_cost
                } else {
                    step_cost
                };
                if next_d <= limit && dist.get(&next_pos).is_none_or(|&best| next_d < best) {
                    dist.insert(next_pos, next_d);
                    open.push(std::cmp::Reverse((next_d, next_pos)));
                }
            }
        }
        None
    }

    /// Whether a visible foreign Settler can claim or contest `h` at least as fast as our Settler
    /// (arriving at `h` in `our_turns` turns).
    ///
    /// A Settler already on `h` (`our_turns == 0`) founds this turn, so no rival can beat it.
    /// Otherwise, a foreign Settler within city-spacing distance that can legally found where it
    /// stands can claim the zone this turn (`0` turns), beating any Settler still in transit;
    /// if it must move first, we compare its terrain-aware arrival turns to `h` against ours
    /// (`their_turns <= our_turns`).
    fn foreign_settler_beats_us(&self, h: Hex, our_turns: i32) -> bool {
        if our_turns <= 0 {
            return false;
        }
        let v = self.view();
        let our_gap = v.rule_experiments.min_city_gap(v.faction_of(self.ctx.me));
        v.units.iter().any(|u| {
            if u.owner == self.ctx.me || u.kind != UnitKind::Settler {
                return false;
            }
            let their_gap = v.rule_experiments.min_city_gap(v.faction_of(u.owner));
            let their_dist = u.pos.distance(h);
            if their_dist > our_gap.max(their_gap) {
                return false;
            }
            let their_turns = if self.foreign_settler_can_found_here(u, their_gap) {
                0
            } else {
                let Some(turns) = self.foreign_settler_travel_turns(u, h, our_turns) else {
                    return false;
                };
                turns
            };
            let block_gap = if their_turns < our_turns {
                our_gap
            } else {
                our_gap.max(their_gap)
            };
            their_dist <= block_gap && their_turns <= our_turns
        })
    }

    /// The best reachable site for this settler, trading site quality against travel time.
    #[cfg(test)]
    pub fn choose_site(&self, s: &UnitView) -> Option<Hex> {
        self.choose_site_scored(s).map(|(_, h)| h)
    }

    /// `choose_site` with the chosen site's value.
    fn choose_site_scored(&self, s: &UnitView) -> Option<(i32, Hex)> {
        let ctx = &self.ctx;
        let gap = self
            .view()
            .rule_experiments
            .min_city_gap(self.view().faction_of(ctx.me));
        // Shared, fog-safe suitability; Normal also values initial productivity. The AI additionally
        // requires a route around remembered hazards, which only the planner tracks.
        let at_war = self.at_war();
        // A Roman veteran is a soldier, not a civilian to be captured on the road, so the
        // Settler's danger detours do not apply to it.
        let spearman = self.roman_soldier_founder(s);
        let field = if spearman {
            ctx.distance_field(s.pos, true)
        } else if at_war {
            let mut blocked = ctx.settler_danger.clone();
            for (i, blocked) in blocked.iter_mut().enumerate() {
                *blocked |= self.enemy_war_tile(ctx.hex_at(i));
            }
            ctx.distance_field_avoiding(s.pos, true, Some(&blocked))
        } else {
            ctx.settler_distance_field(s.pos)
        };
        let first_city = ctx.own_cities.is_empty();
        let mut best: Option<(i32, Hex)> = None;
        let mut fallback: Option<(i32, Hex)> = None;
        let remembered_risk = self.remembered_border_risks();
        let timed_out = self.settlement_timed_out(s);
        let mut timeout_best = None;
        let mut risky: Option<(i32, i32, Hex)> = None;
        // Gene `fallback_risk`: the preferred site dropped for trip risk with the least of it.
        let mut dropped_for_risk: Option<(i32, i32, Hex)> = None;
        // Diagnostics only: a second tile whose verdict is recorded ("probe tile").
        let probe = settler_probe(s.id);
        let mut probe_seen = false;
        // Gene `border_explained`: border-risk sites come back flagged, and only a border no
        // known city explains still rules one out.
        let explained = self.decisions.border_explained > 0;
        let unexplained_risk: &[bool] = if explained {
            self.unexplained_border_risks
                .get_or_init(|| unexplained_border_risks(self.view()))
        } else {
            &[]
        };
        let candidates = if explained {
            settlement_candidates_with_risky(self.view(), self.ctx.site_score.basics(), s)
        } else {
            settlement_candidates_with(
                self.view(),
                self.ctx.site_score.basics(),
                s,
                &self.settle_targets,
            )
        };
        for mut site in candidates {
            let site_option = || format!("unit={:?} site={:?}", s.id, site.pos);
            if site.border_risk
                && self
                    .view()
                    .index(site.pos)
                    .is_none_or(|i| unexplained_risk[i])
            {
                if self.decision_trace.is_some() {
                    let mut row =
                        crate::DecisionOption::new("settler_site", site_option(), "gated_out");
                    row.gate = Some("unexplained border risk".into());
                    self.note_option(row);
                }
                continue;
            }
            let Some(turns) = site.travel_turns else {
                if self.decision_trace.is_some() {
                    let mut row =
                        crate::DecisionOption::new("settler_site", site_option(), "gated_out");
                    row.gate = Some("no route".into());
                    self.note_option(row);
                }
                if probe == Some(site.pos) {
                    probe_seen = true;
                    settler_note(s.id, || "probe tile not a candidate: no route".into());
                }
                continue;
            };
            // Iron and Coal this site would claim are worth the Forges and Factories their
            // supply would put to work, at the site score's 3 points per Production.
            site.score += 3
                * crate::supply_value::site_gain_cached(self.view(), &self.supply_demand, site.pos)
                * self.decisions.supply_value_percent
                / 100;
            let h = site.pos;
            site.score = self.peace_army_site_score(h, site.score + self.mission_site(h));
            let i = self.view().index(h).expect("known site");
            let here = h == s.pos;
            let label = if here {
                Some("own tile")
            } else if probe == Some(h) {
                Some("probe tile")
            } else {
                None
            };
            if probe == Some(h) {
                probe_seen = true;
                settler_note(s.id, || {
                    format!(
                        "probe tile candidate: score {} quality {:?} travel {turns} nearest city {:?}",
                        site.score,
                        ctx.site_score.get(i),
                        site.nearest_city
                    )
                });
            }
            let blocked = if field[i] == UNREACHABLE {
                Some("unreachable")
            } else if self.enemy_war_tile(h) {
                Some("enemy war tile")
            } else if self.enemy_army_near(h) {
                Some("enemy army near")
            } else if remembered_risk[i] {
                Some("remembered border risk")
            } else if ctx.in_danger(h) {
                Some("in danger")
            } else if ctx.settler_danger[i] && !spearman {
                Some("settler danger")
            } else if site.threats > 0 {
                Some("site threats")
            } else if !first_city && self.active_raiding_camp_near(h) {
                Some("active barbarian camp near")
            } else if self.settle_targets.iter().any(|t| t.distance(h) <= gap) {
                Some("another settler's target")
            } else if self.foreign_settler_beats_us(h, turns) {
                Some("foreign settler near")
            } else if !first_city && turns + 8 >= self.turns_remaining() {
                Some("too late in the game")
            } else {
                None
            };
            if let Some(why) = blocked {
                if self.decision_trace.is_some() {
                    let mut row =
                        crate::DecisionOption::new("settler_site", site_option(), "gated_out");
                    row.gate = Some(why.into());
                    self.note_option(row);
                }
                if let Some(label) = label {
                    settler_note(s.id, || format!("{label} rejected: {why}"));
                }
                continue;
            }
            if timed_out
                && let Some((arrival, path)) = self.nearby_settler_route(s, h)
                && !self.route_reveals_settlement_risk(h, &path)
            {
                // A nearby safe site overrides distant-site hysteresis and faction
                // detours. Still evaluate normal travel below: a crowded homeland
                // may have no legal site within two turns, and returning home then
                // would trap the settler forever.
                let value = site.score * self.settlement_productivity(h) / (100 * (arrival + 1));
                if timeout_best.is_none_or(|(b, _)| value > b) {
                    timeout_best = Some((value, h));
                }
            }
            if s.goto == Some(h) && Self::stuck(s) {
                if self.decision_trace.is_some() {
                    let mut row =
                        crate::DecisionOption::new("settler_site", site_option(), "gated_out");
                    row.gate = Some("stuck on current route".into());
                    self.note_option(row);
                }
                if let Some(label) = label {
                    settler_note(s.id, || format!("{label} rejected: stuck"));
                }
                continue;
            }
            // A trained settler has already spent a citizen and a city's production. When
            // no preferred site remains (a rival took it, or war closed the approach), a
            // modest safe site nearby still adds a city, territory and a milestone step;
            // holding the settler at home forever also blocks the next one.
            // A border-risk site the gene `border_explained` lets in has no `site_score`.
            let quality = if site.border_risk {
                ctx.site_score.basics().legal_base_score(self.view(), i)
            } else {
                ctx.site_score.get(i)
            }
            .map(|q| self.india_site_value(h, q));
            // Rome cannot train Settlers. A spare veteran or a captured Settler
            // is already a paid-for city if it can reach safe land. The ordinary
            // quality and capital-distance floors can strand either of them.
            let roman_founder = self.faction == Faction::Rome;
            let preferred = first_city
                || (roman_founder && site.score > 0 && turns <= 10)
                || (quality.is_some_and(|score| score >= self.decisions.settler_min_site_score)
                    && site
                        .nearest_city
                        .is_none_or(|home| home <= self.expedition_range()));
            if !preferred {
                if self.decision_trace.is_some() {
                    let mut row =
                        crate::DecisionOption::new("settler_site", site_option(), "gated_out");
                    row.gate = Some(format!(
                        "site score below {} or nearest city beyond {} (fallback considered separately)",
                        self.decisions.settler_min_site_score,
                        self.decisions.settler_max_site_distance
                    ));
                    self.note_option(row);
                }
                let safe_score = site.score;
                if let Some(label) = label {
                    settler_note(s.id, || {
                        format!(
                            "{label} not preferred (score {} min {}, nearest city {:?} max {}): fallback {safe_score}",
                            quality.unwrap_or(0),
                            self.decisions.settler_min_site_score,
                            site.nearest_city,
                            self.decisions.settler_max_site_distance
                        )
                    });
                }
                if safe_score > 0 && turns <= 8 && fallback.is_none_or(|(b, _)| safe_score > b) {
                    fallback = Some((safe_score, h));
                }
                continue;
            }
            let mut value = self.india_site_value(h, site.score) * self.settlement_productivity(h)
                / 100
                - turns * self.decisions.settler_travel_penalty;
            if roman_founder && s.kind != UnitKind::Settler {
                // Each travel turn keeps a proven founder in the field, unable to
                // replace itself with a city's production. Prefer a nearby legal
                // site over a distant marginally richer one.
                value -= turns * 30;
            }
            value += self.site_strategy_value(h, value, s);
            if self.normal_defense() && !first_city && !spearman {
                // Retain the established two-seat policy used by the paired duel.
                let legacy_risk = self.settler_trip_risk(s.pos, h);
                if legacy_risk >= self.decisions.settler_risk_avoid {
                    if let Some(label) = label {
                        settler_note(s.id, || {
                            format!("{label} rejected: legacy risk {legacy_risk}")
                        });
                    }
                    if !at_war && risky.is_none_or(|(r, b, _)| (legacy_risk, -value) < (r, -b)) {
                        risky = Some((legacy_risk, value, h));
                    }
                    if dropped_for_risk.is_none_or(|(r, b, _)| (legacy_risk, -value) < (r, -b)) {
                        dropped_for_risk = Some((legacy_risk, value, h));
                    }
                    continue;
                }
                value -= value.max(0) * legacy_risk / 250;
            }
            // Commit to the site already on the way to. Fog reveals and hides the same
            // hazard as the settler walks, and the travel discount shifts with every step;
            // without hysteresis two sites can trade places each turn and the settler
            // walks back and forth for the rest of the game. A site that turns unsafe or
            // illegal is still dropped by the filters above.
            if s.goto == Some(h) {
                value = value * self.decisions.settler_commit_percent / 100
                    + self.decisions.settler_commit_bonus;
            }
            if let Some(label) = label {
                settler_note(s.id, || {
                    format!("{label} value {value} (score {})", site.score)
                });
            }
            if best.is_none_or(|(b, _)| value > b) {
                best = Some((value, h));
            }
            if self.decision_trace.is_some() {
                let mut row = crate::DecisionOption::new(
                    "settler_site",
                    site_option(),
                    "considered_rejected",
                );
                row.score = Some(i64::from(value));
                self.note_option(row);
            }
        }
        if let Some(p) = probe.filter(|_| !probe_seen) {
            settler_note(s.id, || {
                let why = legatum_core::settlement::site_blocker(self.view(), p).map_or_else(
                    || "foreign border could hide a city".to_string(),
                    |b| format!("{b:?}"),
                );
                format!(
                    "probe tile not a candidate: {why}{}",
                    self.border_risk_note(p)
                )
            });
        }
        settler_note(s.id, || {
            format!(
                "timeout {timeout_best:?} best {best:?} fallback {fallback:?} risky {risky:?} at_war {at_war}"
            )
        });
        // The planner takes its best site, even if its score is negative.
        let preferred_choice = timeout_best.or(best);
        // Far fallbacks are checked for the trip risk the preferred sites were dropped for;
        // a fallback no safer than the least risky of them loses to it.
        let fallback = match (preferred_choice, fallback, dropped_for_risk) {
            (None, Some((_, site)), Some((dropped_risk, value, near)))
                if self.normal_defense() && !first_city =>
            {
                let fallback_risk = self.settler_trip_risk(s.pos, site);
                settler_note(s.id, || {
                    format!(
                        "fallback {site:?} trip risk {fallback_risk} against {near:?} dropped at {dropped_risk}"
                    )
                });
                if fallback_risk >= dropped_risk {
                    Some((value - value.max(0) * dropped_risk.min(250) / 250, near))
                } else {
                    fallback
                }
            }
            _ => fallback,
        };
        // The ordinary quality floor favors a preferred site even over a higher-valued
        // fallback. A Peace army can erase that quality edge; compare the priced
        // alternatives when the preferred site's Peace exposure is real.
        let chosen =
            if preferred_choice.is_some_and(|(_, site)| self.peace_army_site_risk(site) > 0) {
                match (preferred_choice, fallback) {
                    (Some(preferred), Some(fallback))
                        if fallback.0 > preferred.0
                            && self.peace_army_site_risk(fallback.1)
                                < self.peace_army_site_risk(preferred.1) =>
                    {
                        Some(fallback)
                    }
                    (preferred, fallback) => preferred.or(fallback),
                }
            } else {
                preferred_choice.or(fallback)
            };
        let chosen = chosen.or(if at_war {
            None
        } else {
            risky.map(|(_, value, site)| (value, site))
        });
        if let Some(trace) = &self.decision_trace {
            let mut trace = trace.borrow_mut();
            let prefix = format!("unit={:?} site=", s.id);
            let mut scores: Vec<i64> = trace
                .iter()
                .filter(|r| r.domain == "settler_site" && r.option.starts_with(&prefix))
                .filter_map(|r| r.score)
                .collect();
            scores.sort_unstable_by(|a, b| b.cmp(a));
            for row in trace
                .iter_mut()
                .filter(|r| r.domain == "settler_site" && r.option.starts_with(&prefix))
            {
                row.winner_score = scores.first().copied();
                row.runner_up_score = scores.get(1).copied();
                if chosen.is_some_and(|(_, h)| row.option == format!("unit={:?} site={h:?}", s.id))
                {
                    row.outcome = "selected";
                    row.gate = None;
                }
            }
        }
        chosen
    }

    /// Diagnostics: the evidence behind a border-risk verdict on `site` (the unseen tiles that
    /// could hold a city within spacing, and the visible foreign tiles that imply them).
    fn border_risk_note(&self, site: Hex) -> String {
        use legatum_core::data::CITY_WORK_RADIUS;
        let v = self.view();
        let gap = v.rule_experiments.min_city_gap(v.faction_of(v.me));
        let mut centers = 0;
        let mut explored_centers = 0;
        let mut explained = 0;
        let mut unexplained = 0;
        let mut nearest: Option<i32> = None;
        for c in site.within(gap) {
            let Some(t) = v.tile(c) else { continue };
            if t.visible
                || !t
                    .terrain
                    .is_none_or(|t| t.is_land() && t.move_cost().is_some())
                || v.cities.iter().any(|k| k.pos.distance(c) <= gap)
            {
                continue;
            }
            let borders: Vec<(Hex, legatum_core::PlayerId)> = c
                .within(CITY_WORK_RADIUS)
                .into_iter()
                .filter_map(|b| {
                    v.tile(b)
                        .filter(|bt| bt.visible)
                        .and_then(|bt| bt.owner)
                        .filter(|&o| o != v.me)
                        .map(|o| (b, o))
                })
                .collect();
            if borders.is_empty() {
                continue;
            }
            centers += 1;
            explored_centers += i32::from(t.explored);
            for (b, o) in borders {
                let d = v
                    .cities
                    .iter()
                    .filter(|k| k.owner == o)
                    .map(|k| k.pos.distance(b))
                    .min();
                if let Some(d) = d {
                    nearest = Some(nearest.map_or(d, |n: i32| n.max(d)));
                }
                if d.is_some_and(|d| d <= CITY_WORK_RADIUS) {
                    explained += 1;
                } else {
                    unexplained += 1;
                }
            }
        }
        format!(
            " (centers {centers}, explored {explored_centers}; border tiles explained by a known city within 3: {explained}, not: {unexplained}; farthest known-city distance {nearest:?})"
        )
    }

    /// The shared scorer infers an unseen foreign city only from borders visible right now.
    /// A settler walking away from such a border forgets it, the site looks legal again and
    /// it turns back; near the site it sees the border and turns away. Apply the same
    /// inference to remembered foreign borders that no known city explains.
    pub(crate) fn remembered_border_risks(&self) -> &[bool] {
        self.remembered_border_risks_memo.get_or_init(|| {
            use legatum_core::data::CITY_WORK_RADIUS as BORDER_RADIUS;
            let v = self.view();
            let n = v.tiles.len();
            let has_remembered = v
                .tiles
                .iter()
                .any(|t| !t.visible && t.explored && t.owner.is_some_and(|o| o != self.ctx.me));
            if !has_remembered {
                return vec![false; n];
            }
            let gap = v.rule_experiments.min_city_gap(v.faction_of(v.me));
            let mut near_border = vec![false; n];
            let mut near_gap = vec![false; n];
            for c in &v.cities {
                for h in c.pos.within_iter(BORDER_RADIUS.max(gap)) {
                    let Some(idx) = v.index(h) else { continue };
                    let d = c.pos.distance(h);
                    if d <= BORDER_RADIUS {
                        near_border[idx] = true;
                    }
                    if d <= gap {
                        near_gap[idx] = true;
                    }
                }
            }
            let mut centers = vec![false; n];
            let mut any_center = false;
            for (i, tile) in v.tiles.iter().enumerate() {
                if tile.visible
                    || !tile.explored
                    || near_border[i]
                    || !tile.owner.is_some_and(|o| o != self.ctx.me)
                {
                    continue;
                }
                let pos = self.ctx.hex_at(i);
                for center in pos.within_iter(BORDER_RADIUS) {
                    let Some(j) = v.index(center) else { continue };
                    if centers[j] || near_gap[j] {
                        continue;
                    }
                    let t = &v.tiles[j];
                    // Cities are remembered once seen: an explored tile without one is no
                    // center. Only never-explored land can hide the city behind a border.
                    if t.explored
                        || !t
                            .terrain
                            .is_none_or(|t| t.is_land() && t.move_cost().is_some())
                    {
                        continue;
                    }
                    centers[j] = true;
                    any_center = true;
                }
            }
            let mut risks = vec![false; n];
            if !any_center {
                return risks;
            }
            for (j, possible) in centers.into_iter().enumerate() {
                if possible {
                    for site in self.ctx.hex_at(j).within_iter(gap) {
                        if let Some(k) = v.index(site) {
                            risks[k] = true;
                        }
                    }
                }
            }
            risks
        })
    }

    /// The eastern landmass is public setup information. Its sites and hazards
    /// still have to be discovered and evaluated from our own view.
    pub(crate) fn expedition_range(&self) -> i32 {
        self.decisions.settler_max_site_distance
            + if self.view().can_cross_ocean(self.ctx.me) {
                legatum_core::colonies::WIDTH
            } else {
                0
            }
    }

    /// By midgame the starting Scout is often gone. Use one unassigned
    /// field unit in that case, leaving garrisons and threatened units alone.
    fn explore_east(&mut self) {
        let ctx = &self.ctx;
        if !self.view().can_cross_ocean(ctx.me)
            || ctx
                .own_cities
                .iter()
                .any(|c| c.detail.as_ref().is_some_and(|d| d.colony))
        {
            return;
        }
        let explorer = ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| {
                (u.kind == UnitKind::Scout || crate::composition::charges(u.kind))
                    && u.hp >= 70
                    && !self.has_acted(u.id)
                    && !self.unit_protected_by_allocation(u.id)
                    && !ctx.own_cities.iter().any(|c| c.pos == u.pos)
                    && self.unit_exposure_key(u, u.pos).0 == 0
            })
            .max_by_key(|u| (u.pos.to_offset().0, u.max_moves));
        if let Some(s) = explorer
            && let Some(t) = self.choose_frontier(s, &[])
            && let Some(to) = self.campaign_approach(s, t)
            && to != s.pos
        {
            self.move_or_hold(s, to);
        }
    }

    pub fn plan_scouts(&mut self) {
        self.explore_east();
        let scouts: Vec<&UnitView> = self
            .ctx
            .own_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Scout && !self.unit_protected_by_allocation(u.id))
            .collect();
        if scouts.is_empty() {
            return;
        }
        let mut targets: Vec<Hex> = Vec::new();
        // Retreat exposed scouts before any leader-scouting or sentry assignment so
        // threatened scouts never march toward a distant post through barbarians or city fire.
        for s in &scouts {
            if !self.has_acted(s.id) && self.unit_exposure_key(s, s.pos).0 > 0 && !self.retreat(s) {
                self.unit_order(s.id, Order::SkipUnit { unit: s.id });
            }
        }
        // A known leader fighting on another front is a short opportunity. Send one
        // Scout to open a legal city route before ordinary sentry posts occupy both.
        for s in &scouts {
            if self.has_acted(s.id) {
                continue;
            }
            if let Some(target) = self.busy_leader_scout_target(s)
                && let Some(to) = self.campaign_approach(s, target)
                && to != s.pos
            {
                targets.push(target);
                self.move_or_hold(s, to);
                break;
            }
        }
        // When barbarian raiders have appeared near an own city from an unexplored sector with no
        // known camp, send one free Scout to locate the fogged camp first.
        for s in &scouts {
            if self.has_acted(s.id) {
                continue;
            }
            if let Some(target) = self.barbarian_raid_recon_target(s)
                && let Some(to) = self.campaign_approach(s, target)
                && to != s.pos
            {
                targets.push(target);
                self.mil_dest.insert(target);
                self.move_or_hold(s, to);
                break;
            }
        }
        // An empire that knows nowhere to settle needs its Scouts' eyes on the land, not on
        // a neighbour: sentry duty from the first turns kept a one-city empire from ever
        // seeing a site.
        let need_sites = self.scouts_needed_for_sites();
        if !need_sites {
            self.post_sentry(&scouts);
        }
        for s in &scouts {
            if self.has_acted(s.id) {
                continue;
            }
            if let Some(t) = self
                .busy_leader_scout_target(s)
                .or_else(|| self.choose_frontier(s, &targets))
            {
                targets.push(t);
                // MoveUnit carries a destination, not our safe route. Reuse army
                // approach waypoints so resolution cannot shortcut through a sighting.
                let to = self.campaign_approach(s, t).unwrap_or(s.pos);
                self.move_or_hold(s, to);
            }
        }
        // A temporarily unsafe frontier is still work to revisit after clearance or
        // expiry. Scouts cost no upkeep, so one with nothing to explore just waits;
        // disbanding it would save nothing and give away its sight.
        for s in scouts {
            if !self.has_acted(s.id) {
                self.unit_order(s.id, Order::SkipUnit { unit: s.id });
            }
        }
    }

    /// A small Normal empire with no known good city site and an unexplored frontier sends its
    /// Scouts exploring before any sentry or watch post.
    fn scouts_needed_for_sites(&self) -> bool {
        self.normal_defense()
            && self.ctx.own_cities.len() < 4
            && !self.ctx.frontier.is_empty()
            && self.count_good_sites(1) == 0
    }

    /// Explore toward a unit we actually saw from the public leader's other war. A city
    /// must be found before the second-front plan can pass its reachability gate.
    fn busy_leader_scout_target(&self, scout: &UnitView) -> Option<Hex> {
        if !self.normal_defense() {
            return None;
        }
        let v = self.view();
        let leader = self.runaway_read()?.team;
        if v.teams_at_war(v.team, leader)
            || !v.players.iter().any(|p| {
                p.alive && p.team != v.team && p.team != leader && v.teams_at_war(leader, p.team)
            })
            || v.cities.iter().any(|city| {
                v.team_of(city.owner) == leader
                    && self
                        .ctx
                        .own_cities
                        .iter()
                        .any(|home| home.pos.distance(city.pos) <= 12)
            })
        {
            return None;
        }
        let (at, _) = self
            .opponents?
            .threats
            .approach_sightings
            .iter()
            .filter(|(id, (_, turn))| {
                v.team_of(**id) == leader && v.turn.saturating_sub(*turn) <= 12
            })
            .map(|(id, (at, turn))| (*at, (*turn, std::cmp::Reverse(*id))))
            .max_by_key(|(_, key)| *key)?;
        if !self
            .ctx
            .own_cities
            .iter()
            .any(|home| home.pos.distance(at) <= 18)
        {
            return None;
        }
        // An explored border is a firmer lead than the unit's old sighting. We still
        // stand on permitted land outside it and reveal the city with ordinary sight.
        let border: Vec<_> = v
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| {
                tile.explored && tile.owner.is_some_and(|owner| v.team_of(owner) == leader)
            })
            .map(|(i, _)| self.ctx.hex_at(i))
            .filter(|h| {
                self.ctx
                    .own_cities
                    .iter()
                    .any(|home| home.pos.distance(*h) <= 12)
            })
            .collect();
        let safe_spot = |h: Hex| {
            v.tile(h).is_some_and(|t| {
                t.explored
                    && t.terrain.and_then(|terrain| terrain.move_cost()).is_some()
                    && v.passage_allowed(v.me, scout.kind, t.owner)
            }) && self.safe_scout_tile(scout, h)
                && self.ctx.reachable(scout.pos, h)
                && self.campaign_approach(scout, h).is_some()
        };
        if let Some(target) = border
            .iter()
            .flat_map(|b| b.within_iter(2).map(move |h| (*b, h)))
            .filter_map(|(b, h)| {
                if h.distance(b) < 1 || h == scout.pos {
                    return None;
                }
                let unseen = h
                    .within_iter(2)
                    .filter(|near| v.tile(*near).is_some_and(|t| !t.explored))
                    .count() as i32;
                if unseen <= 0 || !safe_spot(h) {
                    return None;
                }
                Some((h, unseen * 20 - h.distance(b) * 5 - scout.pos.distance(h)))
            })
            .max_by_key(|(h, score)| (*score, *h))
            .map(|(h, _)| h)
        {
            return Some(target);
        }
        at.within_iter(5)
            .filter(|h| {
                v.tile(*h).is_some_and(|t| {
                    t.terrain.and_then(|t| t.move_cost()).is_some()
                        && v.passage_allowed(v.me, scout.kind, t.owner)
                }) && self.safe_campaign_tile(*h)
                    && self.ctx.reachable(scout.pos, *h)
            })
            .filter_map(|h| {
                let unexplored = h
                    .within_iter(2)
                    .filter(|near| v.tile(*near).is_some_and(|t| !t.explored))
                    .count() as i32;
                (unexplored > 0).then_some((h, unexplored))
            })
            .max_by_key(|(h, unseen)| (unseen * 10 - h.distance(at), -scout.pos.distance(*h), *h))
            .map(|(h, _)| h)
    }

    /// Normal next to a rusher (`OpponentAssessment::aggressive_neighbor`: rush-capable by its
    /// public rules within striking range, or massing at our border, or a declarer of wars):
    /// one Scout stands sentry on the tile we may enter that is closest to its city nearest us,
    /// so its army is seen while it gathers and the border readiness (Walls, a shooter, the
    /// defended expansion) starts in time (user, 2026-10-07: "I park my scout around their
    /// cities to get visibility on their troop movements... to get an early warning").
    fn post_sentry(&mut self, scouts: &[&UnitView]) {
        if !self.normal_defense() || self.decisions.sentry == 0 {
            return;
        }
        let Some(model) = self.opponents else {
            return;
        };
        let v = self.view();
        let Some(home) = self
            .ctx
            .capital()
            .or_else(|| self.ctx.own_cities.first().copied())
        else {
            return;
        };
        // Each watched rival's city nearest our cities: rushers (`aggressive_neighbor`) always,
        // and with `sentry` 2 every rival within the neighbour radius (research item 1: "one
        // scout per bordering rival"), rushers first.
        let nearest = |c: &&legatum_core::view::CityView| {
            self.ctx
                .own_cities
                .iter()
                .map(|o| o.pos.distance(c.pos))
                .min()
                .unwrap_or(i32::MAX)
        };
        let mut watched: Vec<(bool, i32, Hex)> = Vec::new();
        for p in v
            .players
            .iter()
            .filter(|p| p.alive && !v.same_team(v.me, p.id))
        {
            let assessment = model.rivals.get(&p.id);
            let rusher = assessment.is_some_and(|r| r.aggressive_neighbor());
            let Some(c) = v
                .cities
                .iter()
                .filter(|c| c.owner == p.id)
                .min_by_key(|c| (nearest(c), c.id))
            else {
                continue;
            };
            let d = nearest(&c);
            if !(rusher || self.decisions.sentry >= 2 && d <= crate::opponents::NEIGHBOR_RADIUS) {
                continue;
            }
            watched.push((!rusher, d, c.pos));
        }
        watched.sort();
        let mut free: Vec<&UnitView> = scouts
            .iter()
            .copied()
            .filter(|s| !self.has_acted(s.id))
            .collect();
        for (_, _, target) in watched {
            let Some(i) =
                (0..free.len()).min_by_key(|i| (free[*i].pos.distance(target), free[*i].id))
            else {
                return;
            };
            let s = free.swap_remove(i);
            self.post_sentry_at(s, target, home.pos);
        }
    }

    fn post_sentry_at(&mut self, s: &UnitView, target: Hex, home: Hex) {
        let v = self.view();
        let post = target
            .within_iter(SENTRY_RADIUS)
            .filter(|h| {
                v.tile(*h).is_some_and(|t| {
                    t.explored
                        && t.terrain.and_then(|terrain| terrain.move_cost()).is_some()
                        && v.passage_allowed(v.me, s.kind, t.owner)
                }) && (*h == s.pos || self.free_tile_for(s, *h))
                    && self.safe_scout_tile(s, *h)
                    && self.ctx.reachable(s.pos, *h)
            })
            .min_by_key(|h| {
                (
                    h.distance(target),
                    v.tile(*h).and_then(|t| t.terrain) != Some(legatum_core::Terrain::Hills),
                    h.distance(home),
                    *h,
                )
            });
        let Some(post) = post else {
            return;
        };
        if post == s.pos {
            self.unit_order(s.id, Order::SkipUnit { unit: s.id });
        } else if let Some(to) = self.campaign_approach(s, post) {
            self.move_or_hold(s, to);
        }
    }

    /// A worthwhile frontier, ruin or reconnaissance tile with a safe known route.
    /// Use the retreat policy's live reach and unexpired sightings, never hidden units.
    pub fn choose_frontier(&self, s: &UnitView, taken: &[Hex]) -> Option<Hex> {
        let ctx = &self.ctx;
        let blocked: Vec<_> = (0..self.view().tiles.len())
            .map(|i| {
                let h = ctx.hex_at(i);
                !self.safe_scout_tile(s, h) || !self.free_tile_for(s, h)
            })
            .collect();
        let field = ctx.distance_field_avoiding(s.pos, true, Some(&blocked));
        let find = self.value_frontier();
        let mut best: Option<(i32, Hex)> = None;
        for &h in &ctx.frontier {
            if h == s.pos || taken.iter().any(|t| t.distance(h) <= 3) {
                continue;
            }
            let Some(i) = ctx.view.index(h) else { continue };
            let d = field[i];
            if d == UNREACHABLE {
                continue;
            }
            let mut cost = match &find {
                Some(f) => f.score(self, h, d),
                None => crate::exploration::frontier_score(ctx, h, d, self.decisions.ruin_bonus),
            };
            if ctx.view.can_cross_ocean(ctx.me) {
                cost -= 12 * h.to_offset().0;
            }
            if self.decisions.approach_scout > 0
                && self.view().turn <= self.decisions.approach_scout_turn as u32
                && self.view().players.iter().any(|p| {
                    // An empire we have not met may be Byzantium.
                    p.alive && (p.unmet || p.faction == legatum_core::Faction::Byzantium)
                })
                && let Some(home) = ctx.own_cities.first()
                && !ctx.enemy_cities.iter().any(|city| {
                    home.pos.distance(city.pos) <= self.decisions.lone_city_strike_radius
                })
            {
                // Reveal the nearby approach before following distant ruins: an
                // unwalled capital is an opening target only for a short window.
                let from_home = home.pos.distance(h);
                if from_home <= self.decisions.lone_city_strike_radius {
                    cost -= from_home * 20;
                } else {
                    cost += 100;
                }
            }
            if self.decisions.recon_weight > 0 {
                // Their passage makes distant reconnaissance useful before a war opens roads.
                let from_home = ctx
                    .own_cities
                    .iter()
                    .map(|c| c.pos.distance(h))
                    .min()
                    .unwrap_or(0);
                cost -= from_home.min(12) * self.decisions.recon_weight;
            }
            if s.goto == Some(h) {
                if Self::stuck(s) {
                    continue;
                }
                cost -= 15;
            }
            if best.is_none_or(|(b, _)| cost < b) {
                best = Some((cost, h));
            }
        }
        // Exploration is not finished when the map is painted. Revisit remembered enemy
        // cities from a safe tile within sight, so campaigns get current defenders and owners.
        // The top threat's front comes first: cities of empires it is fighting may already be
        // its (public city counts move, but not which city), and its own may be weakly held.
        let threat = self.top_threat_team();
        for city in ctx.enemy_cities.iter().filter(|c| !c.visible) {
            let owner = self.view().team_of(city.owner);
            let front = threat.is_some_and(|t| owner == t || self.view().teams_at_war(owner, t));
            for h in city.pos.ring(legatum_core::data::UNIT_SIGHT) {
                if h == s.pos || taken.iter().any(|t| t.distance(h) <= 3) {
                    continue;
                }
                let Some(i) = ctx.view.index(h) else { continue };
                let d = field[i];
                if d == UNREACHABLE || ctx.friendly_military_at[i] || ctx.hostile_at[i] {
                    continue;
                }
                // Gene `stale_intel`: a city not seen for a long time is looked at before
                // any war is declared on it.
                let stale = if self.stale_city(city) { 300 } else { 0 };
                let cost =
                    d * 10 - self.conquest_pressure() / 2 - if front { 100 } else { 0 } - stale;
                if best.is_none_or(|(b, _)| cost < b) {
                    best = Some((cost, h));
                }
            }
        }
        best.map(|(_, h)| h)
    }
}

#[cfg(test)]
mod sparta_1025_founding_tests {
    use super::*;
    use crate::{Brain, Knobs, ScriptedBrain};
    use flate2::read::GzDecoder;
    use legatum_core::{AiDifficulty, Faction, PlayerView, UnitId};
    use std::io::Read;

    // Original setup.seed in sparta-win-final-20261025-0902.legatum.
    const SEED: u64 = 7_732_777_812_994_077;

    fn view() -> PlayerView {
        let mut data = Vec::new();
        GzDecoder::new(include_bytes!("fixtures/sparta-1025/T129-p2.view.json.gz").as_slice())
            .read_to_end(&mut data)
            .expect("historical view gzip");
        serde_json::from_slice(&data).expect("historical India view")
    }

    fn brain(v: &PlayerView) -> ScriptedBrain {
        let mut brain = ScriptedBrain::with_knobs(
            Faction::India,
            SEED,
            v.me,
            Knobs::for_faction(Faction::India),
        );
        brain.difficulty = AiDifficulty::Normal;
        brain
    }

    fn settler_89_order(orders: &[Order]) -> Order {
        orders
            .iter()
            .find(|order| match order {
                Order::FoundCity { unit }
                | Order::MoveUnit { unit, .. }
                | Order::MoveUnitPath { unit, .. }
                | Order::SkipUnit { unit } => *unit == UnitId(89),
                _ => false,
            })
            .expect("unit 89 receives an order")
            .clone()
    }

    #[test]
    fn exposed_kyoto_is_founded() {
        let v = view();
        let settler = v.units.iter().find(|u| u.id == UnitId(89)).unwrap();
        assert_eq!(
            settler_89_order(&brain(&v).plan(&v)),
            Order::FoundCity { unit: settler.id }
        );
    }
}

/// Gene `scout_find`: what exploring a frontier tile is worth to the Scout in the opening.
/// Every unexplored tile it would reveal counts 3, as in `frontier_score`. While some rival's
/// capital is still unseen, each such tile also counts one point per hex of reach it lies
/// inside our nearest city, scaled by the gene's percent: the land around home is where the
/// neighbours, the sites and the ruins that matter are, and a Scout that chases the farthest
/// edge first learns them late.
pub(crate) struct ValueFrontier {
    /// The near-home weight applies on this turn.
    near: bool,
    /// The distance from our cities beyond which unexplored land adds nothing (the map's
    /// expected spacing between capitals, with room for the neighbour next door).
    reach: i32,
    /// `scout_find`, in percent.
    weight: i32,
}

impl ValueFrontier {
    pub(crate) fn score(&self, p: &Planner<'_>, h: Hex, distance: i32) -> i32 {
        let ctx = &p.ctx;
        let home = |t: Hex| {
            ctx.own_cities
                .iter()
                .map(|c| c.pos.distance(t))
                .min()
                .unwrap_or(self.reach)
        };
        let info: i32 = h
            .within_iter(legatum_core::data::UNIT_SIGHT)
            .filter(|n| p.view().tile(*n).is_some_and(|t| !t.explored))
            .map(|n| {
                3 + if self.near {
                    (self.reach - home(n)).max(0) * self.weight / 100
                } else {
                    0
                }
            })
            .sum();
        let bonus = p.decisions.ruin_bonus;
        let ruin = p.view().tile(h).is_some_and(|t| t.ruin);
        distance * 10 - info - if ruin { bonus } else { 0 }
    }
}

impl Planner<'_> {
    /// Gene `scout_find` for this planner, with the facts it needs this turn.
    pub(crate) fn value_frontier(&self) -> Option<ValueFrontier> {
        if !self.normal_defense() || self.decisions.scout_find == 0 {
            return None;
        }
        let v = self.view();
        let majors = v
            .players
            .iter()
            .filter(|p| p.alive && !p.id.is_barbarian())
            .count()
            .max(2) as i32;
        let spacing = (v.width * v.height / majors).max(1).isqrt();
        let in_window = v.turn <= self.decisions.scout_find_turns as u32;
        let unseen_capital = v.players.iter().any(|p| {
            p.alive
                && !p.id.is_barbarian()
                && !v.same_team(v.me, p.id)
                && !v.cities.iter().any(|c| c.owner == p.id)
        });
        let has_known_rival_city = v
            .cities
            .iter()
            .any(|c| !c.owner.is_barbarian() && !v.same_team(v.me, c.owner));
        let weight = if self.faction == Faction::Rome && !has_known_rival_city {
            self.decisions.scout_find.min(200)
        } else {
            self.decisions.scout_find
        };
        Some(ValueFrontier {
            near: in_window && unseen_capital,
            reach: (spacing * 13 / 10).clamp(10, 24),
            weight,
        })
    }
}

/// How far from the watched city a sentry post may be (`post_sentry`).
const SENTRY_RADIUS: i32 = 6;

#[cfg(test)]
mod timeout_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, off},
    };
    use legatum_core::Terrain;
    use legatum_core::{Faction, UnitId};

    #[test]
    fn idle_settler_values_safe_own_border_ruin() {
        let ruin = off(7, 5);
        let view = ViewBuilder::new(12, 12)
            .city(1, ME, off(5, 5), 3)
            .owner(ruin, ME)
            .ruin(ruin)
            .unit(1, ME, UnitKind::Settler, off(6, 5))
            .build();
        let planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        let (target, path) = planner
            .idle_settler_ruin(&view.units[0])
            .expect("safe ruin should beat waiting");
        assert_eq!(target, ruin);
        assert_eq!(path.last(), Some(&ruin));
    }

    #[test]
    fn old_settler_drops_distant_commitment_at_standard_deadline() {
        // Coach g10 native-1790589094877907000-38765-53, P5 T31:
        // fourteen unfounded turns despite available settlement land.
        let far = off(10, 3);
        let mut view = ViewBuilder::new(24, 18)
            .city(1, ME, off(6, 8), 3)
            .patch(far, 2, Terrain::Forest)
            .unit(1, ME, UnitKind::Settler, off(6, 8))
            .goto(1, far)
            .build();
        view.turn_limit = None;
        view.units[0].created_turn = Some(3);
        view.turn = 3 + 20 - 1;
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        assert_eq!(p.choose_site(&view.units[0]), Some(far));
        // The gene changes patience, not the legal-site checks.
        p.decisions.settle_patience = 8;
        assert_ne!(p.choose_site(&view.units[0]), Some(far));
        view.turn += 1;
        let p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        let site = p.choose_site(&view.units[0]).expect("nearby legal land");
        assert_ne!(site, far);
        assert!(site.distance(view.units[0].pos) <= view.units[0].max_moves * 2);
        assert!(legatum_core::settlement::known_legal_site(&view, site));
    }

    #[test]
    fn timed_out_settler_founds_without_random_wait_but_never_into_danger() {
        let mut view = ViewBuilder::new(20, 16)
            .unit(1, ME, UnitKind::Settler, off(8, 8))
            .build();
        view.turn = 21;
        view.units[0].created_turn = Some(1);
        for seed in 0..20 {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                seed,
            );
            p.plan_settlers();
            assert_eq!(p.orders, vec![Order::FoundCity { unit: UnitId(1) }]);
        }
        view = ViewBuilder { view }
            .unit(2, ENEMY, UnitKind::Spearman, off(9, 8))
            .build();
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.plan_settlers();
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::FoundCity { .. }))
        );
    }
    #[test]
    fn timeout_keeps_traveling_when_home_is_surrounded_by_cities() {
        let center = Hex::new(12, 10);
        let mut builder =
            ViewBuilder::new(40, 24)
                .city(1, ME, center, 3)
                .unit(1, ME, UnitKind::Settler, center);
        for (i, direction) in center.neighbors().into_iter().enumerate() {
            let delta = Hex::new(direction.q - center.q, direction.r - center.r);
            builder = builder.city(
                i as u32 + 2,
                ME,
                Hex::new(center.q + 5 * delta.q, center.r + 5 * delta.r),
                2,
            );
        }
        let mut view = builder.build();
        view.turn_limit = None;
        view.turn = 30;
        view.units[0].created_turn = Some(1);
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        assert!(
            legatum_core::settlement::settlement_candidates(&view, &view.units[0], &[])
                .iter()
                .all(|site| p.nearby_settler_route(&view.units[0], site.pos).is_none())
        );
        let site = p
            .choose_site(&view.units[0])
            .expect("safe distant expansion land still exists");
        assert_ne!(site, center);
        p.plan_settlers();
        assert!(
            p.orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnit { unit, to }
            | Order::MoveUnitPath { unit, to, .. } if *unit == UnitId(1) && *to != center))
        );
    }
}

#[cfg(test)]
mod scouting_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, off},
    };
    use legatum_core::{AiDifficulty, Faction};

    fn normal(v: &legatum_core::PlayerView, weight: i32) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 3);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.scout_find = weight;
        p
    }

    /// Our city on the left of a 48x32 map for 8 players, with unexplored land to the east.
    fn view_with_rivals_unfound() -> legatum_core::PlayerView {
        ViewBuilder::new(48, 32)
            .city(1, ME, off(6, 16), 3)
            .unexplored_from_col(14)
            .unit(1, ME, UnitKind::Scout, off(8, 16))
            .build()
    }

    #[test]
    fn unfound_rivals_make_the_land_near_home_worth_more() {
        let v = view_with_rivals_unfound();
        let p = normal(&v, 100);
        let find = p.value_frontier().expect("gene on");
        assert!(find.near, "three rivals, none of their cities known");
        let near = find.score(&p, off(13, 16), 30);
        let far = find.score(&p, off(13, 2), 30);
        assert!(
            near < far,
            "land beside home beats the same view far away ({near} vs {far})"
        );
        // A larger weight values the near land more; the usual score is 3 a tile.
        let heavy = normal(&v, 400);
        assert!(
            heavy
                .value_frontier()
                .unwrap()
                .score(&heavy, off(13, 16), 30)
                < near,
            "a bigger weight pulls harder"
        );
        // Every rival located: the weight stops and the tile is worth the flat 3 a tile.
        let found = ViewBuilder { view: v.clone() }
            .city(9, ENEMY, off(20, 16), 3)
            .city(10, legatum_core::PlayerId(2), off(22, 10), 3)
            .city(11, legatum_core::PlayerId(3), off(22, 22), 3)
            .build();
        let pf = normal(&found, 100);
        let f = pf.value_frontier().unwrap();
        assert!(!f.near);
        assert!(near < f.score(&pf, off(13, 16), 30));
    }

    #[test]
    fn the_weight_ends_with_its_window_and_the_gene_off_changes_nothing() {
        let mut v = view_with_rivals_unfound();
        v.turn = 30;
        assert!(normal(&v, 100).value_frontier().unwrap().near);
        v.turn = 90;
        assert!(
            !normal(&v, 100).value_frontier().unwrap().near,
            "past turn 40 at Standard"
        );
        assert!(normal(&v, 0).value_frontier().is_none(), "gene off");
        let mut off_planner = normal(&v, 100);
        off_planner.difficulty = AiDifficulty::Easy;
        assert!(off_planner.value_frontier().is_none(), "Normal only");
    }

    #[test]
    fn rome_caps_scout_find_until_a_rival_city_is_known() {
        let v_unfound = view_with_rivals_unfound();
        let mut rome_unfound = Planner::new(
            &v_unfound,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            3,
        );
        rome_unfound.difficulty = AiDifficulty::Normal;
        rome_unfound.decisions.scout_find = 350;
        assert_eq!(
            rome_unfound.value_frontier().expect("gene on").weight,
            200,
            "Rome caps scout_find at 200 before any rival city is known"
        );

        let v_found = ViewBuilder::new(48, 32)
            .city(1, ME, off(6, 16), 3)
            .city(2, ENEMY, off(18, 16), 3)
            .unexplored_from_col(20)
            .unit(1, ME, UnitKind::Scout, off(8, 16))
            .build();
        let mut rome_found = Planner::new(
            &v_found,
            Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            3,
        );
        rome_found.difficulty = AiDifficulty::Normal;
        rome_found.decisions.scout_find = 350;
        assert_eq!(
            rome_found.value_frontier().expect("gene on").weight,
            350,
            "Rome applies full scout_find once a rival city is known"
        );

        let sparta_unfound = normal(&v_unfound, 350);
        assert_eq!(
            sparta_unfound.value_frontier().expect("gene on").weight,
            350,
            "Non-Rome factions keep full scout_find unconditionally"
        );
    }
}

#[cfg(test)]
mod settler_near_army_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, off},
    };
    use legatum_core::Faction;

    #[test]
    fn the_site_search_drops_a_tile_with_an_enemy_army_near() {
        // A Settler on a legal site with an enemy Spearman within the threat radius (3),
        // beyond its two moves.
        let settler = off(9, 8);
        let view = ViewBuilder::new(20, 16)
            .city(1, ME, off(3, 8), 3)
            .unit(1, ME, UnitKind::Settler, settler)
            .unit(2, ENEMY, UnitKind::Spearman, settler.ring(3)[0])
            .build();
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.plan_settlers();
        assert!(
            !p.orders
                .iter()
                .any(|o| matches!(o, Order::FoundCity { unit } if *unit == UnitId(1)))
        );
    }
}

#[cfg(test)]
mod settler_in_city_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, off},
    };
    use legatum_core::Faction;

    #[test]
    fn a_settler_in_a_city_an_enemy_can_reach_retreats() {
        // A Spearman two hexes away reaches the city this turn but cannot take a full city;
        // the Settler still counts its reach as exposure.
        let city = off(6, 8);
        let view = ViewBuilder::new(20, 16)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Settler, city)
            .unit(2, ENEMY, UnitKind::Spearman, off(8, 8))
            .build();
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        assert_eq!(p.city_shield(city), crate::tactics::CityShield::Full);
        let ((), notes) = trace_settler(UnitId(1), None, || p.plan_settlers());
        assert!(
            notes.iter().any(|n| n.starts_with("exposed at")),
            "the Spearman's reach makes the Settler retreat: {notes:?}"
        );
    }
}

#[cfg(test)]
mod border_explained_tests {
    //! Gene `border_explained` (decision audit round 4, 2026-10-31).
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::PlayerView;
    use legatum_core::settlement::{border_city_risks, known_legal_site};

    fn hex(view: &PlayerView, i: usize) -> Hex {
        Hex::from_offset(i as i32 % view.width, i as i32 / view.width)
    }

    /// Our city in the west, a known enemy city whose border (radius 2) we see, and the land
    /// past that border explored but out of sight now.
    fn behind_a_known_border() -> PlayerView {
        let enemy_city = off(11, 8);
        let mut b = ViewBuilder::new(24, 16)
            .city(1, ME, off(3, 8), 3)
            .city(2, ENEMY, enemy_city, 3)
            .unit(1, ME, UnitKind::Settler, off(6, 8));
        for h in enemy_city.within(2) {
            b = b.owner(h, ENEMY);
        }
        let mut view = b.build();
        let width = view.width;
        for (i, t) in view.tiles.iter_mut().enumerate() {
            if (i as i32) % width >= 13 {
                t.visible = false;
            }
        }
        view
    }

    fn flagged_legal_sites(view: &PlayerView) -> Vec<Hex> {
        let core = border_city_risks(view);
        (0..view.tiles.len())
            .filter(|&i| core[i] && known_legal_site(view, hex(view, i)))
            .map(|i| hex(view, i))
            .collect()
    }

    #[test]
    fn a_border_a_known_city_explains_implies_no_unseen_city() {
        let view = behind_a_known_border();
        let flagged = flagged_legal_sites(&view);
        assert!(
            !flagged.is_empty(),
            "the shared rule flags legal sites here"
        );
        let mine = unexplained_border_risks(&view);
        assert!(flagged.iter().all(|&h| !mine[view.index(h).unwrap()]));
        // Without the city in view, the same border is evidence again.
        let mut unknown = view.clone();
        unknown.cities.retain(|c| c.owner != ENEMY);
        assert_eq!(
            unexplained_border_risks(&unknown),
            border_city_risks(&unknown)
        );
    }

    #[test]
    fn the_gene_lets_the_site_search_consider_a_site_behind_an_explained_border() {
        let view = behind_a_known_border();
        let probe = *flagged_legal_sites(&view)
            .iter()
            .min_by_key(|h| (h.distance(off(6, 8)), **h))
            .expect("a flagged legal site");
        let notes = |gene: i32| {
            let mut p = crate::fixture::planner(&view, 7);
            p.decisions.border_explained = gene;
            trace_settler(UnitId(1), Some(probe), || p.plan_settlers()).1
        };
        let off_notes = notes(0);
        assert!(
            off_notes
                .iter()
                .any(|n| n.starts_with("probe tile not a candidate")),
            "{off_notes:?}"
        );
        let on_notes = notes(1);
        assert!(
            on_notes
                .iter()
                .any(|n| n.starts_with("probe tile candidate")),
            "{on_notes:?}"
        );
    }
}

#[cfg(test)]
mod fallback_risk_tests {
    //! Gene `fallback_risk` (decision audit round 4, 2026-10-31).
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};

    fn chosen(notes: &[String]) -> Option<Hex> {
        let n = notes.iter().find(|n| n.starts_with("chosen "))?;
        let q = n
            .split("q: ")
            .nth(1)?
            .split(',')
            .next()?
            .trim()
            .parse()
            .ok()?;
        let r = n
            .split("r: ")
            .nth(1)?
            .split(' ')
            .next()?
            .trim()
            .parse()
            .ok()?;
        Some(Hex { q, r })
    }

    #[test]
    fn a_far_fallback_no_safer_than_the_near_site_loses_to_it() {
        // At war: an enemy Spearman four rows south of the Settler (out of reach this turn)
        // puts every site's trip at risk, near and far alike; the far sites (beyond the
        // preferred distance) are the fallback the search never charged for it.
        let city = off(3, 8);
        let view = ViewBuilder::new(30, 18)
            .city(1, ME, city, 3)
            .unit(1, ME, UnitKind::Settler, off(5, 8))
            .unit(2, ENEMY, UnitKind::Spearman, off(5, 12))
            .build();
        let mut p = crate::fixture::planner(&view, 7);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        let on_notes = trace_settler(UnitId(1), None, || p.plan_settlers()).1;
        let max = crate::DecisionParams::default().settler_max_site_distance;
        let near = chosen(&on_notes).expect("a site");
        assert!(near.distance(city) <= max, "{on_notes:?}");
        assert!(
            on_notes.iter().any(|n| n.starts_with("fallback ")),
            "{on_notes:?}"
        );
    }
}

#[cfg(test)]
mod found_now_tests {
    //! Gene `found_now` (decision diff patterns, 2026-11-03).
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, off},
    };
    use legatum_core::{AiDifficulty, Faction, PlayerId, PlayerView};

    fn normal(view: &PlayerView, gene: i32) -> Planner<'_> {
        let mut p = Planner::new(
            view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.found_now = gene;
        p
    }

    fn founds(p: &mut Planner<'_>) -> (bool, Vec<String>) {
        // As the brain plans a turn: the Normal danger map first.
        p.prepare_normal_defense();
        let ((), notes) = trace_settler(UnitId(1), None, || p.plan_settlers());
        let found = p
            .orders
            .iter()
            .any(|o| matches!(o, Order::FoundCity { unit } if *unit == UnitId(1)));
        (found, notes)
    }

    /// Our city, a Settler on a legal site six hexes out and one barbarian unit beside it.
    fn settler_and_barbarian(kind: UnitKind, distance: i32, on_camp: bool) -> PlayerView {
        let settler = off(9, 8);
        let barbarian = settler.ring(distance)[0];
        let mut v = ViewBuilder::new(20, 16)
            .city(1, ME, off(3, 8), 3)
            .unit(1, ME, UnitKind::Settler, settler)
            .unit(2, PlayerId::BARBARIAN, kind, barbarian)
            .build();
        if on_camp {
            v.barbarian_camps = vec![legatum_core::view::BarbarianCampView {
                pos: barbarian,
                visible: true,
            }];
        }
        v
    }

    #[test]
    fn a_barbarian_scout_beside_the_settler_does_not_stop_the_founding() {
        let view = settler_and_barbarian(UnitKind::Scout, 1, false);
        let (off_found, off_notes) = founds(&mut normal(&view, 0));
        assert!(
            !off_found,
            "gene off: the Scout's reach sends it away: {off_notes:?}"
        );
        let (on_found, notes) = founds(&mut normal(&view, 10));
        assert!(on_found, "a camp's Scout only wanders: {notes:?}");
        assert!(notes.iter().any(|n| n.contains("capture 5%")), "{notes:?}");
        let mut easy = normal(&view, 10);
        easy.difficulty = AiDifficulty::Easy;
        assert!(!founds(&mut easy).0, "Normal only");
    }

    #[test]
    fn a_camp_guard_does_not_stop_it_but_a_raider_does() {
        let guard = settler_and_barbarian(UnitKind::Spearman, 2, true);
        let (found, notes) = founds(&mut normal(&guard, 10));
        assert!(found, "the guard holds its camp: {notes:?}");
        let raider = settler_and_barbarian(UnitKind::Spearman, 2, false);
        let (found, notes) = founds(&mut normal(&raider, 10));
        assert!(!found, "a raider takes a lone civilian within its moves");
        assert!(
            notes.iter().any(|n| n.contains("capturable this turn")),
            "{notes:?}"
        );
    }

    #[test]
    fn a_rival_at_peace_beside_it_is_priced_not_a_veto() {
        let settler = off(9, 8);
        let mut v = ViewBuilder::new(24, 16)
            .city(1, ME, off(3, 8), 3)
            .city(2, ENEMY, off(20, 8), 3)
            .unit(1, ME, UnitKind::Settler, settler)
            .unit(2, ENEMY, UnitKind::Archer, settler.ring(1)[0])
            .build();
        v.diplomacy.legacy = false;
        let enemy_team = v.team_of(ENEMY);
        v.diplomacy
            .relations
            .push(legatum_core::diplomacy::Relation {
                a: v.team,
                b: enemy_team,
                state: legatum_core::diplomacy::RelationState::Peace,
                effective_turn: 1,
                guarantee_until: 0,
                version: 1,
                security: None,
                war_id: None,
                declarers: Vec::new(),
            });
        assert!(
            normal(&v, 10).found_now_capture_percent(settler) <= 10,
            "at most the prior for a surprise war"
        );
        let (found, notes) = founds(&mut normal(&v, 10));
        assert!(
            found,
            "a surprise war for one Settler is a chance: {notes:?}"
        );
    }

    #[test]
    fn a_remembered_foreign_border_keeps_the_settler_off_the_tile() {
        // The 8.9.24 Swiss T145 case: an enemy border seen before, out of sight now, with
        // unexplored land behind it that could hold a city within spacing of the site.
        let settler = off(9, 8);
        let mut v = ViewBuilder::new(20, 16)
            .city(1, ME, off(3, 8), 3)
            .unit(1, ME, UnitKind::Settler, settler)
            .unit(2, PlayerId::BARBARIAN, UnitKind::Scout, settler.ring(1)[0])
            .unexplored_from_col(12)
            .build();
        let border = off(11, 8);
        let i = v.index(border).unwrap();
        v.tiles[i].owner = Some(ENEMY);
        v.tiles[i].visible = false;
        let p = normal(&v, 10);
        assert!(p.remembered_border_risks()[v.index(settler).unwrap()]);
        let (found, notes) = founds(&mut normal(&v, 10));
        assert!(!found, "{notes:?}");
        assert!(
            notes.iter().any(|n| n.contains("found here: border risk")),
            "{notes:?}"
        );
    }

    #[test]
    fn land_near_a_rival_or_its_settler_may_be_gone_before_arrival() {
        let v = ViewBuilder::new(30, 12)
            .city(1, ME, off(4, 6), 3)
            .city(2, ENEMY, off(16, 6), 3)
            .build();
        let p = normal(&v, 10);
        let near = p.site_claim_percent(off(13, 6), 2);
        assert!(near > p.site_claim_percent(off(10, 6), 2));
        assert!(
            p.site_claim_percent(off(13, 6), 4) > near,
            "longer trips lose more"
        );
        assert_eq!(
            p.site_claim_percent(off(6, 6), 3),
            0,
            "beyond a rival's reach"
        );
        let mut with_settler = v.clone();
        with_settler.units.push(
            ViewBuilder::new(30, 12)
                .unit(9, ENEMY, UnitKind::Settler, off(6, 9))
                .build()
                .units[0]
                .clone(),
        );
        assert_eq!(
            normal(&with_settler, 10).site_claim_percent(off(6, 6), 1),
            50,
            "a rival Settler within reach"
        );
    }
}

#[cfg(test)]
mod peace_army_site_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, planner, set_armies};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::{AiDifficulty, Faction, TeamId};

    // T87's geometry and public army strengths, cut from the Athens 8.9.47 tape:
    // Normal's preferred (19,22) is two hexes from the Celtic Horseman and four
    // from the Celtic city; the human founded at (15,24).
    fn t87_border() -> legatum_core::PlayerView {
        let mut view = ViewBuilder::new(48, 32)
            .faction(Faction::Athens)
            .city(1, ME, Hex::new(12, 23), 3)
            .city(2, ENEMY, Hex::new(23, 18), 4)
            .unit(1, ME, UnitKind::Settler, Hex::new(15, 24))
            .unit(2, ENEMY, UnitKind::Horseman, Hex::new(18, 21))
            .build();
        view.diplomacy.legacy = false;
        view.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        set_armies(&mut view, &[(ME, 131), (ENEMY, 410)]);
        view
    }

    #[test]
    fn t87_visible_peace_army_prices_the_exposed_site_on_normal_only() {
        let view = t87_border();
        let mut p = planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        let exposed = Hex::new(19, 22);
        let distant = Hex::new(15, 24);
        assert_eq!(exposed.distance(Hex::new(18, 21)), 2);
        assert_eq!(exposed.distance(Hex::new(23, 18)), 4);
        assert!(p.ctx.threat_units.is_empty());
        assert_eq!(p.ctx.peace_armies.len(), 1);
        assert!(p.peace_army_site_risk(exposed) > p.peace_army_site_risk(distant));
        assert!(p.peace_army_site_score(exposed, 98) < 29);
        p.difficulty = AiDifficulty::Easy;
        assert_eq!(p.peace_army_site_score(exposed, 98), 98);
        assert_eq!(p.peace_army_site_score(distant, 29), 29);
    }

    #[test]
    fn t87_border_patrol_signals_the_public_army_two_turns_away() {
        let mut view = t87_border();
        view.units
            .iter_mut()
            .find(|u| u.owner == ENEMY)
            .unwrap()
            .pos = Hex::new(16, 18);
        let mut p = planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        let exposed = Hex::new(19, 22);
        assert_eq!(exposed.distance(Hex::new(16, 18)), 7);
        assert!(p.peace_army_site_score(exposed, 98) < 29);
        p.difficulty = AiDifficulty::Easy;
        assert_eq!(p.peace_army_site_score(exposed, 98), 98);
    }

    #[test]
    fn alliance_and_another_war_remove_or_reduce_the_peace_price() {
        let mut view = t87_border();
        let exposed = Hex::new(19, 22);
        let mut p = planner(&view, 7);
        p.difficulty = AiDifficulty::Normal;
        let peace = p.peace_army_site_risk(exposed);
        view.diplomacy.relations[0].state = RelationState::Alliance;
        let mut ally = planner(&view, 7);
        ally.difficulty = AiDifficulty::Normal;
        assert_eq!(ally.peace_army_site_risk(exposed), 0);
        view.diplomacy.relations[0].state = RelationState::Peace;
        view.diplomacy.relations.push(Relation {
            a: TeamId(2),
            b: TeamId(3),
            state: RelationState::War,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: Some(1),
            declarers: vec![TeamId(2)],
        });
        let mut busy = planner(&view, 7);
        busy.difficulty = AiDifficulty::Normal;
        assert!(busy.peace_army_site_risk(exposed) < peace);
    }
}

#[cfg(test)]
mod foreign_settler_race_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
    use legatum_core::diplomacy::{Relation, RelationState};
    use legatum_core::{AiDifficulty, Faction, TeamId, Terrain};

    fn peace_view(builder: ViewBuilder) -> legatum_core::PlayerView {
        let mut view = builder.build();
        view.diplomacy.legacy = false;
        view.diplomacy.relations.push(Relation {
            a: TeamId(0),
            b: TeamId(2),
            state: RelationState::Peace,
            effective_turn: 1,
            guarantee_until: 0,
            version: 1,
            security: None,
            war_id: None,
            declarers: vec![],
        });
        view
    }

    fn normal_planner(view: &legatum_core::PlayerView) -> Planner<'_> {
        let mut p = planner(view, 7);
        p.difficulty = AiDifficulty::Normal;
        p
    }

    #[test]
    fn settler_one_move_away_beats_foreign_settler_three_tiles_away_unable_to_found() {
        // Issue #1717 geometry: our Settler at (12, 8) is 1 move from site (12, 9);
        // foreign Settler at (9, 9) is 3 tiles away (within min_city_gap) on a tile
        // where it cannot legally found (within 3 tiles of an existing city at (6, 9)).
        let site = off(12, 9);
        let our_pos = off(12, 8);
        let foreign_pos = off(9, 9);
        assert_eq!(our_pos.distance(site), 1);
        assert_eq!(foreign_pos.distance(site), 3);

        let view = peace_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Celts)
                .city(1, ME, off(16, 9), 3)
                .city(2, ENEMY, off(6, 9), 3)
                .unit(1, ME, UnitKind::Settler, our_pos)
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p = normal_planner(&view);
        let s = view.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        assert!(
            !p.foreign_settler_beats_us(site, 1),
            "our Settler 1 move away must beat a foreign Settler 3 tiles away that cannot found where it stands"
        );

        let (_, notes) = trace_settler(UnitId(1), Some(site), || p.choose_site(s));
        assert!(
            !notes
                .iter()
                .any(|n| n.contains("probe tile rejected: foreign settler near")),
            "site should not be rejected for foreign settler near: {notes:?}"
        );
    }

    #[test]
    fn foreign_settler_able_to_found_this_turn_within_gap_still_rejects_site() {
        // Same geometry as above, except the foreign Settler at (9, 9) stands on a legal
        // site (no city within min_city_gap) so it can found on turn 0 before we arrive on turn 1.
        let site = off(12, 9);
        let our_pos = off(12, 8);
        let foreign_pos = off(9, 9);

        let view = peace_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Celts)
                .city(1, ME, off(16, 9), 3)
                .unit(1, ME, UnitKind::Settler, our_pos)
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p = normal_planner(&view);
        let s = view.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        assert!(
            p.foreign_settler_beats_us(site, 1),
            "foreign Settler able to found on turn 0 within min_city_gap beats our 1-turn trip"
        );

        let (_, notes) = trace_settler(UnitId(1), Some(site), || p.choose_site(s));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("probe tile rejected: foreign settler near")),
            "site should be rejected when foreign settler can claim first: {notes:?}"
        );
    }

    #[test]
    fn closer_or_tied_foreign_settler_on_contested_site_still_rejects() {
        // Even when the foreign Settler cannot found on its current tile (embarked on Coast),
        // it still beats or ties us when it is closer to or tied on the contested site.
        let site = off(12, 9);
        let foreign_pos = off(11, 9); // 1 tile from site, on Coast (cannot found here)
        assert_eq!(foreign_pos.distance(site), 1);

        // Tied: our Settler also 1 tile away (1 turn, distance 1).
        let tied_view = peace_view(
            ViewBuilder::new(24, 16)
                .city(1, ME, off(17, 9), 3)
                .terrain(foreign_pos, Terrain::Coast)
                .unit(1, ME, UnitKind::Settler, off(12, 8))
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p_tied = normal_planner(&tied_view);
        assert!(
            p_tied.foreign_settler_beats_us(site, 1),
            "tied turns on a contested site should still back off"
        );

        // Tied on unroaded Hills: both adjacent Settlers need 2 moves (1 turn).
        let hills_view = peace_view(
            ViewBuilder::new(24, 16)
                .city(1, ME, off(17, 9), 3)
                .terrain(site, Terrain::Hills)
                .terrain(foreign_pos, Terrain::Coast)
                .unit(1, ME, UnitKind::Settler, off(12, 8))
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p_hills = normal_planner(&hills_view);
        assert!(
            p_hills.foreign_settler_beats_us(site, 1),
            "tied adjacent Settlers on unroaded Hills (both 1 turn / 2 moves) must still back off"
        );

        // Closer: our Settler is 3 tiles away (2 turns) while foreign Settler is 1 tile away (1 turn).
        let closer_view = peace_view(
            ViewBuilder::new(24, 16)
                .city(1, ME, off(19, 9), 3)
                .terrain(foreign_pos, Terrain::Coast)
                .unit(1, ME, UnitKind::Settler, off(15, 9))
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p_closer = normal_planner(&closer_view);
        assert!(
            p_closer.foreign_settler_beats_us(site, 2),
            "closer foreign Settler must still reject the contested site"
        );
    }

    #[test]
    fn rival_settler_blocked_or_slowed_by_known_impassable_barrier_does_not_beat_us() {
        // Rival Settler is 2 hexes straight-line from `site` (would tie/beat a 2-turn trip
        // under straight-line distance) and cannot found where it stands (too close to its
        // own city), but a known Mountain range blocks the direct path.
        let site = off(12, 9);
        let foreign_pos = off(10, 9);
        assert_eq!(foreign_pos.distance(site), 2);

        // Unreachable rival: ring of Mountains around `foreign_pos` seals it off.
        let mut unreachable_builder = ViewBuilder::new(24, 16)
            .faction(Faction::Celts)
            .city(1, ME, off(18, 9), 3)
            .city(2, ENEMY, off(7, 9), 3)
            .unit(1, ME, UnitKind::Settler, off(15, 9)) // 3 tiles = 2 turns away
            .unit(2, ENEMY, UnitKind::Settler, foreign_pos);
        for n in foreign_pos.neighbors() {
            unreachable_builder = unreachable_builder.terrain(n, Terrain::Mountains);
        }
        let mut unreachable_view = peace_view(unreachable_builder);
        unreachable_view.players[ENEMY.0 as usize].faction = Faction::Rome;
        let p_unreachable = normal_planner(&unreachable_view);
        assert!(
            !p_unreachable.foreign_settler_beats_us(site, 2),
            "unreachable rival behind Mountains must not beat our Settler"
        );

        unreachable_view.players[ENEMY.0 as usize].faction = Faction::Switzerland;
        assert!(
            normal_planner(&unreachable_view).foreign_settler_beats_us(site, 2),
            "a Swiss Settler can cross the same ridge in time"
        );

        // Slower rival: a Mountain wall between `foreign_pos` and `site` forces a detour
        // that takes > 1 turn while our Settler is 1 move away.
        let slower_view = peace_view(
            ViewBuilder::new(24, 16)
                .faction(Faction::Celts)
                .city(1, ME, off(16, 9), 3)
                .city(2, ENEMY, off(7, 9), 3)
                .terrain(off(11, 8), Terrain::Mountains)
                .terrain(off(11, 9), Terrain::Mountains)
                .terrain(off(11, 10), Terrain::Mountains)
                .unit(1, ME, UnitKind::Settler, off(12, 8)) // 1 tile = 1 turn away
                .unit(2, ENEMY, UnitKind::Settler, foreign_pos),
        );
        let p_slower = normal_planner(&slower_view);
        assert!(
            !p_slower.foreign_settler_beats_us(site, 1),
            "rival slowed by a Mountain barrier must not beat our Settler 1 move away"
        );
    }

    #[test]
    fn wartime_threat_still_blocks_site_one_move_away() {
        // Safety control: at war with an enemy Spearman next to the site, our Settler
        // 1 move away must still reject the site for unit safety.
        let site = off(12, 9);
        let our_pos = off(12, 8);
        let view = ViewBuilder::new(24, 16)
            .faction(Faction::Celts)
            .city(1, ME, off(16, 9), 3)
            .unit(1, ME, UnitKind::Settler, our_pos)
            .unit(2, ENEMY, UnitKind::Spearman, off(11, 9))
            .build();
        let p = normal_planner(&view);
        let s = view.units.iter().find(|u| u.id == UnitId(1)).unwrap();
        let (_, notes) = trace_settler(UnitId(1), Some(site), || p.choose_site(s));
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("probe tile rejected:") && !n.contains("foreign settler")),
            "wartime military threat must still reject the unsafe site: {notes:?}"
        );
    }
}

#[cfg(test)]
mod scout_retreat_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
    use legatum_core::{AiDifficulty, Faction, PlayerId, Terrain};

    fn scout_order<'a>(p: &'a Planner<'_>, id: UnitId) -> Option<&'a Order> {
        p.orders.iter().find(|o| match o {
            Order::MoveUnit { unit, .. } | Order::SkipUnit { unit } => *unit == id,
            _ => false,
        })
    }

    #[test]
    fn exposed_wounded_scout_retreats_instead_of_marching_to_distant_sentry_post() {
        // Watched rusher city on the left would pull the scout via post_sentry,
        // while a barbarian threatens the scout's tile. Retreat must run first.
        let mut view = ViewBuilder::new(24, 14)
            .faction(Faction::Germany)
            .city(1, ME, off(10, 7), 3)
            .city(2, ENEMY, off(4, 7), 3)
            .unit_hp(1, ME, UnitKind::Scout, off(16, 7), 53)
            .unit(10, PlayerId::BARBARIAN, UnitKind::Spearman, off(15, 7))
            .build();
        view.players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .faction = Faction::Mongols;
        let model = crate::opponents::OpponentAssessments::default();
        let mut p = planner(&view, 74);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.sentry = 2;
        p.opponents = Some(&model);
        p.plan_scouts();

        let Some(Order::MoveUnit { to, .. }) = scout_order(&p, UnitId(1)) else {
            panic!("expected exposed scout to retreat, got {:?}", p.orders);
        };
        assert_eq!(
            p.unit_exposure_key(&view.units[0], *to).0,
            0,
            "scout must retreat to an unexposed tile, not march to sentry post (got {to:?})"
        );
        assert!(
            to.distance(off(16, 7)) <= 3,
            "retreat should pick a reachable this-turn safe tile, got {to:?}"
        );
    }

    #[test]
    fn scout_under_enemy_city_fire_retreats_instead_of_marching_to_sentry_post() {
        // Wounded scout at range 2 of a firing enemy city must retreat out of city
        // fire instead of letting post_sentry send it to a distant watched city.
        let mut view = ViewBuilder::new(24, 14)
            .faction(Faction::Athens)
            .city(1, ME, off(10, 7), 3)
            .city(2, ENEMY, off(4, 7), 3)
            .city(3, ENEMY, off(16, 7), 3)
            .walled(3)
            .unit_hp(1, ME, UnitKind::Scout, off(18, 7), 25)
            .build();
        view.players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .faction = Faction::Mongols;
        let model = crate::opponents::OpponentAssessments::default();
        let mut p = planner(&view, 150);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.sentry = 2;
        p.opponents = Some(&model);
        p.plan_scouts();

        let Some(Order::MoveUnit { to, .. }) = scout_order(&p, UnitId(1)) else {
            panic!(
                "expected scout under city fire to retreat, got {:?}",
                p.orders
            );
        };
        assert!(
            to.distance(off(16, 7)) > 2,
            "scout must step out of range-2 enemy city fire, got {to:?}"
        );
        assert_eq!(p.unit_exposure_key(&view.units[0], *to).0, 0);
    }

    #[test]
    fn unexposed_scout_does_not_march_through_danger_when_sentry_route_is_blocked() {
        // Scout at (12, 5) is safe where it stands, but a narrow land bridge to the
        // watched city at (2, 5) is blocked by a barbarian at (8, 5). post_sentry_at
        // must not fall back to MoveUnit(post) when campaign_approach returns None.
        let mut b = ViewBuilder::new(16, 10)
            .faction(Faction::Switzerland)
            .city(1, ME, off(13, 5), 3)
            .city(2, ENEMY, off(2, 5), 3)
            .unit(1, ME, UnitKind::Scout, off(12, 5))
            .unit(10, PlayerId::BARBARIAN, UnitKind::Spearman, off(8, 5));
        for y in 0..10 {
            if y != 5 {
                b = b.terrain(off(8, y), Terrain::Ocean);
            }
        }
        let mut view = b.build();
        view.players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .faction = Faction::Mongols;
        let model = crate::opponents::OpponentAssessments::default();
        let mut p = planner(&view, 40);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.sentry = 2;
        p.opponents = Some(&model);
        p.plan_scouts();

        if let Some(Order::MoveUnit { to, .. }) = scout_order(&p, UnitId(1)) {
            assert!(
                to.distance(off(2, 5)) > SENTRY_RADIUS,
                "scout must not march across the barbarian-blocked bridge to a sentry post (got {to:?})"
            );
        }
    }

    #[test]
    fn unexposed_scout_with_safe_route_still_posts_sentry() {
        // Control: when the scout is unexposed and has a clear safe route, post_sentry
        // still sends it toward the watched neighbor city.
        let mut view = ViewBuilder::new(20, 12)
            .faction(Faction::Germany)
            .city(1, ME, off(12, 6), 3)
            .city(2, ENEMY, off(5, 6), 3)
            .unit(1, ME, UnitKind::Scout, off(11, 6))
            .build();
        view.players
            .iter_mut()
            .find(|p| p.id == ENEMY)
            .unwrap()
            .faction = Faction::Mongols;
        let model = crate::opponents::OpponentAssessments::default();
        let mut p = planner(&view, 20);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.sentry = 2;
        p.opponents = Some(&model);
        p.plan_scouts();

        let Some(Order::MoveUnit { to, .. }) = scout_order(&p, UnitId(1)) else {
            panic!(
                "expected safe scout to move to sentry post, got {:?}",
                p.orders
            );
        };
        assert!(
            to.distance(off(5, 6)) <= SENTRY_RADIUS,
            "safe scout should still take sentry post near watched city, got {to:?}"
        );
    }

    #[test]
    fn settler_avoids_founding_beside_active_raiding_camp() {
        let camp = off(9, 8);
        let near_site = off(8, 8);
        let mut v = ViewBuilder::new(20, 16)
            .faction(Faction::India)
            .city(1, ME, off(3, 8), 3)
            .unit(1, ME, UnitKind::Settler, off(5, 8))
            .unit(2, PlayerId::BARBARIAN, UnitKind::Spearman, camp)
            // Active raider off-camp near the camp.
            .unit(3, PlayerId::BARBARIAN, UnitKind::Spearman, off(10, 8))
            .build();
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp,
                visible: true,
            });
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::India, AiDifficulty::Normal);
        let chosen = p.choose_site(&v.units[0]);
        assert!(
            chosen.is_none_or(|site| site.distance(camp) > 4),
            "settler must not choose a site within 4 hexes of an active raiding camp (got {chosen:?}, near_site={near_site:?})"
        );
    }

    #[test]
    fn dormant_barbarian_camp_does_not_block_settling_site() {
        // A dormant camp (only its guard, a barbarian Scout, and a second camp's stationary guard
        // nearby) at distance 4 from `target` (inside the 4-hex camp radius, outside
        // THREAT_RADIUS=3) must NOT block a legal founding site.
        let camp1 = off(12, 8);
        let camp2 = off(16, 8);
        let target = off(8, 8);
        let mut v = ViewBuilder::new(20, 16)
            .faction(Faction::India)
            .city(1, ME, off(3, 8), 3)
            .unit(1, ME, UnitKind::Settler, off(5, 8))
            .unit(2, PlayerId::BARBARIAN, UnitKind::Spearman, camp1)
            .unit(3, PlayerId::BARBARIAN, UnitKind::Spearman, camp2)
            .unit(4, PlayerId::BARBARIAN, UnitKind::Scout, off(14, 8))
            .build();
        v.diplomacy.legacy = false;
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp1,
                visible: true,
            });
        v.barbarian_camps
            .push(legatum_core::view::BarbarianCampView {
                pos: camp2,
                visible: true,
            });
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::India, AiDifficulty::Normal);
        assert!(
            !p.active_raiding_camp_near(target),
            "dormant camp with only guards and a Scout must not register as an active raiding camp"
        );
        // Block every other tile via `city_gap_blocked` so `target` (distance 4 from dormant
        // `camp1`) keeps full Grassland ring yields and is the sole legal site.
        let mut blocked = (*v.city_gap_blocked).clone();
        for x in 0..20 {
            for y in 0..16 {
                let h = off(x, y);
                if h != target {
                    blocked.insert(h);
                }
            }
        }
        v.city_gap_blocked = blocked.into();
        let mut p2 = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p2.difficulty = AiDifficulty::Normal;
        p2.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::India, AiDifficulty::Normal);
        assert_eq!(
            p2.choose_site(&v.units[0]),
            Some(target),
            "settler should still choose a safe legal site beside a dormant camp"
        );
        // Adding an actual off-camp barbarian raider near `camp1` turns it into an active raiding
        // camp, which then blocks `target`.
        let mut v_active = v.clone();
        v_active.units.push(
            ViewBuilder::new(20, 16)
                .unit(5, PlayerId::BARBARIAN, UnitKind::Spearman, off(13, 8))
                .build()
                .units[0]
                .clone(),
        );
        let mut p3 = Planner::new(
            &v_active,
            crate::Knobs::for_faction(Faction::India),
            Faction::India,
            1,
        );
        p3.difficulty = AiDifficulty::Normal;
        p3.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::India, AiDifficulty::Normal);
        assert!(p3.active_raiding_camp_near(target));
        assert_eq!(
            p3.choose_site(&v_active.units[0]),
            None,
            "active raiding camp must block the same site once an off-camp raider is present"
        );
    }
}
