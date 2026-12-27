//! Research and sources: `docs/design/missions/inca.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "Four parts, one road",
    ambition: "An army eats every day it stands. How much land can you hold with storehouses and no coin?",
    missions: [
        [
            Mission {
                name: "A day’s walk",
                why: "DRAFT",
                history: "Along the Inca roads stood tambos, inns with stores for people travelling on state business, often about a day’s walk apart. Nearby villages had to send workers to run them as part of their labour tax.",
                site: &[Distant(5)],
                deeds: &[Build(Roadworks), Work(Food, 8)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Chuño",
                why: "DRAFT",
                history: "Highland people left potatoes out in the frost, trod the water from them and dried them in the sun. Chuño keeps for years. Some found on the Peruvian coast had travelled down from the mountains.",
                site: &[Highland, Small(3)],
                deeds: &[Build(Granary), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The stones that fought",
                why: "DRAFT",
                history: "Legend says that when the Chanka attacked Cusco, stones rose up as soldiers and saved it. The young prince Pachacuti set them up in shrines around the city.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(0),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Huánuco Pampa",
                why: "DRAFT",
                history: "On a cold highland plain the Inca built a provincial capital with 497 storehouses. Most of its houses stood empty until people came to work for the state, which feasted them on beer, meat and maize.",
                site: &[Distant(6)],
                deeds: &[
                    Link(2),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                    Grow(2),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Cochabamba’s maize",
                why: "DRAFT",
                history: "Huayna Capac seized the Cochabamba valley to grow maize for his army. By colonial testimony 14,000 people were brought from many nations to work it. Some were resettled for good.",
                site: &[Distant(6)],
                deeds: &[
                    Improve(Farm, 4),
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
            Mission {
                name: "Vilcabamba",
                why: "DRAFT",
                history: "After losing Cusco, Inca rulers held out at Vilcabamba until 1572. Titu Cusi dictated his own account of the conquest there. When the Spaniards came, the people burned the city and left it smouldering.",
                site: &[Distant(6)],
                deeds: &[Fortify(0), Build(University), Repel(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The muleteer",
                why: "DRAFT",
                history: "Before he led a rebellion, Túpac Amaru II ran mule trains on the trade routes to the silver mines of Potosí. He spent 1777 in Lima, asking for his people to be spared forced labour in the mines. He was refused.",
                site: &[Distant(6)],
                deeds: &[
                    Link(3),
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
                name: "The knots remember",
                why: "DRAFT",
                history: "After the conquest a lord of Xauxa had his knotted cords read aloud to the chronicler Cieza. They listed all that his people had handed the Spaniards since Pizarro came: gold, silver, clothes, maize, llamas.",
                site: &[Provincial],
                deeds: &[
                    GreatDeed,
                    Garrison {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Micaela’s letter",
                why: "DRAFT",
                history: "Micaela Bastidas raised men and supplies for the rebellion of 1780. She wrote to Túpac Amaru that food was short, soldiers were deserting and he must march on Cusco. He delayed, and in 1781 both were executed.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Raid(3),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The grass bridge",
                why: "DRAFT",
                history: "Every June four Quechua communities twist grass into ropes, let last year’s bridge fall into the Apurímac gorge and weave a new one. Cars use a metal bridge nearby, but people still cross the grass one on foot.",
                site: &[Distant(7)],
                deeds: &[Link(4), Work(Food, 12), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The potato park",
                why: "DRAFT",
                history: "In 2004 six Quechua communities near Pisac signed an agreement with the International Potato Center in Lima. More than 400 native varieties went from its collection back to village fields.",
                site: &[Highland, Distant(5)],
                deeds: &[Build(ResearchLab), Improve(Farm, 4), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "No shoes, no Quechua",
                why: "DRAFT",
                history: "In the valleys around old Vilcabamba, landlords forbade their tenants to speak Quechua, wear shoes or build in adobe. From 1958 the tenants’ unions held strikes, and then took over the land.",
                site: &[Frontier(5)],
                deeds: &[Conquer(1), Improve(Farm, 4), Grow(5)],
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
