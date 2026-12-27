//! Research and sources: `docs/design/missions/mongols.md`.
use super::prelude::*;

pub(super) const TREE: Tree = Tree {
    title: "The roads of the khan",
    ambition: "Who will guard the roads when your riders have gone on ahead?",
    branches: [
        Branch {
            name: "The imperial post",
            missions: [
                Mission {
                    name: "A change of horses",
                    history: "Mongol post stations stood roughly twenty miles apart along major trade routes. Messengers could find food, fresh horses and a place to sleep. Merchants could use the stations too.",
                    site: &[Distant(5)],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 2,
                        },
                        Work(Food, 10),
                    ],
                },
                Mission {
                    name: "A share in the caravan",
                    history: "In a merchant partnership called an ortogh, several investors could back a single caravan. If it disappeared on the road, the partners shared the loss. Members could also borrow on favourable terms.",
                    site: &[Distant(8)],
                    deeds: &[Build(Market), Gift(180), Treasury(350)],
                },
                Mission {
                    name: "The silver pass",
                    history: "On a surviving Mongol travel pass the metalworker cut the letters right through an iron disc and filled them with silver. Turn the pass over and the khan’s command appears backwards.",
                    site: &[Distant(6)],
                    deeds: &[GreatDeed, Road, Abroad { units: 2, turns: 9 }],
                },
                Mission {
                    name: "Paper in Tabriz",
                    history: "In September 1294 Gaykhatu Khan put paper money printed in Tabriz into circulation on the Chinese model. People refused it. By November he had withdrawn the decree.",
                    site: &[Distant(8)],
                    deeds: &[Build(Bank), Link(3), Treasury(1200)],
                },
            ],
        },
        Branch {
            name: "At the khan’s court",
            missions: [
                Mission {
                    name: "The four gates",
                    history: "William of Rubruck described a different market at each gate of Karakorum. Grain came to the east gate, sheep and goats to the west, oxen and carts to the south and horses to the north.",
                    site: &[Capital],
                    deeds: &[Treasury(150), Grow(2), Work(Food, 9)],
                },
                Mission {
                    name: "The silver tree",
                    history: "William of Rubruck saw a silver tree at the entrance to the khan’s palace in Karakorum. A craftsman from Paris had fitted pipes through four silver lions at its roots to pour mares’ milk.",
                    site: &[Provincial],
                    deeds: &[Build(Forge), Work(Science, 10), Treasury(400)],
                },
                Mission {
                    name: "Three umpires",
                    history: "William of Rubruck says Möngke Khan sent three secretaries to referee a religious debate. An official announced that anyone who disrupted the proceedings with insults or shouting risked losing his head.",
                    site: &[Provincial, Small(6)],
                    deeds: &[Build(University), Peace(18)],
                },
                Mission {
                    name: "The summer capital",
                    history: "Kublai Khan drew on craftsmen from abroad to build two seats of power. One was his summer capital at Shangdu, the other the city of Daidu on the site of modern Beijing.",
                    site: &[Provincial, Small(6)],
                    deeds: &[Build(Factory), Grow(5), Link(3)],
                },
            ],
        },
        Branch {
            name: "After the siege",
            missions: [
                Mission {
                    name: "Spare mounts",
                    history: "A cavalryman in Chinggis Khan’s army usually had three or four horses. On long journeys the rider changed mounts so that each animal had time to rest.",
                    site: &[Provincial],
                    deeds: &[
                        Muster {
                            class: Mounted,
                            units: 3,
                        },
                        Garrison {
                            units: 3,
                            turns: 10,
                        },
                    ],
                },
                Mission {
                    name: "The captive craftsmen",
                    history: "Mongol forces massacred inhabitants of Bukhara and Samarkand during their conquest of Central Asia. In conquered towns they often singled out craftsmen for forced removal to the capital.",
                    site: &[Capital],
                    deeds: &[Conquer(1), Link(2), Grow(3)],
                },
                Mission {
                    name: "The siege of Baghdad",
                    history: "At the end of 1257 Hülegü ordered his generals to converge on Baghdad. After the city fell in February 1258 his troops spent a week looting and massacring its inhabitants. They executed the caliph.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Muster {
                            class: Ranged,
                            units: 3,
                        },
                        Conquer(1),
                        Raid(3),
                    ],
                },
                Mission {
                    name: "Stars over Maragha",
                    history: "In 1259 Hülegü financed an observatory on a hill outside his summer capital at Maragha. Nasir al-Din Tusi directed it and an instrument maker from Damascus supplied its equipment.",
                    site: &[Conquered],
                    deeds: &[Build(ResearchLab), Road, Peace(20)],
                },
            ],
        },
    ],
};
