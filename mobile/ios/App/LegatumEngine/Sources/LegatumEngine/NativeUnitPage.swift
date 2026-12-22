import SwiftUI

// The unit page (docs/design/phone-native/02-spec.md §7): what the unit tray's More opens. The unit's figures, each with
// its rule and what makes it up on a tap (pillar 5), its level and promotions, its upgrade with its price, its rules, and
// the orders that did not fit the tray. The session sends it as the snapshot's `unit_page` while it is open
// (crates/native/src/unit_page.rs). An order given here puts it away: Upgrade, Siege, Pillage and Disband show pressed in
// the tray; Heal, Explore and Auto-fire move on to the next unit waiting; each keeps its row over the turn button
// once no unit is selected.

struct UnitPageSnapshot: Decodable {
    let name: String
    let kicker: String
    /// What it was told this turn, or stands doing.
    let status: String?
    let tiles: [UnitPageTile]
    let classRule: UnitPageClass?
    let rank: String?
    let next: String?
    let record: String?
    let notes: [String]
    let perks: [UnitPagePerk]
    let choices: [UnitOrderPerk]
    let upgrade: UnitPageUpgrade?
    let city: UnitPageCity?
    /// The dock's filled button; nil: Back to the map.
    let call: UnitOrderAction?
    let orders: [UnitOrderAction]
}

/// One figure (`StatTile` in crates/client/src/unit_facts.rs); `parts` is empty when it has one source.
struct UnitPageTile: Decodable {
    let key: String
    let value: String
    let word: String
    let tip: String
    let bad: Bool
    let parts: [YieldPart]
}

struct UnitPageClass: Decodable {
    let name: String
    let rule: String
}

struct UnitPagePerk: Decodable {
    let name: String
    let summary: String
    let chosenNow: Bool
}

/// The unit's next form (`UpgradeLine`).
struct UnitPageUpgrade: Decodable {
    let name: String
    let gain: String
    let price: String?
    let uses: String?
    let steps: [YieldPart]
    let queued: Bool
    /// What it keeps, and when it acts again.
    let after: String
    let why: String?
    let heldBack: String?
}

struct UnitPageCity: Decodable {
    let id: UInt32
    let name: String
}

private func signed(_ n: Int) -> String { n >= 0 ? "+\(n)" : "−\(-n)" }

struct UnitPageView: View {
    let page: UnitPageSnapshot
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    /// The figure whose rule and sources are open.
    @State private var open: String?
    /// The order waiting for "Are you sure?" (Disband).
    @State private var asking: UnitOrderAction?

    init(page: UnitPageSnapshot, snapshot: Snapshot, game: NativeGame) {
        self.page = page
        self.snapshot = snapshot
        _game = ObservedObject(wrappedValue: game)
    }

    private var notice: String? { snapshot.notice ?? game.problem }

    var body: some View {
        PageFrame(title: page.name, kicker: page.kicker, dismiss: .close, onBack: { game.closePage() }) {
            if let status = page.status {
                line(status)
            }
            figures
            rules
            promotions
            if let upgrade = page.upgrade { upgradeSection(upgrade) }
            if let city = page.city { cityRow(city) }
            if !page.orders.isEmpty { orders }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice {
                    Text(notice)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                dockButton
            }
        }
        .confirmationDialog(asking?.confirm ?? "", isPresented: Binding(
            get: { asking != nil },
            set: { if !$0 { asking = nil } }
        ), titleVisibility: .visible) {
            if let action = asking {
                Button(action.label, role: .destructive) { game.runUnitOrder(action) }
                Button("Cancel", role: .cancel) {}
            }
        }
    }

