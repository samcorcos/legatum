//! Research and sources: `docs/design/missions/russia.md`.
use super::prelude::*;
use crate::types::UnitKind::{Archer, FieldCannon, Howitzer, Pikeman, Rifleman, Tank};

pub(super) const TREE: Tree = Tree {
    title: "The gathering of the lands",
    ambition: "Every regiment you raise is a family that will not till the frontier. Who will live there?",
    missions: [
        [
            Mission {
                name: "Guard the steppe edge",
                why: "Riders come off the grass to rob you. Put forts and families in their way.",
                history: "The princes of Kyiv, in what is now Ukraine, ruled the first Rus state. Volodymyr the Great, who reigned until 1015, lined the rivers near his capital with forts to keep out the Pechenegs, horse nomads who raided from the steppe.",
                site: &[Distant(4), Small(4)],
                deeds: &[
                    Build(Granary),
                    Grow(2),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: Archer,
                    count: 2,
                },
            },
            Mission {
                name: "Win the fur trade",
                why: "Your forests are full of furs. Find someone rich and cold to sell them to.",
                history: "German merchants in Novgorod lived behind a fence, under rules that fined them for swearing in public. No Russian man could stay after dark, though Russian women could use the bathhouse. They came for furs, and for wax to light the churches of the west.",
                site: &[Provincial],
                deeds: &[Build(Market), Friends(1), Treasury(200)],
                prize: Prize::Building {
                    building: Roadworks,
                },
            },
        ],
        [
            Mission {
                name: "Plant a fort in Siberia",
                why: "Past the mountains lies more land than anyone has counted. Claim it with one fort.",
                history: "Yermak broke the Tatar khanate of Sibir, then drowned, some said, in armour the tsar had given him. In 1587 Russians built an ostrog, a wooden fort, at Tobolsk. The next year they invited a Tatar prince in, and took him prisoner.",
                site: &[Distant(5), Small(5)],
                deeds: &[
                    Fortify(0),
                    Grow(3),
                    Garrison {
                        units: 2,
                        turns: 10,
                    },
                ],
                prize: Prize::Gold { amount: 400 },
            },
            Mission {
                name: "Take Kazan by river",
                why: "Kazan blocks your way east. Float a fortress down to its door.",
                history: "Ivan the Terrible wanted the Tatar city of Kazan and needed a base beside it. In 1551 the parts of a whole fortress were made far upriver at Uglich and floated down the Volga. It stood in four weeks, and Kazan fell the next year.",
                site: &[Frontier(5)],
                deeds: &[
                    Conquer(1),
                    Muster {
                        class: Ranged,
                        units: 2,
                    },
                    Grow(2),
                ],
                prize: Prize::Units {
                    unit: Pikeman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Raise a city on a marsh",
                why: "Nobody would choose this ground. Build here and you have your window on the west.",
                history: "In 1703 Peter the Great set some twenty thousand conscripts to wall Hare Island with earth against the Swedes. The city of St Petersburg grew up around the fort. In 1718 Peter’s heir Alexei, whom he had disowned and had flogged, died a prisoner there.",
                site: &[Distant(4), Small(7)],
                deeds: &[
                    Fortify(1),
                    Grow(4),
                    Muster {
                        class: Melee,
                        units: 2,
                    },
                ],
                prize: Prize::Building { building: Bank },
            },
            Mission {
                name: "Arm the runaways",
                why: "The men who fled your taxes ride better than your army. Give them land and a war.",
                history: "Many of the first Cossacks were peasants who had run from serfdom to the open steppe, where they plundered friend and enemy alike. In time the tsars gave their communities land and freedom from tax. In return the runaways’ descendants rode in the tsar’s wars.",
                site: &[Frontier(4)],
                deeds: &[
                    Muster {
                        class: Mounted,
                        units: 3,
                    },
                    Repel(2),
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: FieldCannon,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Open the road to Irkutsk",
                why: "A town weeks from anywhere is only yours if a cart can reach it.",
                history: "Post stations sold travellers hot food and fresh horses. In the winter of 1827 Princess Maria Volkonskaya came this way to join Sergei Volkonsky, a rebel in chains at the mines. To go on from Irkutsk, she signed away her title.",
                site: &[Distant(5), Small(8)],
                deeds: &[Road, Build(Market), Grow(3)],
                prize: Prize::Building { building: Factory },
            },
            Mission {
                name: "Outlast Napoleon",
                why: "Give up ground but keep your army whole. An empty city feeds nobody for long.",
                history: "In 1812 Kutuzov gave up Moscow to Napoleon to save his army. Napoleon waited there five weeks for peace, but the tsar never answered his messages. At Tarutino the Russians dug in and gathered fresh troops, and it was Napoleon who had to leave.",
                site: &[River, Provincial],
                deeds: &[
                    Fortify(2),
                    Veterans { level: 1, units: 3 },
                    Garrison {
                        units: 4,
                        turns: 10,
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
                name: "Open village schools",
                why: "Half your villages cannot read. Start with one that has never had a school.",
                history: "From 1864 elected local councils, the zemstvos, opened schools and hospitals. The writer and doctor Anton Chekhov was elected to one. He drew the plans for village schools and bought the materials himself, and at one opening the peasants brought him bread and salt.",
                site: &[Provincial, Small(9)],
                deeds: &[Build(Mill), Build(University), Grow(4)],
                prize: Prize::Gold { amount: 800 },
            },
            Mission {
                name: "Cross Siberia by rail",
                why: "One line of track turns a dozen lonely towns into a country.",
                history: "In May 1891 a Japanese policeman slashed at Nicholas, heir to the Russian throne, with a sabre. Weeks later, at Vladivostok, Nicholas filled the first wheelbarrow for this railway. Some 2.5 million peasants short of land moved east in the years that followed.",
                site: &[Distant(6)],
                deeds: &[Link(3), Improve(Farm, 3), Grow(4)],
                prize: Prize::Units {
                    unit: Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Move the factories east",
                why: "The front is coming closer. Put your factories where no bomber can reach them.",
                history: "When Germany invaded in 1941, the Soviet Union moved more than 1,500 factories east. Some machines were set up under the open sky before there were walls. At Chelyabinsk several plants became one, called Tank City, which built 18,000 tanks.",
                site: &[Distant(5), Small(10)],
                deeds: &[
                    Build(Factory),
                    Road,
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: Tank,
                    count: 1,
                },
            },
            Mission {
                name: "Hold the ruined city",
                why: "Do not give up another street. Stay so close that their bombers cannot fire.",
                history: "At Stalingrad in 1942 General Chuikov kept his men so close to the Germans that German aircraft risked hitting their own side. Soldiers fought over single houses while civilians hid in the cellars. Bombing may have killed 40,000 people in the city.",
                site: &[Frontier(5)],
                deeds: &[Repel(4), Fortify(2), Veterans { level: 2, units: 2 }],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
        [
            Mission {
                name: "Build a city of science",
                why: "Your best minds are crowded into one capital. Give them a forest and a laboratory.",
                history: "In 1958 the mathematician Mikhail Lavrentyev went to live in a woodman’s cabin in Wolf Ravine, to found a town for scientists in the Siberian forest. His young researchers slept in bunkhouses that froze through by morning. The next summer they renamed it Golden Valley.",
                site: &[Distant(5), Small(12)],
                deeds: &[Build(ResearchLab), Link(2), Grow(5)],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Put a man in orbit",
                why: "Somebody will be first. Build the launch site far away, and tell nobody until it works.",
                history: "On 12 April 1961 Yuri Gagarin circled the Earth, lifting off from Baikonur in Kazakhstan, a place kept secret. A farm worker and her granddaughter met him first. For years officials hid that he had landed by parachute, apart from his craft.",
                site: &[Distant(6)],
                deeds: &[Wonder(None), Road],
                prize: Prize::Building {
                    building: Supermarket,
                },
            },
        ],
        [
            Mission {
                name: "Build a second rail east",
                why: "The old line runs too near a rival’s border. Lay another where nobody lives yet.",
                history: "Prisoners laid the first track. In 1974, fearing China could cut the older line, Brezhnev called for young volunteers. They drove in a golden spike in 1984 with most of the railway not yet working, and it was declared finished as the Soviet Union fell.",
                site: &[Distant(5)],
                deeds: &[
                    Link(2),
                    Grow(5),
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                ],
                prize: Prize::Gold { amount: 1000 },
            },
            Mission {
                name: "Shake hands in orbit",
                why: "Your oldest rival can do half of this and you the other half. Meet above the sky.",
                history: "In July 1975 a Soviet Soyuz and an American Apollo docked in orbit, and their crews shook hands. Alexei Leonov handed his guests tubes with vodka labels. Inside were borsch and blackcurrant juice.",
                site: &[Provincial],
                deeds: &[Friends(2), Gift(700), Build(ResearchLab)],
                prize: Prize::Gold { amount: 1000 },
            },
        ],
    ],
};
