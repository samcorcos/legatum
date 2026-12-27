//! Research and sources: `docs/design/missions/athens.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "An education to Greece",
    ambition: "Every lesson you share makes a rival stronger. How much can Athens give away and still lead?",
    missions: [
        [
            Mission {
                name: "The silver at Laurion",
                why: "DRAFT",
                history: "Around 483 BC the Athenians meant to share out their silver, ten drachmas each. Themistocles persuaded them to build warships with it instead. Enslaved people dug the ore.",
                site: &[Provincial, Highland],
                deeds: &[
                    Improve(Mine, 2),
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
                name: "Aristotle’s school",
                why: "DRAFT",
                history: "Aristotle came to Athens as a foreigner. In 335 BC he rented buildings at the Lyceum, a public gymnasium, and started a school. He taught there for most of his remaining years and gathered a library.",
                site: &[Distant(4), Small(4)],
                deeds: &[Build(Library), Grow(3), Work(Science, 8)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Nine Ways",
                why: "DRAFT",
                history: "Athens and its allies sent ten thousand settlers to Nine Ways in Thrace. When they pushed inland, Thracians wiped them out. A second colony became Amphipolis. When Sparta took it, the commander who came too late was exiled: Thucydides, the historian.",
                site: &[Frontier(5)],
                deeds: &[Fortify(0), Repel(2), Grow(1)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The Long Walls",
                why: "DRAFT",
                history: "Walls about six kilometres long joined Athens to its port. When Athens surrendered to Sparta, they were pulled down to the music of flutes. Later they were rebuilt with Persian help.",
                site: &[Provincial, Coastal],
                deeds: &[Fortify(1), Road, Grow(3)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Philosophers in Persia",
                why: "DRAFT",
                history: "A chronicler says the emperor Justinian ended the teaching of philosophy in Athens in 529. The historian Agathias says seven philosophers left for Persia and disliked it. A peace treaty in 532 let them go home and keep their beliefs.",
                site: &[Distant(4)],
                deeds: &[Build(University), Friends(1), Gift(250)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The second ship",
                why: "DRAFT",
                history: "In 427 BC Athens voted to kill every man in rebel Mytilene, then changed its mind. A second ship chased the first, its crew eating at the oars, and arrived just in time. Athens still executed more than a thousand prisoners.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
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
                name: "Room for the refugees",
                why: "DRAFT",
                history: "After the war of 1919 to 1922, refugees from Asia Minor crowded into Athens. In the Municipal Theatre a family lived on every balcony. Those who settled at Nea Ionia built up a carpet trade.",
                site: &[Frontier(5), Small(8)],
                deeds: &[Build(Factory), Improve(Farm, 2), Grow(6)],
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
                name: "The open university",
                why: "DRAFT",
                history: "When the University of Athens opened in 1837 it had 52 students. Most came from the Ottoman Empire, outside the new Greek kingdom. They paid nothing to attend.",
                site: &[Capital],
                deeds: &[GreatDeed, Peace(15)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The king’s jewel",
                why: "DRAFT",
                history: "In 1380 Athens belonged to the king of Aragon. He granted twelve men to defend the Acropolis, which he called the most precious jewel in the world. Eight years later a Florentine lord took it.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(2),
                    Muster {
                        class: Ranged,
                        units: 4,
                    },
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
        ],
        [
            Mission {
                name: "A girl called Myrtis",
                why: "DRAFT",
                history: "In 1994 and 1995, digging for a metro station at Kerameikos uncovered a mass grave, probably from the great plague of Athens. The station there was cancelled. From one skull, scientists rebuilt the face of a girl of about eleven and named her Myrtis.",
                site: &[Provincial],
                deeds: &[Link(4), Work(Science, 12)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The radio at the gates",
                why: "DRAFT",
                history: "In November 1973 students at the Athens Polytechnic built a radio transmitter and called for help against the military junta. A tank broke down their gate. A later study named 24 dead, struck down in streets and homes across the city.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Repel(3), Grow(4)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The Antikythera scan",
                why: "DRAFT",
                history: "Sponge divers found a wreck off Antikythera in 1900. In it was a bronze machine of gears that followed the sun and moon. In 2005 an X-ray scanner was shipped from Britain to Athens to read its hidden parts.",
                site: &[Distant(6), Coastal],
                deeds: &[Road, Friends(2), Work(Science, 10)],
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
