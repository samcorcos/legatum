//! One fight, three calculations: the turn itself (`rules::battle::plan_fight`), the single
//! forecast (`forecast_attack_mode`) and, for a city, the combined assault
//! (`forecast_city_assault`) each add up the strength lines on their own. These tests hold them
//! to the same strengths, lines and damage, one modifier at a time and together, so that the
//! three can be merged without a change in play (#3164).
//!
//! What a forecast leaves out on purpose is not here: units and supply the viewer can't see, and
//! fights only resolution has (two units meeting on a tile, a defender caught leaving).
//! The Prepared bonus is compared for the single forecast only. The assault adds it against
//! units and not against the city, but a manual attack clears the bonus before it fights, so a
//! player's forecast should not have it (the online host does not clear it yet, #3172).

use super::*;
use crate::events::Event;
use crate::game::spawn_unit;
use crate::resources::update_supply;
use crate::rules::battle::{Fight, FightKind, Target, plan_fight};
use crate::rules::promotion::threshold;
use crate::state::GameState;
use crate::view::player_view;
use crate::view::tests::{P0, P2, add_city, at, test_state};
use crate::visibility;
use UnitKind::*;

/// `at(5, 5)` and, next to it, `at(6, 5)`.
const FROM: Hex = Hex { q: 3, r: 5 };
const TO: Hex = Hex { q: 4, r: 5 };

/// How the order of the forecast's lines compares with the turn's.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Same,
    /// The same lines, but the forecast names the river earlier than the turn (before the Cossack
    /// homeland line and the lines that depend on the defender) and Prepared later (after the
    /// defender lines). Merging the calculations should make these `Same`.
    Reordered,
}

struct Duel {
    s: GameState,
    a: UnitId,
    mode: AttackMode,
}

impl Duel {
    /// `attacker` of P0 on `FROM`, about to attack `TO` next to it.
    fn new(faction: Faction, attacker: UnitKind, mode: AttackMode) -> Self {
        let mut s = test_state(24, 16);
        assert_eq!((FROM, TO), (at(5, 5), at(6, 5)));
        assert_eq!(FROM.distance(TO), 1);
        s.player_mut(P0).faction = faction;
        let a = spawn_unit(&mut s, P0, attacker, FROM);
        Duel { s, a, mode }
    }

    fn against(mut self, faction: Faction, kind: UnitKind) -> (Self, UnitId) {
        self.s.player_mut(P2).faction = faction;
        let d = spawn_unit(&mut self.s, P2, kind, TO);
        (self, d)
    }

    fn at_city(mut self, hp: i32, walls_level: u8) -> (Self, CityId) {
        let c = add_city(&mut self.s, P2, TO, 4);
        let city = self.s.cities.get_mut(&c).unwrap();
        city.hp = hp;
        if walls_level > 0 {
            city.buildings.insert(BuildingKind::Walls);
            city.walls_level = walls_level;
        }
        (self, c)
    }

    fn unit(&mut self, id: UnitId) -> &mut crate::state::Unit {
        self.s.units.get_mut(&id).unwrap()
    }

    fn river(&mut self) {
        self.s
            .map
            .set_river_edge(FROM, FROM.direction_to(TO).unwrap());
    }

    fn terrain(&mut self, pos: Hex, terrain: Terrain) {
        self.s.map.get_mut(pos).unwrap().terrain = terrain;
    }

    fn view(&mut self) -> PlayerView {
        visibility::update_explored(&mut self.s);
        player_view(&self.s, P0)
    }

    fn fight(&self) -> Fight {
        let city = self.s.city_at(TO).map(|c| (c.id, c.hp));
        let unit = self.s.units_at(TO).find(|u| u.owner == P2).map(|u| u.id);
        let target = match (city, unit) {
            (Some((_, 0)), Some(garrison)) | (None, Some(garrison)) => Target::Unit(garrison),
            (Some((city, _)), _) => Target::City(city),
            (None, None) => panic!("nothing to attack"),
        };
        let kind = match self.mode {
            AttackMode::Melee => FightKind::Melee,
            AttackMode::Ranged => FightKind::Ranged,
        };
        plan_fight(&self.s, 1, self.a, target, kind)
    }

