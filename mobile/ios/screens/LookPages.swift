// The cards of what is not yours for the screenshot tour (Pages.swift says what each line holds). Two saves: a playtest
// game, and `look-cards`, a small staged one (`crates/native/tests/look.rs`, which checks these numbers) with Byzantium at
// War with one empire, at Peace with another and yet to meet a third.
private let cards = "look-cards.current.legatum"
private let enemy = 2
private let town = 4
private let dear = 5
private let archer = 9
private let iron = ["q": 4, "r": 8]
private let deposit = ["q": 5, "r": 5]
private let low = ["q": -1, "r": 12]
private let stranger = ["q": 14, "r": 13]

let lookPages: [TourPage] = [
    TourPage("look-tile", map: true, open: { $0.send(["m": "look", "hex": ["q": 11, "r": 12]]) },
             shown: { $0.snapshot?.look?.tile?.name == "Wheat" && $0.advice == nil && $0.ringed == nil }),
    TourPage("look-city", map: true, open: { $0.send(["m": "look_city", "city": 7]) },
             shown: { $0.snapshot?.look?.city?.garrison.isEmpty == false }),
    TourPage("look-unit", map: true, open: { $0.send(["m": "look_unit", "unit": 12]) },
             shown: { $0.snapshot?.look?.unit != nil }),
    // At War with its Walls up, a garrison and a capital's line, an Archer in hand: the tallest city tray.
    TourPage("look-city-war", save: cards, map: true,
             open: { $0.selectUnit(UInt32(archer)); $0.send(["m": "look_city", "city": enemy]) },
             shown: { $0.snapshot?.look?.city?.attack == "Attack" }),
    // Byzantium's price: to buy, bought this turn, and more than it has.
    TourPage("look-buy", save: cards, map: true, open: { $0.send(["m": "look_city", "city": town]) },
             shown: { $0.snapshot?.look?.city?.buyLeads == true }),
    TourPage("look-buying", save: cards, map: true,
             open: { game in
                 await game.wait { !game.isSettling }
                 game.buyCity(UInt32(town), on: true)
                 game.send(["m": "look_city", "city": town])
             },
             shown: { $0.snapshot?.look?.city?.buy?.queued == true }),
    TourPage("look-buy-dear", save: cards, map: true, open: { $0.send(["m": "look_city", "city": dear]) },
             shown: { $0.snapshot?.look?.city?.buy?.reason != nil }),
    // Iron on a river: the longest tile card, then one that leads with an attack.
    TourPage("look-river", save: cards, map: true, open: { $0.send(["m": "deselect"]); $0.send(["m": "look", "hex": deposit]) },
             shown: { $0.snapshot?.look?.tile?.name == "Iron" && $0.snapshot?.preview == nil }),
    TourPage("look-river-attack", save: cards, map: true,
             open: { $0.selectUnit(UInt32(archer)); $0.send(["m": "look", "hex": iron]) },
             shown: { $0.snapshot?.look?.tile != nil && $0.snapshot?.preview?.attack == true }),
    TourPage("look-low", save: cards, map: true, open: { $0.send(["m": "deselect"]); $0.send(["m": "look", "hex": low]) },
             shown: { $0.snapshot?.look?.tile?.name == "Hills" }),
    // Fogged land of an empire not met: no name, no portrait.
    TourPage("look-stranger", save: cards, map: true, open: { $0.send(["m": "deselect"]); $0.send(["m": "look", "hex": stranger]) },
             shown: { $0.snapshot?.look?.tile?.owner?.text == "An unknown empire" }),
]
