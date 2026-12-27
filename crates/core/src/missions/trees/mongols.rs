//! Research and sources: `docs/design/missions/mongols.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The roads of the khan",
    ambition: "Who will guard the roads when your riders have gone on ahead?",
    missions: [
        [
            Mission {
                name: "A change of horses",
                why: "DRAFT",
                history: "Mongol post stations stood roughly twenty miles apart along major trade routes. Messengers could find food, fresh horses and a place to sleep. Merchants could use the stations too.",
                site: &[Distant(5)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Work(Food, 10),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The four gates",
                why: "DRAFT",
                history: "The friar William of Rubruck visited Karakorum, the khan’s capital, and found a different market at each gate: grain at the east, sheep and goats at the west, oxen and carts at the south, horses at the north.",
                site: &[Capital],
                deeds: &[Friends(1), Gift(120), Grow(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Spare mounts",
                why: "DRAFT",
                history: "A cavalryman in Chinggis Khan’s army usually had three or four horses. On long journeys the rider changed mounts so that each animal had time to rest.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 3,
                    },
                    Camps(1),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "A share in the caravan",
                why: "DRAFT",
                history: "In a merchant partnership called an ortogh, several investors could back a single caravan. If it disappeared on the road, the partners shared the loss. Members could also borrow on favourable terms.",
                site: &[Distant(6)],
                deeds: &[Build(Market), Link(2), Treasury(350)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The silver tree",
                why: "DRAFT",
                history: "William of Rubruck saw a silver tree at the entrance to the khan’s palace in Karakorum. A craftsman from Paris had fitted pipes through four silver lions at its roots to pour mares’ milk.",
                site: &[Provincial],
                deeds: &[Build(Forge), Work(Science, 10), Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The captive craftsmen",
                why: "DRAFT",
                history: "Mongol forces massacred inhabitants of Bukhara and Samarkand during their conquest of Central Asia. In conquered towns they often singled out craftsmen for forced removal to the capital.",
                site: &[Capital],
                deeds: &[Conquer(1), Work(Science, 12)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The silver pass",
                why: "DRAFT",
                history: "On a surviving Mongol travel pass the silver letters run right through the iron, so on the back the khan’s command reads backwards. Whoever carried such a pass could claim horses, beds and supplies at his relay stations.",
                site: &[Distant(6)],
                deeds: &[
                    GreatDeed,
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
                name: "The ring of stupas",
                why: "DRAFT",
                history: "In 1586 Avtai Sain Khan founded the Buddhist monastery of Erdene Zuu near the ruins of Karakorum. A stone wall links 108 stupas around the monastery.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(University), Link(2), Peace(15)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The road to Urga",
                why: "DRAFT",
                history: "In June 1921 Mongolian revolutionaries and the Red Army beat back an attack by the warlord Baron Ungern at Kyakhta. In July they entered Urga, now Ulaanbaatar, without a fight.",
                site: &[Frontier(5)],
                deeds: &[
                    Repel(3),
                    Raid(3),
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
        ],
        [
            Mission {
                name: "Insuring the herd",
                why: "DRAFT",
                history: "Mongolia tried a form of livestock insurance in which a herder’s payout depended on how many animals died across the district. Even a family that lost its own herd could miss the threshold.",
                site: &[Small(12), Provincial],
                deeds: &[Build(Bank), Treasury(1000), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Sunlight for the ger",
                why: "DRAFT",
                history: "Mongolia’s solar programme brought electricity to more than half a million nomadic herders. A family could pack up its panel, move on, and still light its ger, the round felt tent, or charge a phone.",
                site: &[Distant(6), Small(12)],
                deeds: &[Build(ResearchLab), Build(Factory), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Volunteers abroad",
                why: "DRAFT",
                history: "During the Second World War Mongolia helped finance Soviet military units. Several hundred Mongolians volunteered to serve in the Red Army.",
                site: &[Distant(5)],
                deeds: &[
                    Gift(650),
                    Abroad {
                        units: 4,
                        turns: 12,
                    },
                    Veterans { level: 2, units: 2 },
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