    /// Where the turn's hit on the city lands.
    fn city_hit(&self, c: CityId, fight: &Fight) -> combat::CityHit {
        let c = &self.s.cities[&c];
        combat::city_hit(
            c.walls_hp(),
            c.hp,
            fight.damage_to_defender,
            fight.wall_percent,
        )
    }

    /// The single forecast has the turn's strengths, lines and damage. `expect` names lines that
    /// must be there, so that a case can't pass without the modifier it is about.
    fn single(&mut self, name: &str, lines: Lines, expect: &[&str]) {
        let view = self.view();
        let f = forecast_attack_mode(&view, self.a, TO, self.mode)
            .unwrap_or_else(|| panic!("{name}: no forecast"));
        let fight = self.fight();
        same_lines(name, &f.attacker_strength, &fight.attacker_strength, lines);
        same_lines(
            name,
            &f.defender_strength,
            &fight.defender_strength,
            Lines::Same,
        );
        for label in expect {
            assert!(
                fight
                    .attacker_strength
                    .parts
                    .iter()
                    .chain(&fight.defender_strength.parts)
                    .any(|(l, _)| l.contains(label)),
                "{name}: no line has {label:?} in {fight:?}"
            );
        }
        // Against a city the forecast counts the Walls bar and the health together.
        let (dealt, to_walls) = match fight.target {
            Target::Unit(d) => (fight.damage_to_defender.min(self.s.units[&d].hp), 0),
            Target::City(c) => {
                let hit = self.city_hit(c, &fight);
                (hit.walls + hit.hp, hit.walls)
            }
        };
        assert_eq!(
            f.walls.as_ref().map_or(0, |w| w.expected_damage),
            to_walls,
            "{name}: Walls"
        );
        assert_eq!(f.expected_damage_to_defender, dealt, "{name}: dealt");
        let hp = self.s.units[&self.a].hp;
        assert_eq!(
            f.expected_damage_to_attacker,
            fight.damage_to_attacker.min(hp),
            "{name}: taken"
        );
    }

    /// The combined assault, with this attack alone in it, does what the turn's fight does. The
    /// assault gives no strengths, so it is compared by damage.
    fn assault(&mut self, name: &str) {
        let view = self.view();
        let f = forecast_city_assault(&view, self.a, TO, self.mode, &[])
            .unwrap_or_else(|| panic!("{name}: no assault forecast"));
        // Walls shoot before the melee, and the wounds weaken the attack.
        let shot = forecast_attack_mode(&view, self.a, TO, self.mode)
            .unwrap()
            .city_strike
            .filter(|_| self.mode == AttackMode::Melee)
            .map_or(0, |s| s.damage);
        let hp = self.s.units[&self.a].hp;
        self.unit(self.a).hp = hp - shot;
        let fight = self.fight();
        self.unit(self.a).hp = hp;

        let share = &f.shares[0];
        match fight.target {
            Target::City(c) => {
                let hit = self.city_hit(c, &fight);
                assert_eq!(
                    (share.walls, share.city_hp),
                    (hit.walls, hit.hp),
                    "{name}: Walls and city health"
                );
            }
            Target::Unit(d) => assert_eq!(
                share.defenders,
                fight.damage_to_defender.min(self.s.units[&d].hp),
                "{name}: garrison"
            ),
        }
        assert_eq!(f.reply, fight.damage_to_attacker, "{name}: reply");
    }

    fn both(&mut self, name: &str, lines: Lines, expect: &[&str]) {
        self.single(name, lines, expect);
        self.assault(name);
    }
}

