//! Research and sources: `docs/design/missions/aztecs.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Out of the lake",
    ambition: "Everything was won from the water or from a neighbour. What will you keep when both turn on you?",
    missions: [
        [
            Mission {
                name: "Chinampas",
                why: "DRAFT",
                history: "Farmers marked out beds in the shallow lake, built them up with mud and rotting plants, and planted willows round the edges. Canals between the beds watered the crops.",
                site: &[Provincial, Small(3)],
                deeds: &[Improve(Farm, 3), Grow(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The burned histories",
                why: "DRAFT",
                history: "The ruler Itzcoatl had the old painted histories burned, saying common people had no need to know them. A surviving book paints the Mexica’s journey from Aztlan as a trail of footprints. Nobody knows where Aztlan was.",
                site: &[Provincial, Small(3)],
                deeds: &[Found(1), Build(Library), Work(Science, 6)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Taken alive",
                why: "DRAFT",
                history: "A Mexica soldier rose in rank by the captives he took. They were led home alive, and many were killed as offerings to the gods. Each rank had its own war suit.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The ally’s dike",
                why: "DRAFT",
                history: "Lake Texcoco kept flooding Tenochtitlan. Moctezuma I asked for help from Nezahualcoyotl, the king of allied Texcoco, and a dike some sixteen kilometres long was built across the lake.",
                site: &[Capital],
                deeds: &[Friends(1), Fortify(1), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The priest’s bad Latin",
                why: "DRAFT",
                history: "In a story told of a college for Nahua nobles, a Spanish priest tells a student that his Latin is wrong: natus should be nato. The student asks, in Latin, what case nato is. The priest knows no Latin, and the student was right.",
                site: &[Provincial, Small(6)],
                deeds: &[Build(University), Gift(250), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Oztoma",
                why: "DRAFT",
                history: "The Mexica took Oztoma and settled warriors and their families in a fortress there. Chronicles from the capital say the Chontal townspeople were wiped out. The province’s own record says they survived.",
                site: &[Frontier(5)],
                deeds: &[Conquer(1), Fortify(1)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Years under water",
                why: "DRAFT",
                history: "In 1629 the lake came back and stood in Mexico City for five years. Perhaps 30,000 people died. The viceroy considered moving the capital to drier ground, then stayed.",
                site: &[Highland, Distant(5)],
                deeds: &[Fortify(1), Link(2), Grow(4)],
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
                name: "The painted bill",
                why: "DRAFT",
                history: "In 1531 the people of Huexotzinco took their Spanish rulers to court over tribute. They painted the bill as evidence, from turkeys to a banner of gold and feathers. The court agreed, and so did the king.",
                site: &[Provincial, Small(8)],
                deeds: &[Grow(4), Treasury(800)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Salt water",
                why: "DRAFT",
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
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The last chinampas",
                why: "DRAFT",
                history: "Mexico City drained its lake and pumped water from Xochimilco’s springs. In 2019 a UN study counted some 20,900 chinampas, with about 3,600 still farmed. Wild axolotls live in the canals.",
                site: &[Distant(6), Small(10)],
                deeds: &[Improve(Farm, 4), Link(4), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "What the diggers struck",
                why: "DRAFT",
                history: "In 1978 electricity workers digging in Mexico City hit a carved stone of the goddess Coyolxauhqui. Thirteen buildings were pulled down to uncover the great temple the Spaniards had destroyed.",
                site: &[Capital],
                deeds: &[Work(Science, 12), Treasury(1200)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Zapata’s tin box",
                why: "DRAFT",
                history: "The village of Anenecuilco kept its old land papers in a tin box. Emiliano Zapata studied them, and a priest translated the Nahuatl words. Zapata hid the box in the church before going to war for the fields.",
                site: &[Frontier(5), Small(10)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Improve(Farm, 4),
                    Raid(3),
                ],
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
