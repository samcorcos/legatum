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
                    history: "Cossacks and traders crossed Siberia from one log fort to the next. Tobolsk, Tomsk and Yakutsk all began as an ostrog on a river bank.",
                    site: &[Distant(5), Small(4)],
                    deeds: &[Fortify(0), Grow(2)],
                },
                Mission {
                    name: "The Siberian Tract",
                    history: "The post road to Siberia ran for thousands of miles over mud and ice. Villages along it had to keep horses ready for the tsar’s couriers.",
                    site: &[Distant(6)],
                    deeds: &[Road, Grow(3)],
                },
                Mission {
                    name: "The rear arsenal",
                    history: "In 1941 whole factories were taken apart, loaded on trains and rebuilt beyond the Urals. Some were turning out tanks before their new roofs were on.",
                    site: &[Distant(6)],
                    deeds: &[Build(Factory), Muster { class: Melee, units: 2 }],
                },
                Mission {
                    name: "Trans-Siberian Railway",
                    history: "Begun in 1891 from both ends at once, the railway carried millions of settlers east and tied Moscow to the Pacific.",
                    site: &[Distant(8)],
                    deeds: &[Road, Build(ResearchLab), Grow(4)],
                },
            ],
        },
        Branch {
            name: "Town and country",
            missions: [
                Mission {
                    name: "Novgorod’s market",
                    history: "Novgorod grew rich on furs and wax. Its citizens met in assembly and hired their princes, and could send them away.",
                    site: &[Provincial],
                    deeds: &[Build(Market), Peace(15)],
                },
                Mission {
                    name: "A window to the west",
                    history: "Peter the Great built his new capital on a cold marsh taken from Sweden. Tens of thousands of conscripts dug its foundations, and many died there.",
                    site: &[Provincial, Coastal],
                    deeds: &[Build(University), Grow(3)],
                },
                Mission {
                    name: "The zemstvo schools",
                    history: "From 1864 elected district councils built village schools and sent doctors to places that had never seen one.",
                    site: &[Provincial],
                    deeds: &[Build(Mill), Build(University), Reach(10)],
                },
                Mission {
                    name: "Akademgorodok",
                    history: "In 1957 the Soviet Union began a city of scientists in the Siberian forest, far from Moscow and a little freer for it.",
                    site: &[Distant(6)],
                    deeds: &[Build(ResearchLab), Work(Science, 12)],
                },
            ],
        },
        Branch {
            name: "The tsar’s service",
            missions: [
                Mission {
                    name: "Service lands",
                    history: "Moscow’s grand princes paid their cavalry in land. A servitor who failed to answer the muster could lose his estate.",
                    site: &[Provincial],
                    deeds: &[Muster { class: Melee, units: 3 }, Grow(1)],
                },
                Mission {
                    name: "The Zasechnaya line",
                    history: "To slow raiders from the steppe, Muscovy felled forests into barriers hundreds of miles long and garrisoned the gaps.",
                    site: &[Frontier(4)],
                    deeds: &[Fortify(1), Garrison { units: 3, turns: 10 }],
                },
                Mission {
                    name: "Cossack host",
                    history: "Cossack hosts held land along the borders in return for service. Each man brought his own horse.",
                    site: &[Frontier(4)],
                    deeds: &[Muster { class: Mounted, units: 3 }, Garrison { units: 4, turns: 10 }],
                },
                Mission {
                    name: "Defence in depth",
                    history: "In 1812 Russia’s armies fell back past Moscow rather than be destroyed. Napoleon held the city for five weeks, then lost his army on the road home.",
                    site: &[Frontier(5)],
                    deeds: &[Fortify(3), Garrison { units: 5, turns: 15 }, Reach(10)],
                },
            ],
        },
    ],
};
