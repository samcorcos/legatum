//! Research and sources: `docs/design/missions/russia.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The gathering of the lands",
    ambition: "Every regiment you raise is a family that will not till the frontier. Who will live there?",
    missions: [
        [
            Mission {
                name: "Ostrog",
                why: "DRAFT",
                history: "Yermak broke the Tatar khanate of Sibir, then drowned, some said, in armour the tsar had given him. In 1587 Russians built an ostrog, a wooden fort, at Tobolsk. The next year they invited a Tatar prince in, and took him prisoner.",
                site: &[Distant(5), Small(5)],
                deeds: &[
                    Fortify(0),
                    Grow(2),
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
                name: "Novgorod’s market",
                why: "DRAFT",
                history: "German merchants in Novgorod lived behind a fence, under rules that fined them for swearing in public. No Russian man could stay after dark, though Russian women could use the bathhouse. They came for furs, and for wax to light the churches of the west.",
                site: &[Provincial],
                deeds: &[Build(Market), Friends(1), Peace(15)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Land for riders",
                why: "DRAFT",
                history: "Moscow annexed Novgorod in 1478 and took down the bell that called its assembly. It killed or moved the great landowners who resisted and shared their estates among cavalrymen. No rider owned his share: when he stopped serving, it was meant to go to another.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Grow(2),
                    Work(Food, 9),
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The great Siberian road",
                why: "DRAFT",
                history: "Post stations sold travellers hot food and fresh horses. In the winter of 1827 Princess Maria Volkonskaya came this way to join Sergei Volkonsky, a rebel in chains at the mines. To go on from Irkutsk, she signed away her title.",
                site: &[Distant(5), Small(7)],
                deeds: &[Road, Build(Market), Work(Food, 9)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Hare Island",
                why: "DRAFT",
                history: "In 1703 Peter the Great set some twenty thousand conscripts to wall Hare Island with earth against the Swedes. The city of St Petersburg grew up around the fort. In 1718 Peter’s heir Alexei, whom he had disowned and had flogged, died a prisoner there.",
                site: &[Coastal, Provincial],
                deeds: &[
                    Fortify(1),
                    Grow(3),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Down the Volga",
                why: "DRAFT",
                history: "Ivan the Terrible wanted the Tatar city of Kazan and needed a base beside it. In 1551 the parts of a whole fortress were made far upriver at Uglich and floated down the Volga. It stood in four weeks, and Kazan fell the next year.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Ranged,
                        units: 2,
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
                name: "Trans-Siberian Railway",
                why: "DRAFT",
                history: "In May 1891 a Japanese policeman slashed at Nicholas, heir to the Russian throne, with a sabre. Weeks later, at Vladivostok, Nicholas filled the first wheelbarrow for this railway. Some 2.5 million peasants short of land moved east in the years that followed.",
                site: &[Distant(6)],
                deeds: &[Link(4), Improve(Farm, 4), Grow(5)],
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
                name: "The zemstvo schools",
                why: "DRAFT",
                history: "From 1864 elected local councils, the zemstvos, opened schools and hospitals. The writer and doctor Anton Chekhov was elected to one. He drew the plans for village schools and bought the materials himself, and at one opening the peasants brought him bread and salt.",
                site: &[Frontier(5), Small(10)],
                deeds: &[Build(Mill), Build(University), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The camp at Tarutino",
                why: "DRAFT",
                history: "In 1812 Kutuzov gave up Moscow to Napoleon to save his army. Napoleon waited there five weeks for peace, but the tsar never answered his messages. At Tarutino the Russians dug in and gathered fresh troops, and it was Napoleon who had to leave.",
                site: &[River, Provincial],
                deeds: &[
                    Fortify(2),
                    Veterans { level: 1, units: 3 },
                    Garrison {
                        units: 4,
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
                name: "A second Pacific line",
                why: "DRAFT",
                history: "Prisoners laid the first track. In 1974, fearing China could cut the older line, Brezhnev called for young volunteers. They drove in a golden spike in 1984 with most of the railway not yet working, and it was declared finished as the Soviet Union fell.",
                site: &[Distant(7)],
                deeds: &[
                    Link(4),
                    Grow(4),
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Akademgorodok",
                why: "DRAFT",
                history: "In 1958 the mathematician Mikhail Lavrentyev went to live in a woodman’s cabin in Wolf Ravine, to found a town for scientists in the Siberian forest. His young researchers slept in bunkhouses that froze through by morning. The next summer they renamed it Golden Valley.",
                site: &[Distant(6), Small(12)],
                deeds: &[Build(ResearchLab), Link(2), Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Cossack host",
                why: "DRAFT",
                history: "Many of the first Cossacks were peasants who had run from serfdom to the open steppe, where they plundered friend and enemy alike. In time the tsars gave their communities land and freedom from tax. In return the runaways’ descendants rode in the tsar’s wars.",
                site: &[Frontier(4)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 4,
                    },
                    Repel(2),
                    Grow(3),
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
