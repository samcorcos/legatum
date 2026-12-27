//! Research and sources: `docs/design/missions/byzantium.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The queen of cities",
    ambition: "Everything hangs on one city. How far beyond its walls will you dare to build?",
    missions: [
        [
            Mission {
                name: "Sixty days",
                why: "DRAFT",
                history: "In 447 an earthquake threw down 57 towers on the walls of Constantinople while Attila was in the Balkans. The city put its rival chariot racing clubs to work. The walls stood again in sixty days.",
                site: &[Capital],
                deeds: &[
                    Fortify(0),
                    Grow(2),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The silkworm eggs",
                why: "DRAFT",
                history: "Procopius says monks brought silkworm eggs from the east to the emperor Justinian. Another writer of the same century, Theophanes, credits a Persian who hid them in a hollow cane. Later tellers gave the monks the cane.",
                site: &[Distant(4)],
                deeds: &[Build(Market), Friends(1), Grow(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The holy mountain",
                why: "DRAFT",
                history: "Hermits lived on Mount Athos before Athanasius built a great monastery there in the 960s. They complained to the emperor, who ruled that both ways of life could stay. His charter was written on goatskin and is still called the Goat.",
                site: &[Distant(5)],
                deeds: &[Found(1), Improve(Farm, 2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The soldier’s fields",
                why: "DRAFT",
                history: "Byzantine families held land in return for sending a soldier. Rich neighbours kept buying them out. In the tenth century an emperor ordered soldiers’ land sold in the last thirty years to be handed back, with nothing for the buyers.",
                site: &[Frontier(5)],
                deeds: &[
                    Improve(Farm, 2),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Ani, given and lost",
                why: "DRAFT",
                history: "In 1045 the emperor invited King Gagik to Constantinople and made him give up Ani, his Armenian capital. Later the emperor made the frontier militia pay taxes instead of serving. In 1064 the Seljuks took the city.",
                site: &[Conquered],
                deeds: &[
                    Fortify(1),
                    Garrison {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "A student at Mystras",
                why: "DRAFT",
                history: "In the last years of the empire, the philosopher Plethon taught a circle of students in the hill town of Mystras. One of them, the monk Bessarion, later became a cardinal in Rome.",
                site: &[Distant(4)],
                deeds: &[Build(University), Fortify(1), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The gate at night",
                why: "DRAFT",
                history: "Crusaders took Constantinople in 1204. In 1261 a small Byzantine force found most of its defenders away. Men climbed the walls, killed drowsy guards, broke down a blocked gate and won back the city.",
                site: &[Capital],
                deeds: &[
                    GreatDeed,
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "DRAFT 1",
                why: "DRAFT",
                history: "DRAFT",
                site: &[Provincial],
                deeds: &[Wonder(None), Grow(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Masters of languages",
                why: "DRAFT",
                history: "After the empire fell, some Greek families of Constantinople rose through trade and learning. From the 1660s they supplied the Ottoman court’s chief interpreters. In the next century many were sent to rule Wallachia and Moldavia.",
                site: &[Frontier(5)],
                deeds: &[Build(StockExchange), Gift(600), Friends(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Bessarion’s crates",
                why: "DRAFT",
                history: "After Constantinople fell, Cardinal Bessarion gathered Greek books so they would not be lost. In 1468 he gave them to Venice, which he called another Byzantium. Years later many were still stacked in crates.",
                site: &[Distant(5)],
                deeds: &[
                    Link(3),
                    Abroad {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Ships under the station",
                why: "DRAFT",
                history: "In 2004 Istanbul began digging a railway station and found the lost harbour of the emperor Theodosius. In the mud lay 37 Byzantine ships, rowed warships among them. The station had to wait for the archaeologists.",
                site: &[Capital],
                deeds: &[Link(4), Work(Science, 12), Treasury(1000)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The far bank",
                why: "DRAFT",
                history: "Silk made the Thracian town of Soufli prosperous. When Greece and Turkey divided Thrace after the First World War, the border followed the river. Much of the town’s land was left on the other side.",
                site: &[Frontier(4)],
                deeds: &[
                    Road,
                    Abroad {
                        units: 2,
                        turns: 10,
                    },
                    Grow(5),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Words under words",
                why: "DRAFT",
                history: "Justinian founded Saint Catherine’s Monastery in Sinai. Its monks kept parchments that had been scraped clean and written over. Modern cameras have read the erased words, some in Caucasian Albanian, a language that had vanished.",
                site: &[Distant(7)],
                deeds: &[Build(ResearchLab), Road, Work(Science, 10)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "DRAFT 2",
                why: "DRAFT",
                history: "DRAFT",
                site: &[Provincial],
                deeds: &[Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "DRAFT 3",
                why: "DRAFT",
                history: "DRAFT",
                site: &[Provincial],
                deeds: &[Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "DRAFT 4",
                why: "DRAFT",
                history: "DRAFT",
                site: &[Provincial],
                deeds: &[Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
    ],
};
