//! Research and sources: `docs/design/missions/rome.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "A city of soldiers",
    ambition: "How many of your best soldiers can you spare to build the next Rome?",
    missions: [
        [
            Mission {
                name: "Tickets for grain",
                why: "DRAFT",
                history: "Augustus paid for tickets that brought grain to a hundred thousand Romans or more. Yet he wrote that free grain made people too lazy to farm, and that he longed to end it. But some ambitious man would only bring it back.",
                site: &[Capital],
                deeds: &[Work(Food, 10), Grow(2), Treasury(150)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Land for service",
                why: "DRAFT",
                history: "To settle his soldiers the young Augustus turned Italians off their land, and pleased nobody. The owners had been robbed, and the soldiers thought they deserved more. Later he paid towns for the land, and boasted that no one before him ever had.",
                site: &[Capital],
                deeds: &[Found(1), Work(Gold, 10)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The square camp",
                why: "DRAFT",
                history: "Josephus led Jewish troops against Rome, surrendered, and took the family name of the emperor who freed him. Then he told readers what he had faced: an army that would not fight until it had levelled the ground and walled a square camp.",
                site: &[Provincial],
                deeds: &[
                    Fortify(0),
                    Garrison {
                        units: 2,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "Winter sailings",
                why: "DRAFT",
                history: "When grain ran short, a crowd in the Forum pelted the emperor Claudius with crusts, and he barely escaped by a back door. After that, says Suetonius, he offered to pay for whatever merchants lost to storms, if they would bring grain in winter.",
                site: &[Coastal],
                deeds: &[Build(Market), Gift(180), Friends(1)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The empty allotments",
                why: "DRAFT",
                history: "Nero sent old soldiers to fill the half-empty towns of Tarentum and Antium. Most slipped away to the provinces where they had served. They were strangers to one another, says Tacitus, not used to marrying or raising children, and left homes with no families.",
                site: &[Small(7), Provincial],
                deeds: &[Veterans { level: 1, units: 2 }, Grow(3), Road],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "A market under canvas",
                why: "DRAFT",
                history: "At Numantia in Spain, Scipio found his army so slack that he threw out the traders and fortune tellers, banned beds and slept on straw himself. Two centuries later Josephus described a Roman camp as a sudden city, with a market place and workshops.",
                site: &[Distant(5)],
                deeds: &[Build(Market), Build(Forge), Repel(2)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "The sunken ship",
                why: "DRAFT",
                history: "Claudius asked what a harbour near Ostia would cost. “You don’t want to do this,” his architects told him. He did it anyway, sank the ship that had brought an obelisk from Egypt, and set a lighthouse on top.",
                site: &[Coastal, Distant(4)],
                deeds: &[Link(3), Gift(400), Grow(3)],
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
                name: "The colony at Colchester",
                why: "DRAFT",
                history: "At Camulodunum, now Colchester, Roman veterans threw Britons out of their homes and called them slaves. They had a grand temple but no walls. When Boudica’s revolt reached them, the last soldiers held out in the temple for two days.",
                site: &[Frontier(4)],
                deeds: &[
                    GreatDeed,
                    Fortify(1),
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
                name: "The crossing to Mona",
                why: "DRAFT",
                history: "Roman horsemen swam beside their mounts to Mona, now Anglesey in Wales. On the shore women in black waved torches and druids cursed, and the soldiers froze with fear. They won, and were cutting down sacred groves when news came of Boudica’s revolt.",
                site: &[Distant(6)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Road,
                ],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Water on arches",
                why: "DRAFT",
                history: "Claudius brought water into Rome on stone arches. Some forty years later Frontinus took charge of the supply and found it was being stolen. Landowners tapped the channels for their fields, and his own workmen sold public water to shops and attic rooms.",
                site: &[River, Provincial],
                deeds: &[Link(4), Improve(Farm, 5), Grow(6)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
            Mission {
                name: "The soldiers’ pension",
                why: "DRAFT",
                history: "In AD 6 Augustus set up a fund to pay off soldiers after twenty years. Eight years later, men on the Rhine took their general’s hand as if to kiss it. They pushed his fingers into their mouths to feel their toothless gums.",
                site: &[Distant(5)],
                deeds: &[Veterans { level: 2, units: 3 }, Grow(4), Treasury(900)],
                prize: Prize::Units {
                    unit: crate::types::UnitKind::Spearman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "A gate every mile",
                why: "DRAFT",
                history: "Hadrian’s plan gave his wall a small fort with a gate through it every mile. At Sewingshields the mile ended on top of a 30-metre crag. The builders put up the little fort there all the same, and seem to have left out the gate.",
                site: &[Distant(6)],
                deeds: &[
                    Fortify(3),
                    Link(3),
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
