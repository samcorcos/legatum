import SwiftUI

// The city page (plans/native-client.md, Phase 2b): one of your cities, every figure with its sources on a tap
// (pillar 5), what it makes, buying a tile, and Change production in the bottom-right slot. The session sends it
// as the snapshot's `city_page` while it is open (crates/native/src/city.rs).

struct CityPage: Decodable {
    let id: UInt32
    let name: String
    let capital: Bool
    let population: Int
    let yields: [YieldLine]
    let growth: CityGrowth
    let making: CityMaking?
    let then: [String]
    let defence: CityDefence
    let buildings: [CityBuilt]
    /// None for an empire with no Gold.
    let tiles: TileBuy?
}

/// One yield per turn and the sources that add up to it (`YieldLine` in crates/client/src/city.rs).
struct YieldLine: Decodable {
    let key: String
    let name: String
    let value: Int
    let bad: Bool
    let tip: String
    let parts: [YieldPart]
    let totalLabel: String
}

struct YieldPart: Decodable {
    let label: String
    let amount: Int
}

struct CityGrowth: Decodable {
    let line: String
    let tip: String
    let stored: Int
    let needed: Int
    let bad: Bool
}

struct CityMaking: Decodable {
    let name: String
    let stored: Int
    /// None for a project, which runs until changed.
    let cost: Int?
    let turns: Int?
}

struct CityDefence: Decodable {
    let hp: Int
    let maxHp: Int
    let strength: Int
    let walls: String?
    let wallsHp: Int
    let wallsMaxHp: Int
}

struct CityBuilt: Decodable {
    let name: String
    let idle: String?
}

struct TileBuy: Decodable {
    let gold: Int
    let blocker: String?
    let rows: [TileRow]
}

struct TileRow: Decodable {
    let tile: HexPos
    let what: String
    let price: Int
    let queued: Bool
    let short: String?
}

extension NativeGame {
    func openCity(_ city: UInt32) { send(["m": "open_city", "city": Int(city)]) }
    func closePage() { send(["m": "close_page"]) }
    func buyTile(_ city: UInt32, _ tile: HexPos) {
        send(["m": "buy_tile", "city": Int(city), "tile": ["q": Int(tile.q), "r": Int(tile.r)]])
    }
}

private func signed(_ n: Int) -> String { n > 0 ? "+\(n)" : n < 0 ? "−\(-n)" : "0" }

private func colour(_ key: String) -> Color {
    switch key {
    case "food": return Atlas.good
    case "gold": return Atlas.gold
    case "science": return Atlas.science
    default: return Atlas.ink
    }
}

/// A page over the map: its title and × on top, its rows in the middle, and its one action at the foot's right.
struct CityFrame<Content: View, Foot: View>: View {
    let title: String
    let kicker: String?
    let close: () -> Void
    @ViewBuilder let content: () -> Content
    @ViewBuilder let foot: () -> Foot

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(Atlas.title(24))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                    if let kicker {
                        Text(kicker)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                    }
                }
                Spacer()
                CloseButton(action: close)
            }
            .padding(.leading, 16)
            .padding(.trailing, 4)
            .padding(.top, 4)
            Divider().opacity(0.5)
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    content()
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            foot()
                .padding(.horizontal, 8)
                .padding(.bottom, 4)
        }
        .background(Atlas.paper.ignoresSafeArea())
    }
}

/// A section's heading on a page.
struct PageHeading: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.title(17))
            .foregroundColor(Atlas.ink)
    }
}

/// A thin progress bar (stored of needed).
struct Meter: View {
    let value: Int
    let max: Int
    let colour: Color

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(Atlas.rule.opacity(0.4))
                Capsule()
                    .fill(colour)
                    .frame(width: geo.size.width * CGFloat(min(1, Double(Swift.max(0, value)) / Double(Swift.max(1, max)))))
            }
        }
        .frame(height: 6)
        .accessibilityHidden(true)
    }
}

struct CityPageView: View {
    let page: CityPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    /// The yield whose sources are open.
    @State private var open: String?

    init(page: CityPage, snapshot: Snapshot, game: NativeGame) {
        self.page = page
        self.snapshot = snapshot
        _game = ObservedObject(wrappedValue: game)
    }

    private var picker: PickerSnapshot? {
        guard let picker = snapshot.picker, !picker.isResearch, picker.city == page.id else { return nil }
        return picker
    }

    var body: some View {
        CityFrame(
            title: page.name,
            kicker: "\(page.capital ? "Your capital" : "Your city") · \(page.population) population",
            close: { game.closePage() },
            content: {
                yields
                growth
                production
                if let tiles = page.tiles { buy(tiles) }
                defence
                built
            },
            foot: { foot }
        )
    }

    // MARK: Yields

