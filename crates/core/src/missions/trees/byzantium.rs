//! Research and sources: `docs/design/missions/byzantium.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "The queen of cities",
    ambition: "Everything hangs on one city. How far beyond its walls will you dare to reach?",
    missions: [
        [
            Mission {
                name: "Win back Carthage",
                why: "Carthage was yours a century ago. Send the fleet and bring it back into the empire.",
                history: "The Vandals had taken Carthage from the Roman empire. In 533 Belisarius won it back for Justinian and ate the lunch cooked for their king. Procopius, who was there, says the soldiers paid for their own food.",
                site: &[Capital],
                deeds: &[Take {
                    aim: Aim::Lost,
                    cities: 1,
                    terms: Terms::Keep,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Cataphract,
                    count: 2,
                },
            },
            Mission {
                name: "Set foe against foe",
                why: "Two peoples threaten your border. Pay one of them, and let the other look behind it.",
                history: "When the Kutrigurs raided the empire around 551, Justinian sent money to their neighbours, the Utigurs, to attack them at home. The Utigurs won and enslaved the women and children. Procopius says many Roman captives escaped during the fighting.",
                site: &[Frontier(5)],
                deeds: &[Subsidy(100), Fortify(0)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Break the great siege",
                why: "An army and a fleet are coming for the city. Finish its walls and let your archers work.",
                history: "The emperor Anastasius II had repaired the walls of Constantinople before an Arab army and fleet arrived in 717. The defenders destroyed ships with Greek fire, a burning liquid. Bulgar allies helped them on land, and the siege ended in 718.",
                site: &[Capital],
                deeds: &[
                    GreatDeed,
                    Rout {
                        units: 3,
                        by: Some(Ranged),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Drive out your hireling",
                why: "You paid him to fight your neighbour, and he stayed. Take the river city and end it.",
                history: "Nikephoros II sent gold to Sviatoslav of Kyiv so that he would attack Bulgaria. Sviatoslav came, and stayed. In 971 the next emperor, John Tzimiskes, besieged him at Dorystolon on the Danube, made him leave and left a garrison there.",
                site: &[Provincial],
                deeds: &[
                    Subsidy(150),
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Hold(4),
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Knight,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Climb in by night",
                why: "Your best city is in other hands and its guards are away. Send men who can climb.",
                history: "Crusaders took Constantinople in 1204. In July 1261 a small Byzantine force found most of its defenders away. Men climbed the walls by night, killed drowsy guards, broke down a blocked gate and won back the city.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
            Mission {
                name: "Buy back the hill town",
                why: "You sold the town and its people hate you for it. Pay what it costs and wall it well.",
                history: "In 1400 Theodore, the Byzantine ruler of Mistra, sold it and Corinth to the Knights of St John, hoping they could stop the Turks. The people of Mistra rose with sticks and stones. He repaid the Knights and regained Corinth in 1404.",
                site: &[Provincial],
                deeds: &[Buy(1), Fortify(1)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Hold the Danube fort",
                why: "The enemy must pass this river town first. Hold it, and they never reach the capital.",
                history: "In 1854 the Ottomans, rulers of Constantinople since 1453, held Silistra against a Russian siege. It is the same Danube town as Dorystolon. The Russians left as Austria threatened to act and British and French troops gathered nearby.",
                site: &[River, Frontier(6)],
                deeds: &[
                    Fortify(2),
                    Rout {
                        units: 4,
                        by: Some(Ranged),
                        place: Place::Home,
                    },
                    Garrison { units: 4, turns: 6 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
            Mission {
                name: "Speak for the sultan",
                why: "The sultan needs people who know every language. Make yourselves hard to replace.",
                history: "After the empire fell, some Greek families of Constantinople rose through trade and learning. From the 1660s they supplied the Ottoman court’s chief interpreters. In the next century many were sent to rule Wallachia and Moldavia, north of the Danube.",
                site: &[Frontier(5)],
                deeds: &[Friends(2), Gift(250)],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Take Edirne back",
                why: "It was yours until the spring. Its new owner is busy elsewhere, so send the cavalry.",
                history: "Bulgaria took Edirne from the Ottomans in March 1913. That July, while Bulgaria fought its neighbours, the Ottoman army returned and found the city evacuated. An international inquiry reported that cavalry sent ahead of the army massacred Bulgarian villagers in Thrace.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Hold(5),
                    },
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::TrenchInfantry,
                    count: 1,
                },
            },
            Mission {
                name: "Shut the straits",
                why: "Whoever passes the straits reaches the capital. Meet them on the beaches with old hands.",
                history: "In 1915 Ottoman troops stopped the Allies at Gallipoli, on the way to Constantinople, with huge losses on both sides. That same spring the Ottoman government began the genocide of the Armenians, in which at least 664,000 people died.",
                site: &[Coastal],
                deeds: &[
                    Rout {
                        units: 5,
                        by: None,
                        place: Place::Home,
                    },
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Throw them off the pass",
                why: "They have come over the mountains into your land. Throw them back and follow them down.",
                history: "Modern Greece was once part of the Byzantine empire. When Italy invaded it in October 1940, Greek troops surrounded an Italian mountain division in the Pindus. In November they crossed into Albania and took the town of Korçë.",
                site: &[Highland],
                deeds: &[
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Tank,
                    count: 1,
                },
            },
            Mission {
                name: "Feed the starving port",
                why: "A city across the water is starving in someone else’s war. Send help, and send a ship.",
                history: "In 1941 people were starving in Greece under Axis occupation. Turkey, which stayed out of the war, sent the steamer Kurtuluş to Piraeus, the port of Athens, with grain, beans and medicine. It sank on a later voyage, and another ship took over.",
                site: &[Coastal],
                deeds: &[Subsidy(350), Voyage(10)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Read the erased words",
                why: "The oldest pages were scraped clean. Save for a camera, and send someone to read them.",
                history: "Justinian founded Saint Catherine’s Monastery in Sinai. Its monks kept parchments that had been scraped clean and written over. Visiting researchers with special cameras have read the erased words, some in Caucasian Albanian, a language that had vanished.",
                site: &[Provincial],
                deeds: &[Voyage(11), Treasury(600)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
            Mission {
                name: "Restore Hagia Sophia",
                why: "Its dome once fell and its mosaics were hidden. Keep the peace and make it a wonder again.",
                history: "The dome of Hagia Sophia, Justinian’s church, fell in 558 and was rebuilt steeper. The Ottomans made the church a mosque, and its mosaics were covered. From 1931 an American team uncovered them, and it was a museum until becoming a mosque again in 2020.",
                site: &[Capital],
                deeds: &[Wonder(None), Peace(8)],
                prize: Prize::Gold { amount: 1200 },
            },
        ],
        [
            Mission {
                name: "Find the lost harbour",
                why: "The new railway runs through an old port. Dig slowly, and win back a whole fleet.",
                history: "In 2004 Istanbul began digging a railway station and found the lost harbour of the emperor Theodosius. In the mud lay 37 Byzantine ships, rowed warships among them. The station had to wait for the archaeologists.",
                site: &[Capital],
                deeds: &[Link(2), Work(Science, 8), Treasury(700)],
                prize: Prize::Building {
                    building: AirDefence,
                },
            },
            Mission {
                name: "Bring the saints home",
                why: "What was taken from your city may come back. Ask as a friend, and guard it when it does.",
                history: "In 2004 the patriarch of Constantinople flew to Rome, and the pope gave him relics of two saints. The Orthodox Church says crusaders took them in 1204. The Vatican says one saint’s bones reached Rome centuries earlier, with Byzantine monks.",
                site: &[Capital],
                deeds: &[Friends(2), Voyage(14), Garrison { units: 2, turns: 5 }],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
