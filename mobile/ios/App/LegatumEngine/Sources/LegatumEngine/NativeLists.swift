import SwiftUI

// Your cities and your army as lists (plans/native-client.md, Phase 2b), opened from the game menu: what needs you
// first, each row with its one number. A city's row opens its page; a unit's selects it on the map. The session
// sends a list as the snapshot's `cities_page` or `army_page` while it is open (crates/native/src/lists.rs).

struct CitiesPage: Decodable {
    /// "6 cities · 2 need you".
    let summary: String?
    let rows: [CityListRow]
    /// The first row, when its build is left to choose.
    let next: UInt32?
    /// The city whose page was just closed: its row is brought back into view. Nil when it was waiting when opened.
    let at: UInt32?
}

struct CityListRow: Decodable {
    let id: UInt32
    let name: String
    let capital: Bool
    /// What it makes, or why it waits ("Granary", "Granary · No output", "Idle").
    let doing: String
    /// What it makes, painted; nil when it makes nothing.
    let picture: PictureInfo?
    let turns: Int?
    /// It needs you.
    let bad: Bool
    let production: Int
}

struct ArmyPage: Decodable {
    /// "23 units · 4 need orders".
    let summary: String?
    let rows: [ArmyListRow]
    /// You have aircraft, which the list leaves out.
    let aircraft: Bool
    /// The first row, when it needs orders.
    let next: UInt32?
}

struct ArmyListRow: Decodable {
    let id: UInt32
    let picture: PictureInfo?
    let name: String
    /// A veteran's own name.
    let named: String?
    let hp: Int
    let status: String
    /// "In Bern", "2 tiles NE of Bern".
    let place: String?
    let pos: HexPos
    /// It needs orders.
    let waits: Bool
}

extension NativeGame {
    func openCities() { send(["m": "open_cities"]) }
    func openArmy() { send(["m": "open_army"]) }

    /// Close the list and select the unit, with the map centred on it (also when it was already in hand).
    func showUnit(_ row: ArmyListRow) {
        // `Feel.after` answers a change of selection; the unit already in hand changes nothing.
        if snapshot?.selected?.id == row.id { Feel.select() }
        selectUnit(row.id)
        focus(row.pos)
    }
}

/// The game menu's rows for the lists.
struct ListMenuItems: View {
    let game: NativeGame

    var body: some View {
        Button("Cities") { game.openCities() }
        Button("Army") { game.openArmy() }
    }
}

