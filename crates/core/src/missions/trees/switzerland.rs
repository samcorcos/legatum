//! Research and sources: `docs/design/missions/switzerland.md`.
use super::prelude::*;
use crate::types::UnitKind::{FieldCannon, Pikeman, Rifleman};

pub(super) const TREE: Tree = Tree {
    title: "Three valleys the whole world trusts",
    ambition: "Hold the passes, grow rich on the traffic, and end up keeping the peace.",
    branches: [
        Branch {
            name: "Over the Gotthard",
            missions: [
                Mission {
                    name: "Open the pass",
                    history: "A hospice on the Gotthard Pass appears in records from 1237. Monks ran it at first, but by 1433 the community of Airolo had taken charge.",
                    site: &[Small(5), Provincial],
                    deeds: &[Build(Granary), Work(Food, 10), Grow(2)],
                },
                Mission {
                    name: "Bridge the gorge",
                    history: "In March 1608 the exiled Irish earl Hugh O’Neill crossed the Alps. A horse carrying his money slipped into the Schöllenen Gorge by the Devil’s Bridge. The horse was saved. A search the next day did not find the money.",
                    site: &[Highland, Provincial],
                    deeds: &[
                        Road,
                        Grow(3),
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "Tunnel the Alps",
                    history: "Vincenzo Vela commemorated the men who died building the Gotthard railway tunnel. His relief shows workers carrying a dead colleague away, one holding a miner’s lamp over him.",
                    site: &[Distant(6)],
                    deeds: &[Link(3), Improve(Mine, 2), Grow(4)],
                },
                Mission {
                    name: "Become the crossroads",
                    history: "The Gotthard Base Tunnel opened to traffic in 2016. Two separate tubes run for 57 kilometres under the Alps, cutting about 30 kilometres off the route between Uri and Ticino.",
                    site: &[Highland, Distant(6)],
                    deeds: &[Link(4), Improve(Mine, 2), Grow(5)],
                },
            ],
        },
        Branch {
            name: "The common purse",
            missions: [
                Mission {
                    name: "Win foreign trade",
                    history: "A buyer in the old Swiss Confederacy might pay with a horseman or a head. The pictures on the cavallotto and the testone gave the coins their names.",
                    site: &[Provincial, Small(5)],
                    deeds: &[Build(Market), Gift(150), Friends(1)],
                },
                Mission {
                    name: "Mint the franc",
                    history: "Before Switzerland adopted a common currency in 1850, even bishops and abbeys had held the right to mint coins. Foreign money also circulated in many places.",
                    site: &[Provincial],
                    deeds: &[Build(Bank), Link(2), Treasury(700)],
                },
                Mission {
                    name: "Master the watch",
                    history: "After fires in the Jura, La Chaux-de-Fonds and Le Locle laid out parallel strips of houses and workshops. Watchmaking sustained both towns on land poorly suited to farming.",
                    site: &[Small(10), Provincial],
                    deeds: &[Build(Factory), Grow(3), Work(Gold, 10)],
                },
                Mission {
                    name: "Keep the world’s peace",
                    history: "In 1864 a committee in Geneva persuaded governments to agree that armies must care for wounded soldiers whichever side they fought on. The treaty also gave medical services a common emblem.",
                    site: &[Provincial, Small(12)],
                    deeds: &[Gift(650), Build(University), Work(Food, 12)],
                },
            ],
        },
        Branch {
            name: "Under the same oath",
            missions: [
                Mission {
                    name: "Swear the oath",
                    history: "In 1291 the communities of Uri, Schwyz and Nidwalden pledged mutual aid against violence. Their charter also forbade anyone to buy the office of judge.",
                    site: &[Provincial],
                    deeds: &[
                        Fortify(0),
                        Garrison {
                            units: 2,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "Hire out the pikes",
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
                },
                Mission {
                    name: "End the civil war",
                    history: "In 1847 General Guillaume Henri Dufour forced Fribourg to surrender before federal troops advanced on Lucerne. He urged restraint during the Swiss civil war. Soldiers did very little looting.",
                    site: &[Frontier(4)],
                    deeds: &[Conquer(1), Veterans { level: 1, units: 3 }, Fortify(1)],
                },
                Mission {
                    name: "Hold the world’s gold",
                    history: "Before the Swiss National Bank opened in 1907, politicians had to agree on a home for it. The compromise gave it two head offices, one in Bern and one in Zurich.",
                    site: &[Distant(5)],
                    deeds: &[
                        GreatDeed,
                        Road,
                        Garrison {
                            units: 4,
                            turns: 12,
                        },
                    ],
                },
            ],
        },
    ],
    goals: &[
        Goal {
            at: (1, 1),
            why: "Build a refuge on the pass, and the road south runs through your country.",
            needs: Needs::All(&[]),
            prize: Prize::Building {
                building: Roadworks,
            },
        },
        Goal {
            at: (1, 2),
            why: "Get your coins into your neighbours’ purses, and their Gold into yours.",
            needs: Needs::All(&[]),
            prize: Prize::Gold { amount: 300 },
        },
        Goal {
            at: (1, 3),
            why: "Bind the valleys together. Nobody takes one without fighting them all.",
            needs: Needs::All(&[]),
            prize: Prize::Units {
                unit: Pikeman,
                count: 2,
            },
        },
        Goal {
            at: (2, 1),
            why: "Carry your road over the gorge, and the mountain towns are part of your country.",
            needs: Needs::All(&[(1, 1)]),
            prize: Prize::Building { building: Mill },
        },
        Goal {
            at: (2, 2),
            why: "Replace a muddle of local coins with one the whole country trusts.",
            needs: Needs::Any(&[(1, 1), (1, 2)]),
            prize: Prize::Building {
                building: University,
            },
        },
        Goal {
            at: (2, 3),
            why: "Make your pikemen the soldiers every king wants, then send them abroad.",
            needs: Needs::All(&[(1, 3)]),
            prize: Prize::Units {
                unit: FieldCannon,
                count: 1,
            },
        },
        Goal {
            at: (3, 1),
            why: "Cut a railway through the mountains that have always stood in your way.",
            needs: Needs::All(&[(2, 1), (2, 2)]),
            prize: Prize::Building { building: Factory },
        },
        Goal {
            at: (3, 2),
            why: "Turn a poor mountain town into the workshop that keeps the world’s time.",
            needs: Needs::All(&[(2, 2)]),
            prize: Prize::Gold { amount: 800 },
        },
        Goal {
            at: (3, 3),
            why: "Win quickly and spare the losers, so the country can live together again.",
            needs: Needs::All(&[(2, 3)]),
            prize: Prize::Units {
                unit: Rifleman,
                count: 2,
            },
        },
        Goal {
            at: (4, 1),
            why: "Run the deepest line under the Alps, and Europe’s traffic goes your way.",
            needs: Needs::All(&[(3, 1)]),
            prize: Prize::Gold { amount: 650 },
        },
        Goal {
            at: (4, 3),
            why: "Be so rich and so well defended that your rivals bank with you.",
            needs: Needs::All(&[(3, 2), (3, 3)]),
            prize: Prize::Building {
                building: StockExchange,
            },
        },
        Goal {
            at: (4, 2),
            why: "You began as three valleys. Now armies stop fighting where you ask them to.",
            needs: Needs::Any(&[(4, 1), (4, 3)]),
            prize: Prize::Gold { amount: 1000 },
        },
    ],
};
