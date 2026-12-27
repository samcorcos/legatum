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
                    site: &[Distant(6)],
                    deeds: &[Build(Market), Link(2), Treasury(350)],
                },
                Mission {
                    name: "The silver pass",
                    history: "On a surviving Mongol travel pass the silver letters run right through the iron, so on the back the khan’s command reads backwards. Whoever carried such a pass could claim horses, beds and supplies at his relay stations.",
                    site: &[Distant(6)],
                    deeds: &[
                        GreatDeed,
                        Garrison {
                            units: 4,
                            turns: 12,
                        },
                    ],
                },
                Mission {
                    name: "Insuring the herd",
                    history: "Mongolia tried a form of livestock insurance in which a herder’s payout depended on how many animals died across the district. Even a family that lost its own herd could miss the threshold.",
                    site: &[Small(12), Provincial],
                    deeds: &[Build(Bank), Treasury(1000), Grow(4)],
                },
            ],
        },
        Branch {
            name: "Court and countryside",
            missions: [
                Mission {
                    name: "The four gates",
                    history: "The friar William of Rubruck visited Karakorum, the khan’s capital, and found a different market at each gate: grain at the east, sheep and goats at the west, oxen and carts at the south, horses at the north.",
                    site: &[Capital],
                    deeds: &[Friends(1), Gift(120), Grow(2)],
                },
                Mission {
                    name: "The silver tree",
                    history: "William of Rubruck saw a silver tree at the entrance to the khan’s palace in Karakorum. A craftsman from Paris had fitted pipes through four silver lions at its roots to pour mares’ milk.",
                    site: &[Provincial],
                    deeds: &[Build(Forge), Work(Science, 10), Grow(3)],
                },
                Mission {
                    name: "The ring of stupas",
                    history: "In 1586 Avtai Sain Khan founded the Buddhist monastery of Erdene Zuu near the ruins of Karakorum. A stone wall links 108 stupas around the monastery.",
                    site: &[Provincial, Small(10)],
                    deeds: &[Build(University), Link(2), Peace(15)],
                },
                Mission {
                    name: "Sunlight for the ger",
                    history: "Mongolia’s solar programme brought electricity to more than half a million nomadic herders. A family could pack up its panel, move on, and still light its ger, the round felt tent, or charge a phone.",
                    site: &[Distant(6), Small(12)],
                    deeds: &[Build(ResearchLab), Build(Factory), Grow(5)],
                },
            ],
        },
        Branch {
            name: "Armies on the move",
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
                        Camps(1),
                    ],
                },
                Mission {
                    name: "The captive craftsmen",
                    history: "Mongol forces massacred inhabitants of Bukhara and Samarkand during their conquest of Central Asia. In conquered towns they often singled out craftsmen for forced removal to the capital.",
                    site: &[Capital],
                    deeds: &[Conquer(1), Work(Science, 12)],
                },
                Mission {
                    name: "The road to Urga",
                    history: "In June 1921 Mongolian revolutionaries and the Red Army beat back an attack by the warlord Baron Ungern at Kyakhta. In July they entered Urga, now Ulaanbaatar, without a fight.",
                    site: &[Frontier(5)],
                    deeds: &[
                        Repel(3),
                        Raid(3),
                        Muster {
                            class: Melee,
                            units: 3,
                        },
                    ],
                },
                Mission {
                    name: "Volunteers abroad",
                    history: "During the Second World War Mongolia helped finance Soviet military units. Several hundred Mongolians volunteered to serve in the Red Army.",
                    site: &[Distant(5)],
                    deeds: &[
                        Gift(650),
                        Abroad {
                            units: 4,
                            turns: 12,
                        },
                        Veterans { level: 2, units: 2 },
                    ],
                },
            ],
        },
    ],
    goals: &[],
};
