//! Research and sources: `docs/design/missions/mongols.md`.
use super::prelude::*;
use crate::types::UnitKind::{AutonomousArmour, Cataphract, Cavalry, EarlyTank};

pub(super) const TREE: Tree = Tree {
    title: "The roads of the khan",
    ambition: "Who will guard the roads when your riders have gone on ahead?",
    missions: [
        [
            Mission {
                name: "Keep spare horses",
                why: "A rider with one horse stops when it tires. Yours need not stop.",
                history: "A cavalryman in Chinggis Khan’s army usually had three or four horses. On long journeys the rider changed mounts so that each animal had time to rest.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 3,
                    },
                    Grow(2),
                ],
                prize: Prize::Gold { amount: 250 },
            },
            Mission {
                name: "Draw in the traders",
                why: "Your riders need grain and iron. Make traders want to come to you.",
                history: "The friar William of Rubruck visited Karakorum, the khan’s capital, and found a different market at each gate: grain at the east, sheep and goats at the west, oxen and carts at the south, horses at the north.",
                site: &[Capital],
                deeds: &[Friends(1), Gift(120), Grow(2)],
                prize: Prize::Units {
                    unit: Cataphract,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Build the horse post",
                why: "Your orders travel no faster than a horse. So change the horse every 30 kilometres.",
                history: "Mongol post stations stood roughly 30 kilometres apart along major trade routes. Messengers could find food, fresh horses and a place to sleep. Merchants could use the stations too.",
                site: &[Distant(5)],
                deeds: &[
                    Build(Roadworks),
                    Road,
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                ],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Seize the craftsmen",
                why: "Your riders can take a city but not build one. Bring back the people who can.",
                history: "Mongol forces massacred inhabitants of Bukhara and Samarkand during their conquest of Central Asia. In conquered towns they often singled out craftsmen for forced removal to the capital.",
                site: &[Capital],
                deeds: &[Conquer(1), Work(Science, 10)],
                prize: Prize::Building { building: Forge },
            },
        ],
        [
            Mission {
                name: "Carry rice to the north",
                why: "Your new capital is hungry and the rice grows far to the south. Dig.",
                history: "Kublai Khan, a grandson of Chinggis, ruled China from what is now Beijing and needed southern rice to feed it. By about 1293 his engineers had brought the Grand Canal to the city. Much of the digging was forced labour.",
                site: &[Provincial],
                deeds: &[Wonder(Some(GrandCanal)), Road],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Back a caravan",
                why: "Share the risk with other merchants, and one lost caravan ruins nobody.",
                history: "In a merchant partnership called an ortogh, several investors could back a single caravan. If it disappeared on the road, the partners shared the loss. Members could also borrow on favourable terms.",
                site: &[Distant(5)],
                deeds: &[Build(Bank), Link(2), Treasury(500)],
                prize: Prize::Building {
                    building: University,
                },
            },
        ],
        [
            Mission {
                name: "Raise a ring of stupas",
                why: "The old capital lies in ruins. Give people a new reason to come.",
                history: "In 1586 Avtai Sain Khan founded the Buddhist monastery of Erdene Zuu near the ruins of Karakorum. A stone wall links 108 stupas, or Buddhist shrines, around the monastery.",
                site: &[Provincial, Small(8)],
                deeds: &[Build(University), Link(2), Grow(3)],
                prize: Prize::Gold { amount: 700 },
            },
            Mission {
                name: "Carry the khan’s pass",
                why: "Show this piece of iron and every stable must give you a horse. Guard the road it opens.",
                history: "On a surviving Mongol travel pass the silver letters run right through the iron, so on the back the khan’s command reads backwards. Whoever carried such a pass could claim horses, beds and supplies at his relay stations.",
                site: &[Distant(6)],
                deeds: &[
                    GreatDeed,
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                ],
                prize: Prize::Units {
                    unit: Cavalry,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Mint your own money",
                why: "Your markets run on foreign silver, tea and sheep. Give the country its own money.",
                history: "Mongolians once paid with foreign coins, silver blocks, tea, furs and livestock. After the revolution a national bank opened in 1924, with 18 Russian specialists and four Mongolians. The tögrög followed in 1925, and foreign money was gone by 1929.",
                site: &[Distant(5)],
                deeds: &[Build(Bank), Treasury(900), Grow(3)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Drive out the warlord",
                why: "A warlord’s men hold your capital. Beat him at the border, then ride in.",
                history: "In June 1921 Mongolian revolutionaries and the Red Army beat back an attack by the warlord Baron Ungern at Kyakhta. In July they entered Urga, now Ulaanbaatar, without a fight.",
                site: &[Frontier(5)],
                deeds: &[
                    Repel(2),
                    Raid(3),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: EarlyTank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Pay for a tank brigade",
                why: "Your herders have horses, wool and savings. Turn them into tanks.",
                history: "During the Second World War Mongolia’s herders sold the Soviet Union nearly 485,000 horses and gave 32,000 more. Mongolians also raised the money for 53 tanks. The Soviet brigade that received them was named Revolutionary Mongolia.",
                site: &[Provincial],
                deeds: &[
                    Build(Factory),
                    Muster {
                        class: Mounted,
                        units: 3,
                    },
                    Grow(3),
                ],
                prize: Prize::Gold { amount: 900 },
            },
            Mission {
                name: "Send volunteers west",
                why: "If your ally falls, you are next. Send money first, then send your own people.",
                history: "During the Second World War Mongolia helped finance Soviet military units. Several hundred Mongolians volunteered to serve in the Red Army.",
                site: &[Distant(5)],
                deeds: &[
                    Gift(600),
                    Abroad {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
        ],
        [
            Mission {
                name: "Insure the herd",
                why: "One hard winter can ruin a family. Make the whole country carry the loss.",
                history: "Mongolia tried a form of livestock insurance in which a herder’s payout depended on how many animals died across the district. Even a family that lost its whole herd might get nothing.",
                site: &[Distant(5), Small(12)],
                deeds: &[Build(StockExchange), Link(2), Grow(4)],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
            Mission {
                name: "Return the wild horses",
                why: "Your last wild horses live in foreign zoos. Make friends there and bring them home.",
                history: "The takhi, Mongolia’s wild horse, was last seen free in the 1960s and lived on only in captivity. In June 1992 a first small herd was flown from Europe to Hustai. By 2018 more than 500 roamed free in Mongolia.",
                site: &[Distant(6), Small(12)],
                deeds: &[Friends(1), Improve(Pasture, 2), Grow(4)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Power every tent",
                why: "Herders will not move to the power line, so the power must move with them.",
                history: "Mongolia’s solar programme brought electricity to more than half a million nomadic herders. A family could pack up its panel, move on, and still light its ger, the round felt tent, or charge a phone.",
                site: &[Distant(5), Small(12)],
                deeds: &[Build(ResearchLab), Build(Factory), Grow(5)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Keep the peace abroad",
                why: "The world once feared your riders. Send soldiers people are glad to see.",
                history: "In 2002 Mongolia sent its first United Nations peacekeepers, two unarmed observers, to Western Sahara. Ten years later it sent a battalion of 850 to South Sudan, where their work included protecting civilians.",
                site: &[Provincial],
                deeds: &[
                    Friends(2),
                    Abroad {
                        units: 4,
                        turns: 12,
                    },
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: AutonomousArmour,
                    count: 2,
                },
            },
        ],
    ],
};
