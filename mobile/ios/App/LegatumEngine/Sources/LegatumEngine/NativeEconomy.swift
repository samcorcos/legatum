import SwiftUI

// The economy and empire orders (plans/native-client.md, Phase 2b): buying a city's build with Gold, city automation,
// the faction goal's one-time actions and a broadcast's free technologies, the research goal and the Science
// conversion after the last technology, and Byzantium's Buy a city. The session sends them as the snapshot's
// `economy` (crates/native/src/economy.rs); every price, refusal and rule comes from Rust.

struct EconomySnapshot: Decodable {
    /// The faction goal's row (the goal button over the turn button).
    let goal: GoalRowInfo?
    /// The open goal plate.
    let goalPlate: GoalPlateInfo?
    /// The open free-technology page.
    let freeTechs: GoalFreeTechs?
    let researchGoal: Named?
    /// The Science conversion's choices, once every technology is known.
    let conversion: [EconomyConversion]?
    /// The research goal's list, while it is open.
    let goalTechs: [EconomyGoalTech]?
    /// The open city page's purchase and automation.
    let city: EconomyCity?
    /// Byzantium's open offer for a rival city.
    let cityBuy: EconomyCityBuy?

    /// One of this module's pages covers the map.
    var pageOpen: Bool { goalPlate != nil || freeTechs != nil || goalTechs != nil || cityBuy != nil }
}

/// The faction goal's row (`GoalRow`, tagged by `type`: "action", "standing" or "retire").
struct GoalRowInfo: Decodable {
    let type: String
    let goalName: String
    let vp: Int
    // An action.
    let label: String?
    let scores: Bool?
    let ordered: Bool?
    let why: String?
    let progress: String?
    // Standing.
    let held: Bool?
    let line: String?
    let at: HexPos?
    // Retire.
    let unit: UInt32?
    let again: Bool?
    let retired: Int?
    let target: Int?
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

struct GoalFreeTechs: Decodable {
    let from: String
    let target: Int
    let chosen: [String]
    let ordered: Bool
    let rows: [GoalFreeTechRow]
}

struct GoalFreeTechRow: Decodable {
    let tech: String
    let name: String
    let era: Int
    /// "chosen", "open" or "blocked".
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
    let chosen: Bool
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
    func buyItem(_ city: UInt32, _ item: JSONValue) { send(["m": "buy_item", "city": Int(city), "item": item.any]) }
    func automate(_ city: UInt32, on: Bool) { send(["m": "automate", "city": Int(city), "on": on]) }
    func openGoal(unit: UInt32? = nil) {
        var request: [String: Any] = ["m": "open_goal"]
        if let unit { request["unit"] = Int(unit) }
        send(request)
    }
    func confirmGoal() { send(["m": "confirm_goal"]) }
    func cancelGoal() { send(["m": "cancel_goal"]) }
    func openFreeTechs() { send(["m": "open_free_techs"]) }
    func pickFreeTech(_ tech: String) { send(["m": "pick_free_tech", "tech": tech]) }
    func confirmFreeTechs() { send(["m": "confirm_free_techs"]) }
    func scienceConversion(_ to: String) { send(["m": "science_conversion", "to": to]) }
    func openResearchGoal() { send(["m": "open_research_goal"]) }
    func researchGoal(_ tech: String?) {
        let value: Any = tech.map { $0 as Any } ?? NSNull()
        send(["m": "research_goal", "tech": value])
    }
    func buyCity(_ city: UInt32) { send(["m": "buy_city", "city": Int(city)]) }
    func closeEconomy() { send(["m": "close_economy"]) }
}

/// A line that says why something can't be done now, or what the last tap did.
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

// MARK: The goal on the foot

/// The faction goal's row over the turn button: its action and what it scores, or what is ordered (with Cancel), or
/// why it can't be taken yet. A tap opens its plate; it is never ink-filled (the turn button keeps that).
struct GoalStrip: View {
    let row: GoalRowInfo
    @ObservedObject var game: NativeGame

    private var title: String {
        switch row.type {
        case "standing": return row.goalName
        case "retire": return row.again == true ? "Retire another veteran" : "Retire a veteran"
        default: return row.ordered == true ? "\(row.label ?? row.goalName) ordered" : (row.label ?? row.goalName)
        }
    }

