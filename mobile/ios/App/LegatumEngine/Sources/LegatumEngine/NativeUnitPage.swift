import SwiftUI

// The unit page (docs/design/phone-native/02-spec.md §7): what the unit tray's More opens. The unit's figures, each with
// its rule and what makes it up on a tap (pillar 5), its level and promotions, its upgrade with its price, its rules, and
// the orders that did not fit the tray. The session sends it as the snapshot's `unit_page` while it is open
// (crates/native/src/unit_page.rs). An order given here puts it away: Upgrade, Siege, Pillage and Disband show pressed in
// the tray; Heal, Explore and Auto-fire move on to the next unit waiting; each keeps its row in This turn.

struct UnitPageSnapshot: Decodable {
    /// The unit its orders name.
    let id: UInt32
    let name: String
    /// Its painting, for `GamePicture`.
    let art: String?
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
    /// The promotion waiting, chosen here (Choose bottom right) as in the tray.
    let choices: [UnitOrderPerk]
    let promotionNote: String?
    /// Naming it, for a veteran of yours at level 3.
    let rename: VeteranRename?
    let upgrade: UnitPageUpgrade?
    let city: UnitPageCity?
    /// The dock's filled button; nil: Back to the map.
    let call: UnitOrderAction?
    let orders: [UnitOrderAction]
}

/// One figure (`StatTile` in crates/client/src/unit_facts.rs); `parts` is empty when it has one source.
struct UnitPageTile: Decodable {
    let key: String
    /// The web's icon, for `GameIcon`.
    let icon: String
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

/// Naming a veteran, a unit or an aircraft (`RenameLine`).
struct VeteranRename: Decodable {
    let unit: UInt32
    /// Its name, or the one it takes this turn; empty while it has none.
    let name: String
    /// "Rename", "Name unit" or "Name it".
    let label: String
    /// The longest name, in letters.
    let max: Int
}

extension NativeGame {
    /// Name a veteran (a free action); Feel.after gives the haptic.
    func rename(_ unit: UInt32, _ name: String) { send(["m": "rename", "unit": Int(unit), "name": name]) }
}

/// The rename row of a veteran's page: a row that opens a field. While the field is open the page's dock says Save
/// (`draft` is its text; nil: closed).
struct VeteranRenameRow: View {
    let rename: VeteranRename
    @Binding var draft: String?
    let busy: Bool
    let save: () -> Void
    @FocusState private var typing: Bool