    private var yields: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                ForEach(page.yields, id: \.key) { line in
                    let selected = open == line.key
                    Button {
                        Feel.select()
                        open = selected ? nil : line.key
                    } label: {
                        VStack(spacing: 2) {
                            Text(line.key == "food" ? signed(line.value) : "\(line.value)")
                                .font(Atlas.number(20))
                                .foregroundColor(line.bad ? Atlas.bad : colour(line.key))
                            Text(line.name)
                                .font(Atlas.body(12))
                                .foregroundColor(Atlas.muted)
                                .lineLimit(1)
                                .minimumScaleFactor(0.8)
                        }
                        .frame(maxWidth: .infinity, minHeight: 56)
                        .background(RoundedRectangle(cornerRadius: 12).fill(selected ? Atlas.vellum : Color.clear))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12)
                                .stroke(selected ? Atlas.ink : Atlas.rule, lineWidth: selected ? 1.5 : 1)
                        )
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .accessibilityLabel("\(line.name) \(line.value)")
                    .accessibilityHint("Shows where it comes from")
                }
            }
            if let key = open, let line = page.yields.first(where: { $0.key == key }) {
                breakdown(line)
            } else {
                Text("Tap a number to see where it comes from.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
        }
    }

    private func breakdown(_ line: YieldLine) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(line.tip)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            ForEach(Array(line.parts.enumerated()), id: \.offset) { _, part in
                HStack(alignment: .firstTextBaseline) {
                    Text(part.label)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 8)
                    Text(signed(part.amount))
                        .font(Atlas.number(14))
                        .foregroundColor(part.amount < 0 ? Atlas.bad : Atlas.ink)
                }
            }
            if !line.parts.isEmpty {
                Divider().opacity(0.6)
                HStack(alignment: .firstTextBaseline) {
                    Text(line.totalLabel)
                        .font(.system(size: 14, weight: .semibold))
                    Spacer()
                    Text(line.key == "food" ? signed(line.value) : "\(line.value)")
                        .font(Atlas.number(15))
                        .foregroundColor(line.bad ? Atlas.bad : Atlas.ink)
                }
                .foregroundColor(Atlas.ink)
            }
        }
        .padding(12)
        .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
    }

    // MARK: Growth and production

    private var growth: some View {
        VStack(alignment: .leading, spacing: 6) {
            PageHeading(text: "Growth")
            Text(page.growth.line)
                .font(.system(size: 16, weight: .semibold))
                .foregroundColor(page.growth.bad ? Atlas.bad : Atlas.ink)
            Meter(value: page.growth.stored, max: page.growth.needed, colour: Atlas.good)
            Text("\(page.growth.stored) of \(page.growth.needed) Food. \(page.growth.tip)")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private var production: some View {
        VStack(alignment: .leading, spacing: 6) {
            PageHeading(text: "Production")
            if let making = page.making {
                Text(making.name)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                if let cost = making.cost {
                    Meter(value: making.stored, max: cost, colour: Atlas.ink)
                    Text(progress(making, cost: cost))
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                } else {
                    Text("Runs until you change it")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
            } else {
                Text("Building nothing: choose what \(page.name) builds")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.accent)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !page.then.isEmpty {
                Text("Then \(page.then.joined(separator: ", "))")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func progress(_ making: CityMaking, cost: Int) -> String {
        let done = "\(making.stored) of \(cost) Production"
        guard let turns = making.turns else { return "\(done) · will not finish at this rate" }
        return "\(done) · \(turns) \(turns == 1 ? "turn" : "turns") left"
    }

    // MARK: Tiles

    private func buy(_ tiles: TileBuy) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            PageHeading(text: "Buy a tile")
            Text(tiles.blocker ?? (tiles.rows.isEmpty ? "No free tile in reach" : "You have \(tiles.gold) Gold. One purchase per city each turn."))
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if tiles.blocker == nil {
                ForEach(Array(tiles.rows.enumerated()), id: \.offset) { _, row in
                    Button {
                        game.buyTile(page.id, row.tile)
                    } label: {
                        HStack(alignment: .center, spacing: 8) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(row.what)
                                    .font(Atlas.body(15))
                                    .foregroundColor(Atlas.ink)
                                if row.queued {
                                    Text("Bought at the end of this turn · tap to cancel")
                                        .font(Atlas.body(12))
                                        .foregroundColor(Atlas.good)
                                } else if let short = row.short {
                                    Text(short)
                                        .font(Atlas.body(12))
                                        .foregroundColor(Atlas.muted)
                                }
                            }
                            Spacer(minLength: 8)
                            if row.queued {
                                Image(systemName: "checkmark")
                                    .foregroundColor(Atlas.good)
                            }
                            Text("\(row.price) Gold")
                                .font(Atlas.number(14))
                                .foregroundColor(Atlas.gold)
                        }
                        .padding(.vertical, 8)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .disabled(row.short != nil && !row.queued)
                    Divider().opacity(0.4)
                }
            }
        }
    }

    // MARK: Defence and buildings

    private var defence: some View {
        VStack(alignment: .leading, spacing: 4) {
            PageHeading(text: "Defence")
            if let walls = page.defence.walls {
                Text("\(walls) \(page.defence.wallsHp) of \(page.defence.wallsMaxHp)")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.ink)
            }
            Text("Health \(page.defence.hp) of \(page.defence.maxHp) · Strength \(page.defence.strength)")
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
        }
    }

    private var built: some View {
        VStack(alignment: .leading, spacing: 4) {
            PageHeading(text: "Built")
            if page.buildings.isEmpty {
                Text("Nothing yet")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
            }
            ForEach(Array(page.buildings.enumerated()), id: \.offset) { _, building in
                HStack(alignment: .firstTextBaseline) {
                    Text(building.name)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.ink)
                    if let idle = building.idle {
                        Text(idle)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.bad)
                    }
                }
            }
        }
    }

    // MARK: Foot

    @ViewBuilder private var foot: some View {
        if let picker {
            PickerSheet(picker: picker, snapshot: snapshot, game: game)
        } else {
            VStack(spacing: 8) {
                if let line = snapshot.notice ?? game.problem {
                    NoticeLine(text: line)
                }
                HStack {
                    Spacer(minLength: 0)
                    Button {
                        game.openProduction(page.id)
                    } label: {
                        Text(page.making == nil ? "Choose production" : "Change production")
                            .frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(game.busy || snapshot.finished)
                }
            }
        }
    }
}
