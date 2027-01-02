//! One fight, three calculations: the turn itself (`rules::battle::plan_fight`), the single
//! forecast (`forecast_attack_mode`) and, for a city, the combined assault
//! (`forecast_city_assault`). All three add up a unit's strength in `combat::Fighter`, but each
//! fills it in from what it knows. These tests hold them to the same strengths, lines and
//! damage, one modifier at a time and together (#3164). A city's own shot and the Air Defence duel
//! have one forecast each, compared with the turn at the end of this file.
//!
//! What a forecast leaves out on purpose is not here: units the viewer can't see, and
//! fights only resolution has (two units meeting on a tile, a defender caught leaving).

use super::*;
use crate::events::Event;
use crate::game::spawn_unit;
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
        plan_fight(&self.s, self.a, target, kind)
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
    fn single(&mut self, name: &str, expect: &[&str]) {
        let view = self.view();
        let f = forecast_attack_mode(&view, self.a, TO, self.mode)
            .unwrap_or_else(|| panic!("{name}: no forecast"));
        let fight = self.fight();
        assert_eq!(f.attacker_strength, fight.attacker_strength, "{name}");
        assert_eq!(f.defender_strength, fight.defender_strength, "{name}");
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

    fn both(&mut self, name: &str, expect: &[&str]) {
        self.single(name, expect);
        self.assault(name);
    }
}

