//! Research and sources: `docs/design/missions/sparta.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The wall of men",
    ambition: "You have the best soldiers in Greece and never enough of them. What is worth losing one for?",
    branches: [
        Branch {
            name: "The Equals",
            missions: [
                Mission {
                    name: "The common table",
                    history: "Each Spartan citizen owed his mess barley, wine, cheese and figs every month. A man too poor to pay was shut out. Helots, whom Sparta held in bondage, grew the food.",
                    site: &[Provincial],
                    deeds: &[Improve(Farm, 2), Veterans { level: 2, units: 2 }],
                },
                Mission {
                    name: "The theatre of whips",
                    history: "Under Roman rule, visitors came to watch Spartan boys being whipped at the altar of Artemis Orthia. Some boys died. In the third century a theatre was built around the altar for the crowd.",
                    site: &[Provincial],
                    deeds: &[Build(Agoge), Veterans { level: 2, units: 3 }],
                },
                Mission {
                    name: "The old captains",
                    history: "In 1835 the new Greek kingdom formed the Phalanx, an honorary corps for ageing officers of the War of Independence. Some could claim public land. One company was based at Areopolis, south of Sparta.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Grow(3)],
                },
                Mission {
                    name: "The statue nobody wanted",
                    history: "Greek Americans paid for a bronze Leonidas to stand in Sparta. People there objected because he was naked, so in 1955 he went to Thermopylae. The 700 Thespians who died beside the Spartans waited until 1997 for a monument.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Veterans { level: 4, units: 2 },
                        Abroad {
                            units: 3,
                            turns: 12,
                        },
                    ],
                },
            ],
        },
        Branch {
            name: "The unwalled city",
            missions: [
                Mission {
                    name: "A city without walls",
                    history: "Classical Sparta was a group of villages with no city wall. Plutarch quotes a letter saying men defend a city better than bricks. He could not tell whether the letter was real.",
                    site: &[Provincial],
                    deeds: &[
                        Garrison {
                            units: 4,
                            turns: 15,
                        },
                        Grow(2),
                    ],
                },
                Mission {
                    name: "The towers of Mani",
                    history: "South of Sparta the families of Mani fortified their houses with towers and feuded with each other. The Ottomans let them rule themselves under a local bey in return for tribute.",
                    site: &[Distant(5)],
                    deeds: &[Fortify(1), Gift(200)],
                },
                Mission {
                    name: "Sparta drawn again",
                    history: "In 1834 King Otto ordered a new Sparta beside the ancient ruins. A Bavarian planner drew wide streets and squares. The hill town of Mystras, which travellers had mistaken for ancient Sparta, was abandoned.",
                    site: &[Provincial, Small(7)],
                    deeds: &[Road, Build(Mill), Grow(4)],
                },
                Mission {
                    name: "Soldiers made of lead",
                    history: "British archaeologists began digging at the shrine of Artemis Orthia in 1906. They found more than 100,000 small lead offerings. Beside the warriors were musicians, dancers and deer.",
                    site: &[Provincial],
                    deeds: &[Work(Science, 12), Peace(20)],
                },
            ],
        },
        Branch {
            name: "Exiles and envoys",
            missions: [
                Mission {
                    name: "Sons sent away",
                    history: "The Spartan colony of Taras in Italy began with men the city wanted gone. Aristotle says they were the illegitimate sons of citizens, caught planning a revolt and sent abroad to settle.",
                    site: &[Provincial],
                    deeds: &[
                        Found(2),
                        Muster {
                            class: Melee,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "One more obol",
                    history: "Sparta needed a fleet to beat Athens, and Persia paid for it. When Prince Cyrus asked Lysander what would please him most, he asked for one more obol a day for the sailors.",
                    site: &[Coastal],
                    deeds: &[
                        Friends(1),
                        Treasury(400),
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                    ],
                },
                Mission {
                    name: "The men who left",
                    history: "Christos Tsakonas left a village near Sparta for America in 1873, then came back for five others. By one estimate, three in four young men of the region emigrated between 1890 and 1910.",
                    site: &[Distant(6), Small(8)],
                    deeds: &[Work(Gold, 12), Friends(2)],
                },
                Mission {
                    name: "The long run",
                    history: "In 490 BC an Athenian runner begged Sparta for help against Persia. The Spartans said their law made them wait for the full moon. In 1982 British airmen ran his route in under two days.",
                    site: &[Distant(6)],
                    deeds: &[
                        Road,
                        Friends(2),
                        Muster {
                            class: Melee,
                            units: 4,
                        },
                    ],
                },
            ],
        },
    ],
};
