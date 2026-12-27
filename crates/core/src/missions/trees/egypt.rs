//! Research and sources: `docs/design/missions/egypt.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The gift of the river",
    ambition: "Every loaf can feed a family or raise a wall, never both. What will Egypt go hungry for?",
    missions: [
        [
            Mission {
                name: "Ankhtifi’s grain",
                why: "DRAFT",
                history: "Ankhtifi governed a province in the south. In his tomb he wrote that Upper Egypt was so hungry people ate their children, while his own towns had grain to give away. Historians argue over how far to believe him.",
                site: &[Provincial, Small(4)],
                deeds: &[Build(Granary), Improve(Farm, 2), Gift(100)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The first strike",
                why: "DRAFT",
                history: "The men who cut the pharaohs’ tombs lived together in one village. When Ramesses III’s officials left them without grain, they walked past the guards shouting that they were hungry. A papyrus records it: the first strike we know of.",
                site: &[Provincial, Small(3)],
                deeds: &[Build(Library), Grow(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The Semna dispatches",
                why: "DRAFT",
                history: "From forts on the upper Nile, officers wrote to Thebes about everyone who came near. One patrol reported the tracks of 32 men and three donkeys at the edge of the desert.",
                site: &[Frontier(4)],
                deeds: &[Fortify(0), Repel(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The farmers’ complaint",
                why: "DRAFT",
                history: "King Ptolemy II gave his finance minister a huge estate in the Fayum. In 257 BC farmers brought in from Heliopolis wrote to him that many mistakes had been made there, because nobody there had experience of farming.",
                site: &[Distant(5)],
                deeds: &[
                    Road,
                    Improve(Farm, 4),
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
        ],
        [
            Mission {
                name: "Free ink",
                why: "DRAFT",
                history: "In 1005 the caliph al-Hakim opened a House of Knowledge in Cairo. People from all walks of life could read and copy the books, with ink and pens supplied free. Its biggest cost was paper.",
                site: &[Provincial, Small(6)],
                deeds: &[Build(University), Treasury(500)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The river regiment",
                why: "DRAFT",
                history: "Sultan al-Salih Ayyub bought slaves, freed them as soldiers and housed them on a Nile island. In 1250 they helped defeat a crusade. Officers then killed the new sultan and chose a woman to rule, Shajar al-Durr, once a slave herself.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Veterans { level: 1, units: 3 },
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The Mahmudiyya Canal",
                why: "DRAFT",
                history: "To bring Alexandria food and fresh water from the Nile, Muhammad Ali conscripted perhaps 300,000 peasants. Estimates of the casualties run from 12,000 to 100,000. Within twenty years sand had almost choked the canal.",
                site: &[Distant(5), Coastal],
                deeds: &[Link(3), Build(StockExchange), Grow(5)],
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
                name: "The hidden kings",
                why: "DRAFT",
                history: "Robbers looted many royal tombs near Luxor. Some three thousand years ago priests moved the mummies to one hidden shaft to keep them safe. In 1881 a steamer took more than fifty of them to Cairo.",
                site: &[Capital],
                deeds: &[
                    GreatDeed,
                    Garrison {
                        units: 3,
                        turns: 15,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The Pasha’s conscripts",
                why: "DRAFT",
                history: "Muhammad Ali filled his new army with peasants taken from their fields. Some pulled out their front teeth so they could not load a musket. He ruled that they could use the others.",
                site: &[Distant(6)],
                deeds: &[
                    Road,
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Grow(3),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The price of bread",
                why: "DRAFT",
                history: "In January 1977 the government halved subsidies on 25 goods, as the IMF advised. Crowds filled the streets for two days, and it backed down. Egyptians call bread aish, which also means life.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(Mill), Grow(6), Treasury(800)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Abu Simbel",
                why: "DRAFT",
                history: "A new dam was about to drown the temples of Abu Simbel. With help from some fifty countries they were cut into blocks and rebuilt 65 metres higher. The same lake took the homes of tens of thousands of Nubians.",
                site: &[Distant(7)],
                deeds: &[Build(ResearchLab), Friends(1), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Password: de Lesseps",
                why: "DRAFT",
                history: "In 1956 teams listened to Nasser on the radio, waiting for the name of the man who built the Suez Canal. It was their signal to seize the canal company’s offices. Most foreign pilots left, but ships kept moving.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Link(4),
                    Repel(3),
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
