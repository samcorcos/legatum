//! Research and sources: `docs/design/missions/celts.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The edge of the map",
    ambition: "You can burn any city you take. What will you build that is worth staying for?",
    missions: [
        [
            Mission {
                name: "Woe to the vanquished",
                why: "DRAFT",
                history: "Gauls captured Rome around 387 BC. Livy says that when the Romans complained of false weights for their ransom, the chief Brennus threw his sword onto the scale and said: “Woe to the vanquished.” The scene may be legend.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Tin at low tide",
                why: "DRAFT",
                history: "Diodorus says Britons took tin by wagon to an island called Ictis when the tide went out. Merchants shipped it to Gaul and carried it on overland. Nobody is sure which island he meant.",
                site: &[Provincial, Highland],
                deeds: &[Improve(Mine, 2), Treasury(200)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Little Britain",
                why: "DRAFT",
                history: "Breton, the language of Brittany, came by sea. Settlers from Britain brought it in the early Middle Ages. Its closest relative is Cornish.",
                site: &[Distant(4)],
                deeds: &[
                    Found(1),
                    Garrison {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The pirate’s petition",
                why: "DRAFT",
                history: "In 1593 the English governor of Connacht was ruining the Irish sea captain Grace O’Malley. She wrote to Queen Elizabeth, offering to attack the queen’s enemies with sword and fire. Then she sailed to England to plead in person.",
                site: &[Frontier(6)],
                deeds: &[Friends(1), Raid(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The swimming cattle",
                why: "DRAFT",
                history: "Drovers swam cattle from the Isle of Skye to the Scottish mainland, with each cow’s jaw tied to the tail of the one ahead. A rowing boat led the first. Some then walked 400 miles south to be fattened and sold.",
                site: &[Distant(5)],
                deeds: &[Road, Treasury(600)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The friars’ typeface",
                why: "DRAFT",
                history: "Irish friars driven abroad opened a college at Louvain. In 1611 their Irish catechism was printed at Antwerp in type made for it. The letters may copy the handwriting of the friar who wrote the book.",
                site: &[Distant(5)],
                deeds: &[
                    Build(University),
                    Grow(3),
                    Abroad {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Rebecca’s daughters",
                why: "DRAFT",
                history: "From 1839 to 1843 farmers in west Wales destroyed the tollgates that taxed their roads. Many of the men dressed as women and were called Rebecca’s daughters. The name may come from a Bible verse about possessing the gates of enemies.",
                site: &[Provincial],
                deeds: &[GreatDeed, Raid(2)],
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
                name: "The quarrymen’s college",
                why: "DRAFT",
                history: "Slate quarrymen in north Wales gave more than £1,200 to found a college at Bangor. It opened in 1884 in an old coaching inn with 58 students. Some 3,000 quarrymen joined the procession.",
                site: &[Provincial, Highland, Small(8)],
                deeds: &[Improve(Mine, 3), Build(University), Work(Gold, 10)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The island of books",
                why: "DRAFT",
                history: "Visiting scholars urged the small community of Great Blasket, off the west coast of Ireland, to write down their lives in Irish. They produced a shelf of admired books. In 1953 the government moved the last of them to the mainland.",
                site: &[Distant(5), Small(8)],
                deeds: &[Build(Library), Grow(5), Friends(1)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The stones of Plogoff",
                why: "DRAFT",
                history: "In 1980 the French state sought approval for a nuclear power station at Plogoff in Brittany. The plans were burned at the town hall. For weeks villagers with stones faced armed police, women at the front, and the project was dropped in 1981.",
                site: &[Frontier(5), Small(10)],
                deeds: &[
                    Raid(4),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The hollow mountain",
                why: "DRAFT",
                history: "Around 1960 workers from Scotland, Ireland, Poland and beyond hollowed out Ben Cruachan for a power station. At least fifteen died. At night it pumps water up the mountain, then lets it fall when the kettles go on.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Treasury(900), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "A letter in Manx",
                why: "DRAFT",
                history: "In 2009 UNESCO listed Manx, the language of the Isle of Man, as extinct. Pupils at a Manx school wrote to complain, in Manx, asking what language they were writing in. The island’s government complained too, and the listing was changed.",
                site: &[Provincial, Small(10)],
                deeds: &[Friends(2), Grow(6), Work(Science, 10)],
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
