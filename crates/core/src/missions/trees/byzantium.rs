//! Research and sources: `docs/design/missions/byzantium.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "The queen of cities",
    ambition: "Everything hangs on one city. How far beyond its walls will you dare to build?",
    missions: [
        [
            Mission {
                name: "Raise the fallen walls",
                why: "Attila is close and your walls are rubble. Have them standing before he arrives.",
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
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
            Mission {
                name: "Steal the secret of silk",
                why: "Silk from the east costs a fortune. Learn to make it, and the fortune is yours.",
                history: "Procopius says monks brought silkworm eggs from the east to the emperor Justinian. Another writer of the same century, Theophanes, credits a Persian who hid them in a hollow cane. The popular story mixes the two.",
                site: &[Distant(4)],
                deeds: &[Build(Market), Friends(1), Grow(2)],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Settle the holy mountain",
                why: "Give the monks a far headland, and they will keep your books when cities burn.",
                history: "Hermits lived on Mount Athos before Athanasius built a great monastery there in the 960s. The hermits complained to the emperor, who ruled that both ways of life could stay. His charter was written on goatskin and is still called the Goat.",
                site: &[Distant(5)],
                deeds: &[Road, Fortify(0), Treasury(250)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Give back the fields",
                why: "Take the land back from the rich, and you will have farmers who fight for it.",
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
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Take the Armenian city",
                why: "Win the strong city on the border. Then pay for its guard, as the emperor did not.",
                history: "In 1045 the emperor invited King Gagik to Constantinople and made him give up Ani, his Armenian capital. Later the emperor made the frontier militia pay taxes instead of serving. In 1064 the Seljuks took the city.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Fortify(1),
                    Garrison {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
            Mission {
                name: "Teach in the hill town",
                why: "The empire is shrinking. Its best ideas can still win over the world.",
                history: "In the last years of the empire, the philosopher Plethon taught a circle of students in the hill town of Mystras. One of them, the monk Bessarion, later became a cardinal in Rome.",
                site: &[Distant(4)],
                deeds: &[Build(University), Fortify(1), Grow(3)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Make the city safe again",
                why: "Your own men crept in by night to win it back. Make sure no enemy can do the same.",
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
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Save the Greek books",
                why: "Your city may fall, but its books need not. Buy them up and get them away safely.",
                history: "After Constantinople fell, Cardinal Bessarion gathered Greek books so they would not be lost. In 1468 he gave them to Venice, which he called another Byzantium. Years later many were still stacked in crates.",
                site: &[Distant(5)],
                deeds: &[Link(2), Treasury(700), Grow(3)],
                prize: Prize::Gold { amount: 900 },
            },
        ],
        [
            Mission {
                name: "Speak for the sultan",
                why: "The sultan needs people who know every tongue. Make yourselves hard to replace.",
                history: "After the empire fell, some Greek families of Constantinople rose through trade and learning. From the 1660s they supplied the Ottoman court’s chief interpreters. In the next century many were sent to rule Wallachia and Moldavia, north of the Danube.",
                site: &[Frontier(5)],
                deeds: &[Build(StockExchange), Gift(600), Friends(2)],
                prize: Prize::Units {
                    unit: UnitKind::TrenchInfantry,
                    count: 1,
                },
            },
            Mission {
                name: "Rebuild the old school",
                why: "Your empire is gone. Teach its children well, and they may run the next one.",
                history: "The Great School of the Nation in Istanbul dates itself to 1454, the year after the city fell. Princes of Wallachia and Moldavia studied there. A Greek banker paid for its red building, which looks like a castle and was finished in 1883.",
                site: &[Small(9), Provincial],
                deeds: &[Work(Science, 10), Road, Grow(5)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Reach the far bank",
                why: "The border has cut a town from its fields. Get its people across the river again.",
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
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Replan the burnt city",
                why: "Half the city has burned. Do not copy the old one. Draw a better one.",
                history: "In 1917 fire left more than 70,000 people homeless in Thessaloniki, once a great Byzantine city. Most were Jews, and many left for good. The architect Ernest Hébrard planned a new centre, with squares and façades that recalled Byzantium.",
                site: &[Provincial],
                deeds: &[Grow(6), Link(2), Treasury(900)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Restore Hagia Sophia",
                why: "Its dome once fell and its mosaics were hidden. Make it a wonder again.",
                history: "The dome of Hagia Sophia, Justinian’s church, fell in 558 and was rebuilt steeper. The Ottomans made the church a mosque, and its mosaics were covered. From 1931 an American team uncovered them, and it was a museum until becoming a mosque again in 2020.",
                site: &[Capital],
                deeds: &[Wonder(None), Grow(3)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Read the erased words",
                why: "The oldest pages were scraped clean and written over. Find a way to read them.",
                history: "Justinian founded Saint Catherine’s Monastery in Sinai. Its monks kept parchments that had been scraped clean and written over. Modern cameras have read the erased words, some in Caucasian Albanian, a language that had vanished.",
                site: &[Distant(5)],
                deeds: &[Build(ResearchLab), Road, Work(Science, 10)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Find the lost harbour",
                why: "The new railway runs through an old port. Dig slowly, and win back a whole fleet.",
                history: "In 2004 Istanbul began digging a railway station and found the lost harbour of the emperor Theodosius. In the mud lay 37 Byzantine ships, rowed warships among them. The station had to wait for the archaeologists.",
                site: &[Capital],
                deeds: &[Link(2), Work(Science, 12), Treasury(1000)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 1,
                },
            },
            Mission {
                name: "Bring the saints home",
                why: "What was taken from your city may come back, if you ask a rival as a friend.",
                history: "In 2004 the pope gave the patriarch in Istanbul relics of two saints of Constantinople. The Orthodox Church says crusaders took them in 1204. The Vatican says one saint’s bones had reached Rome centuries earlier, with Byzantine monks.",
                site: &[Provincial],
                deeds: &[Friends(2), Gift(800), Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
