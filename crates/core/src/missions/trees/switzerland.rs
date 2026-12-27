//! Research and sources: `docs/design/missions/switzerland.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The price of passage",
    ambition: "Can you keep the passes open to travellers and still afford the soldiers to close them?",
    branches: [
        Branch {
            name: "Over the Gotthard",
            missions: [
                Mission {
                    name: "Shelter on the pass",
                    history: "A hospice on the Gotthard Pass appears in records from 1237. Monks ran it at first, but by 1433 the community of Airolo had taken charge.",
                    site: &[Small(5), Provincial],
                    deeds: &[Build(Granary), Work(Food, 10), Grow(2)],
                },
                Mission {
                    name: "The lost purse",
                    history: "In March 1608 the exiled Irish earl Hugh O’Neill crossed the Alps. A horse carrying his money slipped into the Schöllenen Gorge by the Devil’s Bridge. The horse was saved. A search the next day did not find the money.",
                    site: &[Highland, Provincial],
                    deeds: &[
                        Road,
                        Gift(300),
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                    ],
                },
                Mission {
                    name: "Victims of labour",
                    history: "Vincenzo Vela commemorated the men who died building the Gotthard railway tunnel. His relief shows workers carrying a dead colleague away, one holding a miner’s lamp over him.",
                    site: &[Distant(6)],
                    deeds: &[Link(3), Improve(Mine, 3), Grow(4)],
                },
                Mission {
                    name: "Beneath the Alps",
                    history: "The Gotthard Base Tunnel opened to traffic in 2016. Two separate tubes run for 57 kilometres under the Alps, cutting about 30 kilometres off the route between Uri and Ticino.",
                    site: &[Highland, Distant(6)],
                    deeds: &[Link(4), Improve(Mine, 4), Grow(5)],
                },
            ],
        },
        Branch {
            name: "The common purse",
            missions: [
                Mission {
                    name: "A horse in the purse",
                    history: "A buyer in the old Swiss Confederacy might pay with a horseman or a head. The pictures on the cavallotto and the testone gave the coins their names.",
                    site: &[Provincial, Small(5)],
                    deeds: &[Build(Market), Gift(150), Friends(1)],
                },
                Mission {
                    name: "One franc",
                    history: "Before Switzerland adopted a common currency in 1850, even bishops and abbeys had held the right to mint coins. Foreign money also circulated in many places.",
                    site: &[Provincial],
                    deeds: &[Build(Bank), Link(2), Treasury(700)],
                },
                Mission {
                    name: "Watchmakers’ streets",
                    history: "After fires in the Jura, La Chaux-de-Fonds and Le Locle laid out parallel strips of houses and workshops. Watchmaking sustained both towns on land poorly suited to farming.",
                    site: &[Small(10), Provincial],
                    deeds: &[Build(Factory), Grow(3), Work(Gold, 10)],
                },
                Mission {
                    name: "Two head offices",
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
        Branch {
            name: "Under the same oath",
            missions: [
                Mission {
                    name: "The valley charter",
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
                    name: "Foreign service",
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
                    name: "Dufour’s campaign",
                    history: "In 1847 General Guillaume Henri Dufour forced Fribourg to surrender before federal troops advanced on Lucerne. He urged restraint during the Swiss civil war. Soldiers did very little looting.",
                    site: &[Frontier(4)],
                    deeds: &[Conquer(1), Veterans { level: 1, units: 3 }, Fortify(1)],
                },
                Mission {
                    name: "The Geneva Convention",
                    history: "In 1864 a committee in Geneva persuaded governments to agree that armies must care for wounded soldiers whichever side they fought on. The treaty also gave medical services a common emblem.",
                    site: &[Provincial, Small(12)],
                    deeds: &[Gift(650), Build(University), Work(Food, 12)],
                },
            ],
        },
    ],
};