fn same_lines(name: &str, forecast: &Breakdown, turn: &Breakdown, lines: Lines) {
    assert_eq!(forecast.total, turn.total, "{name}: {forecast:?} {turn:?}");
    match lines {
        Lines::Same => assert_eq!(forecast.parts, turn.parts, "{name}: lines"),
        Lines::Reordered => {
            assert_ne!(
                forecast.parts, turn.parts,
                "{name}: the order agrees now, so make this case `Same`"
            );
            let sorted = |b: &Breakdown| {
                let mut parts = b.parts.clone();
                parts.sort();
                parts
            };
            assert_eq!(sorted(forecast), sorted(turn), "{name}: lines");
        }
    }
}

#[test]
fn a_fight_between_units_has_the_turns_lines() {
    use AttackMode::{Melee, Ranged};
    use Faction::*;

    let (mut d, u) = Duel::new(Rome, Spearman, Melee).against(India, Horseman);
    d.unit(d.a).hp = 70;
    d.unit(u).fortify = 6;
    d.unit(u).hp = 60;
    d.terrain(TO, Terrain::Hills);
    d.single(
        "class, wounds, terrain",
        Lines::Same,
        &["Wounded", "Hills", "Fortified"],
    );

    let (mut d, _) = Duel::new(India, Horseman, Melee).against(India, Archer);
    d.river();
    d.single("river before class", Lines::Reordered, &["across a river"]);

    let (mut d, _) = Duel::new(India, Spearman, Melee).against(India, Spearman);
    d.river();
    d.single("river alone", Lines::Same, &["across a river"]);

    let (mut d, _) = Duel::new(India, Horseman, Melee).against(India, Archer);
    d.unit(d.a).prepared = true;
    d.single("Prepared after class", Lines::Reordered, &["Prepared"]);

    let (mut d, _) = Duel::new(India, Archer, Ranged).against(India, Spearman);
    d.unit(d.a).prepared = true;
    d.single("a Prepared shot", Lines::Same, &["Prepared"]);

    // The phalanx on both sides.
    let (mut d, _) = Duel::new(Sparta, Spearman, Melee).against(Sparta, Spearman);
    spawn_unit(&mut d.s, P0, Spearman, at(4, 5));
    spawn_unit(&mut d.s, P2, Spearman, at(7, 5));
    d.single("phalanx", Lines::Same, &["Phalanx"]);
    let fight = d.fight();
    for side in [&fight.attacker_strength, &fight.defender_strength] {
        assert!(side.parts.iter().any(|(l, _)| l == combat::PHALANX_LABEL));
    }

    // Cossacks at home, attacking and defending.
    let (mut d, _) = Duel::new(Russia, Cavalry, Melee).against(India, Musketman);
    d.s.map.get_mut(at(4, 5)).unwrap().owner = Some(P0);
    d.single("Cossack attacks", Lines::Same, &["homeland"]);
    d.river();
    d.single(
        "Cossack attacks over a river",
        Lines::Reordered,
        &["homeland"],
    );
    let (mut d, _) = Duel::new(India, Musketman, Melee).against(Russia, Cavalry);
    d.s.map.get_mut(at(7, 5)).unwrap().owner = Some(P2);
    d.single("Cossack defends", Lines::Same, &["homeland"]);

    // Short of Iron on both sides.
    let (mut d, _) = Duel::new(India, Pikeman, Melee).against(India, Pikeman);
    update_supply(&mut d.s, &mut Vec::new());
    d.single("supply", Lines::Same, &["supply"]);

    // The faction units' own lines.
    let (mut d, _) = Duel::new(Switzerland, Pikeman, Melee).against(India, Knight);
    d.single("Reisläufer attacks", Lines::Same, &["Reisläufer"]);
    let (mut d, _) = Duel::new(India, Knight, Melee).against(Switzerland, Pikeman);
    d.single("Reisläufer defends", Lines::Same, &["Reisläufer"]);
    let (mut d, _) = Duel::new(Celts, Phalangite, Melee).against(Celts, Phalangite);
    d.single(
        "Gaesatae",
        Lines::Same,
        &["furious charge", "no shield wall"],
    );
    let (mut d, _) = Duel::new(Egypt, Archer, Ranged).against(India, Spearman);
    d.single("Chariot Archer", Lines::Same, &["Shooting melee units"]);
    let (mut d, _) = Duel::new(Inca, Archer, Ranged).against(India, Spearman);
    d.terrain(FROM, Terrain::Hills);
    d.single("Warak'aq", Lines::Same, &["high ground"]);
    let (mut d, _) = Duel::new(Mongols, Cataphract, Ranged).against(India, Spearman);
    d.single("Keshig shoots", Lines::Same, &[]);
    let (mut d, _) = Duel::new(Russia, Spearman, Melee).against(Russia, Spearman);
    d.single("Mass Conscription", Lines::Same, &["Mass Conscription"]);
}

