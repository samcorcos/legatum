import SwiftUI

// What a tap or a long press on the map shows of a place that is not yours to order (crates/native/src/look.rs): the
// tile card (the web's `ui/TileCard.tsx`), a rival's or teammate's city (`mobile/trays/CityLookTray.tsx`) and another
// player's unit (`mobile/trays/UnitTray.tsx`). The words and what may be known all come from the session.

/// The open look: at most one of the three.
struct LookSnapshot: Decodable {
    let tile: LookTile?
    let city: LookCity?
    let unit: LookUnit?

    var open: Bool { tile != nil || city != nil || unit != nil }

    /// The look carries the screen's filled button (an attack at hand, else a purchase that can be made).
    var leads: Bool { city?.attack != nil || city?.buyLeads == true }

    /// Which thing is looked at, for the haptic when it changes.
    var id: String? {
        if let tile { return "tile \(tile.hex.q) \(tile.hex.r)" }
        if let city { return "city \(city.city)" }
        return unit.map { "unit \($0.unit)" }
    }
}

/// One line of a card; `tone` is "plain", "muted", "good" or "bad".
struct LookLine: Decodable, Hashable {
    let text: String
    let tone: String
    let icon: String?
}

/// Whose something is, and where you stand with them.
struct LookOwner: Decodable {
    struct Relation: Decodable {
        /// "war", "peace" or "alliance".
        let kind: String
        let text: String
    }

    let text: String
    let faction: String?
    let relation: Relation?
}

/// A city or a unit on the tile, as a row that opens it.
struct LookOccupant: Decodable {
    let city: UInt32?
    let unit: UInt32?
    let own: Bool
    /// A tap on the row opens it.
    let opens: Bool
    let name: String
    let detail: String
}

/// What a row draws: a unit's miniature, or the people whose portrait a city wears.
struct LookRowPicture: Decodable {
    let picture: PictureInfo?
    let faction: String?
}

struct LookTile: Decodable {
    let hex: HexPos
    let name: String
    let kind: String?
    let place: String?
    let picture: PictureInfo?
    let about: [LookLine]
    let terrain: String?
    /// "2 Food · 1 Production"; nil when it gives nothing.
    let yields: String?
    let explored: Bool
    let owner: LookOwner?
    let lines: [LookLine]
    let here: [LookOccupant]
    let rows: [LookRowPicture]
}

struct LookBar: Decodable {
    let now: Int
    let max: Int
}

struct LookCity: Decodable {
    /// Byzantium's price (`CityBuyOffer`).
    struct Buy: Decodable {
        let price: Int
        let queued: Bool
        let never: Bool
        let reason: String?

        /// Opens the offer's page, where it is ordered.
        var words: String { "Buy: \(price.formatted(.number.locale(Locale(identifier: "en_US")))) Gold…" }
    }

    let city: UInt32
    let name: String
    let owner: LookOwner
    let visible: Bool
    let population: Int?
    let strength: Int?
    let health: LookBar?
    let walls: LookBar?
    let wallsName: String
    let wallsBreached: Bool
    let fire: LookLine?
    let line: LookLine?
    /// More on that line, a tap away.
    let why: String?
    let garrison: [LookOccupant]
    let rows: [LookRowPicture]
    /// The owner's colour on paper, "#rrggbb"; nil for an empire not met.
    let ink: String?
    let bounty: String?
    let attack: String?
    let shoot: String?
    let buy: Buy?
    let declareWar: Bool
    let diplomacy: Int?

    var colour: Color? {
        guard let ink, let hex = UInt32(ink.dropFirst(), radix: 16) else { return nil }
        return Color(red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
                     blue: Double(hex & 0xFF) / 255)
    }

    var buyLeads: Bool {
        guard attack == nil, let buy else { return false }
        return !buy.never && !buy.queued && buy.reason == nil
    }
}

struct LookUnit: Decodable {
    let unit: UInt32
    let name: String
    /// What it is, when it has a name of its own.
    let what: String?
    let owner: LookOwner
    let hp: Int
    let tiles: [UnitPageTile]
    let classWords: String
    let classRule: UnitPageClass?
    let rank: String?
    let lines: [LookLine]
    let picture: PictureInfo
}

