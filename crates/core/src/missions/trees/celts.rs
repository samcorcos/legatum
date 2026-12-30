//! Research and sources: `docs/design/missions/celts.md`.
use super::prelude::*;
use crate::types::UnitKind::{
    Arquebusier, Artillery, Crossbowman, Howitzer, Pikeman, Rifleman, Spearman,
};

pub(super) const TREE: Tree = Tree {
    title: "The edge of the map",
    ambition: "You burn the cities you take, and you fight on when you lose. What would make you stop?",
    missions: [
        [
            Mission {
                name: "Hold a city to ransom",
                why: "Take a great city and name your price. If they argue, put your sword on the scales.",
                history: "Gauls captured Rome around 387 BC. Livy says that when the Romans complained of false weights for their ransom, the chief Brennus threw his sword onto the scale and said: “Woe to the vanquished.” The scene may be legend.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Tribute(150),
                ],
                prize: Prize::Units {
                    unit: Spearman,
                    count: 2,
                },
            },
            Mission {
                name: "Burn the Roman towns",
                why: "They took your land and called you slaves. Burn the towns they built on it.",
                history: "Romans flogged Boudica, widow of the Icenian king, and raped her daughters. Around AD 60 her army burned Colchester, London and St Albans. Tacitus says it took no prisoners and killed almost 70,000 people before the Romans crushed the revolt.",
                site: &[River],
                deeds: &[
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Raid(2),
                ],
                prize: Prize::Gold { amount: 400 },
            },
        ],
        [
            Mission {
                name: "Wait at the bridge",
                why: "The bridge is narrow. Let some of them cross, then charge before the rest can help.",
                history: "In 1297 an English army began to cross the only bridge at Stirling. William Wallace and Andrew Moray let some of it over, then attacked, and thousands were killed or drowned. Moray died of his wounds, and England beat Wallace the next year.",
                site: &[River],
                deeds: &[Rout {
                    units: 4,
                    by: Some(Melee),
                    place: Place::Home,
                }],
                prize: Prize::Units {
                    unit: Pikeman,
                    count: 2,
                },
            },
            Mission {
                name: "Take the king’s castles",
                why: "The hills are yours but the castles are his. Find an ally, and take one from him.",
                history: "Owain Glyndŵr led a Welsh rising against the English king from 1400 and took the title Prince of Wales. In 1404 he captured the castles of Aberystwyth and Harlech and made a treaty with France. He later lost both castles.",
                site: &[Highland],
                deeds: &[
                    Friends(1),
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: Crossbowman,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Bargain with the queen",
                why: "The governor is ruining you. Burn his fields, and win over the queen above him.",
                history: "In 1593 the English governor of Connacht was ruining the Irish sea captain Grace O’Malley. She wrote to Queen Elizabeth, offering to attack the queen’s enemies with sword and fire. Then she sailed to England to plead in person.",
                site: &[Frontier(6)],
                deeds: &[Raid(5), Friends(1)],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Break the column",
                why: "They are marching through your country in a long line. Shoot, and never let it close up.",
                history: "In 1598 Hugh O’Neill’s Irish army, many of them trained with guns, attacked an English column marching to relieve a fort in Ulster. Its regiments were too far apart and were beaten one by one. Their commander, Henry Bagenal, was shot dead.",
                site: &[Provincial],
                deeds: &[
                    Rout {
                        units: 4,
                        by: Some(Ranged),
                        place: Place::Home,
                    },
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Break the tollgates",
                why: "Every road charges you to use it. Go out at night and pull the gates down.",
                history: "From 1839 to 1843 farmers in west Wales destroyed the tollgates that taxed their roads. Many of the men dressed as women and were called Rebecca’s daughters. The name may come from a Bible verse about possessing the gates of enemies.",
                site: &[Provincial],
                deeds: &[GreatDeed, Raid(3)],
                prize: Prize::Gold { amount: 700 },
            },
            Mission {
                name: "Remember Limerick",
                why: "You lost the war at home. Join your friend’s army, and meet the same enemy abroad.",
                history: "Irish Catholics could not serve as soldiers at home, so thousands joined the armies of France and Spain. At Fontenoy in 1745 Irish regiments charged the British shouting “Remember Limerick”, the treaty broken after 1691. French and Swiss troops attacked with them.",
                site: &[Coastal],
                deeds: &[
                    Abroad { units: 3, turns: 6 },
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Rise at Easter",
                why: "The empire is busy with a bigger war. Seize the port and declare your own country.",
                history: "At Easter 1916 armed rebels seized parts of Dublin and declared an Irish republic. British troops shelled the centre and ended the rising within a week, and over 180 civilians died. Few people had supported it, but opinion changed when 16 leaders were executed.",
                site: &[Provincial],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
            Mission {
                name: "Win back the hill",
                why: "The landlord took your grazing. Stop paying rent, and send his police home.",
                history: "Crofters at the Braes, on the Isle of Skye, had lost their grazing on Ben Lee, so they stopped paying rent. In April 1882 women and men threw stones at police brought from Glasgow. They got the hill back, but had to pay for it.",
                site: &[Frontier(5)],
                deeds: &[Raid(3), Gift(300)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Raid the barracks",
                why: "You cannot win a set battle. Burn the barracks, ambush the patrols and disappear.",
                history: "From 1919 the Irish Republican Army burned police barracks and ambushed patrols, often in small moving groups. About 1,400 people died, civilians among them. A truce came in July 1921, and the settlement that followed divided the island.",
                site: &[Distant(5)],
                deeds: &[
                    Raid(3),
                    Rout {
                        units: 4,
                        by: None,
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: Artillery,
                    count: 1,
                },
            },
            Mission {
                name: "Fight on from abroad",
                why: "Your country is falling. Take the boats, fight beside a friend, and come back for it.",
                history: "In June 1940 some people on the Île de Sein, a small island off Brittany, heard General de Gaulle on the radio from London. Nearly all the men of fighting age there, 128 in all, crossed to England and joined the Free French.",
                site: &[Coastal],
                deeds: &[
                    Abroad { units: 3, turns: 6 },
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Gold { amount: 900 },
            },
        ],
        [
            Mission {
                name: "Hollow out a mountain",
                why: "Everyone boils the kettle at once. Hide a power station in a mountain to keep up.",
                history: "Around 1960 workers from Scotland, Ireland, Poland and beyond hollowed out Ben Cruachan for a power station. At least fifteen died. At night it pumps water up the mountain, then lets it fall when the kettles go on.",
                site: &[Highland, Provincial],
                deeds: &[Wonder(None), Improve(Mine, 2)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Refuse the reactor",
                why: "The capital wants your cliff for its power station. Stand there until it gives up.",
                history: "In 1980 the French state sought approval for a nuclear power station at Plogoff in Brittany. The plans were burned at the town hall. For weeks villagers with stones faced armed police, women at the front, and the project was dropped in 1981.",
                site: &[Provincial],
                deeds: &[Fortify(1), Garrison { units: 4, turns: 8 }],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Save the Manx language",
                why: "They say your language is dead. Visit every town and record the people who speak it.",
                history: "In 1948 an Irish recording van toured the Isle of Man and recorded eight of the last native speakers of Manx. In 2009 UNESCO listed the language as extinct. Pupils at a Manx school wrote to complain, in Manx, and the listing was changed.",
                site: &[Small(10)],
                deeds: &[Tour(3), Grow(4)],
                prize: Prize::Gold { amount: 1200 },
            },
            Mission {
                name: "Make peace in Belfast",
                why: "Neither side can win. Stop fighting, open your borders and share the power.",
                history: "In some thirty years the Troubles in Northern Ireland killed more than 3,500 people, about half of them civilians. In the Good Friday Agreement of 1998, unionists and nationalists agreed to share power. Voters on both sides of the Irish border approved it.",
                site: &[Provincial],
                deeds: &[Peace(12), Friends(2)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
