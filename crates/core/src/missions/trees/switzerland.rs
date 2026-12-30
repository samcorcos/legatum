//! Research and sources: `docs/design/missions/switzerland.md`.
use super::prelude::*;
use crate::types::UnitKind::{Artillery, Howitzer, Phalangite, Pikeman, Rifleman};

pub(super) const TREE: Tree = Tree {
    title: "Three valleys the whole world trusts",
    ambition: "Can three valleys hold the passes, grow rich on the traffic and end up keeping the peace?",
    missions: [
        [
            Mission {
                name: "Send Rome under the yoke",
                why: "Beat an army that thinks it cannot lose, and make its survivors pay to go home.",
                history: "In 107 BC the Tigurini, a people of the Helvetii, beat a Roman army in southern Gaul and killed the consul Cassius. Caesar says the survivors were sent under a yoke. A summary of Livy says they gave hostages and half their goods.",
                site: &[Frontier(5)],
                deeds: &[
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                    Encamp { units: 2, turns: 3 },
                ],
                prize: Prize::Units {
                    unit: Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Keep the toll road",
                why: "Merchants pay you to cross the mountains. Throw out the army that wants the pass.",
                history: "Merchants crossing this pass paid heavy tolls, so in 57 BC Caesar sent a legion to open it. The local peoples attacked its camp at Octodurus, now Martigny. Caesar claims he killed over 10,000 of them, but the legion burned the village and left.",
                site: &[Provincial],
                deeds: &[
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                    Treasury(100),
                ],
                prize: Prize::Building { building: Walls },
            },
        ],
        [
            Mission {
                name: "Swear the oath",
                why: "Alone, each valley is small. Beat the duke’s army, then bind yourselves to your friends.",
                history: "Three valleys pledged mutual aid in 1291. In November 1315 the men of Schwyz and their allies beat an Austrian army at Morgarten, and in December the three renewed their pact. Historians still dispute where the battle took place.",
                site: &[Highland, Provincial],
                deeds: &[
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                    Friends(1),
                ],
                prize: Prize::Units {
                    unit: Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Take the duke’s treasure",
                why: "Your rival marches with everything they own. Come home with it.",
                history: "In 1476 Charles the Bold took Grandson and had its 412 defenders hanged or drowned. A Confederate army then routed his and captured a fabulously rich camp. Soldiers melted down or cut up much of the treasure as they argued over it.",
                site: &[Frontier(5)],
                deeds: &[
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                    Raid(3),
                ],
                prize: Prize::Gold { amount: 500 },
            },
        ],
        [
            Mission {
                name: "Hold the gate to Italy",
                why: "Whoever holds this town holds the road south. Take it, keep it, and wall your own side.",
                history: "Swiss forces took Bellinzona, whose castles close the valley on the road to Milan, in 1500. The king of France accepted this by treaty in 1503. The people of the town became subjects of Uri, Schwyz and Nidwalden.",
                site: &[Highland],
                deeds: &[
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Fortify(1),
                ],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Hire out the pikes",
                why: "Make your pikemen the soldiers every duke wants, then win his battle for him.",
                history: "The Swiss put Massimiliano Sforza in power in Milan, and he was to pay them 40,000 ducats a year. In 1513 they beat a French army for him at Novara. He was a puppet duke, and the war was fought in his people’s country.",
                site: &[Distant(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Gold { amount: 500 },
            },
        ],
        [
            Mission {
                name: "End the civil war",
                why: "Win quickly and spare the losers, so the country can live together again.",
                history: "In November 1847 General Dufour forced Fribourg to surrender, then Lucerne. Ninety-three people died, but he urged restraint and his soldiers did very little looting. The losing cantons stayed in the country, and some of their wishes shaped its new constitution.",
                site: &[Frontier(4)],
                deeds: &[
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Veterans { level: 1, units: 2 },
                ],
                prize: Prize::Units {
                    unit: Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Mint the franc",
                why: "Replace a muddle of local coins with one that your neighbours will accept too.",
                history: "The franc has been the only Swiss currency since 1850. Before that, even bishops and abbeys had held the right to mint coins, and foreign money circulated in many places. In 1865 Switzerland, France, Belgium and Italy agreed common rules for their coins.",
                site: &[Provincial],
                deeds: &[Build(Bank), Friends(2), Treasury(490)],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Tunnel the Alps",
                why: "Cut a railway through the mountains that have always stood in your way.",
                history: "In 1875 the miners under the Gotthard went on strike, and police killed several of them. The rest worked on through dynamite fumes, dust and disease. In February 1880 the crews from north and south broke through to each other inside the mountain.",
                site: &[Highland, Distant(5)],
                deeds: &[Wonder(None), Link(2)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Fight for a second home",
                why: "You have friends across the border. Go and fight beside them when they are invaded.",
                history: "Thousands of Swiss volunteers fought for France in the First World War, and about 2,900 of them died. The writer Blaise Cendrars, born in Switzerland, served in the Foreign Legion. In September 1915 he lost his right arm in an attack in Champagne.",
                site: &[Provincial],
                deeds: &[
                    Abroad { units: 2, turns: 4 },
                    Rout {
                        units: 2,
                        by: Some(Melee),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Man the mountain forts",
                why: "Make the Alps so costly to storm that no army thinks you are worth it.",
                history: "In May and June 1940 Swiss pilots and gunners fought aircraft, mostly German, that crossed the border. Under German pressure General Guisan then banned air combat. In July he ordered the army into the Alps, which left the people of the lowlands unprotected.",
                site: &[Highland, Distant(5)],
                deeds: &[
                    Fortify(2),
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Care for the wounded",
                why: "Send money into a war that is not yours, and see that the wounded are cared for.",
                history: "In 1864 a Geneva committee, now the Red Cross, persuaded governments that armies must care for wounded soldiers of either side. In the First World War its agency traced prisoners and wrote to their families. Its staff and volunteers filled in seven million cards.",
                site: &[Provincial, Small(12)],
                deeds: &[Subsidy(400), Work(Food, 6)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Hold the world’s gold",
                why: "Be so rich and so well defended that your rivals bank with you.",
                history: "In the Second World War the Swiss National Bank took in gold from both sides and kept accounts for other countries. It bought Germany’s gold until 1945. A Swiss inquiry found that much of it was looted, some from victims of the concentration camps.",
                site: &[Highland],
                deeds: &[GreatDeed, Garrison { units: 4, turns: 8 }],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Become the crossroads",
                why: "Run the deepest line under the Alps, and Europe’s traffic goes your way.",
                history: "The Gotthard Base Tunnel opened to traffic in 2016. Two separate tubes run for 57 kilometres under the Alps, cutting about 30 kilometres off the route between Uri and Ticino.",
                site: &[Provincial],
                deeds: &[Link(3), Work(Gold, 6)],
                prize: Prize::Gold { amount: 1200 },
            },
        ],
        [
            Mission {
                name: "Give the world the Web",
                why: "The whole world trusts you. Pay for its best science, then give the answers away.",
                history: "Tim Berners-Lee, a British scientist, invented the World Wide Web in 1989 at CERN, the physics laboratory near Geneva, so that researchers could share their work. In April 1993 CERN put the software in the public domain, free for anyone to use.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Gift(700), Work(Science, 6)],
                prize: Prize::Building {
                    building: AirDefence,
                },
            },
            Mission {
                name: "Stand between two armies",
                why: "Kings once hired your soldiers to fight. Now send them abroad to watch over a truce.",
                history: "An armistice stopped the fighting in Korea in 1953. Switzerland sent about 150 soldiers to help supervise it. Five Swiss officers are still there beside five Swedes, although North Korea has refused to recognise their commission since 1995.",
                site: &[Provincial],
                deeds: &[Abroad { units: 2, turns: 8 }, Friends(2)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