#[test]
fn promotions_have_the_turns_lines_in_a_fight_between_units() {
    use AttackMode::{Melee, Ranged};
    use Faction::India;
    use VeteranPerk::*;

    let xp = threshold(3).unwrap();
    for (kind, mode, perks, foe) in [
        (Spearman, Melee, [Shock, Breacher, Vanguard], Spearman),
        (Horseman, Melee, [Charge, Pursuit, Outflank], Archer),
        (Horseman, Melee, [Raider, Breakthrough, Pursuit], Spearman),
        (Archer, Ranged, [Volley, Deadeye, Bombardment], Spearman),
        (
            Archer,
            Ranged,
            [Siegecraft, Overwatch, FieldBattery],
            Horseman,
        ),
    ] {
        for wounded in [false, true] {
            let (mut d, u) = Duel::new(India, kind, mode).against(India, foe);
            d.unit(d.a).xp = xp;
            d.unit(d.a).promotions = perks.to_vec();
            if wounded {
                d.unit(u).hp = 80;
            }
            let name = format!("{kind:?} {perks:?}, wounded target: {wounded}");
            d.single(&name, Lines::Same, &["Level 3"]);
        }
    }
    for (kind, perks) in [
        (Spearman, [Bulwark, HoldTheLine, Stalwart]),
        (Archer, [Volley, Overwatch, FieldBattery]),
        (Horseman, [Charge, HeavyArmour, Outflank]),
    ] {
        for terrain in [Terrain::Grassland, Terrain::Hills, Terrain::Forest] {
            let (mut d, u) = Duel::new(India, Spearman, Melee).against(India, kind);
            d.unit(u).xp = xp;
            d.unit(u).promotions = perks.to_vec();
            d.terrain(TO, terrain);
            let name = format!("defending {kind:?} {perks:?} on {terrain:?}");
            d.single(&name, Lines::Same, &["Level 3"]);
        }
    }
}

#[test]
fn rome_has_the_turns_lines_against_barbarians() {
    for (kind, mode) in [(Spearman, AttackMode::Melee), (Archer, AttackMode::Ranged)] {
        let mut d = Duel::new(Faction::Rome, kind, mode);
        let b = spawn_unit(&mut d.s, PlayerId::BARBARIAN, Spearman, TO);
        let view = d.view();
        let f = forecast_attack_mode(&view, d.a, TO, mode).unwrap();
        let fight_kind = match mode {
            AttackMode::Melee => FightKind::Melee,
            AttackMode::Ranged => FightKind::Ranged,
        };
        let fight = plan_fight(&d.s, 1, d.a, Target::Unit(b), fight_kind);
        assert_eq!(f.attacker_strength, fight.attacker_strength);
        assert_eq!(f.defender_strength, fight.defender_strength);
        assert!(
            f.attacker_strength
                .parts
                .iter()
                .any(|(l, _)| l == combat::ROME_VS_BARBARIANS_LABEL)
        );
    }
}