extension NativeGame {
    /// The height a card's text may take: about 28% of the window (160 pt on the smallest phone).
    var lookRoom: CGFloat { max(90, mapView.bounds.height * 0.28) }

    func closeLook() { send(["m": "close_look"]) }
    func lookAttack(_ city: UInt32) { send(["m": "look_attack", "city": Int(city)]) }
    func lookShoot(_ city: UInt32) { send(["m": "look_shoot", "city": Int(city)]) }
    func lookWar(_ city: UInt32) { send(["m": "look_war", "city": Int(city)]) }
    func openCityBuy(_ city: UInt32) { send(["m": "open_city_buy", "city": Int(city)]) }

    /// A row of a card: yours is selected, anything else opens its own look.
    func look(at row: LookOccupant) {
        if let city = row.city {
            send(["m": "look_city", "city": Int(city)])
        } else if let unit = row.unit {
            send(["m": "look_unit", "unit": Int(unit)])
        }
    }
}

/// The open look, in the tray's place at the foot.
struct LookTray: View {
    let look: LookSnapshot
    /// The move or attack the unit in hand would make on the tile.
    let preview: Preview?
    let game: NativeGame

    var body: some View {
        Group {
            if let tile = look.tile {
                LookTileCard(tile: tile, preview: preview, game: game)
            } else if let city = look.city {
                LookCityCard(city: city, game: game)
            } else if let unit = look.unit {
                LookUnitCard(unit: unit, game: game)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
        // Another card starts at its top, with nothing opened.
        .id(look.id)
    }
}

// MARK: The three cards

private struct LookTileCard: View {
    let tile: LookTile
    let preview: Preview?
    @ObservedObject var game: NativeGame
    /// With a preview the tile is reference, so it is folded (the web's `touch-tile-details`).
    @State private var details = false

    private var kicker: String? {
        let parts = [tile.kind, tile.place].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            LookHead(title: tile.name, kicker: kicker, relation: nil, close: { game.closeLook() }) {
                if let picture = tile.picture { GamePicture(picture, size: preview == nil ? 48 : 36, frame: .plain) }
            }
            if let preview {
                LookPreview(preview: preview, game: game)
                Button {
                    Feel.select()
                    details.toggle()
                } label: {
                    HStack {
                        Text("Tile details")
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                        Spacer(minLength: 0)
                        Image(systemName: details ? "chevron.up" : "chevron.down")
                            .font(Atlas.body(12))
                            .foregroundColor(Atlas.muted)
                    }
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(.trailing, 10)
                .accessibilityHint(details ? "Hides them" : "Shows them")
                if details { LookScroll(most: 90) { facts } }
            } else {
                LookScroll(most: game.lookRoom) { facts }
                if let lens = game.snapshot?.lens, lens.settle {
                    SettleTrayKey(lens: lens)
                        .padding(.trailing, 10)
                }
            }
        }
    }

    private var facts: some View {
        VStack(alignment: .leading, spacing: 8) {
            LookLines(lines: tile.about)
            if tile.explored {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    if let terrain = tile.terrain {
                        Text(terrain)
                            .font(Atlas.title(15))
                            .foregroundColor(Atlas.ink)
                    }
                    if let yields = tile.yields {
                        YieldFigures(words: yields)
                    } else {
                        Text("No yield")
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                    }
                }
            }
            if let owner = tile.owner {
                HStack(spacing: 8) {
                    if let faction = owner.faction { PeoplePortrait(faction: faction, size: 24) }
                    LookOwnerLine(owner: owner)
                }
            }
            LookLines(lines: tile.lines)
            LookRows(rows: tile.here, pictures: tile.rows, game: game)
        }
    }
}

/// What the unit in hand would do on the tile, with the button that orders it (the web's Confirm on a held tile).
private struct LookPreview: View {
    let preview: Preview
    @ObservedObject var game: NativeGame

    private var verb: String {
        preview.forecast?.verb ?? (preview.ranged == true ? "Ranged Attack" : preview.attack ? "Attack" : "Move")
    }

