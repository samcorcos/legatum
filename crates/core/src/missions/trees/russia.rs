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
                    history: "Fur traders had already travelled the rivers of western Siberia when Russian forces built a fort at Tobolsk in 1587. By 1604 they had another base for the advance east at Tomsk.",
                    site: &[Distant(5), Small(4)],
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
                    site: &[Distant(6)],
                    deeds: &[
                        Road,
                        Grow(3),
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "The rear arsenal",
                    history: "The Soviet Union moved Tank Factory 183 east from Kharkiv in 1941. At Nizhny Tagil parts of the factory stood open to the winter sky. Workers finished 25 tanks there in December.",
                    site: &[Distant(6)],
                    deeds: &[
                        Build(Factory),
                        Muster {
                            class: Mounted,
                            units: 3,
                        },
                        Grow(2),
                    ],
                },
                Mission {
                    name: "Trans-Siberian Railway",
                    history: "Work on the Trans-Siberian Railway began in 1891. Some bridges and sleepers used green timber that later buckled.",
                    site: &[Distant(8)],
                    deeds: &[Link(4), Found(2), Grow(5)],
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
                    deeds: &[Build(Market), Peace(17)],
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
                    site: &[Provincial, Small(6)],
                    deeds: &[Build(Mill), Build(University), Reach(10)],
                },
                Mission {
                    name: "Akademgorodok",
                    history: "In 1957 the Soviet Union founded a town for scientists at Novosibirsk. The research institutes of Akademgorodok share a forest with a botanical garden beside the Ob reservoir.",
                    site: &[Distant(6), Small(7)],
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
                    name: "The Zasechnaya line",
                    history: "Muscovy used bogs, ditches and barriers of timber to check Crimean Tatar raids. Sentries watched south of the Tula line while troops spent summers along the Oka.",
                    site: &[Frontier(4)],
                    deeds: &[
                        Fortify(1),
                        Garrison {
                            units: 3,
                            turns: 12,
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
                            units: 3,
                        },
                        Repel(2),
                        Grow(2),
                    ],
                },
                Mission {
                    name: "The camp at Tarutino",
                    history: "After leaving Moscow, Kutuzov swung his army round to Tarutino. The Nara River protected the front of his camp while engineers dug trenches on the wooded flank.",
                    site: &[River, Provincial],
                    deeds: &[
                        Fortify(3),
                        Garrison {
                            units: 5,
                            turns: 15,
                        },
                        Reach(10),
                    ],
                },
            ],
        },
    ],
};
