//! Research and sources: `docs/design/missions/switzerland.md`.
use super::prelude::*;
use crate::types::UnitKind::{Artillery, HunterKiller, Pikeman, Rifleman};

pub(super) const TREE: Tree = Tree {
    title: "Three valleys the whole world trusts",
    ambition: "Can three valleys hold the passes, grow rich on the traffic and end up keeping the peace?",
    missions: [
        [
            Mission {
                name: "Open the pass",
                why: "Build a refuge on the pass, and the road south runs through your country.",
                history: "A hospice, a shelter for travellers, on the Gotthard Pass appears in records from 1237. Monks ran it at first, but by 1433 the community of Airolo had taken charge.",
                site: &[Small(5), Provincial],
                deeds: &[Build(Granary), Work(Food, 10), Grow(2)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
            Mission {
                name: "Win foreign trade",
                why: "Get your coins into your neighbours’ purses, and their Gold into yours.",
                history: "Some old Swiss coins were named after their pictures. The cavallotto showed a horse and rider, and the testone showed a head.",
                site: &[Provincial, Small(5)],
                deeds: &[Build(Market), Gift(150), Friends(1)],
                prize: Prize::Gold { amount: 300 },
            },
        ],
        [
            Mission {
                name: "Swear the oath",
                why: "Bind the valleys together. Nobody takes one without fighting them all.",
                history: "In 1291 the communities of Uri, Schwyz and Nidwalden pledged mutual aid against violence. Their charter also forbade anyone to buy the office of judge.",
                site: &[Provincial],
                deeds: &[
                    Fortify(0),
                    Garrison {
                        units: 2,
                        turns: 12,
                    },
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
                    Raid(3),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Gold { amount: 500 },
            },
        ],
        [
            Mission {
                name: "Bridge the gorge",
                why: "Carry your road over the gorge, and the mountain towns are part of your country.",
                history: "The road over the Gotthard crossed the Schöllenen Gorge by the Devil’s Bridge. In March 1608 a horse carrying the exiled Irish earl Hugh O’Neill’s money slipped in there. The horse was saved, but a search the next day did not find the money.",
                site: &[Distant(4)],
                deeds: &[
                    Road,
                    Grow(3),
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                ],
                prize: Prize::Building { building: Mill },
            },
            Mission {
                name: "Hire out the pikes",
                why: "Make your pikemen the soldiers every king wants, then send them abroad.",
                history: "Swiss military contractors supplied soldiers for campaigns of fixed duration. French kings were early customers, and a company known as the Hundred Swiss guarded the king himself.",
                site: &[Distant(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                    Abroad {
                        units: 3,
                        turns: 10,
                    },
                ],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Mint the franc",
                why: "Replace a muddle of local coins with one the whole country trusts.",
                history: "Before Switzerland adopted a common currency in 1850, even bishops and abbeys had held the right to mint coins. Foreign money also circulated in many places.",
                site: &[Provincial],
                deeds: &[Build(Bank), Link(2), Treasury(700)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "End the civil war",
                why: "Win quickly and spare the losers, so the country can live together again.",
                history: "In 1847 General Guillaume Henri Dufour forced Fribourg to surrender before federal troops advanced on Lucerne. He urged restraint during the Swiss civil war. Soldiers did very little looting.",
                site: &[Frontier(4)],
                deeds: &[Conquer(1), Veterans { level: 1, units: 3 }, Fortify(1)],
                prize: Prize::Units {
                    unit: Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Tunnel the Alps",
                why: "Cut a railway through the mountains that have always stood in your way.",
                history: "In 1875 the miners under the Gotthard went on strike, and police killed several of them. The rest worked on through dynamite fumes, dust and disease. In February 1880 the crews from north and south broke through to each other inside the mountain.",
                site: &[Highland, Distant(5)],
                deeds: &[Wonder(None), Improve(Mine, 1)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Master the watch",
                why: "Turn a poor mountain town into the workshop that keeps the world’s time.",
                history: "After fires in the Jura, La Chaux-de-Fonds and Le Locle laid out parallel strips of houses and workshops. Watchmaking sustained both towns on land poorly suited to farming.",
                site: &[Small(10), Provincial],
                deeds: &[Build(Factory), Grow(3), Work(Gold, 10)],
                prize: Prize::Gold { amount: 800 },
            },
        ],
        [
            Mission {
                name: "Man the mountain forts",
                why: "Make the Alps so costly to storm that no army thinks you are worth it.",
                history: "In July 1940, with the Axis powers all around, General Henri Guisan gathered his commanders on the Rütli meadow. The army, he told them, would make its stand in the Alps. That left the people of the lowlands unprotected.",
                site: &[Distant(5)],
                deeds: &[
                    Fortify(2),
                    Link(2),
                    Muster {
                        class: Ranged,
                        units: 1,
                    },
                ],
                prize: Prize::Units {
                    unit: Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Care for the wounded",
                why: "Ask every army to care for the wounded, whichever side they fought on.",
                history: "In 1864 a committee in Geneva, now the Red Cross, persuaded governments to agree that armies must care for wounded soldiers whichever side they fought on. The treaty also gave medical services a common emblem.",
                site: &[Provincial, Small(12)],
                deeds: &[Gift(650), Build(University), Work(Food, 12)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Hold the world’s gold",
                why: "Be so rich and so well defended that your rivals bank with you.",
                history: "In the Second World War the Swiss National Bank took in gold from both sides and kept accounts for other countries. It bought Germany’s gold until 1945. A Swiss inquiry found that much of it was looted, some from victims of the concentration camps.",
                site: &[Distant(5)],
                deeds: &[
                    GreatDeed,
                    Road,
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Dam the high valley",
                why: "Wall in a valley of snowmelt, and light the cities far below it.",
                history: "Some 3,000 workers from the Valais, Italy and beyond built the Grande Dixence dam, 285 metres high. They worked seven days a week and shared beds in huts. One of them, Jean-Luc Godard, spent his wages on a film about it.",
                site: &[Distant(5)],
                deeds: &[Build(Factory), Link(2), Grow(4)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Become the crossroads",
                why: "Run the deepest line under the Alps, and Europe’s traffic goes your way.",
                history: "The Gotthard Base Tunnel opened to traffic in 2016. Two separate tubes run for 57 kilometres under the Alps, cutting about 30 kilometres off the route between Uri and Ticino.",
                site: &[Highland, Distant(6)],
                deeds: &[Link(4), Improve(Mine, 2), Grow(5)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Give the world the Web",
                why: "The whole world trusts you. Pay for its best science, then give the answers away.",
                history: "Tim Berners-Lee, a British scientist, invented the World Wide Web in 1989 at CERN, the physics laboratory near Geneva, so that researchers could share their work. In April 1993 CERN put the software in the public domain, free for anyone to use.",
                site: &[Provincial],
                deeds: &[Build(ResearchLab), Work(Science, 12), Treasury(1200)],
                prize: Prize::Units {
                    unit: HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