    /// Nil when the forecast says it itself.
    private var when: String? {
        if preview.working == true { return "Working out the fight…" }
        if preview.forecast?.line != nil { return nil }
        if preview.ranged == true { return "Fires this turn" }
        if preview.turns <= 1 { return preview.attack ? "Attacks this turn" : "Arrives this turn" }
        return "\(preview.attack ? "Reaches it in" : "Takes") \(preview.turns) turns"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let forecast = preview.forecast { ForecastRows(forecast: forecast) }
            if let risk = preview.riskText {
                Text(risk)
                    .font(Atlas.body(13))
                    .foregroundColor(preview.riskCalm == true ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
            }
            HStack(spacing: 10) {
                if let when {
                    Text(when)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
                Button { game.confirm(preview) } label: {
                    Text(verb).frame(minWidth: 100)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(game.busy || preview.working == true)
            }
        }
        .padding(.trailing, 10)
    }
}

private struct LookCityCard: View {
    let city: LookCity
    @ObservedObject var game: NativeGame
    @State private var explained = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            LookHead(title: city.name, kicker: city.owner.text, relation: city.owner.relation, close: { game.closeLook() }) {
                PeoplePortrait(faction: city.owner.faction, size: 44)
                    .overlay(Circle().strokeBorder(city.colour ?? .clear, lineWidth: 3))
            }
            LookScroll(most: game.lookRoom) {
                VStack(alignment: .leading, spacing: 8) {
                    if city.visible { figures }
                    if let line = city.line { pressing(line) }
                    if explained, let why = city.why {
                        LookLines(lines: [LookLine(text: why, tone: "muted", icon: nil)])
                    }
                    if let fire = city.fire { LookLines(lines: [fire]) }
                    if let bounty = city.bounty {
                        LookLines(lines: [LookLine(text: bounty, tone: "good", icon: "yield-gold")])
                    }
                    LookRows(rows: city.garrison, pictures: city.rows, game: game)
                }
            }
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
            buttons
        }
    }

