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
                why: "Give runners a roof and a meal, and your orders will cross the mountains.",
                history: "Thousands of inns called tambos stood along the Inca roads, often about a day’s walk apart. Relay runners carried the state’s messages. Every household owed the state labour each year, and building roads was one of the tasks.",
                site: &[Distant(4)],
                deeds: &[Build(Roadworks), Tour(2)],
                prize: Prize::Building { building: Granary },
            },
            Mission {
                name: "Make the stones fight",
                why: "The enemy is at the gate and you are few. Let them think the rocks are soldiers.",
                history: "Legend says that when a rival people, the Chanka, attacked Cusco, stones rose up as soldiers and saved it. The young prince Pachacuti set them up in shrines around the city.",
                site: &[Capital],
                deeds: &[Rout {
                    units: 2,
                    by: Some(Ranged),
                    place: Place::Home,
                }],
                prize: Prize::Units {
                    unit: UnitKind::Archer,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Carry off the goldsmiths",
                why: "A rich kingdom on the coast has the best artists you know of. Take it and keep it.",
                history: "Around 1470 the Inca conquered Chimú, a kingdom on the coast of Peru. They held its king in Cusco as a hostage. Thousands of its artists were moved there by force, and its goldsmiths had to work for the Inca.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Port,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Road,
                ],
                prize: Prize::Units {
                    unit: UnitKind::Crossbowman,
                    count: 1,
                },
            },
            Mission {
                name: "Build in the clouds",
                why: "Put a palace on a ridge where nobody would think to build one.",
                history: "Machu Picchu was probably an estate of Pachacuti, who made the Inca state an empire. The royal family came for part of the year. DNA from burials shows that the servants who stayed came from all over the empire, some from Amazonia.",
                site: &[Highland, Distant(5)],
                deeds: &[Wonder(None)],
                prize: Prize::Food { amount: 200 },
            },
        ],
        [
            Mission {
                name: "Plant the army’s maize",
                why: "Your army needs maize. Seize a warm valley, and put your own farmers on the land.",
                history: "The Inca took the valleys of Cochabamba and moved the people who lived there further east. Around 1500 Huayna Capac had maize grown there for his army. Spanish colonial records say 14,000 workers were brought in, though that figure is uncertain.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Largest,
                        cities: 1,
                        terms: Terms::Hold(6),
                    },
                    Build(Mill),
                    Improve(Farm, 3),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
            Mission {
                name: "Flood the plain",
                why: "Their horses win every open fight. Meet them from the terraces and turn the river loose.",
                history: "Manco Inca besieged the Spaniards in Cusco but could not take it. When Hernando Pizarro attacked him at Ollantaytambo, his men fought from the terraces and turned a river onto the ground around the Spanish horses. Pizarro retreated.",
                site: &[Highland],
                deeds: &[
                    Fortify(1),
                    Rout {
                        units: 3,
                        by: Some(Ranged),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Arquebusier,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "March before they rally",
                why: "Your army is hungry and going home. Feed it, then strike before the enemy recovers.",
                history: "Micaela Bastidas raised men and supplies for the rebellion of 1780. After a first victory at Sangarará she wrote to Túpac Amaru that food was short, soldiers were deserting and he must march on Cusco. He delayed, and in 1781 both were executed.",
                site: &[Frontier(5)],
                deeds: &[
                    Work(Food, 6),
                    Rout {
                        units: 4,
                        by: Some(Melee),
                        place: Place::TheirLand,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Win the last battle",
                why: "The king’s last great army is in your mountains. Find an ally, and beat it here.",
                history: "On 9 December 1824 Peruvian and Colombian troops under Antonio José de Sucre met the Spanish king’s army on a high plain near Ayacucho. They were outnumbered, but won and captured the viceroy. It was the last great battle for South America’s independence.",
                site: &[Highland],
                deeds: &[
                    Friends(1),
                    Rout {
                        units: 4,
                        by: None,
                        place: Place::Home,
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
                name: "Lay rails to the sky",
                why: "There is ore behind the high pass, and mules cannot carry enough. Take a train over it.",
                history: "Peru’s Central Railway climbs from the sea to 4,781 metres. Peruvians, Chileans and Chinese labourers were among those who built its bridges, tunnels and zigzags. For about a century no railway in the world went higher.",
                site: &[Highland],
                deeds: &[Link(3), Improve(Mine, 2), Grow(2)],
                prize: Prize::Food { amount: 300 },
            },
            Mission {
                name: "Roll down the rocks",
                why: "An army lives off your villages. Cut its supplies and take the town it holds.",
                history: "Peruvian villagers fought the Chilean army with slings and spears, and one died as he went to roll a rock onto a column. In July 1882 villagers and soldiers killed all 77 Chileans holding Concepción, two women and a newborn baby.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Heights,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Raid(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Howitzer,
                    count: 1,
                },
            },
        ],
        [
            Mission {
                name: "Hold the dry fort",
                why: "The fort is far from home, and the wells are failing. Hold it for as long as you can.",
                history: "In 1932 Bolivia, whose highlands the Inca once ruled, fought Paraguay for the hot plains of the Chaco. Most of its soldiers were Indigenous people from the Andes. At Boquerón they held out for about three weeks, ran out of water and surrendered.",
                site: &[Distant(6)],
                deeds: &[
                    Garrison { units: 4, turns: 8 },
                    Rout {
                        units: 3,
                        by: None,
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 1,
                },
            },
            Mission {
                name: "Take back the valley",
                why: "This land was your people’s before the landlords came. Take it back, and farm it.",
                history: "In the valleys around old Vilcabamba, landlords forbade their tenants to speak Quechua, wear shoes or build in adobe. From 1958 the tenants’ unions held strikes, and then took over the land.",
                site: &[Frontier(5)],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Improve(Farm, 4),
                ],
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
                deeds: &[GreatDeed, Improve(Farm, 4), Grow(3)],
                prize: Prize::Food { amount: 500 },
            },
            Mission {
                name: "Weave the bridge anew",
                why: "A road is only as good as its worst crossing. Remake the bridge every year, together.",
                history: "Every June four Quechua communities twist grass into ropes, let last year’s bridge fall into the Apurímac gorge and weave a new one. Cars use a metal bridge nearby, but people still cross the grass one on foot.",
                site: &[Provincial],
                deeds: &[Link(2), Work(Food, 8)],
                prize: Prize::Food { amount: 500 },
            },
        ],
        [
            Mission {
                name: "Ride over the city",
                why: "Miners and farmers built a town above the old one. Join the high places to the low.",
                history: "In the 1980s thousands of Bolivian miners lost their jobs, and many joined Aymara farmers in El Alto, on the high plain above La Paz. Cable cars now join the two cities. The Inca once ruled the Aymara.",
                site: &[Highland],
                deeds: &[Tour(3), Improve(Mine, 2)],
                prize: Prize::Food { amount: 500 },
            },
            Mission {
                name: "Sow the rain",
                why: "Save the last rains in the hills, and every city on your road will eat in the dry months.",
                history: "About 1,400 years ago, before the Inca, people at Huamantanga cut canals that lead wet-season water into the hillside. It comes out of springs weeks or months later. Villagers have restored the system, and scientists think more like it could help Lima in dry months.",
                site: &[Provincial],
                deeds: &[Improve(Farm, 5), Link(4), Grow(3)],
                prize: Prize::Food { amount: 1500 },
            },
        ],
    ],
};