    @ViewBuilder private var dockButton: some View {
        if let call = page.call {
            Button {
                // Promote opens the tray's chooser and gives no order, so nothing else would answer the tap.
                if call.key == "show_promotion" { Feel.select() }
                game.runUnitOrder(call)
            } label: {
                Text([call.label, call.sub].compactMap { $0 }.joined(separator: " · ")).frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(game.busy)
            .accessibilityLabel([call.label, call.sub].compactMap { $0 }.joined(separator: ", "))
        } else {
            Button {
                Feel.select()
                game.closePage()
            } label: {
                Text("Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    // MARK: Text

    private func line(_ text: String, _ colour: Color = Atlas.ink) -> some View {
        Text(text)
            .font(Atlas.body(15))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func note(_ text: String, _ colour: Color = Atlas.muted) -> some View {
        Text(text)
            .font(Atlas.body(13))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func strong(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 16, weight: .semibold))
            .foregroundColor(Atlas.ink)
            .fixedSize(horizontal: false, vertical: true)
    }

    /// What adds up to a figure or a price, one source a line.
    private func sources(_ parts: [YieldPart], signs: Bool) -> some View {
        ForEach(Array(parts.enumerated()), id: \.offset) { index, part in
            HStack(alignment: .firstTextBaseline) {
                Text(part.label)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                Text(signs && index > 0 ? signed(part.amount) : "\(part.amount)")
                    .font(Atlas.number(14))
                    .foregroundColor(part.amount < 0 ? Atlas.bad : Atlas.ink)
            }
            .accessibilityElement(children: .combine)
        }
    }

    // MARK: Figures

    private var figures: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                ForEach(page.tiles, id: \.key) { tile in
                    figure(tile)
                }
            }
            if let key = open, let tile = page.tiles.first(where: { $0.key == key }) {
                VStack(alignment: .leading, spacing: 6) {
                    Text(tile.tip)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    sources(tile.parts, signs: true)
                }
                .modifier(UnitPageCard(answered: false))
            }
        }
    }

    private func figure(_ tile: UnitPageTile) -> some View {
        let selected = open == tile.key
        return Button {
            Feel.select()
            open = selected ? nil : tile.key
        } label: {
            VStack(spacing: 2) {
                Text(tile.value)
                    .font(Atlas.number(20))
                    .foregroundColor(tile.bad ? Atlas.bad : Atlas.ink)
                // Five of these fit 288 pt at 12 pt ("strength" is the widest).
                Text(tile.word)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(1)
                    .fixedSize()
            }
            .frame(maxWidth: .infinity, minHeight: 56)
            .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
            .overlay(
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(selected ? Atlas.ink : Atlas.rule, lineWidth: selected ? 1.5 : 1)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(UnitOrderOrbStyle())
        .accessibilityLabel(tile.key == "ranged" ? "Ranged strength \(tile.value), \(tile.word)" : "\(tile.word.capitalized) \(tile.value)")
        .accessibilityHint(tile.parts.isEmpty ? "Shows what it means" : "Shows what it means and what adds up to it")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    // MARK: Level and promotions

    @ViewBuilder private var promotions: some View {
        let quiet = [page.next, page.record].compactMap { $0 }
        if page.rank != nil || !quiet.isEmpty || !page.perks.isEmpty || !page.choices.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Promotions")
                if let rank = page.rank { strong(rank) }
                ForEach(quiet, id: \.self) { note($0) }
                ForEach(Array(page.perks.enumerated()), id: \.offset) { _, perk in
                    VStack(alignment: .leading, spacing: 2) {
                        line("\(perk.name): \(perk.summary)")
                        if perk.chosenNow { note("Chosen this turn") }
                    }
                }
                if !page.choices.isEmpty {
                    VStack(alignment: .leading, spacing: 6) {
                        strong("Ready for a promotion")
                        ForEach(page.choices, id: \.perk) { choice in
                            line("\(choice.name): \(choice.summary)")
                        }
                    }
                    .modifier(UnitPageCard(answered: answered("show_promotion")))
                }
            }
        }
    }

    // MARK: Upgrade

    /// The dock answers this section now.
    private func answered(_ key: String) -> Bool { page.call?.key == key && !game.busy }

    private func upgradeSection(_ upgrade: UnitPageUpgrade) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Upgrade")
            VStack(alignment: .leading, spacing: 6) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    strong(upgrade.name)
                    Spacer(minLength: 8)
                    if let price = upgrade.price {
                        Text(price)
                            .font(Atlas.number(15))
                            .foregroundColor(Atlas.gold)
                    }
                }
                line(upgrade.gain)
                if let uses = upgrade.uses { note(uses) }
                // One step costs what the price above says.
                if upgrade.steps.count > 1 { sources(upgrade.steps, signs: false) }
                if let why = upgrade.why {
                    note(why)
                } else if !upgrade.queued {
                    note(upgrade.after)
                }
                if let held = upgrade.heldBack { note(held) }
            }
            .modifier(UnitPageCard(answered: answered("upgrade")))
        }
    }

    // MARK: Rules, its city, other orders

    @ViewBuilder private var rules: some View {
        if page.classRule != nil || !page.notes.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                if let rule = page.classRule { line(rule.rule) }
                ForEach(page.notes, id: \.self) { line($0) }
            }
        }
    }

    private func cityRow(_ city: UnitPageCity) -> some View {
        Button {
            game.openCity(city.id)
        } label: {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("In \(city.name)")
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.ink)
                    note("Open the city")
                }
                Spacer(minLength: 8)
                Image(systemName: "chevron.right")
                    .font(.system(size: 13, weight: .semibold))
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
        .rowGroup()
    }

    private var orders: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "More orders")
            VStack(spacing: 0) {
                ForEach(Array(page.orders.enumerated()), id: \.element.key) { index, action in
                    if index > 0 { RowSeparator() }
                    orderRow(action)
                }
            }
            .rowGroup()
        }
    }

    private func orderRow(_ action: UnitOrderAction) -> some View {
        let refused = action.why != nil
        // What it does or costs, then why it can't be given now.
        let details = [action.sub ?? (refused ? nil : action.whyFull), refused ? action.whyFull ?? action.why : nil]
            .compactMap { $0 }
        return Button {
            if action.confirm != nil {
                Feel.select()
                asking = action
            } else {
                game.runUnitOrder(action)
            }
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(action.label)
                    .font(Atlas.body(16))
                    // Red: asked first, because it can't be undone.
                    .foregroundColor(refused ? Atlas.muted : action.confirm != nil ? Atlas.bad : Atlas.ink)
                ForEach(details, id: \.self) { note($0) }
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(refused || game.busy)
        .accessibilityLabel(action.label)
        .accessibilityValue(details.joined(separator: ". "))
    }
}

/// A block of the page the dock may answer: accent outline while it does, the rule's hairline otherwise.
private struct UnitPageCard: ViewModifier {
    let answered: Bool

    func body(content: Content) -> some View {
        content
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(answered ? Atlas.accent : Atlas.rule, lineWidth: 1))
    }
}
