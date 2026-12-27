//! Research and sources: `docs/design/missions/russia.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The gathering of the lands",
    ambition: "Every regiment you raise is a family that will not till the frontier. Who will live there?",
    branches: [
        Branch {
            name: "The road east",
            missions: [
                Mission {
                    name: "Ostrog",
                    history: "During the conquest of the Tatar khanate of Sibir, Russian forces built a fort at Tobolsk in 1587. Across Siberia the conquerors demanded annual tribute in furs and forced local people to build forts and boats.",
                    site: &[Distant(5), Small(5)],
                    deeds: &[
                        Fortify(0),
                        Grow(2),
                        Garrison {
                            units: 2,
                            turns: 10,
                        },
                    ],
                },
                Mission {
                    name: "The Siberian Tract",
                    history: "Along the Moscow road near Lake Baikal, government post stations replaced older stopping places in the nineteenth century. Travellers paid for hot food, rest and a change of horses.",
                    site: &[Distant(5), Small(7)],
                    deeds: &[Road, Build(Market), Work(Food, 9)],
                },
                Mission {
                    name: "Trans-Siberian Railway",
                    history: "Work on the Trans-Siberian Railway began in 1891. Some bridges and sleepers used green timber that later buckled.",
                    site: &[Distant(6)],
                    deeds: &[Link(4), Improve(Farm, 4), Grow(5)],
                },
                Mission {
                    name: "A second Pacific line",
                    history: "Prisoners of war and political prisoners did much of the forced labour on the eastern section of the Baikal-Amur railway. In 1974 Soviet leaders revived the project, fearing a border attack could cut the Trans-Siberian line.",
                    site: &[Distant(7)],
                    deeds: &[
                        Road,
                        Build(Factory),
                        Muster {
                            class: Melee,
                            units: 4,
                        },
                    ],
                },
            ],
        },
        Branch {
            name: "Town and country",
            missions: [
                Mission {
                    name: "Novgorod’s market",
                    history: "Novgorod supplied Hanseatic merchants with wax for candles and pitch for ships as well as furs. Goods passed from town to town on their way west to Bruges.",
                    site: &[Provincial],
                    deeds: &[Build(Market), Friends(1), Peace(15)],
                },
                Mission {
                    name: "Hare Island",
                    history: "In 1703 Russia built a fortress of timber and earth on Hare Island in the Neva delta. The growing city of St Petersburg relied on forced labour by conscripts and convicts.",
                    site: &[Coastal, Provincial],
                    deeds: &[
                        Fortify(1),
                        Grow(3),
                        Muster {
                            class: Melee,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "The zemstvo schools",
                    history: "Russia’s reform of 1864 introduced elected local councils in parts of European Russia. By 1912 the zemstvos had opened 40,000 primary schools and about 2,000 hospitals.",
                    site: &[Frontier(5), Small(10)],
                    deeds: &[Build(Mill), Build(University), Grow(4)],
                },
                Mission {
                    name: "Akademgorodok",
                    history: "In 1957 the Soviet Union founded a town for scientists at Novosibirsk. The research institutes of Akademgorodok share a forest with a botanical garden beside the Ob reservoir.",
                    site: &[Distant(6), Small(12)],
                    deeds: &[Build(ResearchLab), Link(2), Grow(5)],
                },
            ],
        },
        Branch {
            name: "The tsar’s service",
            missions: [
                Mission {
                    name: "Service lands",
                    history: "After annexing Novgorod in 1478, Moscow executed or forcibly resettled opponents and divided their estates among loyal cavalrymen. Peasant rents helped support the riders.",
                    site: &[Provincial],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                        Grow(2),
                        Work(Food, 9),
                    ],
                },
                Mission {
                    name: "Down the Volga",
                    history: "Ivan IV took Kazan in 1552 and ended the Tatar khanate there. Muscovy then used the conquered city as a base for further expansion down the Volga.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Conquer(1),
                        Muster {
                            class: Ranged,
                            units: 2,
                        },
                        Grow(2),
                    ],
                },
                Mission {
                    name: "The camp at Tarutino",
                    history: "After leaving Moscow, Kutuzov swung his army round to Tarutino. The Nara River protected the front of his camp while engineers dug trenches on the wooded flank.",
                    site: &[River, Provincial],
                    deeds: &[
                        Fortify(2),
                        Veterans { level: 1, units: 3 },
                        Garrison {
                            units: 4,
                            turns: 10,
                        },
                    ],
                },
                Mission {
                    name: "Cossack host",
                    history: "The Russian Empire granted Cossack communities land in common and exemptions from taxation. In return it expected the men to serve in mounted units.",
                    site: &[Frontier(4)],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 4,
                        },
                        Repel(2),
                        Grow(3),
                    ],
                },
            ],
        },
    ],
};
