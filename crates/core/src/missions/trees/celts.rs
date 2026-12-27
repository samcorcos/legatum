//! Research and sources: `docs/design/missions/celts.md`.
use super::prelude::*;
use crate::types::UnitKind::{Crossbowman, Howitzer, Phalangite};

pub(super) const TREE: Tree = Tree {
    title: "The edge of the map",
    ambition: "You sack the cities you take. What will you build that is worth staying for?",
    missions: [
        [
            Mission {
                name: "Hold a city to ransom",
                why: "Take a great city and name your price. If they argue, put your sword on the scales.",
                history: "Gauls captured Rome around 387 BC. Livy says that when the Romans complained of false weights for their ransom, the chief Brennus threw his sword onto the scale and said: “Woe to the vanquished.” The scene may be legend.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Trade tin at low tide",
                why: "Everyone needs tin to make bronze. Bring the buyers to the edge of the map.",
                history: "Diodorus says Britons took tin by wagon to an island called Ictis when the tide went out. Merchants shipped it to Gaul and carried it on overland. Nobody is sure which island he meant.",
                site: &[Distant(4)],
                deeds: &[Build(Market), Treasury(200), Grow(2)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Settle across the sea",
                why: "There is good land across the water. Take your language with you and stay.",
                history: "Breton, the language of Brittany, came by sea. Settlers from Britain brought it in the early Middle Ages. Its closest relative is Cornish.",
                site: &[Distant(4)],
                deeds: &[
                    Found(1),
                    Garrison {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Units {
                    unit: Crossbowman,
                    count: 1,
                },
            },
            Mission {
                name: "Copy the great book",
                why: "Raiders carry off gold and burn the rest. Make something worth saving from them.",
                history: "Saint Columba founded a monastery on the Scottish island of Iona in 563. The Book of Kells was probably made there. After Viking attacks in the early ninth century, monks fled to a new monastery at Kells, in Ireland.",
                site: &[Provincial, Small(5)],
                deeds: &[Build(Library), Work(Science, 10), Grow(2)],
                prize: Prize::Building {
                    building: University,
                },
            },
        ],
        [
            Mission {
                name: "Bargain with the queen",
                why: "The governor is ruining you. Burn his fields, and win over the queen above him.",
                history: "In 1593 the English governor of Connacht was ruining the Irish sea captain Grace O’Malley. She wrote to Queen Elizabeth, offering to attack the queen’s enemies with sword and fire. Then she sailed to England to plead in person.",
                site: &[Frontier(6)],
                deeds: &[Friends(1), Raid(3)],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Print books in Irish",
                why: "Your teachers were driven abroad. Print the books there and send them home.",
                history: "Irish friars driven abroad opened a college at Louvain. In 1611 their Irish book of Catholic teaching was printed at Antwerp in type made for it. The letters may copy the handwriting of the friar who wrote the book.",
                site: &[Distant(5)],
                deeds: &[Build(University), Road, Grow(3)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Break the tollgates",
                why: "Every road charges you to use it. Go out at night and pull the gates down.",
                history: "From 1839 to 1843 farmers in west Wales destroyed the tollgates that taxed their roads. Many of the men dressed as women and were called Rebecca’s daughters. The name may come from a Bible verse about possessing the gates of enemies.",
                site: &[Provincial],
                deeds: &[GreatDeed, Raid(2)],
                prize: Prize::Gold { amount: 700 },
            },
            Mission {
                name: "Swim the cattle south",
                why: "The grass is on your island and the buyers are 640 kilometres away. Start walking.",
                history: "Drovers swam cattle from the Isle of Skye to the Scottish mainland, with each cow’s jaw tied to the tail of the one ahead. A rowing boat led the first. Some then walked 640 kilometres south to be fattened and sold.",
                site: &[Distant(5)],
                deeds: &[Road, Treasury(600)],
                prize: Prize::Building { building: Factory },
            },
        ],
        [
            Mission {
                name: "Build a quarry college",
                why: "Your quarrymen are giving up wages so others can study. Match them.",
                history: "Slate quarrymen in north Wales gave more than £1,200 to found a college at Bangor. It opened in 1884 in an old coaching inn with 58 students. Some 3,000 quarrymen marched at the opening.",
                site: &[Provincial, Small(8)],
                deeds: &[Build(University), Grow(4), Work(Gold, 10)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
            Mission {
                name: "Win back the hill",
                why: "The landlord took your grazing. Stop the rent and send his police home.",
                history: "Crofters at the Braes, on the Isle of Skye, had lost their grazing on Ben Lee, so they stopped paying rent. In April 1882 women and men threw stones at police brought from Glasgow. They got the hill back, but had to pay for it.",
                site: &[Frontier(5)],
                deeds: &[Raid(3), Repel(2)],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Write the island down",
                why: "The island is emptying. Get its stories on paper before the last boat leaves.",
                history: "Visiting scholars urged the small community of Great Blasket, off the west coast of Ireland, to write down their lives in Irish. They produced a shelf of admired books. In 1953 the government moved the last of them to the mainland.",
                site: &[Distant(5), Small(9)],
                deeds: &[Build(Library), Road, Grow(5)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Fight on from abroad",
                why: "Your country is falling. Take the boats and fight on from a friend’s shore.",
                history: "In June 1940 some people on the Île de Sein, a small island off Brittany, heard General de Gaulle on the radio from London. Nearly all the men of fighting age there, 128 in all, crossed to England and joined the Free French.",
                site: &[Coastal],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Abroad {
                        units: 3,
                        turns: 12,
                    },
                ],
                prize: Prize::Gold { amount: 900 },
            },
        ],
        [
            Mission {
                name: "Hollow out a mountain",
                why: "You need power at teatime. Put the power station where nobody will see it.",
                history: "Around 1960 workers from Scotland, Ireland, Poland and beyond hollowed out Ben Cruachan for a power station. At least fifteen died. At night it pumps water up the mountain, then lets it fall when the kettles go on.",
                site: &[Highland, Provincial],
                deeds: &[Wonder(None), Grow(2)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Refuse the reactor",
                why: "The capital wants your cliff for its power station. Stand there until it gives up.",
                history: "In 1980 the French state sought approval for a nuclear power station at Plogoff in Brittany. The plans were burned at the town hall. For weeks villagers with stones faced armed police, women at the front, and the project was dropped in 1981.",
                site: &[Provincial, Small(10)],
                deeds: &[
                    Fortify(2),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Save the Manx language",
                why: "They say your language is dead. Fill a school with children who speak it.",
                history: "In 2009 UNESCO listed Manx, the language of the Isle of Man, as extinct. Pupils at a Manx school wrote to complain, in Manx, asking what language they were writing in. The island’s government complained too, and the listing was changed.",
                site: &[Provincial, Small(10)],
                deeds: &[Build(University), Grow(6), Work(Science, 10)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Make peace in Belfast",
                why: "Neither side can win. Stop fighting, open your borders and share the power.",
                history: "In some thirty years the Troubles in Northern Ireland killed more than 3,500 people, about half of them civilians. In the Good Friday Agreement of 1998, unionists and nationalists agreed to share power. Voters on both sides of the Irish border approved it.",
                site: &[Provincial],
                deeds: &[Peace(15), Friends(2), Gift(600)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
    ],
};
