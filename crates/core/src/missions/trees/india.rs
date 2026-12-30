//! Research and sources: `docs/design/missions/india.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "One empire, many courts",
    ambition: "The farther the court, the less of it reaches the treasury. How far can one ruler be heard?",
    missions: [
        [
            Mission {
                name: "Start from the edges",
                why: "You struck at the centre and lost. Take the border first, and leave guards behind you.",
                history: "Legend says Chandragupta attacked the heart of a kingdom and was beaten. In hiding, he heard a woman scold a boy for eating only the middle of his cake, like Chandragupta. He began again from the frontier, and founded the Maurya empire.",
                site: &[Frontier(4)],
                deeds: &[
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Garrison { units: 2, turns: 4 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Phalangite,
                    count: 2,
                },
            },
            Mission {
                name: "Make peace for elephants",
                why: "Show a neighbour your riders, then make peace on your own terms.",
                history: "Seleucus, one of Alexander’s generals, crossed the Indus to fight Chandragupta. Their peace included a marriage agreement, though its terms are argued over. Seleucus gave up land for 500 elephants, and elephants helped him win a great battle at Ipsus.",
                site: &[Frontier(4)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Friends(1),
                ],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Take the court on tour",
                why: "A ruler who stays at home is soon forgotten. Go and see your cities, and give freely.",
                history: "Outside the rainy season King Harsha was always travelling, to punish and reward in person. His palace of branches and reeds was built at each stop and burned when he left. Every five years he gave away his treasure.",
                site: &[Provincial],
                deeds: &[Tour(3), Gift(100)],
                prize: Prize::Building { building: Mill },
            },
            Mission {
                name: "Put down the sword",
                why: "Take the coast you want. Then count the dead, and let your neighbours live in peace.",
                history: "Ashoka conquered Kalinga, on the east coast. In his own inscriptions he says 100,000 people were killed and 150,000 deported, and that he regrets it. He kept the land, but told his neighbours not to fear him and had healing herbs planted for them.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Peace(10),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Knight,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Count ten years’ crops",
                why: "Tax by the harvest you can prove, and make every town answer to one office.",
                history: "In 1580 the Mughal emperor Akbar’s officials set the land tax from the average of ten years. The aim was more revenue, and historians disagree on how heavy it was. Later each province had its own finance officer, a diwan, answering to the centre.",
                site: &[Provincial],
                deeds: &[GreatDeed, Link(2), Treasury(300)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Raid by the rules",
                why: "Strike from the hills, beat those who chase you, and make them pay you to stop.",
                history: "Shivaji, who founded the Maratha kingdom, forbade his raiders to take cows, women or children. In 1670 he sacked Surat. A Mughal force that tried to stop him on the way home was badly mauled, and for a month it could do little.",
                site: &[Highland],
                deeds: &[
                    Raid(2),
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::TheirLand,
                    },
                    Muster {
                        class: Mounted,
                        units: 1,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Collect from the Nizam",
                why: "Do not storm his guns. Burn his supplies, sit on his land and wait for him to pay.",
                history: "In 1737 the Mughal emperor sent the Nizam of Hyderabad to drive out the Marathas. Bajirao’s horsemen shut him up in Bhopal and cut off his food. In January 1738 he signed away Malwa and promised five million rupees.",
                site: &[Frontier(5)],
                deeds: &[Raid(3), Encamp { units: 2, turns: 3 }, Treasury(150)],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Fire the iron rockets",
                why: "Bring a weapon your enemy has never faced, and take his river city with it.",
                history: "Mysore cased its war rockets in iron, so they flew farther than paper ones. In 1780 it destroyed a British force at Pollilur when the ammunition carts blew up, though whether a rocket hit them is disputed. Mysore then took Arcot.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "March to the sea",
                why: "Break an unjust law without raising a hand. Walk from town to town until all have heard.",
                history: "In 1930 Gandhi and 78 companions walked about 385 kilometres to the sea, speaking to crowds on the way. They gathered salt, breaking Britain’s monopoly on it. More than 60,000 people were arrested as others broke it too, and police beat unarmed marchers.",
                site: &[Coastal, Provincial],
                deeds: &[Tour(3), Peace(8)],
                prize: Prize::Gold { amount: 700 },
            },
            Mission {
                name: "Charge the harbour town",
                why: "Machine guns cover the road below the mountain. Ride at them before they find the range.",
                history: "In 1918 lancers from the Indian states of Jodhpur and Mysore fought for Britain, which ruled India. Below Mount Carmel they charged machine guns on horseback and took the port of Haifa from the Ottoman army. Fighting went on in its streets.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::EarlyTank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Dam the mountain river",
                why: "Stop a mountain river, and put its power to work in your factories.",
                history: "Jawaharlal Nehru opened the power house of the Bhakra Dam in 1961 and called such places the new temples of India. Its power went to the plains. Its lake covered a fifth of Bilaspur and drove out a third of its people.",
                site: &[Highland, Provincial],
                deeds: &[Wonder(None), Build(Factory)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Hold the hill road",
                why: "The only road runs through this hill town. Lose it, and everyone beyond is cut off.",
                history: "In 1944 a Japanese army cut the road to Imphal and surrounded Kohima. About 2,500 defenders, Indian and British, held a shrinking patch of hill until help came. A division of the Indian National Army fought beside Japan, against British rule.",
                site: &[Highland],
                deeds: &[
                    Road,
                    Garrison { units: 3, turns: 4 },
                    Rout {
                        units: 2,
                        by: None,
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Artillery,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Carry the vote uphill",
                why: "Every voice counts, even in the last village before the snow.",
                history: "In India’s first general election the voters of Chini, high in the Himalaya, went first, in October 1951, ahead of the snow. Most Indians could not read, so every candidate had a picture for a symbol and a separate ballot box.",
                site: &[Provincial],
                deeds: &[Road, Link(2), Grow(3)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "End the last colonies",
                why: "Two ports on your coast still answer to a far empire. Take both before help can sail.",
                history: "In December 1961 India sent about 30,000 troops into Goa, Daman and Diu, which Portugal ruled, and the Portuguese surrendered within two days. India said it was ending colonial rule. The United States and others said it broke the United Nations Charter.",
                site: &[Frontier(5)],
                deeds: &[Take {
                    aim: Aim::Port,
                    cities: 2,
                    terms: Terms::Within(4),
                }],
                prize: Prize::Units {
                    unit: UnitKind::MainBattleTank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Land on the Moon",
                why: "Your last lander crashed. Find out why, build another and go back.",
                history: "In 2019 a software fault sent India’s lander off course, and it was lost close to the Moon. The next one had almost the same design. On 23 August 2023 it became the first to land near the lunar south pole.",
                site: &[Provincial, Small(10)],
                deeds: &[Work(Science, 6), Grow(3)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Bring the world to court",
                why: "The old rulers took their court on the road. Now take your guests to see every corner.",
                history: "India led the G20, a club of large economies, from December 2022 to November 2023. It held about 200 meetings in 60 cities instead of only the capital. At the New Delhi summit the African Union became a permanent member.",
                site: &[Provincial],
                deeds: &[Tour(3), Friends(2), Link(3)],
                prize: Prize::Gold { amount: 3000 },
            },
        ],
    ],
};