    var body: some View {
        Group {
            if let text = draft {
                HStack(spacing: 8) {
                    TextField("Its name", text: Binding(
                        get: { text },
                        // The core takes at most `max` letters: typing stops there.
                        set: { draft = String(String.UnicodeScalarView($0.unicodeScalars.prefix(rename.max))) }
                    ))
                    .font(Atlas.body(17))
                    .textInputAutocapitalization(.words)
                    .disableAutocorrection(true)
                    .submitLabel(.done)
                    .focused($typing)
                    .onSubmit(save)
                    .accessibilityLabel("Name")
                    Button {
                        draft = nil
                    } label: {
                        Text("Cancel")
                            .font(Atlas.body(15))
                            .foregroundColor(Atlas.accent)
                            .frame(minWidth: 44, minHeight: 44)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Cancel renaming")
                }
                .padding(.horizontal, 12)
                .frame(minHeight: 48)
                .onAppear { typing = true }
            } else {
                Button {
                    Feel.select()
                    draft = rename.name
                } label: {
                    HStack(spacing: 8) {
                        Text(rename.label)
                            .font(Atlas.body(16))
                            .foregroundColor(Atlas.ink)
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
                .disabled(busy)
            }
        }
        .rowGroup()
        // The field closes once the name is taken (the session's name changes); a refusal keeps it open, text and all.
        .onChange(of: rename.name) { _ in draft = nil }
    }
}

/// The dock's Save while a veteran's name is typed (`draft`): live once it holds more than spaces.
struct VeteranRenameSave: View {
    let draft: String
    let busy: Bool
    let save: () -> Void

    var body: some View {
        let empty = draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        Button(action: save) {
            Text("Save").frame(minWidth: 132)
        }
        .buttonStyle(AtlasButtonStyle(filled: !empty))
        .disabled(busy || empty)
        .accessibilityLabel("Save the name")
    }
}

/// Send the typed name; the field stays open until the session takes it (`VeteranRenameRow` closes it then). A name
/// the veteran already has changes nothing, so the field closes at once.
func saveVeteranName(_ game: NativeGame, _ rename: VeteranRename?, _ draft: inout String?) {
    guard let rename, let text = draft else { return }
    let typed = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    if typed == rename.name {
        draft = nil
    } else {
        game.rename(rename.unit, text)
    }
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
    /// The perk picked for the waiting promotion, which Choose takes.
    @State private var picked: String?
    /// The name being typed; nil: the field is closed.
    @State private var draft: String?
    /// Measured width of the stat-tile row: below 316 pt a 5-tile row gives "strength" its full 12 pt width without
    /// scaling and shares the rest across the four shorter tiles.
    @State private var figuresWidth: CGFloat = 0

    init(page: UnitPageSnapshot, snapshot: Snapshot, game: NativeGame) {
        self.page = page
        self.snapshot = snapshot
        _game = ObservedObject(wrappedValue: game)
    }

    private var notice: String? { snapshot.notice ?? game.problem }

    var body: some View {
        PageFrame(title: page.name, kicker: page.kicker, art: page.art, dismiss: .close, onBack: { game.closePage() }) {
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
                Button(action.label, role: .destructive) { game.runUnitOrder(action, unit: page.id) }
                Button("Keep it", role: .cancel) {}
            }
        }
    }

    private func saveName() { saveVeteranName(game, page.rename, &draft) }

    @ViewBuilder private var dockButton: some View {
        if let draft {
            VeteranRenameSave(draft: draft, busy: game.busy, save: saveName)
        } else if let call = page.call, call.key == "promote" {
            // The perk picked above; until one is, there is nothing to choose.
            Button {
                if let perk = picked { game.unitOrder("promote", unit: page.id, ["perk": perk]) }
            } label: {
                Text(call.label).frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: picked != nil))
            .disabled(picked == nil || game.busy)
        } else if let call = page.call {
            Button {
                game.runUnitOrder(call, unit: page.id)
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
            .font(Atlas.strong(16))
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
        let five = page.tiles.count >= 5
        let tight = five && figuresWidth < 316
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: tight ? 4 : 6) {
                ForEach(page.tiles, id: \.key) { tile in
                    figure(tile, tight: tight)
                }
            }
            .background(GeometryReader { proxy in
                Color.clear
                    .onAppear { figuresWidth = proxy.size.width }
                    .onChange(of: proxy.size.width) { figuresWidth = $0 }
            })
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

    private func figure(_ tile: UnitPageTile, tight: Bool) -> some View {
        let selected = open == tile.key
        let wide = tight && tile.key == "strength"
        return Button {
            Feel.select()
            open = selected ? nil : tile.key
        } label: {
            VStack(spacing: 2) {
                // Five tiles fit 288 pt at 320 pt with 4 pt padding and full 12 pt labels: "strength" takes its
                // intrinsic width (~57 pt, ~58 pt with Bold Text) and the four shorter tiles share the rest (~54 pt).
                HStack(spacing: 2) {
                    GameIcon(name: tile.icon, size: tight ? 12 : 14)
                        .foregroundColor(Atlas.ink)
                    Text(tile.value)
                        .font(Atlas.number(tight ? 15 : 17))
                        .foregroundColor(tile.bad ? Atlas.bad : Atlas.ink)
                        .lineLimit(1)
                        .fixedSize()
                }
                Text(tile.word)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(1)
                    .fixedSize()
            }
            .padding(.horizontal, 4)
            .frame(maxWidth: wide ? nil : .infinity, minHeight: 56)
            .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
            .overlay(
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(selected ? Atlas.ink : Atlas.rule, lineWidth: selected ? 1.5 : 1)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(UnitOrderOrbStyle())
        .fixedSize(horizontal: wide, vertical: false)
        .layoutPriority(wide ? 1 : 0)
        .accessibilityLabel(tile.key == "ranged" ? "Ranged strength \(tile.value), \(tile.word)" : "\(tile.word.capitalized) \(tile.value)")
        .accessibilityHint(tile.parts.isEmpty ? "Shows what it means" : "Shows what it means and what adds up to it")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    // MARK: Level and promotions

    @ViewBuilder private var promotions: some View {
        let quiet = [page.next, page.record].compactMap { $0 }
        if page.rank != nil || !quiet.isEmpty || !page.perks.isEmpty || !page.choices.isEmpty || page.rename != nil {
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
                        PerkCards(choices: page.choices, picked: $picked) { perk in
                            game.unitOrder("promote", unit: page.id, ["perk": perk])
                        }
                        if let text = page.promotionNote { note(text) }
                    }
                    .modifier(UnitPageCard(answered: answered("promote") && picked != nil && draft == nil))
                }
                if let rename = page.rename {
                    VeteranRenameRow(rename: rename, draft: $draft, busy: game.busy, save: saveName)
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
            HStack(spacing: 10) {
                GameIcon(name: "city", size: 20)
                    .foregroundColor(Atlas.ink)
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
                game.runUnitOrder(action, unit: page.id)
            }
        } label: {
            HStack(spacing: 10) {
                // Red: asked first, because it can't be undone.
                let ink = refused ? Atlas.muted : action.confirm != nil ? Atlas.bad : Atlas.ink
                GameIcon(name: action.icon, size: 20)
                    .foregroundColor(ink)
                VStack(alignment: .leading, spacing: 2) {
                    Text(action.label)
                        .font(Atlas.body(16))
                        .foregroundColor(ink)
                    ForEach(details, id: \.self) { note($0) }
                }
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
