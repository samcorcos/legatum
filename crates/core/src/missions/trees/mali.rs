//! Research and sources: `docs/design/missions/mali.md`.
use super::prelude::*;
use crate::types::UnitKind;

pub(super) const TREE: Tree = Tree {
    title: "Gold of the Sahel",
    ambition: "Gold buys armies, iron and learning, but every mine runs dry. How long can trade hold an empire together?",
    missions: [
        [
            Mission {
                name: "Trade down the Niger",
                why: "Swap river grain for distant ore, and a town on the floodplain can grow rich.",
                history: "From about 250 BCE, Djenné-Djenno on the Inland Niger Delta imported iron ore, stone and Saharan copper in exchange for rice, grain and dried fish. Excavations found smelted iron and mud-brick walls, but no royal palace or central king.",
                site: &[River],
                deeds: &[Build(Market), Found(1), Grow(2)],
                prize: Prize::Building { building: Granary },
            },
            Mission {
                name: "Break the Sosso yoke",
                why: "Unite rival chiefs and crush the conqueror who holds your homeland.",
                history: "Around 1235, Sundiata Keita led a coalition of Malinke chiefs against the Sosso king Sumanguru Kanté at Kirina. Both oral epics and later Arab chronicles mark the victory as the founding of the Mali Empire.",
                site: &[Frontier(4)],
                deeds: &[
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Muster {
                        class: Mounted,
                        units: 2,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Cataphract,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Walk the Great Hajj",
                why: "Pour your gold into rival courts along the road, and make the world remember Mali.",
                history: "In 1324, Mansa Musa crossed the Sahara to Cairo and Mecca with a vast royal caravan. Writing twelve years later, the Arab scholar al-Umari reported that his gifts depressed Cairo’s gold price for years, though modern historians debate how long the drop lasted.",
                site: &[Capital],
                deeds: &[GreatDeed, Voyage(10)],
                prize: Prize::Building {
                    building: University,
                },
            },
            Mission {
                name: "Ride to Gao",
                why: "Push downriver with heavy horsemen and bring the eastern trade hubs under Niani.",
                history: "Under Mansa Musa and his successors, Malian armies brought Gao and Timbuktu into the empire’s orbit, linking the goldfields of Bambuk and Buré to trans-Saharan routes. Mounted warriors armed with imported horses and iron spears guarded the northern frontier.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::River,
                        cities: 1,
                        terms: Terms::Keep,
                    },
                    Rout {
                        units: 2,
                        by: Some(Mounted),
                        place: Place::Anywhere,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Knight,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Copy the Sankore books",
                why: "Spend trade wealth on scholars and manuscripts, and turn a caravan town into a beacon.",
                history: "During the fifteenth and sixteenth centuries, Timbuktu’s Sankore mosque and teaching circles drew scholars from across West and North Africa. Families built private libraries of astronomy, law and history, funded by merchants trading gold, salt, copper and books.",
                site: &[Provincial],
                deeds: &[Build(University), Wonder(None)],
                prize: Prize::Gold { amount: 500 },
            },
            Mission {
                name: "Claim the desert salt",
                why: "Salt from the Sahara buys gold in the south. Force a rival to pay you in scarce goods.",
                history: "Salt slabs mined at Taghaza in the northern Sahara were vital to trade along the Niger. Throughout the sixteenth century, West African rulers and Moroccan sultans fought over the mines and their tolls, seeking reliable supplies across the desert.",
                site: &[Frontier(5)],
                deeds: &[Concession(Want::Resource), Tour(2)],
                prize: Prize::Units {
                    unit: UnitKind::Cuirassier,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Answer the muskets",
                why: "Gunpowder broke the old savannah empires. Arm your own ranks and strike into rival land.",
                history: "In 1591, a Moroccan force using muskets routed the Songhai army at Tondibi and took Timbuktu and Gao. Later, the Bamana state of Ségou rebuilt river power along the Niger, adopting firearms and defending its fortresses against rivals.",
                site: &[Provincial],
                deeds: &[
                    Rout {
                        units: 3,
                        by: Some(Ranged),
                        place: Place::TheirLand,
                    },
                    Build(Bank),
                ],
                prize: Prize::Units {
                    unit: UnitKind::Rifleman,
                    count: 2,
                },
            },
            Mission {
                name: "Hold the Ségou river",
                why: "Fortify a provincial river town and keep its trade road open to the capital.",
                history: "Founded along the Niger in the seventeenth century and expanded by Mamari Kulibali, the Bamana state of Ségou became a major trading and political power. Its canoes, garrisons and fortified towns held the middle Niger until 1861.",
                site: &[Distant(6)],
                deeds: &[Fortify(2), Road, Gift(300)],
                prize: Prize::Building { building: Bank },
            },
        ],
        [
            Mission {
                name: "Defend Sikasso’s wall",
                why: "Stand behind earthen ramparts against modern guns and drive the raiders back.",
                history: "In 1887 and 1888, Kenedougou’s king Tieba Traoré held Sikasso’s earthen walls against Samory Touré’s siege with French support. Ten years later, his successor Babemba Traoré defied French colonial forces until their artillery breached the city in 1898.",
                site: &[Frontier(5)],
                deeds: &[
                    Fortify(2),
                    Rout {
                        units: 3,
                        by: Some(Melee),
                        place: Place::Home,
                    },
                ],
                prize: Prize::Units {
                    unit: UnitKind::TrenchInfantry,
                    count: 2,
                },
            },
            Mission {
                name: "Lay the Niger rail",
                why: "Link the interior to the wider world by rail so heavy goods reach your factories.",
                history: "In 1904, the Kayes to Koulikoro railway reached Bamako under French colonial rule, built largely with forced African labour. Joined to Dakar in 1924, the line carried groundnuts, cotton and later organised African railway workers across West Africa.",
                site: &[Provincial],
                deeds: &[Link(3), Build(Factory), Work(Gold, 6)],
                prize: Prize::Gold { amount: 900 },
            },
        ],
        [
            Mission {
                name: "March to distant fronts",
                why: "Send hardened soldiers far from home to fight alongside allies in foreign wars.",
                history: "During both World Wars, French Sudan, modern Mali, supplied thousands of conscripted Tirailleurs sénégalais who fought in Europe and Africa. Many veterans returned home after 1945 demanding equal rights and self-rule.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Largest,
                        cities: 1,
                        terms: Terms::Return,
                    },
                    Abroad { units: 2, turns: 4 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::Infantry,
                    count: 2,
                },
            },
            Mission {
                name: "Divert the Niger floods",
                why: "Channel river water into dry plains so your cities feed themselves without imports.",
                history: "Between 1934 and 1945, colonial authorities built the Markala dam across the Niger using forced labour to irrigate the dry northern plains for cotton. After independence, Malian farmers turned the Office du Niger into the country’s main rice bowl.",
                site: &[Small(9)],
                deeds: &[Improve(Farm, 4), Work(Food, 6), Grow(2)],
                prize: Prize::Building {
                    building: StockExchange,
                },
            },
        ],
        [
            Mission {
                name: "Proclaim the Republic",
                why: "Stand on your own feet with strong institutions, roads and a deep public purse.",
                history: "After the brief Mali Federation with Senegal broke apart, Modibo Keita proclaimed the independent Republic of Mali on 22 September 1960. The new republic took the medieval empire’s name and built state schools, farms and a national currency.",
                site: &[Provincial],
                deeds: &[Build(StockExchange), Link(3), Grow(2)],
                prize: Prize::Building {
                    building: ResearchLab,
                },
            },
            Mission {
                name: "Smuggle the manuscripts",
                why: "Defend your scholars’ city and retake lost ground before irreplaceable records burn.",
                history: "When armed militants occupied northern Mali in 2012, archivists and local families led by Abdel Kader Haidara smuggled hundreds of thousands of Timbuktu manuscripts south to Bamako in metal trunks by boat, donkey cart and truck before liberation in 2013.",
                site: &[Provincial],
                deeds: &[
                    Take {
                        aim: Aim::Lost,
                        cities: 1,
                        terms: Terms::Taken,
                    },
                    Garrison { units: 3, turns: 5 },
                ],
                prize: Prize::Units {
                    unit: UnitKind::MainBattleTank,
                    count: 2,
                },
            },
        ],
        [
            Mission {
                name: "Guard the Sahel routes",
                why: "Secure the northern desert corridors with modern arms and coalition partners.",
                history: "Across the arid Sahel, modern Mali’s northern towns sit on ancient caravan routes linking West Africa to the Mediterranean. Protecting those roads and cities requires rapid mobile forces, regional alliances and steady logistics far from the capital.",
                site: &[Distant(7)],
                deeds: &[
                    Take {
                        aim: Aim::Nearest,
                        cities: 1,
                        terms: Terms::Hold(3),
                    },
                    Friends(2),
                ],
                prize: Prize::Units {
                    unit: UnitKind::CombatDrone,
                    count: 2,
                },
            },
            Mission {
                name: "Grow the Sahel green",
                why: "Turn desert sun and restored land into lasting wealth that outlives every mine.",
                history: "Joined by the African Union’s Great Green Wall and the 50-megawatt Kita Solar Power Station, operating since 2020, modern Malian communities are restoring degraded Sahel farmland and turning sunlight into power that never runs dry.",
                site: &[Provincial],
                deeds: &[Improve(Farm, 5), Build(Supermarket), Work(Science, 6)],
                prize: Prize::Gold { amount: 3_000 },
            },
        ],
    ],
};
