import SwiftUI

// The economy and empire orders (plans/native-client.md, Phase 2b): buying a city's build with Gold, city automation,
// the faction goal's one-time actions and a broadcast's free technologies, the research goal and the Science
// conversion after the last technology, and Byzantium's Buy a city. The session sends them as the snapshot's
// `economy` (crates/native/src/economy.rs); every price, refusal and rule comes from Rust.

struct EconomySnapshot: Decodable {
    /// The open goal plate.
    let goalPlate: GoalPlateInfo?
    /// The open free-technology page.
    let freeTechs: GoalFreeTechs?
    let researchGoal: Named?
    /// The Science conversion's choices, once every technology is known.
    let conversion: [EconomyConversion]?
    /// The research goal's list, while it is open.
    let goalTechs: [EconomyGoalTech]?
    /// The research goal's painting.
    let researchGoalArt: PictureInfo?
    /// The painting and headline of each technology those two pages list, by its id.
    let techArt: [String: TechArtInfo]?
    /// The open city page's purchase and automation.
    let city: EconomyCity?
    /// Byzantium's open offer for a rival city.
    let cityBuy: EconomyCityBuy?
    /// The rows over the turn button (at most two): a one-time action to take, and the orders queued for the turn's end.
    let strip: [EconomyStripRow]
    /// The open list of queued orders.
    let queued: EconomyQueuedPage?
    /// The faction goal's standing switch (pause the Royal Tomb, reopen the country), from the game menu.
    let goalMenu: String?

    /// One of this module's pages covers the map.
    var pageOpen: Bool { goalPlate != nil || freeTechs != nil || goalTechs != nil || cityBuy != nil || queued != nil }
}

/// A row over the turn button, or of the queued list. `open` and `cancel` are the requests a tap and its × send.
struct EconomyStripRow: Decodable {
    let title: String
    let line: String?
    let vp: Int?
    let queued: Bool
    let open: JSONValue?
    let cancel: JSONValue?
    let cancelLabel: String?
}

struct EconomyQueuedPage: Decodable {
    let title: String
    let rows: [EconomyStripRow]
}

struct GoalPlateInfo: Decodable {
    let kicker: String
    let heading: String
    let button: String
    let gains: [String]
    let costs: [String]
    let notes: [String]
    let rows: [GoalPlateRow]
    let when: String
    let blocker: String?
}

struct GoalPlateRow: Decodable {
    let name: String
    let what: String
    /// "cost", "gain" or "muted".
    let tone: String
}

/// A technology's painting and what it is for ("Unlocks Granary").
struct TechArtInfo: Decodable {
    let picture: PictureInfo
    let line: String?
}

struct GoalFreeTechs: Decodable {
    let from: String
    let target: Int
    let chosen: [String]
    let rows: [GoalFreeTechRow]
    /// Technologies not open yet: one "Later technologies" line.
    let later: Int
}

struct GoalFreeTechRow: Decodable {
    let tech: String
    let name: String
    let era: Int
    let eraName: String
    /// "chosen" or "open".
    let state: String
}

struct EconomyConversion: Decodable {
    let to: String
    let name: String
    let gain: Int
    let chosen: Bool
}

struct EconomyGoalTech: Decodable {
    let tech: String
    let name: String
    let era: Int
    let eraName: String
    let chosen: Bool
}

/// One era's rows, under its heading.
private struct EconomyEra<Row>: Identifiable {
    let id: Int
    let name: String
    var rows: [Row]
}

/// Rows grouped under their era's heading, in the order given.
private func economyEras<Row>(_ rows: [Row], era: (Row) -> Int, name: (Row) -> String) -> [EconomyEra<Row>] {
    var out: [EconomyEra<Row>] = []
    for row in rows {
        if let last = out.indices.last, out[last].id == era(row) {
            out[last].rows.append(row)
        } else {
            out.append(EconomyEra(id: era(row), name: name(row), rows: [row]))
        }
    }
    return out
}

struct EconomyCity: Decodable {
    let city: UInt32
    let buy: EconomyBuyOffer?
    let automated: Bool
}

struct EconomyBuyOffer: Decodable {
    let item: JSONValue
    let name: String
    /// None: never bought (a world wonder).
    let price: Int?
    let gold: Int
    let queued: Bool
    let reason: String?
}

struct EconomyCityBuy: Decodable {
    let city: UInt32
    let name: String
    let owner: String
    let price: Int
    let parts: [EconomyPricePart]
    let free: Int
    let queued: Bool
    let never: Bool
    let reason: String?
}

