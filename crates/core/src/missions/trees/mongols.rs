//! Research and sources: `docs/design/missions/mongols.md`.
use super::prelude::*;
use crate::types::UnitKind::{AutonomousArmour, Cataphract, Cavalry, Cuirassier, EarlyTank, Tank};

pub(super) const TREE: Tree = Tree {
    title: "The roads of the khan",
    ambition: "Who will guard the roads when your riders have gone on ahead?",
    missions: [
        [
            Mission {
                name: "Close the hunting ring",
                why: "An enemy who slips away will be back. Close every road before you strike.",
                history: "In the great winter hunt, riders formed a wide ring and drove the game inwards for weeks. The historian Juvaini wrote that officers who let animals escape were beaten, often even killed. Mongol armies encircled their enemies in the same way.",
                site: &[Frontier(6)],
                deeds: &[
                    Ring(3),
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: Cataphract,
                    count: 2,
                },
            },
            Mission {
                name: "Keep spare horses",
                why: "A rider with fresh horses can beat an army on its own land before it is ready.",
                history: "A cavalryman in Chinggis Khan’s army usually had three or four horses. He changed mounts so that each animal had time to rest. Speed and surprise marked the khan’s campaigns.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Rout {
                        units: 2,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Build the horse post",
                why: "Your orders travel no faster than a horse. So change the horse every 30 kilometres.",
                history: "Mongol post stations stood roughly 30 kilometres apart along major trade routes. Messengers could find food, fresh horses and a place to sleep. Merchants could use the stations too.",
                site: &[Distant(5)],
                deeds: &[GreatDeed, Tour(3)],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Seize the craftsmen",
                why: "Your riders can take a city but not build one. Bring back the people who can.",
                history: "In 1221 the Mongols took Gurganj, in Central Asia, house by house. Juvaini says they sent its craftsmen east, enslaved the children and young women and killed the other men. His figure of 100,000 craftsmen is doubted.",
                site: &[Capital],
                deeds: &[Take {
                    aim: Aim::Largest,
                    cities: 1,
                    terms: Terms::Triumph,
                }],
                prize: Prize::Building { building: Forge },
            },
        ],
        [
            Mission {
                name: "Carry rice to the north",
                why: "Your new capital is hungry and the rice grows far to the south. Dig.",
                history: "Kublai Khan, a grandson of Chinggis, ruled China from what is now Beijing and needed southern rice to feed it. By about 1293 his engineers had brought the Grand Canal to the city. Much of the digging was forced labour.",
                site: &[Provincial],
                deeds: &[Wonder(Some(GrandCanal)), Road],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Ring Baghdad",
                why: "The richest city you know trusts its walls. Leave it no road and no river to use.",
                history: "In 1258 Hülegü’s army built a wall around Baghdad and closed the river above and below it. When the city gave up, the Mongols massacred men, women and children. The caliph was killed too; accounts differ on how.",
                site: &[Frontier(6)],
                deeds: &[
                    Ring(3),
                    Take {
                        aim: Aim::Largest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Make Beijing trade",
                why: "They will not trade with you. Plunder their land until they pay for peace.",
                history: "Altan Khan wanted trade with Ming China and was refused. In 1550 his army surrounded Beijing for three days and looted the country around it. A horse market opened, then failed, and his raids went on until a treaty in 1571.",
                site: &[Provincial],
                deeds: &[Raid(3), Tribute(100)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Catch the emperor",
                why: "He has marched out with his whole army. Destroy it before he gets home.",
                history: "In 1449 Esen, leader of the Oirats, the western Mongols, defeated a Chinese army and captured the Ming emperor who led it. Four years later Esen was killed, and the Mongol revival ended with him.",
                site: &[Frontier(5)],
                deeds: &[
                    Rout {
                        units: 3,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: Cavalry,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Win back Kyakhta",
                why: "A foreign garrison holds your border town. Come at it from every side and keep it.",
                history: "On 18 March 1921 a few hundred Mongolian partisans under Sükhbaatar attacked the border town of Kyakhta from several sides and drove out a much larger Chinese garrison. Fires then burned much of the town. A new Mongolian government began there.",
                site: &[Distant(6)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Ring(3),
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                ],
                prize: Prize::Units {
                    unit: EarlyTank,
                    count: 1,
                },
            },
            Mission {
                name: "Drive out the warlord",
                why: "A warlord’s men hold your capital. Find a friend and beat him when he marches.",
                history: "Baron Ungern, a Russian warlord, ruled from Urga, now Ulaanbaatar, and forced Mongolians into his army. When he marched north in 1921, Sükhbaatar’s cavalry broke his advance force. The Red Army helped defeat him, and in July they entered Urga together.",
                site: &[Frontier(5)],
                deeds: &[
                    Friends(1),
                    Rout {
                        units: 3,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Pay for a tank brigade",
                why: "Your friend is fighting for its life and you are not. Send money, and raise riders.",
                history: "During the Second World War Mongolia’s herders sold the Soviet Union nearly 485,000 horses and gave 32,000 more. Mongolians also raised the money for 53 tanks. The Soviet brigade that received them was named Revolutionary Mongolia.",
                site: &[Provincial],
                deeds: &[
                    Subsidy(500),
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                ],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Hold the Khalkha River",
                why: "The enemy has crossed your border far from any railway. Bring supplies, then ride.",
                history: "In 1939 Soviet and Mongolian troops fought Japan on Mongolia’s eastern border. Trucks hauled supplies 700 kilometres from the railway. Mongolian cavalry stood at both ends of the line in August, when Soviet tanks surrounded and crushed the Japanese force.",
                site: &[Frontier(4)],
                deeds: &[
                    Road,
                    Rout {
                        units: 3,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: Tank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Return the wild horses",
                why: "Your last wild horses live in foreign zoos. Go and bring them home.",
                history: "The takhi, Mongolia’s wild horse, was last seen free in the 1960s and lived on only in captivity. In June 1992 a first small herd was flown from Europe to Hustai. By 2018 more than 500 roamed free in Mongolia.",
                site: &[Provincial],
                deeds: &[Voyage(12), Grow(3)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Find a third neighbour",
                why: "Two giants surround you. Make friends further off and show them your country.",
                history: "In 1990, after a democratic revolution, Mongolia wanted friends beyond Russia and China. The American secretary of state, James Baker, spoke of a “third neighbour”. He came back in 1991, addressed parliament and went out to the Gobi Desert.",
                site: &[Provincial],
                deeds: &[Friends(2), Tour(2)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Power every tent",
                why: "Herders will not move to the power line, so the power must move with them.",
                history: "Mongolia’s solar programme brought electricity to more than half a million nomadic herders. A family could pack up its panel, move on, and still light its ger, the round felt tent, or charge a phone.",
                site: &[Small(12)],
                deeds: &[Build(ResearchLab), Tour(3)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Guard the gate at Hillah",
                why: "Your soldiers are guests in a dangerous land. Stop whoever comes for the camp.",
                history: "Mongolia sent soldiers to Iraq after the American-led invasion of 2003. In February 2004 the sentry Azzaya shot a suicide bomber who was driving a truck at an allied camp in Hillah. Bombs there killed at least 11 Iraqis that day.",
                site: &[Provincial],
                deeds: &[
                    Abroad { units: 2, turns: 4 },
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::AllyLand,
                    },
                ],
                prize: Prize::Units {
                    unit: AutonomousArmour,
                    count: 2,
                },
            },
        ],
    ],
};
