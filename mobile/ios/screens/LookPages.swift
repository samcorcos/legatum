// The cards of what is not yours for the screenshot tour (Pages.swift says what each line holds): a resource's tile, a
// rival's city with its garrison, and a rival's unit.
let lookPages: [TourPage] = [
    TourPage("look-tile", map: true, open: { $0.send(["m": "look", "hex": ["q": 11, "r": 12]]) },
             shown: { $0.snapshot?.look?.tile?.name == "Wheat" }),
    TourPage("look-city", map: true, open: { $0.send(["m": "look_city", "city": 7]) },
             shown: { $0.snapshot?.look?.city?.garrison.isEmpty == false }),
    TourPage("look-unit", map: true, open: { $0.send(["m": "look_unit", "unit": 12]) },
             shown: { $0.snapshot?.look?.unit != nil }),
]