/// One line of a price: a `[label, amount]` pair.
struct EconomyPricePart: Decodable {
    let label: String
    let amount: Int

    init(from decoder: Decoder) throws {
        var pair = try decoder.unkeyedContainer()
        label = try pair.decode(String.self)
        amount = try pair.decode(Int.self)
    }
}

extension NativeGame {
    /// Buy the city's build at the turn's end, or cancel it (`on` false).
    func buyItem(_ city: UInt32, _ item: JSONValue, on: Bool) {
        send(["m": "buy_item", "city": Int(city), "item": item.any, "on": on])
    }
    func automate(_ city: UInt32, on: Bool) { send(["m": "automate", "city": Int(city), "on": on]) }
    func openGoal(unit: UInt32? = nil) {
        var request: [String: Any] = ["m": "open_goal"]
        if let unit { request["unit"] = Int(unit) }
        send(request)
    }
    func confirmGoal() { send(["m": "confirm_goal"]) }
    /// Send a request the session built (a strip row's open or cancel).
    func economyRequest(_ request: JSONValue) {
        if let request = request.any as? [String: Any] { send(request) }
    }
    func cancelGoal(unit: UInt32? = nil) {
        var request: [String: Any] = ["m": "cancel_goal"]
        if let unit { request["unit"] = Int(unit) }
        send(request)
    }
    func openFreeTechs() { send(["m": "open_free_techs"]) }
    func pickFreeTech(_ tech: String) { send(["m": "pick_free_tech", "tech": tech]) }
    func confirmFreeTechs() { send(["m": "confirm_free_techs"]) }
    func scienceConversion(_ to: String) { send(["m": "science_conversion", "to": to]) }
    func openResearchGoal() { send(["m": "open_research_goal"]) }
    func researchGoal(_ tech: String?) {
        let value: Any = tech.map { $0 as Any } ?? NSNull()
        send(["m": "research_goal", "tech": value])
    }
    func buyCity(_ city: UInt32, on: Bool) { send(["m": "buy_city", "city": Int(city), "on": on]) }
    func closeEconomy() { send(["m": "close_economy"]) }
}

/// A line that says why something can't be done now (refusals only: a success leaves its own trace).
private struct EconomyNotice: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

// MARK: The strip over the turn button

/// The rows over the turn button (at most two, from Rust): the faction goal's one-time action when it can be taken, and
/// the orders queued for the turn's end, each with its ×. Never ink-filled (the turn button keeps that).
struct GoalStrip: View {
    let rows: [EconomyStripRow]
    @ObservedObject var game: NativeGame

    /// Over the turn button only for a one-time action to take or a queued order.
    static func shows(_ rows: [EconomyStripRow]) -> Bool { !rows.isEmpty }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                if index > 0 { RowSeparator() }
                EconomyStripRowView(row: row, game: game)
            }
        }
        .plaque(corner: 14)
    }
}

/// One strip or queued-list row: a tap opens its page; its × cancels the order.
struct EconomyStripRowView: View {
    let row: EconomyStripRow
    @ObservedObject var game: NativeGame

    private var rowContent: some View {
        HStack(spacing: 10) {
            Image(systemName: row.queued ? "checkmark.seal" : "rosette")
                .font(.system(size: 18))
                .foregroundColor(row.queued ? Atlas.good : Atlas.ink)
                .frame(width: 24)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 4) {
                    Text(row.title)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                    if let vp = row.vp {
                        Text("· +\(vp) VP")
                            .font(Atlas.number(13))
                            .foregroundColor(Atlas.gold)
                    }
                }
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                if let line = row.line {
                    Text(line)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 0)
            if row.open != nil {
                Image(systemName: "chevron.right")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
            }
        }
        .padding(.vertical, 8)
        .padding(.leading, 14)
        .padding(.trailing, row.cancel == nil ? 14 : 0)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .contentShape(Rectangle())
    }

    var body: some View {
        HStack(spacing: 8) {
            if let open = row.open {
                Button {
                    Feel.select()
                    game.economyRequest(open)
                } label: { rowContent }
                .buttonStyle(RowStyle())
                .disabled(game.busy)
            } else {
                rowContent.accessibilityElement(children: .combine)
            }
            if let cancel = row.cancel {
                CloseButton(label: row.cancelLabel ?? "Cancel") { game.economyRequest(cancel) }
                    .disabled(game.busy)
            }
        }
    }
}

