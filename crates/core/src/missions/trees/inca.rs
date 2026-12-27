//! Research and sources: `docs/design/missions/inca.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "Four parts, one road",
    ambition: "An army eats every day it stands. How much land can you hold with storehouses and no coin?",
    missions: [
        [
            Mission {
                name: "Put inns on the road",
                why: "Give every traveller a roof and a meal, and your orders will cross mountains.",
                history: "Along the Inca roads stood tambos, inns with stores for people travelling on state business, often about a day’s walk apart. Nearby villages had to send workers to run them as part of their labour tax.",
                site: &[Distant(4)],
                deeds: &[Build(Roadworks), Work(Food, 8)],
                prize: Prize::Units {
                    unit: UnitKind::Archer,
                    count: 2,
                },
            },
            Mission {
                name: "Freeze the harvest",
                why: "Let the frost dry your potatoes, and one good year will feed you through ten.",
                history: "Highland people left potatoes out in the frost, trod the water from them and dried them in the sun. The dried potatoes, called chuño, keep for years. Some found on the Peruvian coast had travelled down from the mountains.",
                site: &[Highland, Small(3)],
                deeds: &[Build(Granary), Grow(3)],
                prize: Prize::Units {
                    unit: UnitKind::Spearman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Make the stones fight",
                why: "The enemy is at the gate and you are few. Let them think the rocks are soldiers.",
                history: "Legend says that when a rival people, the Chanka, attacked Cusco, stones rose up as soldiers and saved it. The young prince Pachacuti set them up in shrines around the city.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(0),
                    Muster {
                        class: Ranged,
                        units: 3,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Crossbowman,
                    count: 1,
                },
            },
            Mission {
                name: "Stock the cold plain",
                why: "Stock a city on the cold plain, and an army can march past without going hungry.",
                history: "On a cold highland plain the Inca built a provincial capital with 497 storehouses. Most of its houses stood empty until people came to work for the state, which feasted them on beer, meat and maize.",
                site: &[Distant(5)],
                deeds: &[
                    Link(2),
                    Garrison {
                        units: 4,
                        turns: 12,
                    },
                    Grow(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Pikeman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Plant the army’s maize",
                why: "Fill a warm valley with maize, and your soldiers will never turn back for food.",
                history: "Huayna Capac seized the Cochabamba valley to grow maize for his army. Spanish colonial records say 14,000 people were brought from many nations to work it. Some were resettled for good.",
                site: &[Distant(5)],
                deeds: &[
                    Build(Mill),
                    Muster {
                        class: Melee,
                        units: 3,
                    },
                    Grow(3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Build in the clouds",
                why: "Put a palace on a ridge where nobody would think to build one.",
                history: "Machu Picchu was probably an estate of Pachacuti, who made the Inca state an empire. The royal family came for part of the year. DNA from burials shows that the servants who stayed came from all over the empire, some from Amazonia.",
                site: &[Highland, Distant(5)],
                deeds: &[Wonder(None), Road],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Run the mule trains",
                why: "Whoever runs the mules hears every village’s complaints. Learn the roads.",
                history: "Before he led a rebellion, Túpac Amaru II ran mule trains on the trade routes to the silver mines of Potosí. He spent 1777 in Lima, asking for his people to be spared forced labour in the mines. He was refused.",
                site: &[Distant(5)],
                deeds: &[
                    Link(2),
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                    Grow(3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::FieldCannon,
                    count: 1,
                },
            },
            Mission {
                name: "March before they rally",
                why: "Your army is hungry and going home. Strike now, or there will be nobody to lead.",
                history: "Micaela Bastidas raised men and supplies for the rebellion of 1780. She wrote to Túpac Amaru that food was short, soldiers were deserting and he must march on Cusco. He delayed, and in 1781 both were executed.",
                site: &[Frontier(5)],
                deeds: &[
                    Muster {
                        class: Melee,
                        units: 4,
                    },
                    Raid(3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Raise your own school",
                why: "Nobody will build one for you. Make the bricks yourselves and open the doors.",
                history: "In 1931 the Aymara teacher Avelino Siñani and Elizardo Pérez founded a school at Warisata in Bolivia, a country the Inca once ruled. Villagers made its bricks, on land that big landowners had taken from them. It was destroyed in 1940.",
                site: &[Provincial, Small(8)],
                deeds: &[Build(University), Work(Science, 10), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::Cavalry,
                    count: 1,
                },
            },
            Mission {
                name: "Lay rails to the sky",
                why: "There is ore behind the high pass, and mules cannot carry enough. Take a train over it.",
                history: "Peru’s Central Railway climbs from the sea to 4,781 metres. Peruvians, Chileans and Chinese labourers were among those who built its bridges, tunnels and zigzags. For about a century no railway in the world went higher.",
                site: &[Highland, Frontier(5)],
                deeds: &[Link(3), Improve(Mine, 2), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Weave the bridge anew",
                why: "A road is only as good as its worst crossing. Remake it every year, together.",
                history: "Every June four Quechua communities twist grass into ropes, let last year’s bridge fall into the Apurímac gorge and weave a new one. Cars use a metal bridge nearby, but people still cross the grass one on foot.",
                site: &[Distant(5)],
                deeds: &[Link(2), Work(Food, 12), Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 1,
                },
            },
            Mission {
                name: "Take back the valley",
                why: "You work the landlord’s fields for nothing. Stop working, and then take the fields.",
                history: "In the valleys around old Vilcabamba, landlords forbade their tenants to speak Quechua, wear shoes or build in adobe. From 1958 the tenants’ unions held strikes, and then took over the land.",
                site: &[Frontier(5)],
                deeds: &[Conquer(1), Improve(Farm, 4), Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::Tank,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Bring the potatoes home",
                why: "The world’s laboratories hold your seeds. Ask for them back and plant them.",
                history: "In 2004 six Quechua communities near Pisac signed an agreement with the International Potato Center in Lima. More than 400 native varieties went from its collection back to village fields.",
                site: &[Highland, Distant(5)],
                deeds: &[GreatDeed, Build(ResearchLab), Grow(4)],
                prize: Prize::Units {
                    unit: UnitKind::RocketArtillery,
                    count: 1,
                },
            },
            Mission {
                name: "Give Quechua its due",
                why: "Put the people’s language in the law and the newspapers. Millions speak it.",
                history: "Peru made Quechua an official language on 27 May 1975. The state paid for a newspaper in it, Cronicawan. After a coup that August a new government undid many of the changes, and the paper closed within weeks.",
                site: &[Provincial, Small(10)],
                deeds: &[Road, Build(University), Grow(6)],
                prize: Prize::Units {
                    unit: UnitKind::MechanisedInfantry,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Sow the rain",
                why: "Let the wet months soak into the mountain, and it will give them back in the dry.",
                history: "Above Lima, the village of Huamantanga still tends stone channels 1,400 years old, older than the Inca. They lead rain into the hillside, and it comes out of springs weeks or months later. Scientists think more of them could help Lima.",
                site: &[Highland, Frontier(5)],
                deeds: &[Improve(Farm, 5), Link(4), Grow(5)],
                prize: Prize::Units {
                    unit: UnitKind::CombatDrone,
                    count: 1,
                },
            },
            Mission {
                name: "Ride over the city",
                why: "Four parts, one road, and no room left for it. Hang the road from a cable.",
                history: "Since 2014 cable cars have joined La Paz in Bolivia to El Alto on the high plain above it. The network is the longest of its kind in the world. Every station has a Spanish name and an Aymara one.",
                site: &[Distant(5), Small(10)],
                deeds: &[Build(Supermarket), Link(2), Grow(6)],
                prize: Prize::Units {
                    unit: UnitKind::HunterKiller,
                    count: 3,
                },
            },
        ],
    ],
};
