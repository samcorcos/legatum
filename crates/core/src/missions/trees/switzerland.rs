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
                    history: "Travellers crossing the Gotthard could find shelter at a hospice run by the Humiliati. The chapel on the pass was consecrated in 1230.",
                    site: &[Highland, Small(5)],
                    deeds: &[Build(Granary), Work(Food, 12)],
                },
                Mission {
                    name: "The stone arch",
                    history: "In 1595 builders spanned the Schöllenen Gorge with a stone arch. For another two centuries goods still went over the Gotthard on muleback.",
                    site: &[Highland, Provincial],
                    deeds: &[Road, Build(Market), Treasury(350)],
                },
                Mission {
                    name: "Victims of labour",
                    history: "Vincenzo Vela commemorated the men who died building the Gotthard railway tunnel. His relief shows workers carrying a dead colleague away, one holding a miner’s lamp over him.",
                    site: &[Highland, Provincial],
                    deeds: &[Build(Factory), Work(Science, 10), Grow(3)],
                },
                Mission {
                    name: "Beneath the Alps",
                    history: "The Gotthard Base Tunnel opened to traffic in 2016. Two separate tubes run for 57 kilometres under the Alps, cutting about 30 kilometres off the route between Uri and Ticino.",
                    site: &[Highland, Distant(6)],
                    deeds: &[Link(4), Friends(1), Build(StockExchange)],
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
                    deeds: &[Build(Market), Gift(100)],
                },
                Mission {
                    name: "One franc",
                    history: "Before Switzerland adopted a common currency in 1850, even bishops and abbeys had held the right to mint coins. Foreign money also circulated in many places.",
                    site: &[Capital],
                    deeds: &[Build(Bank), Link(2), Treasury(700)],
                },
                Mission {
                    name: "Watchmakers’ streets",
                    history: "After fires in the Jura, La Chaux-de-Fonds and Le Locle laid out parallel strips of houses and workshops. Watchmaking sustained both towns on land poorly suited to farming.",
                    site: &[Small(6), Provincial],
                    deeds: &[Build(Factory), Reach(10), Work(Gold, 10)],
                },
                Mission {
                    name: "Two head offices",
                    history: "Before the Swiss National Bank opened in 1907, politicians had to agree on a home for it. The compromise gave it two head offices, one in Bern and one in Zurich.",
                    site: &[Provincial],
                    deeds: &[GreatDeed, Build(StockExchange), Road],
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
                    name: "Armed neutrality",
                    history: "In 1815 the European powers recognised Swiss neutrality. The settlement that followed Napoleon’s defeat also fixed the borders of Switzerland.",
                    site: &[Frontier(4)],
                    deeds: &[
                        Fortify(2),
                        Garrison {
                            units: 4,
                            turns: 14,
                        },
                        Peace(18),
                    ],
                },
                Mission {
                    name: "The Geneva Convention",
                    history: "In 1864 a committee in Geneva persuaded governments to agree that armies must care for wounded soldiers whichever side they fought on. The treaty also gave medical services a common emblem.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Gift(750),
                        Abroad {
                            units: 4,
                            turns: 15,
                        },
                        Peace(20),
                    ],
                },
            ],
        },
    ],
};