    private var line: String {
        switch row.type {
        case "standing": return row.line ?? ""
        case "retire":
            if row.unit == nil, let why = row.why { return why }
            return "\(row.retired ?? 0) of \(row.target ?? 0) veterans retired"
        default:
            if row.ordered == true { return "Happens when the turn ends" }
            return row.why ?? row.progress ?? "\(row.goalName): your faction goal"
        }
    }

    /// The row can be tapped: an action not yet ordered and not blocked, a veteran ready, or a standing goal's place.
    private var tappable: Bool {
        if game.busy { return false }
        switch row.type {
        case "standing": return row.at != nil
        case "retire": return row.unit != nil
        default: return row.ordered != true && row.why == nil
        }
    }

    private var scores: Bool { row.type != "action" || row.scores == true }

    var body: some View {
        HStack(spacing: 8) {
            Button {
                Feel.select()
                if row.type == "standing", let at = row.at {
                    game.focus(at)
                } else if row.type == "retire" {
                    game.openGoal(unit: row.unit)
                } else {
                    game.openGoal()
                }
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: row.ordered == true || row.held == true ? "checkmark.seal" : "rosette")
                        .font(.system(size: 18))
                        .foregroundColor(row.ordered == true || row.held == true ? Atlas.good : Atlas.ink)
                        .frame(width: 24)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 4) {
                            Text(title)
                                .font(.system(size: 15, weight: .semibold))
                                .foregroundColor(Atlas.ink)
                            if scores && row.ordered != true {
                                Text("· +\(row.vp) VP")
                                    .font(Atlas.number(13))
                                    .foregroundColor(Atlas.muted)
                            }
                        }
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                        Text(line)
                            .font(Atlas.body(12))
                            .foregroundColor(Atlas.muted)
                            .lineLimit(2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 0)
                    if tappable {
                        Image(systemName: "chevron.right")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundColor(Atlas.muted)
                    }
                }
                .padding(.vertical, 8)
                .padding(.leading, 14)
                .padding(.trailing, row.ordered == true ? 0 : 14)
                .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(RowStyle())
            .disabled(!tappable)
            if row.ordered == true {
                CloseButton { game.cancelGoal() }
                    .accessibilityLabel("Cancel the order")
                    .disabled(game.busy)
            }
        }
        .plaque(corner: 14)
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
                    Feel.commit()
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

/// A rival's broadcast (or a captured Athenian city) gives free technologies: pick them, then Take them.
struct GoalFreeTechPage: View {
    let free: GoalFreeTechs
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var title: String {
        free.target == 1 ? "Choose 1 free technology" : "Choose \(free.target) free technologies"
    }