/// The open list, over the map.
struct ListsLayer: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    /// When the list of cities came up.
    @State private var citiesSince = Date.distantPast

    var body: some View {
        if let page = snapshot.citiesPage {
            cities(page)
        } else if let page = snapshot.armyPage {
            army(page)
        }
    }

    // MARK: Cities

    private func cities(_ page: CitiesPage) -> some View {
        ScrollViewReader { scroll in
            citiesPage(page)
                .onAppear {
                    citiesSince = Date()
                    // Once the rows are laid out.
                    if let at = page.at { DispatchQueue.main.async { scroll.scrollTo(at, anchor: .center) } }
                }
        }
    }

    private func citiesPage(_ page: CitiesPage) -> some View {
        PageFrame(title: "Your cities", kicker: page.summary, dismiss: .close, onBack: {
            // The × stands where the city page's Back was: a double tap there must not close the list too.
            if Date().timeIntervalSince(citiesSince) > 0.4 { game.closePage() }
        }) {
            if page.rows.isEmpty {
                note("No cities yet. A Settler founds one.")
            } else {
                LazyVStack(spacing: 0) {
                    ForEach(Array(page.rows.enumerated()), id: \.element.id) { index, row in
                        if index > 0 { RowSeparator() }
                        Button { game.openCity(row.id) } label: { cityRow(row) }
                            .buttonStyle(RowStyle())
                            .accessibilityLabel(spoken(row))
                            .accessibilityHint("Opens the city")
                            .overlay(answered(row.id == page.next))
                    }
                }
                .rowGroup()
            }
        } dock: {
            dock(page.rows.first { $0.id == page.next }.map { row in
                ("Choose production", "Choose production in \(row.name)", { game.openProduction(row.id) })
            })
        }
    }

    private func doing(_ row: CityListRow) -> String {
        guard let turns = row.turns else { return row.doing }
        return "\(row.doing) · \(turns) \(turns == 1 ? "turn" : "turns")"
    }

    private func spoken(_ row: CityListRow) -> String {
        "\(row.name)\(row.capital ? ", your capital" : ""). \(row.bad ? "Needs you: " : "")\(doing(row)). "
            + "\(row.production) Production"
    }

    /// A city that makes nothing has no painting: a red alert when it needs you, else the city's icon.
    @ViewBuilder private func cityPicture(_ row: CityListRow) -> some View {
        if let picture = row.picture {
            GamePicture(picture)
        } else {
            Circle()
                .fill((row.bad ? Atlas.bad : Atlas.rule).opacity(row.bad ? 0.12 : 0.3))
                .frame(width: 40, height: 40)
                .overlay {
                    GameIcon(name: row.bad ? "ui-alert" : "city", size: 18)
                        .foregroundColor(row.bad ? Atlas.bad : Atlas.ink)
                }
                .overlay(Circle().strokeBorder(Atlas.rule, lineWidth: 1))
                .accessibilityHidden(true)
        }
    }

    private func cityRow(_ row: CityListRow) -> some View {
        HStack(alignment: .center, spacing: 8) {
            cityPicture(row)
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 5) {
                    Text(row.name)
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.ink)
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                    if row.capital {
                        HouseStar()
                            .fill(Atlas.gold)
                            .frame(width: 14, height: 14)
                    }
                }
                Text(doing(row))
                    .font(Atlas.body(13))
                    .foregroundColor(row.bad ? Atlas.bad : Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            YieldFigure(figure: "\(row.production)", unit: "production", size: 16)
            opens("chevron.right")
        }
        .listRow()
    }

    // MARK: Army

    private func army(_ page: ArmyPage) -> some View {
        PageFrame(title: "Your army", kicker: page.summary, dismiss: .close, onBack: { game.closePage() }) {
            if page.aircraft {
                note("Aircraft are on their city's page.")
            }
            if page.rows.isEmpty {
                if !page.aircraft { note("No units.") }
            } else {
                // The waiting units come first, so the split keeps the order. One kind alone needs no headings.
                let waiting = page.rows.filter(\.waits), rest = page.rows.filter { !$0.waits }
                if waiting.isEmpty || rest.isEmpty {
                    units(page.rows, next: page.next)
                } else {
                    VStack(alignment: .leading, spacing: 8) {
                        SectionHeading(title: "Need orders")
                        units(waiting, next: page.next)
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        SectionHeading(title: "The rest")
                        units(rest, next: nil)
                    }
                }
            }
        } dock: {
            dock(page.rows.first { $0.id == page.next }.map { row in
                ("Give orders", orders(row), { game.showUnit(row) })
            })
        }
    }

    private func units(_ rows: [ArmyListRow], next: UInt32?) -> some View {
        LazyVStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                if index > 0 { RowSeparator() }
                Button { game.showUnit(row) } label: { unitRow(row) }
                    .buttonStyle(RowStyle())
                    .accessibilityLabel(spoken(row))
                    .accessibilityHint("Selects it on the map")
                    .overlay(answered(row.id == next))
            }
        }
        .rowGroup()
    }

    /// What VoiceOver says for Give orders: which unit, and where it is.
    private func orders(_ row: ArmyListRow) -> String {
        ["Give orders to \(row.named ?? "your \(row.name)")", row.place].compactMap { $0 }.joined(separator: ", ")
    }

    private func status(_ row: ArmyListRow) -> String {
        [row.status, row.place].compactMap { $0 }.joined(separator: " · ")
    }

    private func spoken(_ row: ArmyListRow) -> String {
        "\([row.name, row.named].compactMap { $0 }.joined(separator: ", ")). "
            + "\(row.waits ? "Needs orders: " : "")\(status(row)). Health \(row.hp)"
    }

    private func unitRow(_ row: ArmyListRow) -> some View {
        HStack(alignment: .center, spacing: 8) {
            GamePicture(row.picture)
            VStack(alignment: .leading, spacing: 2) {
                (Text(row.name).foregroundColor(Atlas.ink)
                    + Text(row.named.map { "  \($0)" } ?? "").foregroundColor(Atlas.muted))
                    .font(Atlas.body(16))
                    .fixedSize(horizontal: false, vertical: true)
                Text(status(row))
                    .font(Atlas.body(13))
                    .foregroundColor(row.waits ? Atlas.ink : Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            VStack(alignment: .trailing, spacing: 3) {
                HStack(spacing: 3) {
                    GameIcon(name: "mark-heal", size: 13)
                    Text("\(row.hp)")
                        .font(Atlas.number(13))
                }
                .foregroundColor(Atlas.ink)
                Meter(value: row.hp, max: 100, colour: Atlas.health(Double(row.hp) / 100))
                    .frame(width: 52)
            }
            .fixedSize()
            opens("map")
        }
        .listRow()
    }

    // MARK: Parts

    /// The mark at a row's end that a tap opens something: a page, or the map.
    private func opens(_ symbol: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 13))
            .foregroundColor(Atlas.muted)
            .accessibilityHidden(true)
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .font(Atlas.body(15))
            .foregroundColor(Atlas.muted)
            .fixedSize(horizontal: false, vertical: true)
    }

    /// The accent outline of the one row the dock answers.
    private func answered(_ on: Bool) -> some View {
        RoundedRectangle(cornerRadius: 12)
            .strokeBorder(on && !game.busy ? Atlas.accent : Color.clear, lineWidth: 1)
            .padding(2)
            .allowsHitTesting(false)
    }

    /// The first decision waiting in the list (its words, what VoiceOver says, what it does), else Back to the map.
    private func dock(_ next: (title: String, spoken: String, go: () -> Void)?) -> some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let notice = snapshot.notice ?? game.problem {
                Text(notice)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Button {
                if let next { next.go() } else { game.closePage() }
            } label: {
                Text(next?.title ?? "Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .accessibilityLabel(next?.spoken ?? "Back to the map")
            .disabled(game.busy)
        }
    }
}

private extension View {
    func listRow() -> some View {
        self
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .contentShape(Rectangle())
    }
}
