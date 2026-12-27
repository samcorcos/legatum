//! Research and sources: `docs/design/missions/aztecs.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "Out of the lake",
    ambition: "Everything was won from the water or from a neighbour. What will you keep when both turn on you?",
    missions: [
        [
            Mission {
                name: "Farm the lake",
                why: "There is no land left to give your people. Build some.",
                history: "Farmers marked out beds in the shallow lake, built them up with mud and rotting plants, and planted willows round the edges. Canals between the beds watered the crops.",
                site: &[Provincial, Small(3)],
                deeds: &[Found(1), Improve(Farm, 3)],
                prize: Prize::Units {
                    unit: UnitKind::Spearman,
                    count: 2,
                },
            },
            Mission {
                name: "Rewrite your history",
                why: "Decide what your people will remember about where they came from.",
                history: "The ruler Itzcoatl had the old painted histories burned, saying common people had no need to know them. A surviving book paints the Mexica’s journey from Aztlan as a trail of footprints. Nobody knows where Aztlan was.",
                site: &[Provincial, Small(3)],
                deeds: &[Build(Library), Work(Science, 6), Grow(2)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Take them alive",
                why: "A captive is worth more than a dead enemy. Send soldiers who can bring one home.",
                history: "A Mexica soldier rose in rank by the captives he took. They were led home alive, and many were killed as offerings to the gods. Each rank had its own war suit.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Raid(2),
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Wall out the lake",
                why: "The water that guards your city also floods it. Build a wall across it.",
                history: "Lake Texcoco kept flooding Tenochtitlan. Moctezuma I asked for help from Nezahualcoyotl, the king of allied Texcoco, and a dike some sixteen kilometres long was built across the lake.",
                site: &[Capital],
                deeds: &[Fortify(1), Link(2), Grow(3)],
                prize: Prize::Gold { amount: 450 },
            },
        ],
        [
            Mission {
                name: "Out-argue the priest",
                why: "Open a college, and your students will know Latin better than the priests do.",
                history: "In a story told of a college for Nahua (Aztec) nobles, a Spanish priest says a student’s Latin is wrong. The student answers with a question about Latin grammar. The priest cannot follow it, and the student was right.",
                site: &[Provincial, Small(6)],
                deeds: &[Road, Build(University), Grow(3)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Hold the causeways",
                why: "They have cut the water and they outnumber you. Make them pay for every bridge.",
                history: "In 1521 the Spaniards and many thousands of Indigenous allies cut the aqueduct to Tenochtitlan, a city already struck by smallpox. People drank from the salt lake and ate lizards and leather. The city held for about three months.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(2),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                    Repel(4),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Move to higher ground",
                why: "Build a second city on dry land, in case the lake takes the first.",
                history: "In 1629 the lake came back and stood in Mexico City for five years. Perhaps 30,000 people died. The viceroy considered moving the capital to drier ground, then stayed.",
                site: &[Distant(5), Small(7)],
                deeds: &[Road, Build(Bank), Grow(5)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Hold the hill forts",
                why: "The best army in the world is climbing the hill. Meet it with what you have.",
                history: "On 5 May 1862 French troops attacked the hill forts at Puebla. Farmers from the mountains to the north, many of them Indigenous and armed mostly with machetes, were first to face them. The French failed to take the hill.",
                site: &[Highland, Frontier(6)],
                deeds: &[
                    Fortify(2),
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Repel(3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Buy back the oil",
                why: "Take the wells from the foreign companies, then find the Gold to pay for them.",
                history: "In 1938 President Lázaro Cárdenas seized the foreign oil companies, which had defied Mexico’s Supreme Court over workers’ pay. Mexico had to compensate them. Crowds came to Mexico City’s arts palace to help, bringing anything from jewellery to chickens.",
                site: &[Provincial, Small(8)],
                deeds: &[Build(Factory), Treasury(900), Grow(4)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Fight for the fields",
                why: "A big estate has taken your village’s land. Take up arms and win it back.",
                history: "The village of Anenecuilco kept its old land papers in a tin box. Emiliano Zapata studied them, and a priest translated the Nahuatl words. Zapata hid the box in the church before going to war for the fields.",
                site: &[Frontier(5), Small(8)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Improve(Farm, 4),
                    Raid(3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::TrenchInfantry,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Dig up the great temple",
                why: "It lies under your busiest streets. Pull down the houses and find it.",
                history: "In 1978 electricity workers digging in Mexico City hit a carved stone of the goddess Coyolxauhqui. Thirteen buildings were pulled down to uncover the great temple the Spaniards had destroyed.",
                site: &[Capital],
                deeds: &[Work(Science, 10), Treasury(900), Grow(4)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Cover a library in stone",
                why: "Fetch rock of every colour, and tell your whole history on one building.",
                history: "Juan O’Gorman covered Mexico City’s university library in pictures of the country’s history, from the peoples before the conquest onwards. He used natural stones from many regions. He found none in blue, so that part is crushed glass.",
                site: &[Provincial],
                deeds: &[Wonder(None), Link(3)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Save the lake farms",
                why: "Your people’s oldest farms still feed the city. Keep them from being paved over.",
                history: "Mexico City drained its lake and pumped water from Xochimilco’s springs. In 2019 a UN study counted some 20,900 chinampas, farm beds built up in the lake, with about 3,600 still farmed. Wild axolotls live in the canals.",
                site: &[Distant(5), Small(10)],
                deeds: &[Build(Supermarket), Link(2), Grow(6)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Dig out the neighbours",
                why: "You learned to pull people from the rubble. Go wherever the ground shakes next.",
                history: "After the 1985 earthquake in Mexico City, young people with no training searched fallen buildings to find survivors. They became the Topos, the Moles of Tlatelolco. The next year they went to help in San Salvador, and later to many other countries.",
                site: &[Provincial],
                deeds: &[
                    Abroad {
                        units: 3,
                        turns: 10,
                    },
                    Gift(600),
                ],
                prize: Prize::Units {
                    unit: UnitKind::MechanisedInfantry,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Bring back the lake",
                why: "It took centuries to drain. Feed the city from farms that leave room for the water.",
                history: "The Spaniards began draining the lakes around Mexico City in 1607. In 2018 voters rejected an airport already being built on the dry bed of Lake Texcoco. A park with restored wetlands opened there in 2024.",
                site: &[Provincial, Small(10)],
                deeds: &[Improve(Farm, 5), Peace(20), Grow(6)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Photograph a black hole",
                why: "You kept the mountains. Put a great dish on a volcano, and see what nobody has ever seen.",
                history: "A telescope on the Sierra Negra, a volcano in Puebla, joined others around the world in 2017 to act as one. Together they produced the first images of black holes. Their sharpness could pick out a doughnut on the Moon.",
                site: &[Distant(5)],
                deeds: &[Build(ResearchLab), Work(Science, 12), Link(2)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
