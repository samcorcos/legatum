//! Research and sources: `docs/design/missions/germany.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Iron, trade and learning",
    ambition: "Can you feed the towns that supply your workshops and still give their inventors time to experiment?",
    missions: [
        [
            Mission {
                name: "The monks’ waterworks",
                why: "DRAFT",
                history: "Around 1225 the monks of Walkenried dug ponds and ditches to power their mines and smelters. Theirs became one of Germany’s richest monasteries. Plague emptied the hills, and three centuries later only an abbot and twelve monks were left, but miners went on digging ditches.",
                site: &[Highland],
                deeds: &[Improve(Mine, 1), Work(Science, 10), Build(Workshop)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Lübeck’s hired men",
                why: "DRAFT",
                history: "In 1362 the Danish king beat the Hanseatic fleet, and Lübeck beheaded the mayor who had led it. Brun Warendorp commanded the city’s hired soldiers that year. Within a few years he was mayor, with a new Danish war to run.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Build(Market),
                    Treasury(150),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Colour by hand",
                why: "DRAFT",
                history: "Gutenberg tried printing his Bible’s headings in red, gave up, and left gaps for each buyer to have coloured by hand. In 1455 his backer Johann Fust sued him for the money he had lent. Gutenberg probably lost the Bibles and much of his workshop.",
                site: &[Small(6)],
                deeds: &[Build(Library), Work(Science, 10)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Two kinds of water",
                why: "DRAFT",
                history: "Augsburg’s river water drove the pumps that raised its spring water into towers, and by 1545 the city kept the two apart. In 1580 Montaigne saw the rich Fuggers’ use for theirs: fish ponds with hidden taps that drenched the ladies’ petticoats.",
                site: &[River],
                deeds: &[Build(Forge), Improve(Farm, 2), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Helsingborg holds out",
                why: "DRAFT",
                history: "Seven years after losing at Helsingborg had cost one mayor of Lübeck his head, another came back to besiege it. Brun Warendorp died in the campaign in August 1369. In September the castle surrendered to the merchants’ towns, and Denmark made peace the next year.",
                site: &[Distant(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                    Road,
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The fourth faculty",
                why: "DRAFT",
                history: "Heidelberg’s university opened in 1386 with three faculties. Its charter promised a fourth, medicine, which came two years later. In 1474 the doctors bought two medical books, a purchase still on record, and in 1593 they planted a garden of healing herbs.",
                site: &[Provincial, Small(7)],
                deeds: &[Build(University), Link(2), Peace(15)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The St Antony ironworks",
                why: "DRAFT",
                history: "In 1758 Franz von der Wenge, a cathedral canon, lit the Ruhr’s first blast furnace. Nuns downstream had sued to stop him, fearing for their fish, and lost. After his death an abbess’s men and an ironmaster fought over the works with weapons.",
                site: &[Provincial],
                deeds: &[GreatDeed, Improve(Mine, 3), Grow(4)],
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
                name: "The warehouse islands",
                why: "DRAFT",
                history: "Hamburg joined the German customs union but kept a free port, where goods paid no duty. To build its warehouses the city cleared 20,000 people, many of them dockers, from these islands. It gave them no help to find new homes.",
                site: &[River, Provincial],
                deeds: &[Link(3), Build(StockExchange), Gift(500)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "A common measure",
                why: "DRAFT",
                history: "Berlin wanted to know whether gas or electric street lamps were cheaper. An institute on land given by the industrialist Werner Siemens measured light so exactly that it overturned a law of physics. Max Planck’s “act of desperation” to explain it began quantum physics.",
                site: &[Distant(5)],
                deeds: &[Build(Factory), Road, Treasury(850)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Houses by the pit",
                why: "DRAFT",
                history: "Franz Haniel wanted coke to make steel, and in 1847 he founded a coal mine at Essen. The company built miners’ homes, each with a shed and a big garden to feed the family. The pit closed in 1986, but homes still stand.",
                site: &[Distant(5)],
                deeds: &[Link(3), Improve(Mine, 2), Grow(6)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The Berlin airlift",
                why: "DRAFT",
                history: "When the Soviets blocked the way into West Berlin in 1948, 19,000 people built an airport at Tegel in three months. Two Soviet-run radio towers stood too close to it. The French general Ganeval warned the Soviets, got no answer and blew the towers up.",
                site: &[Frontier(5)],
                deeds: &[Friends(1), Work(Food, 12), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The testing ground",
                why: "DRAFT",
                history: "After the war the Americans wanted to dissolve Germany’s main research society, which had stood close to the Nazis. The British saved it by naming it after the physicist Max Planck. In 1948 it was refounded in the clubhouse of an aerodynamics testing ground.",
                site: &[Provincial, Small(12)],
                deeds: &[Build(ResearchLab), Link(3), Grow(5)],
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
