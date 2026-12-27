//! Research and sources: `docs/design/missions/sparta.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "The wall of men",
    ambition: "You have the best soldiers in Greece and never enough of them. What is worth losing one for?",
    missions: [
        [
            Mission {
                name: "Send the rebels abroad",
                why: "Angry young men are a danger at home. Overseas they are a colony.",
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
                    unit: UnitKind::Spearman,
                    count: 2,
                },
            },
            Mission {
                name: "Live without walls",
                why: "Let others hide behind stone. Show them that your soldiers are wall enough.",
                history: "Classical Sparta was a group of villages with no city wall. Plutarch quotes a letter saying men defend a city better than bricks. He could not tell whether the letter was real.",
                site: &[Provincial],
                deeds: &[
                    Garrison {
                        units: 4,
                        turns: 15,
                    },
                    Grow(2),
                ],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Raise boys as soldiers",
                why: "Take the boys young and feed them little. Nobody will want to fight the men.",
                history: "Spartan boys left home at seven to live in companies. Plutarch says that from twelve they had one coat a year, slept on rushes they broke off by hand, and stole to eat. Any who were caught were whipped, for stealing so badly.",
                site: &[Provincial],
                deeds: &[
                    Build(Agoge),
                    Road,
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Take the rich valley",
                why: "Better soil lies over the mountains. Take it, and make its people feed your army.",
                history: "Sparta conquered the Messenians and turned them into helots, bound to land they no longer owned. The Spartan poet Tyrtaeus said they carried half their crop to their masters, like donkeys worn out by heavy loads.",
                site: &[Frontier(5)],
                deeds: &[Conquer(1), Veterans { level: 2, units: 2 }],
                prize: Prize::Building { building: Mill },
            },
        ],
        [
            Mission {
                name: "Arm your serfs",
                why: "The people you hold in bondage outnumber you. Arm the boldest and send them far away.",
                history: "Sparta held a whole people, the helots, in bondage. Thucydides says about two thousand of the bravest were promised freedom, crowned, then secretly killed. Sparta sent 700 others far away to fight as soldiers under Brasidas.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Raid(3),
                ],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Find the silver for war",
                why: "Your enemy is richer than you. Find the silver to pay an army that can beat it.",
                history: "Sparta needed a fleet to beat Athens, and Persia paid for it. When Prince Cyrus asked Lysander what would please him most, he asked for one more obol, a small silver coin, a day for each sailor.",
                site: &[Distant(4)],
                deeds: &[
                    Treasury(500),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Build from the spoils",
                why: "Let the losers pay for the one building in Sparta that everybody talks about.",
                history: "Pausanias thought the Persian Portico the most striking sight in Sparta’s marketplace. It was built from spoils of the Persian wars, with marble figures of Persians on its pillars. Over time the Spartans altered it until it was large and splendid.",
                site: &[Provincial],
                deeds: &[Wonder(None), Veterans { level: 2, units: 2 }],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Hold the open city",
                why: "Smoke is rising across the river and you have no walls. Find enough men to hold.",
                history: "About 370 BC a Theban army marched into Sparta’s valley. Women who had never seen an enemy there watched the smoke of burning farms. The unwalled city held, after promising freedom to any helot who fought for it.",
                site: &[Small(7), Provincial],
                deeds: &[
                    Road,
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Garrison {
                        units: 4,
                        turns: 10,
                    },
                ],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Save a foreign army",
                why: "Your old soldiers know more than other people’s generals. Lend them out.",
                history: "In 255 BC Rome was beating Carthage. Xanthippus, a hired soldier trained at Sparta, said its generals were to blame, drilled the army and won. Polybius says he then sailed away before envy could ruin him.",
                site: &[Provincial],
                deeds: &[GreatDeed, Abroad { units: 2, turns: 8 }],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Move up to the castle",
                why: "The open valley is no longer safe. Build high, and people will climb to join you.",
                history: "In 1249 a Frankish lord built a castle at Mystras, on a steep hill near Sparta. Years of war followed, and the people of Sparta left their open city to settle under its walls.",
                site: &[Distant(4)],
                deeds: &[Fortify(2), Road, Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Beat them on the beach",
                why: "The men are away and troop ships are in the bay. Pick up whatever is sharp.",
                history: "In 1826 an Egyptian army tried to crush Mani, south of Sparta. While the men of Mani held a wall at Verga, it landed troops at Diros. Greek accounts say women left the harvest and attacked them with sickles.",
                site: &[Provincial, Coastal],
                deeds: &[Fortify(1), Repel(4)],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 1,
                },
            },
            Mission {
                name: "Rebuild Sparta",
                why: "Your people have a country again. Bring them down from the hill to a new city.",
                history: "After independence the new Greek state built Sparta again on its ancient site, with wide streets and squares. Most people left Mystras, ruined in the war, and came back down to the valley.",
                site: &[Provincial, Small(10)],
                deeds: &[
                    Link(2),
                    Grow(6),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Answer the call for help",
                why: "Sparta once came too late. Build the road and keep the friends to be there in time.",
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
                    unit: UnitKind::MechanisedInfantry,
                    count: 1,
                },
            },
            Mission {
                name: "Press the olives",
                why: "War made Sparta famous. The trees on its hills can make it rich.",
                history: "Modern Sparta lies in one of the main olive regions of Greece. Its old power company building is now a museum of olive oil. The oldest things on show are fossil olive leaves from Santorini, 50,000 to 60,000 years old.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(Supermarket), Road, Grow(5)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Help the freed city",
                why: "People you once held down built walls to keep you out. Now help their city stand.",
                history: "Thebes broke Sparta’s army, then built the walled city of Messene in 369 BC for Messenians who had been helots. It ended Spartan rule over them. Since 1986 archaeologists have uncovered its theatre, stadium and mighty walls.",
                site: &[Conquered],
                deeds: &[Fortify(2), Repel(3), Grow(4)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Build a lasting city",
                why: "Raise a city so grand that nobody in times to come can doubt what Sparta was.",
                history: "Thucydides warned that if Sparta were ever deserted, its temples and scattered villages would make people doubt that it had been so strong. The ruins of Athens, he thought, would make that city look twice as powerful as it was.",
                site: &[Provincial],
                deeds: &[Build(StockExchange), Fortify(3), Grow(6)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
