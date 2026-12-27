//! Research and sources: `docs/design/missions/sparta.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The wall of men",
    ambition: "You have the best soldiers in Greece and never enough of them. What is worth losing one for?",
    missions: [
        [
            Mission {
                name: "Half the harvest",
                why: "DRAFT",
                history: "Sparta conquered the Messenians and turned them into helots, bound to land they no longer owned. The Spartan poet Tyrtaeus said they carried half their crop to their masters, like donkeys worn out by heavy loads.",
                site: &[Frontier(5)],
                deeds: &[Conquer(1), Veterans { level: 2, units: 2 }],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "A city without walls",
                why: "DRAFT",
                history: "Classical Sparta was a group of villages with no city wall. Plutarch quotes a letter saying men defend a city better than bricks. He could not tell whether the letter was real.",
                site: &[Provincial],
                deeds: &[
                    Garrison {
                        units: 4,
                        turns: 15,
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
                name: "Sons sent away",
                why: "DRAFT",
                history: "The Spartan colony of Taras in Italy began with men the city wanted gone. Aristotle says they were the illegitimate sons of citizens, caught planning a revolt and sent abroad to settle.",
                site: &[Provincial],
                deeds: &[
                    Found(2),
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
                name: "The crowned helots",
                why: "DRAFT",
                history: "Thucydides says Sparta invited its bravest helots to claim their freedom. About two thousand were chosen and crowned, then secretly killed. Sparta sent 700 others far away to fight as soldiers under Brasidas.",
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
                name: "Smoke over the Eurotas",
                why: "DRAFT",
                history: "About 370 BC a Theban army marched into Sparta’s valley. Women who had never seen an enemy there watched the smoke of burning farms. The unwalled city held, after promising freedom to any helot who fought for it.",
                site: &[Provincial],
                deeds: &[
                    Repel(3),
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
                name: "One more obol",
                why: "DRAFT",
                history: "Sparta needed a fleet to beat Athens, and Persia paid for it. When Prince Cyrus asked Lysander what would please him most, he asked for one more obol, a small silver coin, a day for each sailor.",
                site: &[Coastal],
                deeds: &[
                    Friends(1),
                    Treasury(400),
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
        ],
        [
            Mission {
                name: "The sickles of Diros",
                why: "DRAFT",
                history: "In 1826 an Egyptian army tried to crush Mani, south of Sparta. While the men of Mani held a wall at Verga, it landed troops at Diros. Greek accounts say women left the harvest and attacked them with sickles.",
                site: &[Provincial, Coastal],
                deeds: &[Fortify(1), Repel(4)],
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
                name: "Uphill to Mystras",
                why: "DRAFT",
                history: "In 1249 a Frankish lord built a castle on a steep hill near Sparta. Years of war followed, and the people of Sparta left their open city to settle under its walls.",
                site: &[Distant(4)],
                deeds: &[Fortify(2), Road, Grow(5)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Xanthippus at Carthage",
                why: "DRAFT",
                history: "In 255 BC Rome was beating Carthage. Xanthippus, a hired soldier trained at Sparta, said its generals were to blame, drilled the army and won. Polybius says he then sailed away before envy could ruin him.",
                site: &[Provincial],
                deeds: &[GreatDeed, Abroad { units: 2, turns: 8 }],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The city of freed helots",
                why: "DRAFT",
                history: "Thebes broke Sparta’s army, then built the walled city of Messene in 369 BC for Messenians who had been helots. It ended Spartan rule over them. Since 1986 archaeologists have uncovered its theatre, stadium and mighty walls.",
                site: &[Conquered],
                deeds: &[Fortify(2), Repel(3), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Sparta drawn again",
                why: "DRAFT",
                history: "After independence the new Greek state built Sparta again on its ancient site, with wide streets and squares. Most people left Mystras, ruined in the war, and came back down to the valley.",
                site: &[Provincial, Small(10)],
                deeds: &[
                    Link(4),
                    Grow(6),
                    Garrison {
                        units: 5,
                        turns: 15,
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
                name: "The long run",
                why: "DRAFT",
                history: "In 490 BC an Athenian runner begged Sparta for help against Persia. The Spartans said their law made them wait for the full moon. In 1982 British airmen retraced the run in under two days.",
                site: &[Distant(6)],
                deeds: &[
                    Road,
                    Friends(2),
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
