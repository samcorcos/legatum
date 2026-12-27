//! Research and sources: `docs/design/missions/rome.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "A city of soldiers",
    ambition: "How many of your best soldiers can you spare to build the next Rome?",
    branches: [
        Branch {
            name: "Bread for Rome",
            missions: [
                Mission {
                    name: "Tickets for grain",
                    history: "Augustus says that when taxes fell into arrears he paid for grain and cash tickets himself. On some occasions he issued them to more than a hundred thousand people.",
                    site: &[Capital],
                    deeds: &[Work(Food, 10), Grow(2), Treasury(150)],
                },
                Mission {
                    name: "Winter sailings",
                    history: "Suetonius says that during a grain shortage a crowd pelted Claudius with bread in the Forum. To bring grain to Rome even in winter, he promised to cover merchants’ losses at sea from storms.",
                    site: &[Coastal],
                    deeds: &[Build(Market), Gift(180), Friends(1)],
                },
                Mission {
                    name: "The sunken ship",
                    history: "At Ostia, Claudius sank the ship that had carried an obelisk from Egypt. It became the foundation for a harbour structure bearing a lighthouse modelled on the one at Alexandria.",
                    site: &[Coastal, Provincial],
                    deeds: &[Road, Build(Mill), Grow(4)],
                },
                Mission {
                    name: "Water on arches",
                    history: "Claudius brought water into Rome on stone arches. At the other end of the aqueducts, the water ran into a series of decorated pools.",
                    site: &[River],
                    deeds: &[Link(4), Build(Supermarket), Grow(6)],
                },
            ],
        },
        Branch {
            name: "The veteran colonies",
            missions: [
                Mission {
                    name: "Land for service",
                    history: "Augustus paid towns for land to give his soldiers. By his own reckoning he spent more than twice as much on estates in Italy as in all the provinces together.",
                    site: &[Capital],
                    deeds: &[Found(1), Work(Gold, 10)],
                },
                Mission {
                    name: "The empty allotments",
                    history: "Tacitus says veterans sent to Tarentum and Antium drifted back to the provinces where they had served. The two towns were still short of people.",
                    site: &[Small(5), Provincial],
                    deeds: &[
                        Veterans { level: 1, units: 2 },
                        Grow(3),
                        Garrison {
                            units: 2,
                            turns: 10,
                        },
                    ],
                },
                Mission {
                    name: "Camulodunum",
                    history: "At Camulodunum in Britain, Roman veterans forced families out of their houses and off their farms. Tacitus says the colony had no fortifications when the revolt began.",
                    site: &[Frontier(4)],
                    deeds: &[
                        GreatDeed,
                        Fortify(1),
                        Muster {
                            class: Melee,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "Cash on discharge",
                    history: "In AD 6 Augustus put 170 million sesterces of his own money into a military treasury. It paid soldiers leaving the army after at least twenty years.",
                    site: &[Provincial],
                    deeds: &[Veterans { level: 2, units: 3 }, Found(2), Treasury(900)],
                },
            ],
        },
        Branch {
            name: "Under arms",
            missions: [
                Mission {
                    name: "The square camp",
                    history: "Josephus describes Roman soldiers levelling uneven ground to lay out a square camp. They enclosed it before engaging the enemy.",
                    site: &[Provincial],
                    deeds: &[
                        Fortify(0),
                        Garrison {
                            units: 2,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "A market under canvas",
                    history: "Inside a Roman camp Josephus found space for a market, workshops and even a court where officers settled disputes. The general’s tent stood in the middle.",
                    site: &[Distant(5)],
                    deeds: &[
                        Build(Market),
                        Build(Workshop),
                        Garrison {
                            units: 3,
                            turns: 10,
                        },
                    ],
                },
                Mission {
                    name: "The road to Ariminum",
                    history: "Augustus listed the bridges on the Via Flaminia by exception. He claimed credit for work on the road from Rome to Ariminum and every bridge bar two.",
                    site: &[Distant(7)],
                    deeds: &[
                        Road,
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                        Found(1),
                    ],
                },
                Mission {
                    name: "A gate every mile",
                    history: "The builders of Hadrian’s Wall planned a guarded gate every mile with two watchtowers between gates. Before the work was finished they had added fourteen forts.",
                    site: &[Distant(6)],
                    deeds: &[
                        Fortify(3),
                        Link(3),
                        Garrison {
                            units: 5,
                            turns: 15,
                        },
                    ],
                },
            ],
        },
    ],
};