#[test]
fn an_attack_on_a_city_has_the_turns_lines_and_damage_in_both_forecasts() {
    use AttackMode::{Melee, Ranged};
    use Faction::*;
    use VeteranPerk::*;

    for walls in [0, 1, 3] {
        for (faction, kind, mode, perks, expect) in [
            (India, Spearman, Melee, vec![], ""),
            (
                India,
                Pikeman,
                Melee,
                vec![Shock, Breacher, Vanguard],
                "+20%",
            ),
            (
                India,
                Horseman,
                Melee,
                vec![Charge, Breakthrough],
                "Mounted against a city",
            ),
            (Mongols, Cataphract, Ranged, vec![], ""),
            (Mongols, Cataphract, Melee, vec![], "Mounted against a city"),
            (
                India,
                Archer,
                Ranged,
                vec![Siegecraft, Deadeye, Bombardment],
                "+20%",
            ),
            (Inca, Archer, Ranged, vec![], "high ground"),
            (India, FieldCannon, Ranged, vec![], ""),
            (India, Artillery, Ranged, vec![], ""),
            (Celts, Phalangite, Melee, vec![], "furious charge"),
            (Russia, Cavalry, Melee, vec![], "homeland"),
        ] {
            for river in [false, true] {
                let (mut d, _) = Duel::new(faction, kind, mode).at_city(200, walls);
                d.s.map.get_mut(at(4, 5)).unwrap().owner = Some(P0);
                d.terrain(FROM, Terrain::Hills);
                d.unit(d.a).xp = threshold(perks.len().max(1) as u8).unwrap();
                d.unit(d.a).promotions = perks.clone();
                d.unit(d.a).hp = 90;
                let mut lines = Lines::Same;
                if river {
                    d.river();
                    if faction == Russia {
                        lines = Lines::Reordered;
                    }
                }
                let name = format!("{faction:?} {kind:?} {mode:?}, Walls {walls}, river {river}");
                let expect: Vec<&str> = [expect].into_iter().filter(|e| !e.is_empty()).collect();
                d.both(&name, lines, &expect);
            }
        }
        // The phalanx and missing supply.
        let (mut d, _) = Duel::new(Sparta, Spearman, Melee).at_city(200, walls);
        spawn_unit(&mut d.s, P0, Spearman, at(4, 5));
        d.both("phalanx at a city", Lines::Same, &["Phalanx"]);
        let (mut d, _) = Duel::new(India, Pikeman, Melee).at_city(200, walls);
        update_supply(&mut d.s, &mut Vec::new());
        d.both("supply at a city", Lines::Same, &["supply"]);
        // Siege bought for a unit takes the Walls it reaches out of the city's defence.
        let (mut d, _) = Duel::new(India, Pikeman, Melee).at_city(200, walls);
        d.unit(d.a).siege = true;
        d.s.player_mut(P0).techs.extend(TechId::ALL);
        assert_eq!(d.fight().wall_percent, 100, "Siege reaches these Walls");
        d.both("bought Siege", Lines::Same, &[]);
    }
}

#[test]
fn an_attack_on_a_fallen_citys_garrison_has_the_turns_lines_and_damage_in_both_forecasts() {
    use AttackMode::{Melee, Ranged};
    use Faction::*;
    use VeteranPerk::*;

    for (attacker, kind, mode, defender, garrison) in [
        (India, Spearman, Melee, India, Spearman),
        (India, Horseman, Melee, India, Archer),
        (India, Horseman, Melee, India, Spearman),
        (India, Knight, Melee, Switzerland, Pikeman),
        (Switzerland, Pikeman, Melee, India, Knight),
        (Egypt, Archer, Ranged, India, Spearman),
        (Inca, Archer, Ranged, India, Spearman),
        (Celts, Phalangite, Melee, Celts, Phalangite),
        (Russia, Cavalry, Melee, Russia, Cavalry),
        (India, Pikeman, Melee, India, Pikeman),
        (Sparta, Spearman, Melee, Sparta, Spearman),
    ] {
        for river in [false, true] {
            for terrain in [Terrain::Grassland, Terrain::Hills] {
                let (d, _) = Duel::new(attacker, kind, mode).at_city(0, 0);
                let (mut d, g) = d.against(defender, garrison);
                spawn_unit(&mut d.s, P0, kind, at(4, 5));
                spawn_unit(&mut d.s, P2, garrison, at(7, 5));
                d.s.map.get_mut(at(4, 5)).unwrap().owner = Some(P0);
                d.terrain(FROM, Terrain::Hills);
                d.terrain(TO, terrain);
                d.unit(g).fortify = 3;
                d.unit(g).hp = 90;
                d.unit(g).xp = threshold(2).unwrap();
                d.unit(g).promotions = vec![Bulwark, HoldTheLine];
                d.unit(d.a).xp = threshold(3).unwrap();
                d.unit(d.a).promotions = match mode {
                    Melee => vec![Shock, Pursuit, Outflank],
                    Ranged => vec![Volley, Deadeye, Bombardment],
                };
                update_supply(&mut d.s, &mut Vec::new());
                let name = format!(
                    "{attacker:?} {kind:?} at {defender:?} {garrison:?}, river {river}, {terrain:?}"
                );
                if river {
                    d.river();
                }
                // Only the order can differ, and only when the river line has another after it.
                let f = forecast_attack_mode(&d.view(), d.a, TO, mode).unwrap();
                let lines = if f.attacker_strength.parts == d.fight().attacker_strength.parts {
                    Lines::Same
                } else {
                    assert!(river, "{name}: only a river moves a line");
                    Lines::Reordered
                };
                d.both(&name, lines, &["Hold the Line"]);
            }
        }
    }
}