    var body: some View {
        PageFrame(title: title, kicker: free.from, dismiss: .close, onBack: { game.closeEconomy() }) {
            Text("\(free.chosen.count) of \(free.target) chosen. Pick one you could research now; a pick can open the next.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(Array(free.rows.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    let chosen = row.state == "chosen"
                    Button {
                        Feel.select()
                        game.pickFreeTech(row.tech)
                    } label: {
                        HStack {
                            Text(row.name)
                                .font(Atlas.body(16))
                                .foregroundColor(row.state == "blocked" ? Atlas.muted : Atlas.ink)
                            Spacer(minLength: 8)
                            if chosen {
                                Label("Chosen", systemImage: "checkmark")
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.good)
                            } else if row.state == "blocked" {
                                Text("Not yet")
                                    .font(Atlas.body(13))
                                    .foregroundColor(Atlas.muted)
                            }
                        }
                        .padding(.vertical, 10)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .disabled(row.state == "blocked" || (!chosen && free.chosen.count >= free.target))
                    .accessibilityAddTraits(chosen ? .isSelected : [])
                }
            }
            .rowGroup()
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice = snapshot.notice { EconomyNotice(text: notice) }
                Button {
                    Feel.commit()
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

/// On the research picker: the research goal (a later era's technology to head for) and, once every technology is
/// known, what half the Science becomes.
struct EconomyResearchExtras: View {
    let economy: EconomySnapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let options = economy.conversion {
                Text("Every technology is known. Half your Science becomes Gold, Food or Production; change it each turn.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 6) {
                    ForEach(options, id: \.to) { option in
                        Button {
                            Feel.select()
                            game.scienceConversion(option.to)
                        } label: {
                            VStack(spacing: 2) {
                                Text("+\(option.gain)")
                                    .font(Atlas.number(17))
                                Text(option.name)
                                    .font(Atlas.body(12))
                            }
                            .foregroundColor(Atlas.ink)
                            .frame(maxWidth: .infinity, minHeight: 52)
                            .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                            .overlay(
                                RoundedRectangle(cornerRadius: 12)
                                    .strokeBorder(option.chosen ? Atlas.ink : Atlas.rule, lineWidth: option.chosen ? 1.5 : 1)
                            )
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .disabled(game.busy)
                        .accessibilityLabel("\(option.name), +\(option.gain) a turn")
                        .accessibilityAddTraits(option.chosen ? .isSelected : [])
                    }
                }
            } else {
                Button {
                    Feel.select()
                    game.openResearchGoal()
                } label: {
                    HStack {
                        Text("Goal")
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                        Text(economy.researchGoal?.name ?? "None")
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundColor(Atlas.ink)
                        Spacer(minLength: 8)
                        Image(systemName: "chevron.right")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundColor(Atlas.muted)
                    }
                    .padding(.horizontal, 12)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .rowGroup()
                .accessibilityHint("A later technology your research heads for")
            }
        }
    }
}

/// The research goal: a technology of a later era. When the queue runs out, research heads for it.
struct EconomyResearchGoalPage: View {
    let techs: [EconomyGoalTech]
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: "Research goal", kicker: "A later technology to head for", onBack: { game.closeEconomy() }) {
            if let notice = snapshot.notice { EconomyNotice(text: notice) }
            Text("When your queue runs out, research heads for the goal: its era's technologies first, cheapest first.")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if techs.isEmpty {
                Text("No later technology is left.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            } else {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(techs.enumerated()), id: \.offset) { index, tech in
                        if index > 0 { RowSeparator() }
                        Button {
                            Feel.select()
                            game.researchGoal(tech.chosen ? nil : tech.tech)
                        } label: {
                            HStack {
                                Text(tech.name)
                                    .font(Atlas.body(16))
                                    .foregroundColor(Atlas.ink)
                                Spacer(minLength: 8)
                                if tech.chosen {
                                    Label("Goal · tap to clear", systemImage: "checkmark")
                                        .font(Atlas.body(13))
                                        .foregroundColor(Atlas.good)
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
                    }
                }
                .rowGroup()
            }
        } dock: {
            EmptyView()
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
                Feel.select()
                game.automate(city.city, on: on)
            })) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Automate")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                    Text(city.automated ? "Your queue first, then builds that grow your economy" : "Picks builds that grow your economy when the queue is empty")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .tint(Atlas.ink)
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
            Feel.commit()
            game.buyItem(city.city, buy.item)
        } label: {
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(buy.queued ? "Buying \(buy.name)" : "Buy \(buy.name) now")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundColor(off ? Atlas.muted : Atlas.ink)
                    Text(buy.queued ? "Arrives at turn end · tap to cancel" : buy.reason ?? "Finishes it at turn end. You have \(buy.gold) Gold.")
                        .font(Atlas.body(12))
                        .foregroundColor(buy.queued ? Atlas.good : Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 8)
                if buy.queued {
                    Image(systemName: "checkmark").foregroundColor(Atlas.good)
                }
                if let price = buy.price {
                    Text("\(price) Gold")
                        .font(Atlas.number(14))
                        .foregroundColor(off ? Atlas.muted : Atlas.gold)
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
        PageFrame(title: offer.name, kicker: offer.owner, dismiss: .close, showsDock: !offer.never,
                  onBack: { game.closeEconomy() }) {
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
                    Text("Units in or next to it and Walls raise the price. The city is yours at turn end.")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        } dock: {
            if !offer.never {
                VStack(alignment: .trailing, spacing: 8) {
                    if let why = (offer.queued ? nil : offer.reason) ?? snapshot.notice {
                        EconomyNotice(text: why)
                    }
                    Button {
                        Feel.commit()
                        game.buyCity(offer.city)
                    } label: {
                        Text(offer.queued ? "Cancel the purchase" : "Buy for \(offer.price) Gold").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: !offer.queued))
                    .disabled((!offer.queued && offer.reason != nil) || game.busy)
                }
            }
        }
    }
}