/// The orders queued for the turn's end (or the veterans retiring), each with its ×.
struct EconomyQueuedPageView: View {
    let page: EconomyQueuedPage
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: page.title, dismiss: .close, onBack: { game.closeEconomy() }) {
            VStack(spacing: 0) {
                ForEach(Array(page.rows.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    EconomyStripRowView(row: row, game: game)
                }
            }
            .rowGroup()
        } dock: {
            Button {
                Feel.select()
                game.closeEconomy()
            } label: {
                Text("Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

// MARK: The goal plate

/// The faction goal's confirm: the question, what it gains and costs, a row per city it touches, and the one filled
/// button bottom right that orders it (off, with the reason above it, when it can't be ordered now).
struct GoalPlateView: View {
    let plate: GoalPlateInfo
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private func line(_ text: String, good: Bool?) -> some View {
        let symbol = good == true ? "arrowtriangle.up.fill" : good == false ? "arrowtriangle.down.fill" : "circle.fill"
        let colour = good == true ? Atlas.good : good == false ? Atlas.bad : Atlas.rule
        let said = good == true ? "Good: " : good == false ? "Bad: " : ""
        return HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: symbol)
                .font(.system(size: good == nil ? 7 : 11))
                .foregroundColor(colour)
                .frame(width: 12)
            Text(text)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(said + text)
    }

    var body: some View {
        PageFrame(title: plate.heading, kicker: plate.kicker, dismiss: .close, onBack: { game.closeEconomy() }) {
            VStack(alignment: .leading, spacing: 10) {
                ForEach(plate.gains, id: \.self) { line($0, good: true) }
                ForEach(plate.costs, id: \.self) { line($0, good: false) }
                ForEach(plate.notes, id: \.self) { line($0, good: nil) }
            }
            if !plate.rows.isEmpty {
                VStack(spacing: 0) {
                    ForEach(Array(plate.rows.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        HStack(alignment: .firstTextBaseline) {
                            Text(row.name)
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundColor(row.tone == "muted" ? Atlas.muted : Atlas.ink)
                            Spacer(minLength: 8)
                            Text(row.what)
                                .font(Atlas.body(14))
                                .foregroundColor(row.tone == "cost" ? Atlas.bad : row.tone == "gain" ? Atlas.good : Atlas.muted)
                                .multilineTextAlignment(.trailing)
                        }
                        .padding(.vertical, 10)
                        .padding(.horizontal, 12)
                        .frame(minHeight: 44)
                        .accessibilityElement(children: .combine)
                    }
                }
                .rowGroup()
            }
            Text(plate.when)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let why = plate.blocker ?? snapshot.notice {
                    EconomyNotice(text: why)
                }
                Button {
                    game.confirmGoal()
                } label: {
                    Text(plate.button).frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(plate.blocker != nil || game.busy)
            }
        }
    }
}

// MARK: Free technologies

/// A technology's name over its headline, in a list the player picks one from.
private struct TechWords: View {
    let name: String
    let line: String?
    /// It can't be picked now.
    var off = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name)
                .font(Atlas.body(16))
                .foregroundColor(off ? Atlas.muted : Atlas.ink)
            if let line {
                Text(line)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// A rival's broadcast (or a captured Athenian city) gives free technologies: pick them, then Take them.
struct GoalFreeTechPage: View {
    let free: GoalFreeTechs
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var title: String {
        free.target == 1 ? "Choose 1 free technology" : "Choose \(free.target) free technologies"
    }

    /// As many as you get are chosen: the rest wait until one is put back.
    private var full: Bool { free.chosen.count >= free.target }

    private func row(_ row: GoalFreeTechRow) -> some View {
        let chosen = row.state == "chosen"
        let art = snapshot.economy?.techArt?[row.tech]
        return Button {
            Feel.select()
            game.pickFreeTech(row.tech)
        } label: {
            HStack(spacing: 10) {
                GamePicture(art?.picture, frame: .plain, dimmed: full && !chosen)
                VStack(alignment: .leading, spacing: 2) {
                    TechWords(name: row.name, line: art?.line, off: full && !chosen)
                    if chosen {
                        // Under the name, which needs the row's width. The selected trait says it to VoiceOver.
                        Label("Chosen", systemImage: "checkmark")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.good)
                            .accessibilityHidden(true)
                    }
                }
                Spacer(minLength: 8)
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(full && !chosen)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    var body: some View {
        PageFrame(title: title, kicker: free.from, dismiss: .close, onBack: { game.closeEconomy() }) {
            Text("Pick a technology you can research now. Each pick can unlock the next.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            ForEach(economyEras(free.rows, era: { $0.era }, name: { $0.eraName })) { era in
                VStack(alignment: .leading, spacing: 6) {
                    SectionHeading(title: era.name)
                    VStack(spacing: 0) {
                        ForEach(Array(era.rows.enumerated()), id: \.offset) { index, tech in
                            if index > 0 { RowSeparator() }
                            row(tech)
                        }
                    }
                    .rowGroup()
                }
            }
            if free.later > 0 {
                HStack {
                    Text("Later technologies")
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                    Spacer(minLength: 8)
                    Text("\(free.later)")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.muted)
                }
                .padding(.horizontal, 12)
                .frame(minHeight: 44)
                .accessibilityElement(children: .combine)
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice = snapshot.notice { EconomyNotice(text: notice) }
                Button {
                    game.confirmFreeTechs()
                } label: {
                    Text(free.chosen.count == 1 ? "Take this technology" : "Take these technologies").frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(free.chosen.isEmpty || game.busy)
            }
        }
    }
}

// MARK: Research extras

/// On the Research page once every technology is known, in place of the list: what half the Science becomes.
struct EconomyConversionPanel: View {
    let options: [EconomyConversion]
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Half your Science now becomes Gold, Food or Production. You can switch each turn.")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: 6) {
                ForEach(options, id: \.to) { option in
                    Button {
                        game.scienceConversion(option.to)
                    } label: {
                        YieldFigure(figure: "+\(option.gain)", unit: option.name.lowercased(), size: 17)
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                        .overlay(
                            RoundedRectangle(cornerRadius: 12)
                                .strokeBorder(option.chosen ? Atlas.ink : Atlas.rule, lineWidth: option.chosen ? 1.5 : 1)
                        )
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .disabled(game.busy)
                    .accessibilityLabel("\(option.name), +\(option.gain) a turn")
                    .accessibilityAddTraits(option.chosen ? .isSelected : [])
                }
            }
        }
    }
}

/// The Research page's last row: the research goal, a later technology research heads for. A tap pushes its page.
struct EconomyResearchGoalRow: View {
    let goal: Named?
    /// Its painting.
    let art: PictureInfo?
    @ObservedObject var game: NativeGame

    var body: some View {
        Button {
            Feel.select()
            game.openResearchGoal()
        } label: {
            HStack(spacing: 10) {
                // The width of the rows' paintings above it, so its words line up with theirs.
                GamePicture(goal == nil ? PictureInfo(art: nil, icon: "milestone-six-techs") : art, frame: .plain)
                VStack(alignment: .leading, spacing: 2) {
                    Text("Research goal")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                    Text(goal?.name ?? "Not set")
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 8)
                Image(systemName: "chevron.right")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(game.busy)
        .accessibilityHint("A later technology your research heads for")
    }
}

/// The research goal: a technology of a later era. When the queue is empty, research heads for it.
struct EconomyResearchGoalPage: View {
    let techs: [EconomyGoalTech]
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private func row(_ tech: EconomyGoalTech) -> some View {
        let art = snapshot.economy?.techArt?[tech.tech]
        return Button {
            game.researchGoal(tech.chosen ? nil : tech.tech)
        } label: {
            HStack(spacing: 10) {
                GamePicture(art?.picture, frame: .plain)
                VStack(alignment: .leading, spacing: 2) {
                    TechWords(name: tech.name, line: art?.line)
                    if tech.chosen {
                        Text("Chosen · Tap to clear")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .accessibilityHidden(true)
                    }
                }
                Spacer(minLength: 8)
                if tech.chosen {
                    // A single choice: the accent check marks it (the selected trait says it to VoiceOver).
                    Image(systemName: "checkmark")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                        .accessibilityHidden(true)
                }
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(game.busy)
        .accessibilityAddTraits(tech.chosen ? .isSelected : [])
        .accessibilityHint(tech.chosen ? "Tap to clear" : "")
    }

    var body: some View {
        PageFrame(title: "Research goal", onBack: { game.closeEconomy() }) {
            Text("When your queue is empty, you research toward this technology: everything it needs, oldest first.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if techs.isEmpty {
                Text("No later technology is left.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            } else {
                ForEach(economyEras(techs, era: { $0.era }, name: { $0.eraName })) { era in
                    VStack(alignment: .leading, spacing: 6) {
                        SectionHeading(title: era.name)
                        VStack(spacing: 0) {
                            ForEach(Array(era.rows.enumerated()), id: \.offset) { index, tech in
                                if index > 0 { RowSeparator() }
                                row(tech)
                            }
                        }
                        .rowGroup()
                    }
                }
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice = snapshot.notice { EconomyNotice(text: notice) }
                Button {
                    Feel.select()
                    game.closeEconomy()
                } label: {
                    Text("All technologies").frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
    }
}

// MARK: The city page

/// On the city page, under its build: buy the build with Gold (its price, or why it can't be bought), and let the
/// city choose its own builds.
struct EconomyCityRows: View {
    let city: EconomyCity
    @ObservedObject var game: NativeGame
    let finished: Bool

    var body: some View {
        VStack(spacing: 0) {
            if let buy = city.buy {
                buyRow(buy)
                RowSeparator()
            }
            Toggle(isOn: Binding(get: { city.automated }, set: { on in
                game.automate(city.city, on: on)
            })) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Automate")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                    Text("Picks a build that grows your economy when the queue is empty")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .tint(Atlas.good)
            .disabled(game.busy || finished)
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(minHeight: 52)
        }
        .rowGroup()
    }

    private func buyRow(_ buy: EconomyBuyOffer) -> some View {
        let off = !buy.queued && buy.reason != nil
        return Button {
            game.buyItem(city.city, buy.item, on: !buy.queued)
        } label: {
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(buy.queued ? "Buying \(buy.name)" : "Buy \(buy.name)")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(off ? Atlas.muted : Atlas.ink)
                    Text(buy.queued ? "At turn end · Tap to cancel" : buy.reason ?? "Finishes at turn end. You have \(buy.gold) Gold.")
                        .font(Atlas.body(12))
                        .foregroundColor(buy.queued ? Atlas.good : Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 8)
                if buy.queued {
                    Image(systemName: "checkmark").foregroundColor(Atlas.good).accessibilityHidden(true)
                }
                if let price = buy.price, !off {
                    // A refusal says the price itself ("Costs 120 Gold. You have 80.").
                    YieldFigure(figure: "\(price)", unit: "gold")
                }
            }
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(off || game.busy || finished)
    }
}

// MARK: Buy a city

/// Byzantium's offer for a rival city: its price and what makes it up, and Buy (or why not) bottom right.
struct EconomyCityBuyPage: View {
    let offer: EconomyCityBuy
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: offer.name, kicker: offer.owner, dismiss: .close, onBack: { game.closeEconomy() }) {
            if offer.never {
                Text("A capital is never for sale.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            } else {
                VStack(alignment: .leading, spacing: 6) {
                    SectionHeading(title: "Price")
                    VStack(spacing: 0) {
                        ForEach(Array(offer.parts.enumerated()), id: \.offset) { index, part in
                            if index > 0 { RowSeparator() }
                            HStack {
                                Text(part.label)
                                    .font(Atlas.body(14))
                                    .foregroundColor(Atlas.ink)
                                    .fixedSize(horizontal: false, vertical: true)
                                Spacer(minLength: 8)
                                Text("\(part.amount)")
                                    .font(Atlas.number(14))
                                    .foregroundColor(Atlas.ink)
                            }
                            .padding(.vertical, 8)
                            .padding(.horizontal, 12)
                            .frame(minHeight: 44)
                        }
                        RowSeparator()
                        HStack {
                            Text("Total")
                                .font(.system(size: 14, weight: .semibold))
                            Spacer()
                            Text("\(offer.price) Gold")
                                .font(Atlas.number(15))
                                .foregroundColor(Atlas.gold)
                        }
                        .padding(.vertical, 8)
                        .padding(.horizontal, 12)
                        .frame(minHeight: 44)
                    }
                    .rowGroup()
                    if offer.queued {
                        // The purchase's trace, with its cancel.
                        HStack(spacing: 8) {
                            Image(systemName: "checkmark.seal")
                                .foregroundColor(Atlas.good)
                                .accessibilityHidden(true)
                            Text("Buying \(offer.name) at turn end")
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundColor(Atlas.good)
                            Spacer(minLength: 0)
                            CloseButton(label: "Cancel buying \(offer.name)") { game.buyCity(offer.city, on: false) }
                                .disabled(game.busy)
                        }
                        .padding(.leading, 12)
                        .frame(minHeight: 52)
                        .rowGroup()
                    } else {
                        Text("The city is yours at turn end.")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if offer.never {
                    backToMap
                } else if offer.queued {
                    backToMap
                } else {
                    if let why = offer.reason ?? snapshot.notice {
                        EconomyNotice(text: why)
                    }
                    Button {
                        game.buyCity(offer.city, on: true)
                    } label: {
                        Text("Buy for \(offer.price) Gold").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(offer.reason != nil || game.busy)
                }
            }
        }
    }

    private var backToMap: some View {
        Button {
            Feel.select()
            game.closeEconomy()
        } label: {
            Text("Back to the map").frame(minWidth: 132)
        }
        .buttonStyle(AtlasButtonStyle(filled: true))
    }
}