/// The garrison and the owner's units ordered in beside it, against two attackers: resolution
/// plays the whole round, so this also covers how the damage and the reply are shared out.
#[test]
fn a_supported_assault_ends_as_the_turn_does() {
    for (faction, kind) in [
        (Faction::India, Spearman),
        (Faction::Sparta, Spearman),
        (Faction::India, Horseman),
        (Faction::Russia, Cavalry),
    ] {
        let mut s = test_state(24, 16);
        s.player_mut(P0).faction = Faction::India;
        s.player_mut(P2).faction = faction;
        let target = at(7, 5);
        let around = target.neighbors();
        let c = add_city(&mut s, P2, target, 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let a = spawn_unit(&mut s, P0, Spearman, around[3]);
        let b = spawn_unit(&mut s, P0, Spearman, around[4]);
        let g = spawn_unit(&mut s, P2, kind, target);
        s.units.get_mut(&g).unwrap().fortify = 3;
        let helpers = [
            spawn_unit(&mut s, P2, kind, around[0]),
            spawn_unit(&mut s, P2, kind, around[1]),
        ];
        visibility::update_explored(&mut s);
        let f = forecast_city_assault_supported(
            &player_view(&s, P0),
            a,
            target,
            AttackMode::Melee,
            &[AlongsideAttack {
                unit: b,
                mode: AttackMode::Melee,
            }],
            &helpers,
        )
        .unwrap();
        for u in [a, b].into_iter().chain(helpers) {
            s.units.get_mut(&u).unwrap().goto = Some(target);
        }
        crate::rules::movement::resolve_movement(&mut s, &mut Vec::new());
        let hp = |u: UnitId| s.units.get(&u).map_or(0, |u| u.hp);
        let name = format!("{faction:?} {kind:?}");
        assert_eq!(f.supporters.len(), 2, "{name}");
        assert_eq!(f.garrison.unwrap().hp_after, hp(g), "{name}: garrison");
        for (id, x) in helpers.into_iter().zip(&f.supporters) {
            assert_eq!(x.hp_after, hp(id), "{name}: supporter");
        }
        assert_eq!(f.reply.min(100), 100 - hp(a), "{name}: reply");
    }
}

/// An air strike flies from its hangar: the turn stands a temporary unit in for it, and so does
/// the forecast.
#[test]
fn an_air_strike_has_the_turns_lines_and_damage() {
    use crate::orders::Order;
    for (kind, perks) in [
        (Bomber, vec![]),
        (
            Bomber,
            vec![VeteranPerk::DiveBomber, VeteranPerk::PrecisionBombing],
        ),
        (
            Fighter,
            vec![VeteranPerk::DiveBomber, VeteranPerk::PrecisionBombing],
        ),
        (Biplane, vec![]),
    ] {
        for city_hp in [None, Some(200), Some(0)] {
            let mut s = test_state(24, 16);
            let home = add_city(&mut s, P0, at(4, 5), 3);
            spawn_unit(&mut s, P0, Scout, FROM);
            if let Some(hp) = city_hp {
                let c = add_city(&mut s, P2, TO, 3);
                s.cities.get_mut(&c).unwrap().hp = hp;
            }
            spawn_unit(&mut s, P2, Spearman, TO);
            crate::rules::air::base_new(&mut s, home, kind);
            s.aircraft[0].xp = threshold(2).unwrap();
            s.aircraft[0].promotions = perks.clone();
            let plane = s.aircraft[0].id;
            update_supply(&mut s, &mut Vec::new());
            visibility::update_explored(&mut s);
            let name = format!("{kind:?} {perks:?} at city {city_hp:?}");
            let f = forecast_air_strike(&player_view(&s, P0), plane, TO)
                .unwrap_or_else(|| panic!("{name}: no forecast"));
            let orders = std::collections::BTreeMap::from([(
                P0,
                vec![Order::AirStrike { plane, target: TO }],
            )]);
            let (_, events) = crate::rules::resolve_tactical_turn(&s, &orders);
            let battle = events
                .iter()
                .find_map(|e| match e {
                    Event::Battle {
                        air_strike: true,
                        attacker_strength,
                        defender_strength,
                        damage_to_defender,
                        defender,
                        ..
                    } => Some((
                        attacker_strength,
                        defender_strength,
                        damage_to_defender,
                        defender,
                    )),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: no strike in {events:?}"));
            assert_eq!(&f.attacker_strength, battle.0, "{name}: attack lines");
            assert_eq!(&f.defender_strength, battle.1, "{name}: defence lines");
            let hp = city_hp.filter(|hp| *hp > 0).unwrap_or(100);
            assert_eq!(
                f.expected_damage_to_defender,
                (*battle.2).min(hp),
                "{name}: damage"
            );
            let at_city = matches!(battle.3, crate::events::Defender::City { .. });
            assert_eq!(at_city, city_hp == Some(200), "{name}: who defends");
        }
    }
}

/// The two part on one point: a unit in a city that isn't an enemy's. The turn gives it Hold the
/// Line for the city; the forecast looks only at enemy cities and doesn't. A unit can't normally
/// end a move in another empire's city (a peaceful one blocks it, an allied one is transit only).
/// Merging the calculations should take the turn's answer.
#[test]
fn hold_the_line_in_a_neutral_city_is_only_in_the_turn() {
    let (mut d, u) =
        Duel::new(Faction::India, Spearman, AttackMode::Melee).against(Faction::India, Spearman);
    let neutral = PlayerId(3);
    add_city(&mut d.s, neutral, TO, 3);
    // The attacker stands outside its land, which peace closes.
    d.s.map.get_mut(FROM).unwrap().owner = None;
    d.unit(u).xp = threshold(2).unwrap();
    d.unit(u).promotions = vec![VeteranPerk::Bulwark, VeteranPerk::HoldTheLine];
    let me = d.s.player(P0).team;
    let theirs = d.s.player(neutral).team;
    for r in &mut d.s.diplomacy.as_mut().unwrap().relations {
        if r.between(me, theirs) {
            r.state = crate::diplomacy::RelationState::Peace;
        }
    }
    let f = forecast_attack_mode(&d.view(), d.a, TO, d.mode).unwrap();
    let fight = plan_fight(&d.s, 1, d.a, Target::Unit(u), FightKind::Melee);
    assert_eq!(f.attacker_strength, fight.attacker_strength);
    let mut turn = fight.defender_strength;
    let (label, bonus) = turn.parts.pop().unwrap();
    assert!(label.starts_with("Hold the Line"), "{label}");
    assert_eq!(f.defender_strength.parts, turn.parts);
    assert_eq!(f.defender_strength.total, turn.total - bonus);
}