    /// Two short rows: population and strength, then the Walls and the health.
    private var figures: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 18) {
                if let population = city.population {
                    LookFigure(icon: "city", value: "\(population)", word: "population")
                }
                if let strength = city.strength {
                    LookFigure(icon: "fortify", value: "\(strength)", word: "strength")
                }
            }
            HStack(spacing: 14) {
                if let walls = city.walls {
                    LookMeter(icon: "building-walls", label: city.wallsName, bar: walls, colour: Atlas.stone)
                } else if city.wallsBreached {
                    LookLines(lines: [LookLine(text: "Walls breached", tone: "plain", icon: "building-walls")])
                }
                if let health = city.health {
                    LookMeter(icon: "mark-heal", label: "Health", bar: health,
                              colour: Atlas.health(Double(health.now) / Double(max(1, health.max))))
                }
            }
        }
    }

    /// The line that matters most; with more to say, a tap says it.
    @ViewBuilder private func pressing(_ line: LookLine) -> some View {
        if city.why == nil {
            LookLines(lines: [line])
        } else {
            Button {
                Feel.select()
                explained.toggle()
            } label: {
                HStack(alignment: .center, spacing: 6) {
                    LookLines(lines: [line])
                    Spacer(minLength: 0)
                    Image(systemName: explained ? "chevron.up" : "chevron.down")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint(explained ? "Hides the reason" : "Says why")
        }
    }

    private var quietBuy: Bool { city.buy.map { !$0.never && !$0.queued } == true && !city.buyLeads }

    /// The quiet buttons two to a row, then the one that leads at the bottom right. Buying has a row of its own.
    private var buttons: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if city.buy?.queued == true {
                Button { game.buyCity(city.city, on: false) } label: { Text("Cancel buying").frame(maxWidth: .infinity) }
                    .buttonStyle(AtlasButtonStyle())
            }
            if quietBuy, let buy = city.buy {
                VStack(alignment: .leading, spacing: 4) {
                    Button { game.openCityBuy(city.city) } label: { Text(buy.words).frame(maxWidth: .infinity) }
                        .buttonStyle(AtlasButtonStyle())
                        .disabled(buy.reason != nil)
                        .accessibilityValue(buy.reason ?? "")
                    if let reason = buy.reason {
                        LookLines(lines: [LookLine(text: reason, tone: "muted", icon: nil)])
                            .accessibilityHidden(true)
                    }
                }
            }
            let quiet = quietButtons
            ForEach(Array(stride(from: 0, to: quiet.count, by: 2)), id: \.self) { i in
                HStack(spacing: 8) {
                    ForEach(quiet[i..<min(i + 2, quiet.count)], id: \.label) { button in
                        Button(action: button.act) { Text(button.label).frame(maxWidth: .infinity) }
                            .buttonStyle(AtlasButtonStyle())
                    }
                }
            }
            if let attack = city.attack {
                Button { game.lookAttack(city.city) } label: { Text(attack).frame(minWidth: 132) }
                    .buttonStyle(AtlasButtonStyle(filled: true))
            } else if city.buyLeads, let buy = city.buy {
                Button { game.openCityBuy(city.city) } label: {
                    Text(buy.words).frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
        .padding(.trailing, 10)
        .disabled(game.busy)
    }

    private struct Quiet {
        let label: String
        let act: () -> Void
    }

    private var quietButtons: [Quiet] {
        var out: [Quiet] = []
        if let team = city.diplomacy { out.append(Quiet(label: "Diplomacy") { game.openEmpire(team) }) }
        if city.declareWar { out.append(Quiet(label: "Declare War…") { game.lookWar(city.city) }) }
        if let shoot = city.shoot { out.append(Quiet(label: shoot) { game.lookShoot(city.city) }) }
        return out
    }
}

private struct LookUnitCard: View {
    let unit: LookUnit
    @ObservedObject var game: NativeGame
    /// What its class does in a fight, a tap away.
    @State private var explained = false

    private var about: some View {
        Text([unit.classWords, unit.rank].compactMap { $0 }.joined(separator: " · "))
            .font(Atlas.body(14))
            .foregroundColor(Atlas.muted)
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
    }

    private var kicker: String { [unit.what, unit.owner.text].compactMap { $0 }.joined(separator: " · ") }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            LookHead(title: unit.name, kicker: kicker, relation: unit.owner.relation, close: { game.closeLook() }) {
                GamePicture(unit.picture, size: 60, frame: .plain)
            }
            LookScroll(most: game.lookRoom) {
                VStack(alignment: .leading, spacing: 8) {
                    LookMeter(icon: "mark-heal", label: "Health", bar: LookBar(now: unit.hp, max: 100),
                              colour: Atlas.health(Double(unit.hp) / 100))
                    HStack(spacing: 18) {
                        ForEach(unit.tiles.filter { $0.key != "health" }, id: \.key) { tile in
                            LookFigure(value: tile.value, word: tile.word, bad: tile.bad)
                                .accessibilityLabel(tile.tip)
                        }
                    }
                    if let rule = unit.classRule {
                        Button {
                            Feel.select()
                            explained.toggle()
                        } label: {
                            HStack(spacing: 6) {
                                about
                                Image(systemName: explained ? "chevron.up" : "chevron.down")
                                    .font(Atlas.body(12))
                                    .foregroundColor(Atlas.muted)
                                Spacer(minLength: 0)
                            }
                            .frame(minHeight: 44)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityHint(explained ? "Hides its rule" : "Says what it beats")
                        if explained { LookLines(lines: [LookLine(text: rule.rule, tone: "plain", icon: nil)]) }
                    } else {
                        about
                    }
                    LookLines(lines: unit.lines)
                }
            }
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
                    .padding(.trailing, 10)
            }
        }
    }
}

// MARK: The parts

/// A card's picture, name, whose it is and its ×.
private struct LookHead<Picture: View>: View {
    let title: String
    let kicker: String?
    let relation: LookOwner.Relation?
    let close: () -> Void
    @ViewBuilder let picture: () -> Picture

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            picture()
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                if let kicker { LookOwnerLine(owner: LookOwner(text: kicker, faction: nil, relation: relation)) }
            }
            .padding(.top, 4)
            Spacer(minLength: 0)
            CloseButton(action: close)
        }
        .padding(.top, 8)
    }
}

/// "Rome · War", the relation in its colour.
private struct LookOwnerLine: View {
    let owner: LookOwner

    private var colour: Color {
        switch owner.relation?.kind {
        case "war": return Atlas.bad
        case "alliance": return Atlas.good
        default: return Atlas.muted
        }
    }

