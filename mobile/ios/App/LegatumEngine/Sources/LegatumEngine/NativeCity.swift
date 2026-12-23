import SwiftUI

// The city page (plans/native-client.md, Phase 2b): one of your cities, every figure with its sources on a tap
// (pillar 5), what it makes, buying a tile, and Change production in the bottom-right slot. The session sends it
// as the snapshot's `city_page` while it is open (crates/native/src/city.rs).

struct CityPage: Decodable {
    let id: UInt32
    /// Opened from the list of cities: closing the page goes back to it.
    let fromList: Bool
    let name: String
    let capital: Bool
    let population: Int
    let yields: [YieldLine]
    let growth: CityGrowth
    let making: CityMaking?
    let then: [String]
    /// Each of those builds' paintings.
    let thenArt: [PictureInfo]?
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
    let picture: PictureInfo?
    /// The yield its people build with: "production", or "food" for Egypt.
    let unit: String
    /// The tile a wonder or an improvement goes on, "Hills (Iron), 2 tiles NE".
    let place: String?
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
    let picture: PictureInfo?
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
    /// What it yields once worked, "2 Production · 1 Food".
    let yields: String
    let price: Int
    let queued: Bool
    let short: String?
}

extension NativeGame {
    func openCity(_ city: UInt32) { send(["m": "open_city", "city": Int(city)]) }
    func closePage() { send(["m": "close_page"]) }
    func buyTile(_ city: UInt32, _ tile: HexPos, on: Bool) {
        send(["m": "buy_tile", "city": Int(city), "tile": ["q": Int(tile.q), "r": Int(tile.r)], "on": on])
    }
}

