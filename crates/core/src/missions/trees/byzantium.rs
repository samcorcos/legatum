//! Research and sources: `docs/design/missions/byzantium.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The queen of cities",
    ambition: "Everything hangs on one city. How far beyond its walls will you dare to build?",
    branches: [
        Branch {
            name: "The city",
            missions: [
                Mission {
                    name: "Sixty days",
                    history: "In 447 an earthquake threw down 57 towers on the walls of Constantinople while Attila was in the Balkans. The city put its rival chariot racing clubs to work. The walls stood again in sixty days.",
                    site: &[Capital],
                    deeds: &[Fortify(0), Repel(2)],
                },
                Mission {
                    name: "The soldier’s fields",
                    history: "Byzantine families held land in return for sending a soldier. Rich neighbours kept buying them out. In the tenth century emperors set a minimum holding that a soldier’s family could not sell.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Improve(Farm, 2),
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                    ],
                },
                Mission {
                    name: "Gardens under the walls",
                    history: "The land walls of Constantinople outlived the empire that built them. In 1733 more than 300 gardeners worked beside them, growing cabbages, leeks and melons for the Ottoman city.",
                    site: &[Capital],
                    deeds: &[GreatDeed, Grow(3)],
                },
                Mission {
                    name: "Under the plaster",
                    history: "Theodore Metochites paid for the mosaics of the Chora church, fell from power and died there a monk. After it became a mosque they were plastered over. An American team began restoring them in 1948.",
                    site: &[Capital],
                    deeds: &[Work(Science, 12), Friends(2)],
                },
            ],
        },
        Branch {
            name: "Gold before iron",
            missions: [
                Mission {
                    name: "The silkworm eggs",
                    history: "Monks told the emperor Justinian that worms made silk and that their eggs could be carried. They travelled back east and brought some to Constantinople. The famous hollow cane appears only in a later version.",
                    site: &[Distant(4)],
                    deeds: &[Build(Market), Friends(1)],
                },
                Mission {
                    name: "Ani, given and lost",
                    history: "In 1045 the emperor invited King Gagik to Constantinople and made him give up Ani, his Armenian capital. Later the frontier militia was told to pay taxes instead of serving. In 1064 the Seljuks took the city.",
                    site: &[Conquered],
                    deeds: &[
                        Fortify(1),
                        Garrison {
                            units: 3,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "Masters of languages",
                    history: "After the empire fell, some Greek families of Constantinople rose through trade and learning. From 1661 they served as chief interpreters to the Ottoman court. In the next century many were sent to rule Wallachia and Moldavia.",
                    site: &[Frontier(5)],
                    deeds: &[Build(StockExchange), Friends(3)],
                },
                Mission {
                    name: "The far bank",
                    history: "Silk made the Thracian town of Soufli prosperous. When Greece and Turkey divided Thrace after the First World War, the border followed the river. Much of the town’s land was left on the other side.",
                    site: &[Frontier(4)],
                    deeds: &[Road, Friends(2), Grow(4)],
                },
            ],
        },
        Branch {
            name: "What the monks kept",
            missions: [
                Mission {
                    name: "The holy mountain",
                    history: "Hermits lived on Mount Athos before Athanasius built a great monastery there in the 960s. They complained to the emperor. He ruled that hermits and monasteries could share the mountain.",
                    site: &[Distant(5)],
                    deeds: &[Found(1), Peace(15)],
                },
                Mission {
                    name: "The school at Mystras",
                    history: "In the last years of the empire, painters and scholars gathered in the hill town of Mystras. The philosopher Plethon taught there. One of his students, Bessarion, later became a cardinal in Rome.",
                    site: &[Distant(4)],
                    deeds: &[Build(University), Fortify(1)],
                },
                Mission {
                    name: "Bessarion’s crates",
                    history: "After Constantinople fell, Cardinal Bessarion gathered Greek books so they would not be lost. In 1468 he gave them to Venice, which he called another Byzantium. Years later many were still stacked in crates.",
                    site: &[Distant(5)],
                    deeds: &[Gift(400), Friends(2)],
                },
                Mission {
                    name: "Words under words",
                    history: "Justinian founded Saint Catherine’s Monastery in Sinai. Its monks kept parchments that had been scraped clean and written over. Modern cameras have read the erased words, some in Caucasian Albanian, a language that had vanished.",
                    site: &[Distant(7)],
                    deeds: &[Build(ResearchLab), Work(Science, 12)],
                },
            ],
        },
    ],
};