    var body: some View {
        (Text(owner.text).foregroundColor(Atlas.muted)
            + Text(owner.relation.map { " · \($0.text)" } ?? "").foregroundColor(colour))
            .font(Atlas.body(14))
            .fixedSize(horizontal: false, vertical: true)
    }
}

private struct LookLines: View {
    let lines: [LookLine]

    private func colour(_ tone: String) -> Color {
        switch tone {
        case "bad": return Atlas.bad
        case "good": return Atlas.good
        case "muted": return Atlas.muted
        default: return Atlas.ink
        }
    }

    var body: some View {
        ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                if let icon = line.icon {
                    GameIcon(name: icon, size: 15)
                        .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 2 }
                }
                Text(line.text)
                    .font(Atlas.body(14))
                    .fixedSize(horizontal: false, vertical: true)
            }
            .foregroundColor(colour(line.tone))
        }
    }
}

/// "28 strength".
private struct LookFigure: View {
    var icon: String?
    let value: String
    let word: String
    var bad = false

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 4) {
            if let icon {
                GameIcon(name: icon, size: 14)
                    .foregroundColor(Atlas.muted)
                    .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 2 }
            }
            Text(value)
                .font(Atlas.number(16))
                .foregroundColor(bad ? Atlas.bad : Atlas.ink)
            Text(word)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
        }
        .fixedSize()
        .accessibilityElement(children: .combine)
    }
}

/// Its icon, a bar and the figure; VoiceOver says the word.
private struct LookMeter: View {
    let icon: String
    let label: String
    let bar: LookBar
    let colour: Color

    var body: some View {
        HStack(spacing: 6) {
            GameIcon(name: icon, size: 15)
                .foregroundColor(Atlas.muted)
            Meter(value: bar.now, max: bar.max, colour: colour)
            Text(bar.now == bar.max ? "\(bar.now)" : "\(bar.now) of \(bar.max)")
                .font(Atlas.number(13))
                .foregroundColor(Atlas.ink)
                .fixedSize()
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(label) \(bar.now) of \(bar.max)")
    }
}

/// What stands on the tile; a tap opens it, or selects it when it is yours.
private struct LookRows: View {
    let rows: [LookOccupant]
    let pictures: [LookRowPicture]
    let game: NativeGame

    var body: some View {
        if !rows.isEmpty {
            VStack(spacing: 0) {
                ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                    if i > 0 { RowSeparator() }
                    Button { game.look(at: row) } label: {
                        HStack(spacing: 10) {
                            if i < pictures.count { picture(pictures[i]) }
                            VStack(alignment: .leading, spacing: 2) {
                                Text(row.name)
                                    .font(Atlas.title(15))
                                    .foregroundColor(Atlas.ink)
                                Text(row.detail)
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.muted)
                            }
                            .multilineTextAlignment(.leading)
                            .fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 0)
                            if row.opens {
                                Image(systemName: "chevron.right")
                                    .font(Atlas.body(12))
                                    .foregroundColor(Atlas.muted)
                            }
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .frame(minHeight: 48)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .allowsHitTesting(row.opens)
                    .accessibilityRemoveTraits(row.opens ? [] : .isButton)
                    .accessibilityHint(!row.opens ? "" : row.own ? "Selects it" : "Shows it")
                }
            }
            .rowGroup()
        }
    }

    @ViewBuilder private func picture(_ of: LookRowPicture) -> some View {
        if let picture = of.picture {
            GamePicture(picture, size: 36)
        } else {
            PeoplePortrait(faction: of.faction, size: 36)
        }
    }
}

private struct LookHeightKey: PreferenceKey {
    static let defaultValue: CGFloat = 0

    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// As tall as what is in it, up to `most`, which leaves the map in view and the turn row on the screen; past that it
/// scrolls.
private struct LookScroll<Content: View>: View {
    let most: CGFloat
    @ViewBuilder let content: () -> Content
    @State private var height: CGFloat = 0

    var body: some View {
        ScrollView {
            content()
                .padding(.trailing, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(GeometryReader { geo in
                    Color.clear.preference(key: LookHeightKey.self, value: geo.size.height)
                })
        }
        .frame(height: min(max(height, 1), most))
        .onPreferenceChange(LookHeightKey.self) { height = $0 }
    }
}