private func signed(_ n: Int) -> String { n > 0 ? "+\(n)" : n < 0 ? "−\(-n)" : "0" }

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

    /// The production picker for this city, open: a page pushed over the city's.
    private var picker: PickerSnapshot? {
        guard let picker = snapshot.picker, !picker.isResearch, picker.city == page.id else { return nil }
        return picker
    }

    private var notice: String? { snapshot.notice ?? game.problem }

    @Environment(\.accessibilityReduceMotion) var reduceMotion

    var body: some View {
        ZStack {
            if let picker {
                choose(picker)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
            } else {
                city
                    .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.22), value: picker != nil)
    }

    /// The raze control, when this page's city is one you captured.
    private var raze: UnitOrderRaze? {
        snapshot.raze.flatMap { $0.city == page.id ? $0 : nil }
    }

    private var city: some View {
        PageFrame(
            title: page.name,
            kicker: "\(page.capital ? "Your capital" : "Your city") · \(page.population) population",
            dismiss: page.fromList ? .back : .close,
            // Names its city, so a double tap can't close the list behind it too.
            onBack: { game.send(["m": "close_page", "city": Int(page.id)]) }
        ) {
            yields
            growth
            production
            if let economy = snapshot.economy?.city, economy.city == page.id {
                // Buy the build with Gold, and Automate (NativeEconomy.swift).
                EconomyCityRows(city: economy, game: game, finished: snapshot.finished)
            }
            if let tiles = page.tiles { buy(tiles) }
            // A city taken this turn asks about razing first, above its defence.
            if let raze, raze.capturedThisTurn { UnitOrderRazeSection(raze: raze, game: game) }
            defence
            AirCitySection(city: page.id, snapshot: snapshot, game: game)
            built
            if let raze, !raze.capturedThisTurn { UnitOrderRazeSection(raze: raze, game: game) }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice {
                    Text(notice)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                Button {
                    game.openProduction(page.id)
                } label: {
                    Text(page.making == nil ? "Choose production" : "Change production")
                        .frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .advisorRing(game.ringed == "changeProduction")
                .disabled(game.busy || snapshot.finished)
            }
        }
    }

    /// The production picker as a page of its own: back returns to the city, a choice builds and returns.
    private func choose(_ picker: PickerSnapshot) -> some View {
        AdvisedRowReveal(game: game) {
            PageFrame(title: "Choose what \(page.name) builds", onBack: { game.closePicker() }) {
                if let notice {
                    Text(notice)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                }
                PickerList(picker: picker, game: game)
                    .rowGroup()
            } dock: {
                EmptyView()
            }
        }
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
                        // The icon carries the yield's name; the sources a tap opens say it in words.
                        HStack(spacing: 4) {
                            GameIcon(name: "yield-\(line.key)", size: 18)
                            Text(line.key == "food" ? signed(line.value) : "\(line.value)")
                                .font(Atlas.number(20))
                                .lineLimit(1)
                                .minimumScaleFactor(0.7)
                        }
                        .foregroundColor(line.bad ? Atlas.bad : Atlas.yield(line.key))
                        .padding(.horizontal, 4)
                        .frame(maxWidth: .infinity, minHeight: 56)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12)
                                .strokeBorder(selected ? Atlas.ink : Atlas.rule, lineWidth: selected ? 1.5 : 1)
                        )
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(line.name) \(line.value)")
                    .accessibilityHint("Shows where it comes from")
                    .accessibilityAddTraits(selected ? .isSelected : [])
                }
            }
            if let key = open, let line = page.yields.first(where: { $0.key == key }) {
                breakdown(line)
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
                Rectangle().fill(Atlas.rule).frame(height: 1)
                HStack(alignment: .firstTextBaseline) {
                    Text(line.totalLabel)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                    Spacer()
                    Text(line.key == "food" ? signed(line.value) : "\(line.value)")
                        .font(Atlas.number(15))
                        .foregroundColor(line.bad ? Atlas.bad : Atlas.ink)
                }
            }
        }
        .padding(12)
        .rowGroup()
    }

    // MARK: Growth and production

    private var growth: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading(title: "Growth")
            Text(page.growth.line)
                .font(.system(size: 16, weight: .semibold))
                .foregroundColor(page.growth.bad ? Atlas.bad : Atlas.ink)
            Meter(value: page.growth.stored, max: page.growth.needed, colour: Atlas.food)
            Text("\(page.growth.stored) of \(page.growth.needed) Food. \(page.growth.tip)")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private var production: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionHeading(title: "Production")
            if let making = page.making {
                HStack(alignment: .center, spacing: 10) {
                    GamePicture(making.picture)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(making.name)
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        if let place = making.place {
                            Text("On \(place)")
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                if let cost = making.cost {
                    Meter(value: making.stored, max: cost, colour: Atlas.yield(making.unit))
                    Text(progress(making, cost: cost))
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                } else {
                    Text("Runs until you change it")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                }
            } else {
                Text("Building nothing")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.accent)
            }
            ForEach(Array(page.then.prefix(3).enumerated()), id: \.offset) { index, name in
                HStack(spacing: 8) {
                    GamePicture(page.thenArt.flatMap { $0.indices.contains(index) ? $0[index] : nil }, size: 28)
                    Text("Then \(name)")
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            if page.then.count > 3 {
                Text("Then \(page.then.count - 3) more")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
            }
        }
    }

    private func progress(_ making: CityMaking, cost: Int) -> String {
        let done = "\(making.stored) of \(cost) \(making.unit.capitalized)"
        guard let turns = making.turns else { return "\(done) · will not finish at this rate" }
        return "\(done) · \(turns) \(turns == 1 ? "turn" : "turns") left"
    }

    // MARK: Tiles

    private func buy(_ tiles: TileBuy) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Buy a tile")
            Text(tiles.blocker ?? (tiles.rows.isEmpty ? "No free tile in reach" : "You have \(tiles.gold) Gold. One tile per city each turn."))
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if tiles.blocker == nil, !tiles.rows.isEmpty {
                VStack(spacing: 0) {
                    ForEach(Array(tiles.rows.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        tileRow(row)
                    }
                }
                .rowGroup()
            }
        }
    }

    private func tileRow(_ row: TileRow) -> some View {
        let short = row.short != nil && !row.queued
        return Button {
            game.buyTile(page.id, row.tile, on: !row.queued)
        } label: {
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(row.what)
                        .font(Atlas.body(15))
                        .foregroundColor(short ? Atlas.muted : Atlas.ink)
                    YieldFigures(words: row.yields)
                    if row.queued {
                        Text("Buying at turn end · Tap to cancel")
                            .font(Atlas.body(12))
                            .foregroundColor(Atlas.good)
                    } else if let why = row.short {
                        Text(why)
                            .font(Atlas.body(12))
                            .foregroundColor(Atlas.muted)
                    }
                }
                Spacer(minLength: 8)
                if row.queued {
                    Image(systemName: "checkmark")
                        .foregroundColor(Atlas.good)
                }
                YieldFigure(figure: "\(row.price)", unit: "gold", ink: short ? Atlas.muted : nil)
                Image(systemName: "chevron.right")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(short)
    }

    // MARK: Defence and buildings

    /// The bar in front is the headline (#2183): the Walls when the city has them, else its health.
    private var defence: some View {
        let d = page.defence
        return VStack(alignment: .leading, spacing: 6) {
            SectionHeading(title: "Defence")
            if let walls = d.walls {
                HStack(alignment: .center, spacing: 6) {
                    GameIcon(name: "building-walls", size: 18)
                    Text(walls)
                        .font(.system(size: 16, weight: .semibold))
                    Spacer()
                    Text("\(d.wallsHp) of \(d.wallsMaxHp)")
                        .font(Atlas.number(15))
                }
                .foregroundColor(Atlas.ink)
                Meter(value: d.wallsHp, max: d.wallsMaxHp, colour: Atlas.stone)
                Text("Health \(d.hp) of \(d.maxHp) · Strength \(d.strength)")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            } else {
                HStack(alignment: .center, spacing: 6) {
                    GameIcon(name: "building-walls", size: 18)
                    Text("Health")
                        .font(.system(size: 16, weight: .semibold))
                    Spacer()
                    Text("\(d.hp) of \(d.maxHp)")
                        .font(Atlas.number(15))
                }
                .foregroundColor(Atlas.ink)
                Meter(value: d.hp, max: d.maxHp, colour: Atlas.health(Double(d.hp) / Double(max(1, d.maxHp))))
                Text("Strength \(d.strength)")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var built: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Buildings")
            if page.buildings.isEmpty {
                Text("Nothing yet")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
            }
            ForEach(Array(page.buildings.enumerated()), id: \.offset) { _, building in
                HStack(alignment: .center, spacing: 10) {
                    GamePicture(building.picture, size: 36, dimmed: building.idle != nil)
                    Text(building.name)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.ink)
                    if let idle = building.idle {
                        Text(idle)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.bad)
                    }
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
