//! Research and sources: `docs/design/missions/rome.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "A city of soldiers",
    ambition: "How many of your best soldiers can you spare to build the next Rome?",
    missions: [
        [
            Mission {
                name: "Walk home in triumph",
                why: "Take a city, make peace, then march home and show Rome what its soldiers won.",
                history: "In 167 BC Aemilius Paullus came home from beating King Perseus of Macedon. His own soldiers opposed his triumph, because they wanted more plunder. On the way back they had sacked some seventy towns in Epirus and carried off 150,000 people.",
                site: &[Capital],
                deeds: &[Take {
                    aim: Aim::Nearest,
                    cities: 1,
                    terms: Terms::Triumph,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Give land to the poor",
                why: "Men with no farm have nothing to fight for. Settle them, and your army fills again.",
                history: "Rich men had taken over the farms, and the poor lost their will to serve in war. Wild beasts have dens, said Tiberius Gracchus, but Italy’s soldiers have only air and light. His law gave them land. Senators and their followers clubbed him to death.",
                site: &[Provincial],
                deeds: &[
                    Found(1),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Ring the hill town",
                why: "The town stands too high to storm. Shut in the people who defy you, then take it.",
                history: "In 52 BC Caesar shut Vercingetorix and his Gauls inside Alesia, a town on a high hill, behind eleven miles of siege works. Hunger and a failed rescue made them surrender. Caesar gave each of his soldiers a captive as plunder.",
                site: &[Frontier(6)],
                deeds: &[
                    Ring(4),
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Hold(4),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Settle among enemies",
                why: "Plant your veterans beside a rival, with a walled city near enough to come to their aid.",
                history: "At Camulodunum, now Colchester, Roman veterans threw Britons out of their homes and called them slaves. They had a grand temple but no walls. When Boudica’s revolt reached them, the last soldiers held out in the temple for two days.",
                site: &[Frontier(4)],
                deeds: &[GreatDeed, Fortify(1)],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Ride into Bologna",
                why: "A pope should not have to ask at the gates. Camp on their land until the city gives way.",
                history: "In 1506 Pope Julius II led his own army against Perugia and Bologna, whose ruling families ignored him. Perugia gave in without a fight, and Bologna’s ruler fled. In 1511 the French drove the pope’s troops out of Bologna again.",
                site: &[Provincial],
                deeds: &[
                    Encamp { units: 3, turns: 4 },
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Hold(6),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
            Mission {
                name: "Raise the great dome",
                why: "Popes now rule the city of the Caesars. Build something an emperor would envy.",
                history: "Pope Julius II laid the first stone of the new St Peter’s in 1506. Michelangelo designed its dome, but died in 1564 with only the drum built. Giacomo della Porta and Domenico Fontana finished the vault in 1590.",
                site: &[Provincial],
                deeds: &[Wonder(None), Grow(2)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Land with a thousand",
                why: "Land with a small army, beat the first force you meet, then make for a great city.",
                history: "In May 1860 Garibaldi landed at Marsala in Sicily with about a thousand volunteers. They won at Calatafimi and took Palermo after three days of fighting. When peasants later rose against the landowners, his government put them down harshly.",
                site: &[Coastal],
                deeds: &[
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                    Take {
                        aim: Aim::Largest,
                        cities: 1,
                        terms: Terms::Hold(5),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Breach the old wall",
                why: "The city you want as your capital has ancient walls. Bring up the guns and open them.",
                history: "On 20 September 1870 Italian guns broke the ancient wall of Rome beside Porta Pia, and troops went in. The pope lost the city, which became Italy’s capital. He excommunicated everyone who took part and never accepted it.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Hold the river line",
                why: "The army fell back to this river. If the enemy crosses and stays, the plain is lost.",
                history: "In June 1918 Austro-Hungarian armies crossed the river Piave. Italian guns, helped by British, French and Czechoslovak divisions, pinned them against the flooded river until they withdrew. The two sides lost well over 200,000 people killed, wounded or captured.",
                site: &[River],
                deeds: &[
                    Rout {
                        units: 4,
                        by: Some(Ranged),
                        place: Place::Home,
                    },
                    Garrison { units: 4, turns: 6 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::EarlyTank,
                    count: 1,
                },
            },
            Mission {
                name: "Keep faith with soldiers",
                why: "Your soldiers were promised land. Bring veterans home and see that the farms are there.",
                history: "After the defeat at Caporetto in 1917, Italy set up a national fund for ex-soldiers, and its peasant troops were promised land. The historian Angelo Bitti says the promise of land came to little after the war.",
                site: &[Provincial],
                deeds: &[Veterans { level: 1, units: 2 }, Improve(Farm, 3), Grow(3)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Rise in the north",
                why: "Cut the roads, rise in two cities at once, and have them free before help arrives.",
                history: "In April 1945 partisans across northern Italy rose against the German army and Mussolini’s Fascists. In Genoa a German general surrendered to them on 25 April, two days before Allied troops entered. They also freed Milan and Turin.",
                site: &[Provincial],
                deeds: &[
                    Raid(2),
                    Take {
                        aim: Aim::Nearest,
                        cities: 2,
                        terms: Terms::Within(8),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 1,
                },
            },
            Mission {
                name: "Drive them from the bay",
                why: "Your people are being marched off to forced labour. Drive the soldiers out of this city.",
                history: "In September 1943, after the German army ordered men into forced labour, the people of Naples rose. About a thousand fought, joined by Italian soldiers, and some 300 died. Allied troops arriving on 1 October found the city free.",
                site: &[Coastal, Provincial],
                deeds: &[
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::Home,
                    },
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Artillery,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Drive the sun motorway",
                why: "Join the far ends of the country, then send someone to drive it from city to city.",
                history: "Modern Italy laid the first stone of its Sun Motorway in 1956. Eight years later it ran from Milan to Naples by way of Rome, over 113 viaducts. Lorries that had needed two days for the journey now took eight hours.",
                site: &[Provincial],
                deeds: &[Link(2), Tour(3), Grow(2)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Unite old enemies",
                why: "Rome once made nations kneel. Now ask them here to sign as equals and feed each other.",
                history: "In 1957 six countries signed the Treaty of Rome on the Capitoline Hill. It began what is now the European Union and promised a common farm policy. The printing was late, so most of the pages they signed were blank.",
                site: &[Provincial],
                deeds: &[Friends(2), Improve(Farm, 4), Peace(10)],
                prize: Prize::Gold { amount: 1200 },
            },
        ],
        [
            Mission {
                name: "Dig under the old city",
                why: "You cannot dig a hole in Rome without finding Rome. Build the new, and keep the old.",
                history: "Builders of a metro line in Rome struck an army barracks from Hadrian’s time, nine metres down. It had 39 rooms, some with mosaic floors. The station, Porta Metronia, opened in December 2025 with panels showing what was found.",
                site: &[Capital],
                deeds: &[Work(Science, 8), Grow(4), Treasury(700)],
                prize: Prize::Building {
                    building: AirDefence,
                },
            },
            Mission {
                name: "Bring the soldier home",
                why: "Win the port and the peace, then walk one soldier home for all who never came back.",
                history: "In 1921 Maria Bergamas of Trieste, who had lost her son in the First World War, chose one of eleven unidentified Italian soldiers. A train carried him slowly to Rome, where he was buried on 4 November. Nobody knows his name.",
                site: &[Capital],
                deeds: &[
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Triumph,
                    },
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
