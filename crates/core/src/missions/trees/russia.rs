//! Research and sources: `docs/design/missions/russia.md`.
use super::prelude::*;
use crate::types::UnitKind::{Archer, Arquebusier, FieldCannon, Howitzer, Pikeman, Rifleman, Tank};

pub(super) const TREE: Tree = Tree {
    title: "The gathering of the lands",
    ambition: "Every unit you raise is a family that will not till the frontier. Who will live there?",
    missions: [
        [
            Mission {
                name: "Guard the steppe edge",
                why: "Riders raid your farms from the open grassland. Wall the border and beat them there.",
                history: "The princes of Kyiv, in what is now Ukraine, ruled the first Rus state. Volodymyr the Great lined the rivers near his capital with forts against the Pechenegs, horse nomads from the steppe. Yaroslav the Wise routed their army in about 1037.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(0),
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: Archer,
                    count: 2,
                },
            },
            Mission {
                name: "Win the fur trade",
                why: "The furs are far away and the buyers are here. Fetch them and open a market.",
                history: "In the twelfth and thirteenth centuries men of Novgorod travelled as far as the Ural Mountains and took furs as tribute from the peoples who lived there. German merchants bought the furs in Novgorod, along with wax and honey.",
                site: &[Provincial],
                deeds: &[Voyage(8), Build(Market)],
                prize: Prize::Gold { amount: 250 },
            },
        ],
        [
            Mission {
                name: "Plant a fort in Siberia",
                why: "Past the mountains lies a vast land where others already live. Hold it with one fort.",
                history: "The Cossack leader Yermak broke the Tatar khanate of Sibir, then drowned, some said, in armour the tsar had given him. In 1587 Russians built an ostrog, a wooden fort, at Tobolsk. The next year they invited a Tatar prince in, and took him prisoner.",
                site: &[Distant(5), Small(5)],
                deeds: &[Fortify(0), Grow(2), Garrison { units: 2, turns: 7 }],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Take Kazan by river",
                why: "Kazan blocks your way east. Put a fortress at its door, then take it for good.",
                history: "Ivan the Terrible wanted the Tatar city of Kazan and needed a base beside it. In 1551 the parts of a whole fortress were floated down the Volga and put up in four weeks. Ivan conquered Kazan the next year and ended its khanate.",
                site: &[River, Frontier(5)],
                deeds: &[
                    Fortify(0),
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                ],
                prize: Prize::Units {
                    unit: Pikeman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Win back Moscow",
                why: "Foreign soldiers hold your city. Raise an army of townsmen and win it back.",
                history: "In 1611, with a Polish garrison in Moscow, a butcher named Kuzma Minin persuaded the townspeople of Nizhny Novgorod to pay for an army. Prince Pozharsky commanded it and besieged Moscow. The garrison surrendered in October 1612.",
                site: &[Distant(4)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Hold(3),
                    },
                ],
                prize: Prize::Units {
                    unit: Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Arm the runaways",
                why: "Men who fled your lords ride better than your army. Send them to take a port.",
                history: "Many early Cossacks were runaways from serfdom who lived by raiding. In 1637 Don Cossacks took the Ottoman port of Azov and destroyed its garrison. The tsar did not want a war over it, and in 1642 he ordered them to give it back.",
                site: &[Frontier(4)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Return,
                    },
                ],
                prize: Prize::Units {
                    unit: FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Raise a city on a marsh",
                why: "Nobody would choose this ground, but it is your way to the sea. Wall it and hold it.",
                history: "In 1703 Peter the Great set some twenty thousand conscripts to wall Hare Island with earth against the Swedes. The city of St Petersburg grew up around the fort. Swedish armies attacked it in 1704, 1705 and 1708, and failed to take it.",
                site: &[Coastal, Frontier(6)],
                deeds: &[
                    Fortify(1),
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                    Grow(2),
                ],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Outlast Napoleon",
                why: "Do not risk everything in one battle. Let him come deep, then destroy his army.",
                history: "In 1812 Kutuzov gave up Moscow to save his army. Napoleon waited there five weeks for a peace the tsar never offered, then marched out with about 95,000 men. Battle, hunger and cold destroyed most of them before they left Russia.",
                site: &[Provincial, River],
                deeds: &[
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Cross Siberia by rail",
                why: "One line of track turns a dozen lonely towns into a country. Lay it, then ride it.",
                history: "The railway across Siberia was begun at Vladivostok in 1891. Most of its builders were exiles and convicts. By 1916, when the last bridge was finished, some 2.5 million peasants short of land had moved east.",
                site: &[Distant(6)],
                deeds: &[Link(3), Tour(3)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Lay rails to the oasis",
                why: "The last army sent here ran out of supplies. Lay your road first, then march.",
                history: "In 1880 General Skobelev began a railway into the desert to supply his war on the Turkmen. In January 1881 he stormed their fortress of Geok Tepe and massacred some 8,000 people, women and children among them. Russia kept the land.",
                site: &[Distant(5)],
                deeds: &[
                    Road,
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                ],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Hold the ruined city",
                why: "Do not give up another street. Close the ring behind them and win the city back.",
                history: "At Stalingrad in 1942 soldiers fought over single houses while civilians hid in the cellars. German bombing may have killed 40,000 people. In November Soviet armies met behind the Germans and trapped about 220,000 men, the last of whom surrendered in February.",
                site: &[River],
                deeds: &[
                    Ring(3),
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Hold(3),
                    },
                ],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Bring the banners home",
                why: "The war ends in their capital. Take it, make peace and bring your soldiers home.",
                history: "The Red Army took Berlin in May 1945. Historians estimate that Soviet soldiers raped about 100,000 women and girls there. On 24 June troops marched across Red Square in Moscow and threw some 200 captured German banners to the ground.",
                site: &[Capital],
                deeds: &[
                    Take {
                        aim: Aim::Capital,
                        cities: 1,
                        terms: Terms::Triumph,
                    },
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::TheirLand,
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
                name: "Build a city of science",
                why: "Your best minds are crowded into one capital. Give them a forest and a laboratory.",
                history: "In 1958 the mathematician Mikhail Lavrentyev went to live in a woodman’s cabin in Wolf Ravine, to found a town for scientists in the Siberian forest. His young researchers slept in bunkhouses that froze through by morning. The next summer they renamed it Golden Valley.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Work(Science, 6), Grow(3)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Put a man in orbit",
                why: "Somebody will be first. Build the launch site far away, and tell nobody until it works.",
                history: "On 12 April 1961 Yuri Gagarin circled the Earth, lifting off from Baikonur in Kazakhstan, a place kept secret. A farm worker and her granddaughter met him first. For years officials hid that he had landed by parachute, apart from his craft.",
                site: &[Distant(6)],
                deeds: &[Wonder(None), Road],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Break ice to the Pole",
                why: "No ship has sailed to the top of the world. Send one there and bring it home.",
                history: "On 9 August 1977 the Soviet nuclear icebreaker Arktika left Murmansk. Eight days later it became the first surface ship to reach the North Pole, after breaking through some 1,200 nautical miles of old ice. It was back by 22 August.",
                site: &[Coastal],
                deeds: &[Voyage(14), Build(ResearchLab)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Shake hands in orbit",
                why: "You have filled the land. Now meet your oldest rival half way, above the sky.",
                history: "In July 1975 a Soviet Soyuz and an American Apollo docked in orbit, and their crews shook hands. Alexei Leonov handed his guests tubes with vodka labels. Inside were borsch and blackcurrant juice.",
                site: &[Provincial],
                deeds: &[Friends(2), Peace(10), Build(ResearchLab)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