/// An easier AI's weaker units (`handicap`) are the turn's, attacking and defending.
#[test]
fn an_easier_ai_has_the_turns_lines() {
    let level = |d: &mut Duel, p: PlayerId, level| {
        d.s.player_mut(p).is_human = false;
        let seat = &mut d.s.setup.players[p.0 as usize];
        (seat.is_human, seat.difficulty) = (false, level);
    };
    for easy in [crate::AiDifficulty::VeryEasy, crate::AiDifficulty::Easy] {
        for (kind, mode) in [
            (Phalangite, AttackMode::Melee),
            (Archer, AttackMode::Ranged),
        ] {
            for side in [P0, P2] {
                let (mut d, _) =
                    Duel::new(Faction::India, kind, mode).against(Faction::Athens, Phalangite);
                level(&mut d, P0, crate::AiDifficulty::Normal);
                level(&mut d, P2, crate::AiDifficulty::Normal);
                level(&mut d, side, easy);
                d.single(&format!("{easy:?} {side:?} {kind:?}"), &["Easy level"]);
            }
        }
        let (mut d, _) = Duel::new(Faction::India, Phalangite, AttackMode::Melee).at_city(60, 0);
        level(&mut d, P0, easy);
        level(&mut d, P2, easy);
        d.both(&format!("{easy:?} against a city"), &["Easy level"]);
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
    d.single("class, wounds, terrain", &["Wounded", "Hills", "Fortified"]);

    let (mut d, _) = Duel::new(India, Horseman, Melee).against(India, Archer);
    d.river();
    d.single("river before class", &["across a river"]);

    let (mut d, _) = Duel::new(India, Spearman, Melee).against(India, Spearman);
    d.river();
    d.single("river alone", &["across a river"]);

    // The phalanx on both sides.
    let (mut d, _) = Duel::new(Sparta, Spearman, Melee).against(Sparta, Spearman);
    spawn_unit(&mut d.s, P0, Spearman, at(4, 5));
    spawn_unit(&mut d.s, P2, Spearman, at(7, 5));
    d.single("phalanx", &["Phalanx"]);
    let fight = d.fight();
    for side in [&fight.attacker_strength, &fight.defender_strength] {
        assert!(side.parts.iter().any(|(l, _)| l == combat::PHALANX_LABEL));
    }

    // Cossacks at home, attacking and defending.
    let (mut d, _) = Duel::new(Russia, Cavalry, Melee).against(India, Musketman);
    d.s.map.get_mut(at(4, 5)).unwrap().owner = Some(P0);
    d.single("Cossack attacks", &["homeland"]);
    d.river();
    d.single("Cossack attacks over a river", &["homeland"]);
    let (mut d, _) = Duel::new(India, Musketman, Melee).against(Russia, Cavalry);
    d.s.map.get_mut(at(7, 5)).unwrap().owner = Some(P2);
    d.single("Cossack defends", &["homeland"]);

    // The faction units' own lines.
    let (mut d, _) = Duel::new(Switzerland, Pikeman, Melee).against(India, Knight);
    d.single("Reisläufer attacks", &["Reisläufer"]);
    let (mut d, _) = Duel::new(India, Knight, Melee).against(Switzerland, Pikeman);
    d.single("Reisläufer defends", &["Reisläufer"]);
    let (mut d, _) = Duel::new(Celts, Phalangite, Melee).against(Celts, Phalangite);
    d.single("Gaesatae", &["furious charge", "no shield wall"]);
    let (mut d, _) = Duel::new(Egypt, Archer, Ranged).against(India, Spearman);
    d.single("Chariot Archer", &["Shooting melee units"]);
    let (mut d, _) = Duel::new(Inca, Archer, Ranged).against(India, Spearman);
    d.terrain(FROM, Terrain::Hills);
    d.single("Warak'aq", &["high ground"]);
    let (mut d, _) = Duel::new(Mongols, crate::data::KESHIG_KIND, Ranged).against(India, Spearman);
    d.single("Keshig shoots", &[]);
    let (mut d, _) = Duel::new(Russia, Spearman, Melee).against(Russia, Spearman);
    d.single("Mass Conscription", &["Mass Conscription (−10%)"]);
    let (mut d, _) = Duel::new(Russia, Spearman, Melee).against(Russia, Spearman);
    d.s.setup.rule_experiments.peoples_test = true;
    d.single("The peoples test", &["Mass Conscription (−20%)"]);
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
            d.single(&name, &["Level 3"]);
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
            d.single(&name, &["Level 3"]);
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
        let fight = plan_fight(&d.s, d.a, Target::Unit(b), fight_kind);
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

/// On an easier level barbarians are weaker in the turn and in the forecast alike.
#[test]
fn barbarians_have_the_turns_lines_on_an_easier_level() {
    for (kind, mode, fight_kind) in [
        (Spearman, AttackMode::Melee, FightKind::Melee),
        (Archer, AttackMode::Ranged, FightKind::Ranged),
    ] {
        let against = |level| {
            let mut d = Duel::new(Faction::India, kind, mode);
            for (i, p) in d.s.players.iter_mut().enumerate() {
                p.is_human = i == 0;
                let seat = &mut d.s.setup.players[i];
                (seat.is_human, seat.difficulty) = (i == 0, level);
            }
            let b = spawn_unit(&mut d.s, PlayerId::BARBARIAN, Spearman, TO);
            let f = forecast_attack_mode(&d.view(), d.a, TO, mode).unwrap();
            let fight = plan_fight(&d.s, d.a, Target::Unit(b), fight_kind);
            assert_eq!(f.attacker_strength, fight.attacker_strength);
            assert_eq!(f.defender_strength, fight.defender_strength);
            f.defender_strength
        };
        let full = against(crate::AiDifficulty::Normal);
        for level in [crate::AiDifficulty::VeryEasy, crate::AiDifficulty::Easy] {
            let weaker = against(level);
            assert!(weaker.total < full.total, "{level:?}");
            let named = |(l, _): &(String, i32)| l.contains("Easy level");
            assert!(weaker.parts.iter().any(named), "{level:?}");
        }
    }
}

#[test]
fn half_built_walls_absorb_hits_and_add_half_strength_without_firing() {
    for (kind, mode) in [(Horseman, AttackMode::Melee), (Archer, AttackMode::Ranged)] {
        let (mut d, id) = Duel::new(Faction::Mongols, kind, mode).at_city(200, 0);
        d.s.player_mut(P2).faction = Faction::India;
        let c = d.s.cities.get_mut(&id).unwrap();
        c.walls_level = 1;
        c.walls_damage = 50;
        let v = d.view();
        let town = v.cities.iter().find(|c| c.id == id).unwrap();
        assert!(!city_fires(town));
        assert_eq!(town.walls_hp, 50);
        let fight = d.fight();
        assert_eq!(fight.wall_percent, 50);
        assert!(
            fight
                .defender_strength
                .parts
                .contains(&("Walls".to_string(), 5))
        );
        d.both("half-built Walls", &["Walls"]);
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
            (Mongols, crate::data::KESHIG_KIND, Ranged, vec![], ""),
            (
                Mongols,
                crate::data::KESHIG_KIND,
                Melee,
                vec![],
                "Mounted against a city",
            ),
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
                if river {
                    d.river();
                }
                let name = format!("{faction:?} {kind:?} {mode:?}, Walls {walls}, river {river}");
                let expect: Vec<&str> = [expect].into_iter().filter(|e| !e.is_empty()).collect();
                d.both(&name, &expect);
            }
        }
        // The phalanx.
        let (mut d, _) = Duel::new(Sparta, Spearman, Melee).at_city(200, walls);
        spawn_unit(&mut d.s, P0, Spearman, at(4, 5));
        d.both("phalanx at a city", &["Phalanx"]);
        // Siege bought for a unit takes the Walls it reaches out of the city's defence.
        let (mut d, _) = Duel::new(India, Pikeman, Melee).at_city(200, walls);
        d.unit(d.a).siege = true;
        d.s.player_mut(P0).techs.extend(TechId::ALL);
        assert_eq!(d.fight().wall_percent, 100, "Siege reaches these Walls");
        d.both("bought Siege", &[]);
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
                let name = format!(
                    "{attacker:?} {kind:?} at {defender:?} {garrison:?}, river {river}, {terrain:?}"
                );
                if river {
                    d.river();
                }
                d.both(&name, &["Hold the Line"]);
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
        (Faction::India, Archer),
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
            // The city's own interceptor is weaker too when an easier AI holds it.
            s.player_mut(P2).is_human = false;
            s.setup.players[P2.0 as usize].difficulty = crate::AiDifficulty::VeryEasy;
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

/// A unit in a city that isn't an enemy's still gets Hold the Line for the city. A unit can't
/// normally end a move there (a peaceful city blocks it, an allied one is transit only).
#[test]
fn hold_the_line_counts_in_a_neutral_city() {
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
    let fight = plan_fight(&d.s, d.a, Target::Unit(u), FightKind::Melee);
    assert_eq!(f.attacker_strength, fight.attacker_strength);
    assert_eq!(f.defender_strength, fight.defender_strength);
    let (label, _) = f.defender_strength.parts.last().unwrap();
    assert!(label.starts_with("Hold the Line"), "{label}");
}

/// A walled city shoots by itself. Its forecast has the shot's strengths, lines and damage, and
/// the quiet one the same totals.
#[test]
fn a_citys_own_shot_has_the_turns_lines_and_damage() {
    use AttackMode::Melee;
    use Faction::*;
    use VeteranPerk::*;

    for (faction, kind, perks, expect) in [
        (India, Spearman, vec![], "Fortified"),
        (Sparta, Spearman, vec![], "Phalanx"),
        (Russia, Cavalry, vec![], "homeland"),
        (Celts, Phalangite, vec![], "no shield wall"),
        (India, Spearman, vec![Bulwark, HoldTheLine], "Bulwark"),
        (India, Horseman, vec![Charge, HeavyArmour], "Heavy Armour"),
    ] {
        for (city_faction, walls, city_hp) in [(India, 1, 200), (Rome, 3, 90)] {
            let (mut d, c) = Duel::new(faction, kind, Melee).at_city(city_hp, walls);
            d.s.player_mut(P2).faction = city_faction;
            spawn_unit(&mut d.s, P0, kind, at(4, 5));
            d.s.map.get_mut(at(4, 5)).unwrap().owner = Some(P0);
            d.terrain(FROM, Terrain::Hills);
            d.unit(d.a).hp = 70;
            d.unit(d.a).fortify = 3;
            d.unit(d.a).xp = threshold(perks.len().max(1) as u8).unwrap();
            d.unit(d.a).promotions = perks.clone();
            let name = format!("{city_faction:?} Walls {walls} at {faction:?} {kind:?} {perks:?}");

            let view = d.view();
            let city = view.cities.iter().find(|x| x.id == c).unwrap();
            let unit = view.units.iter().find(|u| u.id == d.a).unwrap();
            let f = forecast_city_strike(&view, city, unit, FROM)
                .unwrap_or_else(|| panic!("{name}: no forecast"));
            let quiet = forecast_city_strike_quiet(&view, city, unit, FROM).unwrap();
            let mut events = Vec::new();
            crate::rules::battle::resolve_ranged(&mut d.s, &[], &mut events);
            let Some(Event::Battle {
                attacker_strength,
                defender_strength,
                damage_to_defender,
                ..
            }) = events.first()
            else {
                panic!("{name}: no shot in {events:?}")
            };
            assert_eq!(&f.city_strength, attacker_strength, "{name}: city");
            assert_eq!(&f.attacker_defense, defender_strength, "{name}: unit");
            assert_eq!(f.damage, *damage_to_defender, "{name}: damage");
            assert_eq!(
                (
                    quiet.city_strength.total,
                    quiet.attacker_defense.total,
                    quiet.damage
                ),
                (attacker_strength.total, defender_strength.total, f.damage),
                "{name}: quiet"
            );
            assert!(
                defender_strength
                    .parts
                    .iter()
                    .any(|(l, _)| l.contains(expect)),
                "{name}: no line has {expect:?} in {defender_strength:?}"
            );
        }
    }
}

/// A city's Air Defence meets a strike with a Jet Fighter of its own, which the turn makes for
/// the duel and the forecast makes up.
#[test]
fn an_air_defence_duel_has_the_turns_lines_and_damage() {
    use crate::orders::Order;
    use VeteranPerk::*;

    for (kind, perks) in [
        (Bomber, vec![]),
        (Bomber, vec![DiveBomber, PrecisionBombing]),
        (Fighter, vec![Dogfighter, Ace]),
        (Biplane, vec![]),
    ] {
        for (hp, terrain) in [(100, Terrain::Grassland), (60, Terrain::Hills)] {
            let mut s = test_state(24, 16);
            let home = add_city(&mut s, P0, at(4, 5), 3);
            spawn_unit(&mut s, P0, Scout, FROM);
            let c = add_city(&mut s, P2, TO, 3);
            s.cities
                .get_mut(&c)
                .unwrap()
                .buildings
                .insert(BuildingKind::AirDefence);
            s.map.get_mut(TO).unwrap().terrain = terrain;
            crate::rules::air::base_new(&mut s, home, kind);
            s.aircraft[0].hp = hp;
            s.aircraft[0].xp = threshold(2).unwrap();
            s.aircraft[0].promotions = perks.clone();
            let plane = s.aircraft[0].id;
            visibility::update_explored(&mut s);
            let name = format!("{kind:?} {perks:?}, health {hp}, {terrain:?}");
            let f = forecast_air_strike(&player_view(&s, P0), plane, TO)
                .and_then(|f| f.air_defence)
                .unwrap_or_else(|| panic!("{name}: no duel forecast"));
            let orders = std::collections::BTreeMap::from([(
                P0,
                vec![Order::AirStrike { plane, target: TO }],
            )]);
            let (_, events) = crate::rules::resolve_tactical_turn(&s, &orders);
            let (striker, interceptor, damage) = events
                .iter()
                .find_map(|e| match e {
                    Event::Battle {
                        ranged: false,
                        attacker,
                        attacker_strength,
                        defender_strength,
                        damage_to_attacker,
                        ..
                    } if attacker.unit() == Some(plane) => {
                        Some((attacker_strength, defender_strength, *damage_to_attacker))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name}: no duel in {events:?}"));
            assert_eq!(f.striker_strength, striker.total, "{name}: striker");
            assert_eq!(f.striker_parts, striker.parts, "{name}: striker lines");
            assert_eq!(f.interceptor_strength, interceptor.total, "{name}: defence");
            assert_eq!(
                f.interceptor_parts, interceptor.parts,
                "{name}: defence lines"
            );
            assert_eq!(
                f.expected_damage_to_attacker,
                damage.min(hp),
                "{name}: damage"
            );
            assert_eq!(f.loss_chance, if damage >= hp { 100 } else { 0 }, "{name}");
        }
    }
}

#[test]
fn the_second_melee_round_hits_the_wounded_guard_without_another_reply() {
    let (mut duel, city) = Duel::new(Faction::India, Spearman, AttackMode::Melee).at_city(40, 0);
    let front = duel.a;
    let guard = spawn_unit(&mut duel.s, P2, Spearman, TO);
    duel.unit(guard).fortify = 3;
    let via = TO.neighbor(2);
    let rear = spawn_unit(&mut duel.s, P0, Spearman, via.neighbor(2));
    let view = duel.view();
    let movement = AssaultMovement {
        routes: vec![AssaultRoute {
            unit: rear,
            path: vec![via, TO],
        }],
        departing: vec![rear],
    };
    let forecast = |unit, other| {
        forecast_city_assault_with_movement(
            &view,
            unit,
            TO,
            AttackMode::Melee,
            &[AlongsideAttack {
                unit: other,
                mode: AttackMode::Melee,
            }],
            Some(&movement),
        )
        .unwrap()
    };
    let first = forecast(front, rear);
    let second = forecast(rear, front);
    assert_eq!(first.reply_attackers, Some(1));
    assert_eq!(second.reply_attackers, Some(0));
    duel.unit(front).goto = Some(TO);
    duel.unit(rear).goto = Some(TO);
    duel.unit(rear).path = vec![via, TO];
    crate::rules::movement::resolve_movement(&mut duel.s, &mut Vec::new());
    assert_eq!(first.reply, 100 - duel.s.units[&front].hp);
    assert_eq!(second.reply, 100 - duel.s.units[&rear].hp);
    for f in [first, second] {
        assert_eq!(f.attacks, 2);
        assert_eq!(f.city_hp_after, duel.s.cities[&city].hp);
        assert_eq!(f.garrison.unwrap().hp_after, duel.s.units[&guard].hp);
    }
}

#[test]
fn melee_uses_the_city_and_garrison_left_by_the_volley() {
    use crate::Order;
    use crate::rules::test_support::{city, game, hex, unit};
    // City, guard, attacker, city fire, counterattack. Equality is lethal.
    for (hp, guard, start, fire, reply) in [
        (45, 0, 23, 0, 24),
        (45, 0, 24, 0, 24),
        (45, 0, 25, 0, 24),
        (1, 1, 100, 0, 0), // The volley empties the city and kills its garrison before melee.
        (0, 41, 31, 0, 28),
        (0, 35, 28, 0, 28),
        (0, 35, 29, 0, 28),
        (0, 10, 25, 0, 0),
        (25, 0, 63, 38, 24),
    ] {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(1, 1), 2);
        let to = hex(5, 4);
        let c = city(&mut s, 1, to, 3);
        let target = s.cities.get_mut(&c).unwrap();
        target.hp = hp;
        if fire > 0 {
            target.buildings.insert(BuildingKind::Walls);
            target.walls_level = 1;
            target.walls_damage = 99;
        }
        let spear = unit(&mut s, 0, Spearman, hex(4, 4));
        s.units.get_mut(&spear).unwrap().hp = start;
        let bow = unit(&mut s, 0, Archer, hex(3, 4));
        let g = (guard > 0).then(|| {
            let id = unit(&mut s, 1, Spearman, to);
            s.units.get_mut(&id).unwrap().hp = guard;
            id
        });
        visibility::update_explored(&mut s);
        let orders = vec![
            Order::RangedAttack {
                unit: bow,
                target: to,
            },
            Order::MoveUnit { unit: spear, to },
        ];
        assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
        if guard == 1 {
            let volley = [(P0, orders[..1].to_vec())].into();
            let (shot, _) = crate::rules::test_support::resolve_units(&s, &volley);
            assert!(!shot.units.contains_key(&g.unwrap()));
        }
        let (next, _) = crate::resolve_turn(&s, &[(P0, orders)].into());
        let after = next.units.get(&spear).map_or(0, |u| u.hp);
        assert_eq!(
            after,
            (start - fire - reply).max(0),
            "city {hp}, guard {guard}, spear {start}"
        );
        assert_eq!(next.cities[&c].owner == P0, after > 0);
        let queue = [
            AlongsideAttack {
                unit: bow,
                mode: AttackMode::Ranged,
            },
            AlongsideAttack {
                unit: spear,
                mode: AttackMode::Melee,
            },
        ];
        for a in queue {
            let predict =
                |s| forecast_city_assault(&player_view(s, P0), a.unit, to, a.mode, &queue).unwrap();
            let f = predict(&s);
            assert_eq!(f.reply, if a.unit == spear { reply } else { 0 });
            assert_eq!(f.capture_chance, if after > 0 { 100 } else { 0 });
            if let Some(id) = g {
                assert_eq!(f.garrison.as_ref().unwrap().hp_after, 0);
                let mut hidden = s.clone();
                hidden.units.get_mut(&id).unwrap().xp = 15;
                assert_eq!(f, predict(&hidden));
            }
        }
    }
}

#[test]
fn each_volley_uses_one_strength_snapshot() {
    use crate::Order;
    use crate::rules::test_support::{city, game, hex, unit};
    let mut s = game(&[0, 1]);
    s.players[0].gold = 100; // Keep upkeep from disbanding one of the four attackers.
    city(&mut s, 0, hex(1, 1), 2);
    let to = hex(5, 4);
    let c = city(&mut s, 1, to, 3);
    let mut orders = Vec::new();
    let mut queue = Vec::new();
    for (i, kind) in [Archer, Archer, Spearman, Spearman].into_iter().enumerate() {
        let unit = unit(&mut s, 0, kind, to.neighbor(i));
        let mode = if kind == Archer {
            orders.push(Order::RangedAttack { unit, target: to });
            AttackMode::Ranged
        } else {
            orders.push(Order::MoveUnit { unit, to });
            AttackMode::Melee
        };
        queue.push(AlongsideAttack { unit, mode });
    }
    visibility::update_explored(&mut s);
    assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
    let (next, _) = crate::resolve_turn(&s, &[(P0, orders)].into());
    let view = player_view(&s, P0);
    for a in &queue {
        let f = forecast_city_assault(&view, a.unit, to, a.mode, &queue).unwrap();
        assert_eq!(f.city_hp_after, next.cities[&c].hp);
        for ranged in [true, false] {
            let hits: Vec<_> = f.shares.iter().filter(|h| h.ranged == ranged).collect();
            assert_eq!(hits[0].city_hp, hits[1].city_hp);
        }
        assert_eq!(f.reply, 100 - next.units[&a.unit].hp);
    }
}

#[test]
fn melee_hits_follow_unit_ids_while_shares_start_with_the_selection() {
    use crate::Order;
    use crate::rules::test_support::{city, game, hex, resolve_units, unit};
    // The Horseman is much better against the Archer than against the city.
    // Only the Spearman breaking the city first leaves enough damage to capture.
    for first in [Spearman, Horseman] {
        let mut s = game(&[0, 1]);
        city(&mut s, 0, hex(1, 1), 2);
        let to = hex(5, 4);
        let c = city(&mut s, 1, to, 3);
        s.cities.get_mut(&c).unwrap().hp = 40;
        let g = unit(&mut s, 1, Archer, to);
        s.units.get_mut(&g).unwrap().hp = 80;
        let second = if first == Spearman {
            Horseman
        } else {
            Spearman
        };
        let low = unit(&mut s, 0, first, hex(4, 4));
        let high = unit(&mut s, 0, second, hex(6, 4));
        visibility::update_explored(&mut s);
        let orders = vec![
            Order::MoveUnit { unit: high, to },
            Order::MoveUnit { unit: low, to },
        ];
        assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
        let (next, _) = resolve_units(&s, &[(P0, orders)].into());
        let taken = next.cities[&c].owner == P0;
        assert_eq!(taken, first == Spearman);
        let view = player_view(&s, P0);
        let queue = [high, low].map(|unit| AlongsideAttack {
            unit,
            mode: AttackMode::Melee,
        });
        for a in queue {
            let f = forecast_city_assault(&view, a.unit, to, a.mode, &queue).unwrap();
            assert_eq!(f.capture_chance, if taken { 100 } else { 0 });
            assert_eq!(f.reply, 100 - next.units[&a.unit].hp);
            assert_eq!(f.shares[0].unit, a.unit);
            for h in &f.shares {
                assert_eq!(h.city_hp, if h.unit == low { 40 } else { 0 });
            }
        }
    }
}

fn recovered_walls(population: i32) -> (GameState, CityId, CityId) {
    use crate::rules::test_support::{city, game, hex};
    let mut s = game(&[0, 1]);
    s.players[1].faction = Faction::Byzantium;
    s.setup.players[1].faction = Faction::Byzantium;
    let home = city(&mut s, 0, hex(2, 4), 2);
    let to = hex(5, 4);
    let c = city(&mut s, 1, to, population);
    let target = s.cities.get_mut(&c).unwrap();
    target.hp = 0;
    target
        .buildings
        .extend([BuildingKind::Walls, BuildingKind::WallsOfConstantinople]);
    target.walls_level = 1;
    (s, home, c)
}

#[test]
fn recovered_walls_do_not_shield_a_fallen_citys_garrison() {
    use crate::Order;
    use crate::rules::test_support::{hex, resolve_units, unit};
    // A surviving guard, a guard killed by the volley, and an empty city with
    // a held shot that either lands after movement or is cancelled by capture.
    for (guard, melee) in [(100, true), (10, true), (0, false), (0, true)] {
        let (mut s, _, c) = recovered_walls(8);
        let to = s.cities[&c].pos;
        let g = (guard > 0).then(|| {
            let id = unit(&mut s, 1, Spearman, to);
            s.units.get_mut(&id).unwrap().hp = guard;
            id
        });
        let bow = unit(&mut s, 0, Archer, hex(3, 4));
        let spear = unit(&mut s, 0, Spearman, hex(4, 4));
        let mut orders = vec![Order::RangedAttack {
            unit: bow,
            target: to,
        }];
        let mut queue = vec![AlongsideAttack {
            unit: bow,
            mode: AttackMode::Ranged,
        }];
        if melee {
            orders.push(Order::MoveUnit { unit: spear, to });
            queue.push(AlongsideAttack {
                unit: spear,
                mode: AttackMode::Melee,
            });
        }
        visibility::update_explored(&mut s);
        assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
        let (next, _) = resolve_units(&s, &[(P0, orders)].into());
        let taken = next.cities[&c].owner == P0;
        assert_eq!(taken, melee && guard <= 10);
        let view = player_view(&s, P0);
        for a in &queue {
            let f = forecast_city_assault(&view, a.unit, to, a.mode, &queue).unwrap();
            assert_eq!(f.capture_chance, if taken { 100 } else { 0 });
            assert_eq!(f.reply, 100 - next.units[&a.unit].hp);
            assert_eq!(f.walls_hp, 1000);
            // Capture removes the wonder after fighting. No hit broke it.
            assert_eq!(
                f.walls_hp_after,
                if taken {
                    1000
                } else {
                    next.cities[&c].walls_hp()
                }
            );
            if let Some(id) = g {
                let left = next.units.get(&id).map_or(0, |u| u.hp);
                assert_eq!(f.garrison.unwrap().hp_after, left);
                assert_eq!(
                    f.shares.iter().map(|h| h.defenders).sum::<i32>(),
                    guard - left
                );
            } else {
                let shot = f.shares.iter().find(|h| h.unit == bow).unwrap();
                assert_eq!(shot.population > 0, !taken);
                assert_eq!(shot.walls > 0, !taken);
            }
        }
    }
}

#[test]
fn recovered_walls_do_not_protect_an_entering_guard() {
    use crate::Order;
    use crate::rules::test_support::{resolve_units, unit};
    for hp in [10, 60, 100] {
        let (mut s, _, c) = recovered_walls(8);
        let to = s.cities[&c].pos;
        let guard = unit(&mut s, 1, Spearman, to.neighbor(1));
        s.units.get_mut(&guard).unwrap().hp = hp;
        let pair = [3, 4].map(|i| unit(&mut s, 0, Pikeman, to.neighbor(i)));
        visibility::update_explored(&mut s);
        let orders = pair.map(|unit| Order::MoveUnit { unit, to }).to_vec();
        let relief = vec![Order::MoveUnit { unit: guard, to }];
        let (next, _) = resolve_units(&s, &[(P0, orders), (PlayerId(1), relief)].into());
        let taken = next.cities[&c].owner == P0;
        assert_eq!(taken, hp < 100);
        let queue = pair.map(|unit| AlongsideAttack {
            unit,
            mode: AttackMode::Melee,
        });
        for a in pair {
            let f = forecast_city_assault_supported(
                &player_view(&s, P0),
                a,
                to,
                AttackMode::Melee,
                &queue,
                &[guard],
            )
            .unwrap();
            assert_eq!(f.capture_chance, if taken { 100 } else { 0 });
            assert_eq!(
                f.supporters[0].hp_after,
                next.units.get(&guard).map_or(0, |u| u.hp)
            );
            assert_eq!(f.walls_hp_after, 1000);
        }
    }
}

#[test]
fn single_bomber_overkill_requires_empty_walls() {
    use crate::Order;
    use crate::rules::test_support::{resolve_units, unit};

    for walls in [true, false] {
        let (mut s, home, c) = recovered_walls(2);
        let city = s.cities.get_mut(&c).unwrap();
        if !walls {
            city.buildings.clear();
            city.walls_level = 0;
        }
        let target = city.pos;
        let guard = unit(&mut s, 1, Spearman, target);
        s.units.get_mut(&guard).unwrap().hp = 10;
        unit(&mut s, 0, Scout, target.neighbor(3)); // Spot the garrison.
        crate::rules::air::base_new(&mut s, home, Bomber);
        let plane = s.aircraft.last().unwrap().id;
        visibility::update_explored(&mut s);

        let orders = vec![Order::AirStrike { plane, target }];
        assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
        let f = forecast_air_strike(&player_view(&s, P0), plane, target).unwrap();
        let (next, events) = resolve_units(&s, &[(P0, orders)].into());
        assert!(!next.units.contains_key(&guard));
        let mut bombards = events
            .iter()
            .filter(|e| matches!(e, Event::CityBombarded { .. }));
        if walls {
            let city = &next.cities[&c];
            assert_eq!((city.hp, city.walls_hp(), city.population), (0, 1000, 2));
            assert!(f.spill.is_none());
        } else {
            let spill = f.spill.unwrap();
            assert_eq!(spill.population_lost, 1);
            assert!(matches!(bombards.next(), Some(Event::CityBombarded {
                city, population_lost: 1, population_left: 1, overkill: 1, ..
            }) if *city == c));
        }
        assert!(bombards.next().is_none());
    }
}

#[test]
fn recovered_walls_stop_air_overkill_and_held_shots_use_the_surviving_population() {
    use crate::Order;
    use crate::rules::test_support::{resolve_units, unit};
    for (population, guarded) in [(1, true), (2, true), (5, true), (5, false)] {
        let (mut s, home, c) = recovered_walls(population);
        let to = s.cities[&c].pos;
        let mut orders = Vec::new();
        let mut queue = Vec::new();
        for _ in 0..2 {
            crate::rules::air::base_new(&mut s, home, Bomber);
            let plane = s.aircraft.last().unwrap().id;
            orders.push(Order::AirStrike { plane, target: to });
            queue.push(AlongsideAttack {
                unit: plane,
                mode: AttackMode::Ranged,
            });
        }
        let (attacker, mode) = if guarded {
            let g = unit(&mut s, 1, Spearman, to);
            s.units.get_mut(&g).unwrap().hp = 10;
            let spear = unit(&mut s, 0, Spearman, to.neighbor(3));
            orders.push(Order::MoveUnit { unit: spear, to });
            (spear, AttackMode::Melee)
        } else {
            let bow = unit(&mut s, 0, Archer, to.neighbor(3));
            orders.push(Order::RangedAttack {
                unit: bow,
                target: to,
            });
            (bow, AttackMode::Ranged)
        };
        visibility::update_explored(&mut s);
        let (next, events) = resolve_units(&s, &[(P0, orders)].into());
        let f = forecast_city_assault(&player_view(&s, P0), attacker, to, mode, &queue).unwrap();
        assert_eq!(next.cities[&c].owner == P0, guarded);
        assert_eq!(f.capture_chance, if guarded { 100 } else { 0 });
        let lost: i32 = events
            .iter()
            .filter_map(|e| match e {
                Event::CityBombarded {
                    population_lost, ..
                } => Some(*population_lost),
                _ => None,
            })
            .sum();
        assert_eq!(lost, if guarded { 0 } else { 3 });
        assert_eq!(
            f.shares.iter().map(|h| h.population).sum::<u32>(),
            lost as u32
        );
        if !guarded {
            assert_eq!(f.walls_hp_after, next.cities[&c].walls_hp());
        }
    }
}

/// At the last population a hit does nothing at all: recovered Walls keep their health too, no fight is counted, and
/// both forecasts say so (#4380).
#[test]
fn a_hit_at_the_last_population_leaves_recovered_walls_alone() {
    use crate::Order;
    use crate::rules::test_support::{resolve_units, unit};
    for (population, walls_hit) in [(1, false), (2, true)] {
        let (mut s, home, c) = recovered_walls(population);
        let to = s.cities[&c].pos;
        let bow = unit(&mut s, 0, Archer, to.neighbor(3));
        crate::rules::air::base_new(&mut s, home, Bomber);
        let plane = s.aircraft.last().unwrap().id;
        visibility::update_explored(&mut s);
        let strike = vec![Order::AirStrike { plane, target: to }];
        assert_eq!(
            crate::rules::validate_orders(&s, P0, &strike).is_empty(),
            walls_hit
        );
        let shot = vec![Order::RangedAttack {
            unit: bow,
            target: to,
        }];
        assert!(crate::rules::validate_orders(&s, P0, &shot).is_empty());
        let (next, events) = resolve_units(&s, &[(P0, shot)].into());
        assert_eq!(next.cities[&c].population, 1);
        assert_eq!(next.cities[&c].walls_hp() < 1000, walls_hit);
        assert_eq!(next.cities[&c].last_attacked_turn.is_some(), walls_hit);
        let dealt = events
            .iter()
            .find_map(|e| match e {
                Event::Battle {
                    damage_to_defender, ..
                } => Some(*damage_to_defender),
                _ => None,
            })
            .unwrap();
        assert_eq!(dealt > 0, walls_hit);
        let view = player_view(&s, P0);
        let alone = forecast_attack_mode(&view, bow, to, AttackMode::Ranged).unwrap();
        assert_eq!(alone.expected_damage_to_defender > 0, walls_hit);
        assert_eq!(alone.walls.is_some(), walls_hit);
        let pooled = forecast_city_assault(&view, bow, to, AttackMode::Ranged, &[]).unwrap();
        assert_eq!(pooled.walls_hp_after, next.cities[&c].walls_hp());
        assert_eq!(pooled.shares[0].population > 0, walls_hit);
    }
}

/// Every mix of attacks by three units on one city, over many starting states: the combined
/// forecast must name the city health, Walls, garrison, losses and capture that the turn brings.
/// City health and Walls are compared while the city holds, an attacker's loss in melee without
/// Walls. Supporters, aircraft, hidden XP and the defender's own orders are not in the scenes.
#[test]
fn every_small_assault_ends_as_forecast() {
    use crate::Order;
    use crate::rules::test_support::{city, game, hex, resolve_fights, unit};
    let to = hex(5, 4);
    let mut checked = 0;
    let mut captures = 0;
    let mut wrong = Vec::new();
    for kinds in [
        [Spearman, Archer, Horseman],
        [Archer, Archer, Spearman],
        [Horseman, Spearman, FieldCannon],
    ] {
        for wounds in [[100, 100, 100], [30, 100, 15], [100, 40, 60]] {
            for (hp, walls) in [
                (0, 0),
                (1, 0),
                (45, 0),
                (200, 0),
                (0, 60),
                (30, 1),
                (200, 100),
            ] {
                for (guard, guard_hp) in [
                    (None, 0),
                    (Some(Spearman), 5),
                    (Some(Spearman), 60),
                    (Some(Archer), 100),
                ] {
                    let mut s = game(&[0, 1]);
                    s.players[0].gold = 100;
                    city(&mut s, 0, hex(1, 1), 2);
                    let c = city(&mut s, 1, to, 3);
                    let target = s.cities.get_mut(&c).unwrap();
                    target.hp = hp;
                    if walls > 0 {
                        target.buildings.insert(BuildingKind::Walls);
                        target.walls_level = 1;
                        target.walls_damage = 100 - walls;
                    }
                    let g = guard.map(|kind| {
                        let id = unit(&mut s, 1, kind, to);
                        s.units.get_mut(&id).unwrap().hp = guard_hp;
                        id
                    });
                    let us: Vec<_> = (0..3)
                        .map(|i| {
                            let id = unit(&mut s, 0, kinds[i], to.neighbor(i * 2));
                            s.units.get_mut(&id).unwrap().hp = wounds[i];
                            id
                        })
                        .collect();
                    visibility::update_explored(&mut s);
                    let view = player_view(&s, P0);
                    for mask in 1..8 {
                        let mut orders = Vec::new();
                        let mut queue = Vec::new();
                        for i in (0..3).filter(|i| mask & (1 << i) != 0) {
                            let unit = us[i];
                            let mode = if crate::data::attacks_in_melee(kinds[i]) {
                                orders.push(Order::MoveUnit { unit, to });
                                AttackMode::Melee
                            } else {
                                orders.push(Order::RangedAttack { unit, target: to });
                                AttackMode::Ranged
                            };
                            queue.push(AlongsideAttack { unit, mode });
                        }
                        assert!(crate::rules::validate_orders(&s, P0, &orders).is_empty());
                        let next = resolve_fights(&s, &[(P0, orders)].into());
                        let after = &next.cities[&c];
                        let taken = after.owner == P0;
                        captures += usize::from(taken);
                        for a in &queue {
                            let f = forecast_city_assault(&view, a.unit, to, a.mode, &queue)
                                .expect("an attack on a city has a forecast");
                            checked += 1;
                            let mut say = |what: &str, forecast: i32, turn: i32| {
                                if forecast != turn {
                                    wrong.push(format!(
                                        "{what}: forecast {forecast}, turn {turn}: {kinds:?} at {wounds:?}, attacks {mask:03b}, city {hp}, Walls {walls}, garrison {guard:?} {guard_hp}"
                                    ));
                                }
                            };
                            say(
                                "capture",
                                f.capture_chance as i32,
                                if taken { 100 } else { 0 },
                            );
                            if !taken {
                                say("city health", f.city_hp_after, after.hp);
                                say("Walls", f.walls_hp_after, after.walls_hp());
                            }
                            if let Some(g) = g {
                                let left = next.units.get(&g).map_or(0, |u| u.hp);
                                say("garrison", f.garrison.as_ref().unwrap().hp_after, left);
                            }
                            if walls == 0 && a.mode == AttackMode::Melee {
                                let left = next.units.get(&a.unit).map_or(0, |u| u.hp);
                                let start = s.units[&a.unit].hp;
                                say("attacker", (start - f.reply).max(0), left);
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "{checked} forecasts, {captures} captures, {} wrong",
        wrong.len()
    );
    assert!(
        checked > 3000 && captures > 200,
        "{checked} forecasts, {captures} captures"
    );
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(400)].join("\n")
    );
}

#[test]
fn flower_wars_counts_city_hits_only_in_the_round_the_guard_dies() {
    for (guard_hp, rear_kind, paid) in [
        (45, Horseman, false),
        (15, Horseman, true),
        (45, Spearman, true),
    ] {
        let (mut duel, _) = Duel::new(Faction::Aztecs, Spearman, AttackMode::Melee).at_city(10, 0);
        duel.s.players[0].gold = 100;
        let home = add_city(&mut duel.s, P0, at(1, 1), 2);
        let front = duel.a;
        let guard = spawn_unit(&mut duel.s, P2, Spearman, TO);
        duel.unit(guard).hp = guard_hp;
        let via = TO.neighbor(2);
        let rear = spawn_unit(&mut duel.s, P0, rear_kind, via.neighbor(2));
        let view = duel.view();
        let movement = AssaultMovement {
            routes: vec![AssaultRoute {
                unit: rear,
                path: vec![via, TO],
            }],
            departing: vec![rear],
        };
        let mut predicted = false;
        for (unit, other) in [(front, rear), (rear, front)] {
            let mode = AttackMode::Melee;
            let single = forecast_attack_mode(&view, unit, TO, mode).unwrap();
            let assault = forecast_city_assault_with_movement(
                &view,
                unit,
                TO,
                mode,
                &[AlongsideAttack { unit: other, mode }],
                Some(&movement),
            )
            .unwrap();
            let share = assault.shares.iter().find(|x| x.unit == unit).unwrap();
            assert_eq!(assault.garrison.unwrap().hp_after, 0);
            predicted |=
                single.flower_wars_city == Some(home) && share.garrison_kill && assault.reply < 100;
        }
        duel.unit(front).goto = Some(TO);
        duel.unit(rear).goto = Some(TO);
        duel.unit(rear).path = vec![via, TO];
        let mut events = vec![];
        crate::rules::movement::resolve_movement(&mut duel.s, &mut events);
        assert!(!duel.s.units.contains_key(&guard));
        let award = events
            .iter()
            .any(|e| matches!(e, Event::FlowerWars {city, ..} if *city == home));
        assert_eq!(award, paid);
        assert_eq!(predicted, award);
    }
}

#[test]
fn flower_wars_counts_a_simultaneous_hit_even_when_no_health_is_left() {
    let (mut duel, _) = Duel::new(Faction::Aztecs, Horseman, AttackMode::Melee).at_city(10, 0);
    duel.s.players[0].gold = 100;
    let home = add_city(&mut duel.s, P0, at(1, 1), 2);
    let horse = duel.a;
    let guard = spawn_unit(&mut duel.s, P2, Spearman, TO);
    duel.unit(guard).hp = 15;
    let spear = spawn_unit(&mut duel.s, P0, Spearman, TO.neighbor(2));
    let view = duel.view();
    let mode = AttackMode::Melee;
    let assault = forecast_city_assault(
        &view,
        spear,
        TO,
        mode,
        &[AlongsideAttack { unit: horse, mode }],
    )
    .unwrap();
    let share = |unit| assault.shares.iter().find(|x| x.unit == unit).unwrap();
    assert_eq!(share(spear).defenders, 0);
    assert!(share(horse).garrison_kill);
    assert!(share(spear).garrison_kill);
    for unit in [horse, spear] {
        duel.unit(unit).goto = Some(TO);
    }
    let mut events = vec![];
    crate::rules::movement::resolve_movement(&mut duel.s, &mut events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::FlowerWars {city, ..} if *city == home))
    );
}

#[test]
fn armour_close_terrain_penalty_matches_across_fight_forecast_and_assault() {
    // 1. Both EarlyTank and Tank across Plains, Hills, Forest, and combined river + terrain.
    for kind in [EarlyTank, Tank] {
        for (terrain, across_river) in [
            (Terrain::Plains, false),
            (Terrain::Hills, false),
            (Terrain::Forest, false),
            (Terrain::Hills, true),
            (Terrain::Forest, true),
        ] {
            let (mut duel, _) = Duel::new(Faction::India, kind, AttackMode::Melee)
                .against(Faction::India, Infantry);
            duel.terrain(TO, terrain);
            if across_river {
                duel.river();
            }
            let fight = duel.fight();
            let view = duel.view();
            let fc = forecast_attack_mode(&view, duel.a, TO, AttackMode::Melee).unwrap();
            assert_eq!(
                fc.attacker_strength, fight.attacker_strength,
                "{kind:?} on {terrain:?} river={across_river}"
            );
            assert_eq!(
                fc.defender_strength, fight.defender_strength,
                "{kind:?} on {terrain:?} river={across_river}"
            );
            assert_eq!(
                fc.expected_damage_to_defender,
                fight.damage_to_defender.min(data::UNIT_HP),
                "{kind:?} on {terrain:?} river={across_river}"
            );
            assert_eq!(
                fc.expected_damage_to_attacker,
                fight.damage_to_attacker.min(data::UNIT_HP),
                "{kind:?} on {terrain:?} river={across_river}"
            );
            // Tank attacking Infantry on Hills across a river stacks both penalties as separate lines.
            if kind == Tank && terrain == Terrain::Hills && across_river {
                assert_eq!(fight.damage_to_defender, 9);
                assert_eq!(fight.damage_to_attacker, 96);
                assert!(
                    fc.attacker_strength
                        .parts
                        .iter()
                        .any(|(l, v)| l == combat::ARMOUR_CLOSE_TERRAIN_LABEL && *v == -16)
                );
                assert!(
                    fc.attacker_strength
                        .parts
                        .iter()
                        .any(|(l, v)| l.contains("river") && *v < 0)
                );
            }
        }
    }

    // 2. City with HP and 0-HP city garrison on both Plains and Hills (charged once, never doubled).
    for kind in [EarlyTank, Tank] {
        for terrain in [Terrain::Plains, Terrain::Hills] {
            for (hp, with_guard) in [(data::CITY_HP, false), (0, true)] {
                let (mut duel, _) =
                    Duel::new(Faction::India, kind, AttackMode::Melee).at_city(hp, 0);
                duel.terrain(TO, terrain);
                if with_guard {
                    spawn_unit(&mut duel.s, P2, Infantry, TO);
                }
                let fight = duel.fight();
                let view = duel.view();
                let fc = forecast_attack_mode(&view, duel.a, TO, AttackMode::Melee).unwrap();
                let assault =
                    forecast_city_assault(&view, duel.a, TO, AttackMode::Melee, &[]).unwrap();
                assert_eq!(
                    fc.attacker_strength, fight.attacker_strength,
                    "{kind:?} city hp={hp} on {terrain:?}"
                );
                assert_eq!(
                    fc.expected_damage_to_defender, fight.damage_to_defender,
                    "{kind:?} city hp={hp} on {terrain:?}"
                );
                let penalty_lines = fc
                    .attacker_strength
                    .parts
                    .iter()
                    .filter(|(l, _)| l == combat::ARMOUR_CLOSE_TERRAIN_LABEL)
                    .count();
                assert_eq!(penalty_lines, 1, "penalty must apply once, never doubled");
                if hp > 0 {
                    assert_eq!(
                        assault.city_hp - assault.city_hp_after,
                        fight.damage_to_defender
                    );
                } else {
                    assert_eq!(assault.shares[0].defenders, fight.damage_to_defender);
                }
            }
        }
    }

    // 3. Ranged defenders: one-shot in open Plains, survive on Forest / Hills / 0-HP Plains city.
    for (armour, gun, open_dmg, forest_dmg, hills_dmg, city_dmg) in [
        (Tank, Artillery, 132, 62, 57, 69),
        (MainBattleTank, RocketArtillery, 174, 72, 67, 82),
    ] {
        for (terrain, expected) in [
            (Terrain::Plains, open_dmg),
            (Terrain::Forest, forest_dmg),
            (Terrain::Hills, hills_dmg),
        ] {
            let (mut duel, _) =
                Duel::new(Faction::India, armour, AttackMode::Melee).against(Faction::India, gun);
            duel.terrain(TO, terrain);
            let fight = duel.fight();
            let view = duel.view();
            let fc = forecast_attack_mode(&view, duel.a, TO, AttackMode::Melee).unwrap();
            assert_eq!(
                fight.damage_to_defender, expected,
                "{armour:?} vs {gun:?} on {terrain:?}"
            );
            assert_eq!(fc.expected_damage_to_defender, expected.min(data::UNIT_HP));
        }
        let (mut duel, _) = Duel::new(Faction::India, armour, AttackMode::Melee).at_city(0, 0);
        duel.terrain(TO, Terrain::Plains);
        spawn_unit(&mut duel.s, P2, gun, TO);
        let fight = duel.fight();
        let view = duel.view();
        let fc = forecast_attack_mode(&view, duel.a, TO, AttackMode::Melee).unwrap();
        let assault = forecast_city_assault(&view, duel.a, TO, AttackMode::Melee, &[]).unwrap();
        assert_eq!(
            fight.damage_to_defender, city_dmg,
            "{armour:?} vs {gun:?} in 0-HP city"
        );
        assert_eq!(fc.expected_damage_to_defender, city_dmg);
        assert_eq!(assault.shares[0].defenders, city_dmg);
    }

    // 4. City supporters (defend_on): Tank assaulting a 0-HP city backed by an adjacent supporter
    // pays the close-terrain penalty against both garrison and supporter, matching resolution.
    {
        let (mut duel, _) = Duel::new(Faction::India, Tank, AttackMode::Melee).at_city(0, 0);
        duel.terrain(TO, Terrain::Plains);
        let guard = spawn_unit(&mut duel.s, P2, Infantry, TO);
        let sup_pos = TO
            .neighbors()
            .into_iter()
            .find(|&h| h != FROM && h.distance(FROM) > 1)
            .unwrap();
        duel.terrain(sup_pos, Terrain::Plains);
        let supporter = spawn_unit(&mut duel.s, P2, Infantry, sup_pos);
        let view = duel.view();
        let assault = forecast_city_assault_supported(
            &view,
            duel.a,
            TO,
            AttackMode::Melee,
            &[],
            &[supporter],
        )
        .unwrap();
        duel.unit(duel.a).goto = Some(TO);
        duel.unit(supporter).goto = Some(TO);
        crate::rules::movement::resolve_movement(&mut duel.s, &mut Vec::new());
        let hp = |u: UnitId| duel.s.units.get(&u).map_or(0, |u| u.hp);
        assert_eq!(assault.garrison.unwrap().hp_after, hp(guard));
        assert_eq!(assault.supporters[0].hp_after, hp(supporter));
        assert_eq!(assault.reply.min(100), 100 - hp(duel.a));
    }

    // 5. Defending armour on Hills/Forest pays no close-terrain penalty (parity with forecast).
    {
        let (mut duel, _) =
            Duel::new(Faction::India, Infantry, AttackMode::Melee).against(Faction::India, Tank);
        duel.terrain(TO, Terrain::Hills);
        let fight = duel.fight();
        let view = duel.view();
        let fc = forecast_attack_mode(&view, duel.a, TO, AttackMode::Melee).unwrap();
        assert_eq!(fc.defender_strength, fight.defender_strength);
        assert_eq!(fc.expected_damage_to_defender, fight.damage_to_defender);
        assert!(
            !fc.defender_strength
                .parts
                .iter()
                .any(|(l, _)| l == combat::ARMOUR_CLOSE_TERRAIN_LABEL)
        );
    }
}
