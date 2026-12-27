import SwiftUI

// Aircraft on the native screens (plans/native-client.md, Phase 2b): the air wing page for one aircraft and its base
// (strike, scout, move to another city, upgrade, or keep it as it is), the bar shown while a strike or a recon is
// aimed on the map, and the city page's list of the aircraft based there. Everything comes from the session's
// snapshot (`air_page`, `air_aim`, `aircraft`; crates/native/src/air.rs); the rules are crates/client/src/air.rs.

struct AirWingPage: Decodable {
    let plane: UInt32
    let name: String
    let picture: PictureInfo
    let city: UInt32
    let cityName: String
    let hp: Int
    let fighter: Bool
    let healAmount: Int?
    let healing: Bool
    let status: String
    /// A Fighter's Air Superiority range; nil for other aircraft.
    let reach: String?
    let unsupplied: String?
    let ordered: Bool
    let held: Bool
    let hangar: [AirHangarRow]
    let targets: [AirTargetRow]
    /// Online, the host still owes a forecast for a hostile target.
    let forecastsPending: Bool
    /// The target the filled button strikes before a row is picked; nil: keeping the aircraft as it is leads.
    let best: HexPos?
    let noTarget: String?
    let reconBlocker: String?
    let scoutLine: String
    let scouts: [AirTargetRow]
    let rebases: [AirRebaseRow]
    let upgrades: [AirUpgradeRow]
    let holdLabel: String?
    /// The air perks it holds, and the one chosen this turn.
    let perks: [UnitPagePerk]
    /// Its promotion while one waits: chosen here.
    let promotion: AirPromotion?
    let rename: VeteranRename?
    /// Disband, asked first; nil once the game is over.
    let disband: AirDisband?
}

struct AirPromotion: Decodable {
    let choices: [UnitOrderPerk]
    let note: String
}

struct AirDisband: Decodable {
    let confirm: String
    /// "Frees a hangar slot and 1 Oil".
    let frees: String
    let on: Bool
}

struct AirHangarRow: Decodable {
    let id: UInt32
    let name: String
    let picture: PictureInfo
    let hp: Int
    let status: String
    let free: Bool
}

struct AirTargetRow: Decodable {
    let at: HexPos
    let name: String
    let short: String
    let place: String
    let result: String
    let peace: Bool
    let kill: Bool
}

struct AirRebaseRow: Decodable {
    let city: UInt32
    let name: String
    let count: Int
    let cap: Int
    let available: Bool
    let blocker: String?
}

struct AirUpgradeRow: Decodable {
    let via: String
    let to: String
    let name: String
    let cost: Int
    let effect: String
    let need: String?
    let uses: String?
    let blocker: String?
}

/// Aiming on the map (`air_aim`): the line to show, and the tapped strike's forecast.
struct AirAimState: Decodable {
    let plane: UInt32
    let picture: PictureInfo
    let aim: String
    let title: String
    let sub: String
    let target: AirAimedStrike?
}

struct AirAimedStrike: Decodable {
    let at: HexPos
    let name: String
    let result: String
    let defenderHp: Int
    let defenderHpAfter: Int
    let intercept: String?
    /// Why it lands on a city with an Air Defence.
    let note: String?
    /// The forecast is in and nothing hits back; false while it is not known.
    let safe: Bool
}

/// One of your aircraft in a line (`aircraft`).
struct AirLine: Decodable {
    let id: UInt32
    let city: UInt32
    let name: String
    let picture: PictureInfo
    let hp: Int
    let status: String
}

extension NativeGame {
    func openAir(_ plane: UInt32) { send(["m": "open_air", "plane": Int(plane)]) }
    func aimAir(_ plane: UInt32, _ aim: String) { send(["m": "aim_air", "plane": Int(plane), "aim": aim]) }
    func stopAim() { send(["m": "stop_aim"]) }
    func airStrike(_ plane: UInt32, _ at: HexPos) {
        send(["m": "air_strike", "plane": Int(plane), "target": ["q": Int(at.q), "r": Int(at.r)]])
    }
    func airRecon(_ plane: UInt32, _ at: HexPos) {
        send(["m": "air_recon", "plane": Int(plane), "target": ["q": Int(at.q), "r": Int(at.r)]])
    }
    func rebase(_ plane: UInt32, to city: UInt32) { send(["m": "rebase", "plane": Int(plane), "to": Int(city)]) }
    func upgradeAircraft(_ plane: UInt32, to via: String) {
        send(["m": "upgrade_aircraft", "plane": Int(plane), "to": via])
    }
    func airHeal(_ plane: UInt32) { send(["m": "air_heal", "plane": Int(plane)]) }
    func holdAir(_ plane: UInt32, on: Bool) { send(["m": "hold_air", "plane": Int(plane), "on": on]) }
    func cancelAirOrder(_ plane: UInt32) { send(["m": "cancel_air_order", "plane": Int(plane)]) }
    func promoteAircraft(_ plane: UInt32, _ perk: String) {
        send(["m": "promote_aircraft", "plane": Int(plane), "perk": perk])
    }
    func disbandAircraft(_ plane: UInt32) { send(["m": "disband_aircraft", "plane": Int(plane), "on": true]) }
}

/// What the player picked on the page, waiting for the button bottom right.
private enum AirChoice: Equatable {
    case target(HexPos)
    case scout(HexPos)
    case rebase(UInt32)
    case upgrade(String)
    /// A perk of the waiting promotion (free: it still flies).
    case perk(String)
}

struct AirWingPageView: View {
    let page: AirWingPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    @State private var choice: AirChoice?
    /// The name being typed; nil: the field is closed.
    @State private var draft: String?
    /// Disband waits for "Are you sure?".
    @State private var asking = false

    init(page: AirWingPage, snapshot: Snapshot, game: NativeGame) {
        self.page = page
        self.snapshot = snapshot
        _game = ObservedObject(wrappedValue: game)
    }

    private var notice: String? { snapshot.notice ?? game.problem }
    private var over: Bool { snapshot.finished || game.busy }

    var body: some View {
        PageFrame(
            title: page.name,
            kicker: "Based in \(page.cityName)",
            dismiss: .close,
            onBack: { game.closePage() }
        ) {
            status
            if page.fighter && !page.ordered {
                Text("Air Superiority lasts until damaged. Fighters duel one on one over Bomber targets. Each free defender can stop one Bomber without taking damage.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let amount = page.healAmount {
                Button {
                    game.airHeal(page.plane)
                } label: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Heal +\(amount) health")
                            .font(Atlas.strong(16))
                            .foregroundColor(Atlas.ink)
                        Text(page.fighter ? "Pause Air Superiority until fully healed." : "Rest in the hangar until fully healed.")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                    }
                    .padding(12)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .disabled(over)
                .rowGroup()
            }
            // A waiting promotion first: it is free and never takes its order.
            if let promotion = page.promotion { promotionCard(promotion) }
            if page.hangar.count > 1 { hangar }
            if !page.ordered {
                strike
                scout
                if !page.rebases.isEmpty { rebases }
                if !page.upgrades.isEmpty { upgrades }
            }
            if !page.perks.isEmpty || page.rename != nil { veteran }
            // Hidden while it has an order: Disband would replace it (Cancel order first).
            if let disband = page.disband, !page.ordered { disbandRow(disband) }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let notice {
                    Text(notice)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                HStack(spacing: 8) {
                    Spacer(minLength: 0)
                    quiet
                    primary
                }
            }
        }
        .onChange(of: page.plane) { _ in
            choice = nil
            draft = nil
        }
        .onChange(of: page.ordered) { _ in choice = nil }
        .onChange(of: page.promotion == nil) { _ in
            if case .perk = choice { choice = nil }
        }
        .confirmationDialog(page.disband?.confirm ?? "", isPresented: $asking, titleVisibility: .visible) {
            Button("Disband", role: .destructive) { game.disbandAircraft(page.plane) }
            Button("Keep it", role: .cancel) {}
        }
    }

    /// A perk is picked: the dock takes it before anything else, since it costs the aircraft nothing.
    private var perkPicked: String? {
        if case .perk(let perk) = choice { return perk }
        return nil
    }

    private func saveName() { saveVeteranName(game, page.rename, &draft) }

    /// The row the dock answers: the one tapped, else the target the session suggests (`AirPage::best`).
    private var chosen: AirChoice? { choice ?? page.best.map { .target($0) } }

    /// The quiet button on the dock's left: Cancel order, the undo of Wait, or Wait beside a chosen order.
    @ViewBuilder private var quiet: some View {
        if draft != nil || perkPicked != nil {
            EmptyView()
        } else if page.ordered {
            Button(page.healing && page.fighter ? "Resume" : "Cancel order") { game.cancelAirOrder(page.plane) }
                .accessibilityLabel(page.healing && page.fighter ? "Resume Air Superiority" : "Cancel order")
                .buttonStyle(AtlasButtonStyle())
                .disabled(over)
        } else if page.held, choice == nil, let hold = page.holdLabel {
            // "Undo" fits beside "Back to the map" at 320 pt; VoiceOver hears what it undoes.
            Button("Undo") { game.holdAir(page.plane, on: !page.held) }
                .accessibilityLabel("Undo \(hold)")
                .buttonStyle(AtlasButtonStyle())
                .disabled(over)
        } else if chosen != nil, !page.held, let hold = page.holdLabel {
            Button(hold) { game.holdAir(page.plane, on: !page.held) }
                .buttonStyle(AtlasButtonStyle())
                .disabled(over)
        }
    }

    /// `quiet` shows a button. The filled one keeps its minimum width only when it stands alone, so both fit at 320 pt.
    private var hasQuiet: Bool {
        guard draft == nil, perkPicked == nil else { return false }
        return page.ordered || (page.holdLabel != nil && (page.held ? choice == nil : chosen != nil))
    }

    /// The one filled button: the chosen row's order, Back to the map once it is answered, or keeping it as it is.
    @ViewBuilder private var primary: some View {
        if let draft {
            VeteranRenameSave(draft: draft, busy: over, save: saveName)
        } else if let perk = perkPicked {
            Button {
                game.promoteAircraft(page.plane, perk)
            } label: {
                Text("Choose").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(over)
        } else if page.ordered || (page.held && choice == nil) {
            Button {
                game.closePage()
            } label: {
                Text("Back to the map").lineLimit(1).frame(minWidth: hasQuiet ? nil : 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        } else if let chosen, let act = action(for: chosen) {
            Button {
                act.act()
            } label: {
                Text(act.label).lineLimit(2).multilineTextAlignment(.center).frame(minWidth: hasQuiet ? nil : 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(over)
        } else if let hold = page.holdLabel {
            Button {
                game.holdAir(page.plane, on: !page.held)
            } label: {
                Text(hold).lineLimit(1).frame(minWidth: hasQuiet ? nil : 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(over)
        }
    }

    private func action(for choice: AirChoice) -> (label: String, act: () -> Void)? {
        switch choice {
        case .target(let at):
            guard let row = page.targets.first(where: { $0.at == at }), !row.peace else { return nil }
            return ("Strike \(row.short)", { game.airStrike(page.plane, at) })
        case .scout(let at):
            guard page.reconBlocker == nil, let row = page.scouts.first(where: { $0.at == at }) else { return nil }
            return ("Scout \(row.short)", { game.airRecon(page.plane, at) })
        case .rebase(let city):
            guard let row = page.rebases.first(where: { $0.city == city }), row.available else { return nil }
            return ("Move to \(row.name)", { game.rebase(page.plane, to: city) })
        case .upgrade(let via):
            guard let row = page.upgrades.first(where: { $0.via == via }), row.blocker == nil else { return nil }
            return ("Upgrade · \(row.cost) Gold", { game.upgradeAircraft(page.plane, to: via) })
        case .perk:
            return nil
        }
    }

    // MARK: Sections

    private var status: some View {
        HStack(alignment: .top, spacing: 12) {
            GamePicture(page.picture, size: 60, frame: .plain)
            VStack(alignment: .leading, spacing: 6) {
                Text(page.status)
                    .font(Atlas.strong(16))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 8) {
                    Meter(value: page.hp, max: 100, colour: Atlas.health(Double(page.hp) / 100))
                        .frame(width: 80)
                    Text("Health \(page.hp)")
                        .font(Atlas.number(13))
                        .foregroundColor(Atlas.muted)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Health \(page.hp)")
                if let reach = page.reach {
                    Text(reach)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if let unsupplied = page.unsupplied {
                    Text(unsupplied)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.bad)
                }
            }
        }
        .accessibilityElement(children: .combine)
    }

    /// The waiting promotion: pick a card, then Choose (or tap the picked card again).
    private func promotionCard(_ promotion: AirPromotion) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Ready for a promotion")
                .font(Atlas.strong(16))
                .foregroundColor(Atlas.ink)
            PerkCards(choices: promotion.choices, picked: Binding(
                get: { perkPicked },
                set: { choice = $0.map(AirChoice.perk) }
            )) { perk in
                game.promoteAircraft(page.plane, perk)
            }
            Text(promotion.note)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(RoundedRectangle(cornerRadius: 12)
            .stroke(perkPicked != nil && draft == nil && !over ? Atlas.accent : Atlas.rule, lineWidth: 1))
    }

    /// Its perks and its name, below the orders.
    private var veteran: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Promotions")
            ForEach(Array(page.perks.enumerated()), id: \.offset) { _, perk in
                VStack(alignment: .leading, spacing: 2) {
                    Text("\(perk.name): \(perk.summary)")
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    if perk.chosenNow {
                        Text("Chosen this turn")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                    }
                }
            }
            if let rename = page.rename {
                VeteranRenameRow(rename: rename, draft: $draft, busy: over, save: saveName)
            }
        }
    }

    /// Disband, in red because it can't be undone, asked first; ordered, it is the page's order and Cancel order
    /// takes it back.
    private func disbandRow(_ disband: AirDisband) -> some View {
        Button {
            Feel.select()
            asking = true
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text("Disband")
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.bad)
                Text(disband.frees)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(over)
        .rowGroup()
        .accessibilityLabel("Disband")
        .accessibilityValue(disband.frees)
    }

    private var hangar: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "In this hangar")
            VStack(spacing: 0) {
                ForEach(Array(page.hangar.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    if row.id == page.plane {
                        // The aircraft this page is about: a plain row, not a button.
                        AirRowLabel(picture: row.picture, title: row.name, mark: " · this aircraft", sub: row.status,
                                    trailing: "Health \(row.hp)", chosen: false, dim: false)
                            .accessibilityElement(children: .combine)
                    } else {
                        Button {
                            game.openAir(row.id)
                        } label: {
                            AirRowLabel(picture: row.picture, title: row.name, sub: row.status, trailing: "Health \(row.hp)",
                                        chosen: false, dim: false)
                        }
                        .buttonStyle(RowStyle())
                        .accessibilityHint(row.free ? "No order yet this turn" : "Has its order this turn")
                    }
                }
            }
            .rowGroup()
        }
    }

    private var strike: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Strike")
            if let why = page.noTarget {
                Text(why)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if page.forecastsPending {
                Text("Working out the damage…")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            if !page.targets.isEmpty {
                Text("Damage assumes the strike gets through. Enemy Fighters may intercept.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                VStack(spacing: 0) {
                    ForEach(Array(page.targets.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        Button {
                            Feel.select()
                            choice = .target(row.at)
                        } label: {
                            // A strike that destroys its target is marked ▲, read as "Good:".
                            AirRowLabel(title: row.name,
                                        sub: row.result.isEmpty
                                            ? row.place : "\(row.place) · \(row.kill ? "▲ " : "")\(row.result)",
                                        trailing: nil,
                                        chosen: chosen == .target(row.at), dim: row.peace,
                                        good: row.kill)
                        }
                        .buttonStyle(RowStyle())
                        .disabled(row.peace || over)
                        .accessibilityLabel("\(row.name), \(row.place), \(row.kill ? "Good: " : "")\(row.result)")
                        .accessibilityAddTraits(chosen == .target(row.at) ? .isSelected : [])
                    }
                }
                .rowGroup()
                Button("Choose on the map") { game.aimAir(page.plane, "strike") }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(over || page.targets.allSatisfy(\.peace))
            }
        }
    }

    private var scout: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Scout")
            Text(page.reconBlocker ?? page.scoutLine)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if page.reconBlocker == nil {
                // The places it can scout as a list (VoiceOver's path), beside choosing any tile on the map.
                if !page.scouts.isEmpty {
                    VStack(spacing: 0) {
                        ForEach(Array(page.scouts.enumerated()), id: \.offset) { index, row in
                            if index > 0 { RowSeparator() }
                            Button {
                                Feel.select()
                                choice = .scout(row.at)
                            } label: {
                                AirRowLabel(title: row.name, sub: row.place, trailing: nil,
                                            chosen: chosen == .scout(row.at), dim: false)
                            }
                            .buttonStyle(RowStyle())
                            .disabled(over)
                            .accessibilityAddTraits(chosen == .scout(row.at) ? .isSelected : [])
                        }
                    }
                    .rowGroup()
                }
                Button("Choose on the map") { game.aimAir(page.plane, "recon") }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(over)
            }
        }
    }

    private var rebases: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Move to another city")
            Text("It arrives at the end of the turn, at any distance, and cannot strike this turn.")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            VStack(spacing: 0) {
                ForEach(Array(page.rebases.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    Button {
                        Feel.select()
                        choice = .rebase(row.city)
                    } label: {
                        AirRowLabel(title: row.name, sub: row.blocker ?? "\(row.count) of \(row.cap) in its hangar",
                                    trailing: nil, chosen: chosen == .rebase(row.city), dim: !row.available)
                    }
                    .buttonStyle(RowStyle())
                    .disabled(!row.available || over)
                    .accessibilityAddTraits(chosen == .rebase(row.city) ? .isSelected : [])
                }
            }
            .rowGroup()
        }
    }

    private var upgrades: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Upgrade")
            VStack(spacing: 0) {
                ForEach(Array(page.upgrades.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    Button {
                        Feel.select()
                        choice = .upgrade(row.via)
                    } label: {
                        AirRowLabel(title: "To \(row.name)",
                                    sub: row.blocker ?? [row.effect, row.uses].compactMap { $0 }.joined(separator: " · "),
                                    trailing: "\(row.cost) Gold", chosen: chosen == .upgrade(row.via),
                                    dim: row.blocker != nil)
                    }
                    .buttonStyle(RowStyle())
                    .disabled(row.blocker != nil || over)
                    .accessibilityAddTraits(chosen == .upgrade(row.via) ? .isSelected : [])
                }
            }
            .rowGroup()
        }
    }
}

/// A row on the air wing page: what, a line under it, a figure on the right; the chosen row is outlined in ink.
private struct AirRowLabel: View {
    /// An aircraft's painting, drawn whole (a round crop cuts its wings); nil on a row about anything else.
    var picture: PictureInfo? = nil
    let title: String
    /// A muted note after the title (" · this aircraft").
    var mark: String? = nil
    let sub: String
    let trailing: String?
    let chosen: Bool
    let dim: Bool
    /// A strike that destroys its target: its line in the good colour.
    var good: Bool = false

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            if let picture { GamePicture(picture, size: 40, frame: .plain) }
            VStack(alignment: .leading, spacing: 2) {
                (Text(title).foregroundColor(dim ? Atlas.muted : Atlas.ink)
                    + Text(mark ?? "").foregroundColor(Atlas.muted))
                    .font(Atlas.body(15))
                    .fixedSize(horizontal: false, vertical: true)
                Text(sub)
                    .font(Atlas.body(12))
                    .foregroundColor(good ? Atlas.good : Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 8)
            if let trailing {
                Text(trailing)
                    .font(Atlas.number(14))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.vertical, 8)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 12).fill(chosen ? Atlas.vellum : Color.clear))
        .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(chosen ? Atlas.ink : Color.clear, lineWidth: 1.5))
        .contentShape(Rectangle())
    }
}

/// While a strike or a recon is aimed on the map: what to tap, and for a tapped target the strike's forecast with
/// Strike bottom right. The × goes back to the air wing page.
struct AirAimBar: View {
    let aim: AirAimState
    let game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .center, spacing: 8) {
                GamePicture(aim.picture, size: 40, frame: .plain)
                Text(aim.title)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.stopAim() }
            }
            if let t = aim.target {
                Text(t.result)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                if t.defenderHp > 0 {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text("Health")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                        Text("\(t.defenderHp) → \(t.defenderHpAfter)")
                            .font(Atlas.number(14))
                            .foregroundColor(Atlas.ink)
                        Spacer(minLength: 0)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("Health \(t.defenderHp) to \(t.defenderHpAfter)")
                }
                Text(t.intercept ?? (t.safe ? "\(t.note ?? "Enemy Fighters may intercept") · tap the target again" : "Tap the target again to strike"))
                    .font(Atlas.body(13))
                    .foregroundColor(t.intercept == nil ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
                HStack {
                    Spacer(minLength: 0)
                    Button {
                        game.airStrike(aim.plane, t.at)
                    } label: {
                        Text("Strike").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                }
                .padding(.trailing, 10)
            } else {
                Text(aim.sub)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

/// The city page's aircraft: each based there, with what it is doing; a tap opens its air wing page.
struct AirCitySection: View {
    let city: UInt32
    let snapshot: Snapshot
    let game: NativeGame

    var body: some View {
        let planes = (snapshot.aircraft ?? []).filter { $0.city == city }
        if !planes.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Aircraft")
                VStack(spacing: 0) {
                    ForEach(Array(planes.enumerated()), id: \.offset) { index, plane in
                        if index > 0 { RowSeparator() }
                        Button {
                            game.openAir(plane.id)
                        } label: {
                            HStack(spacing: 8) {
                                AirRowLabel(picture: plane.picture, title: plane.name, sub: plane.status, trailing: "Health \(plane.hp)",
                                            chosen: false, dim: false)
                                Image(systemName: "chevron.right")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundColor(Atlas.muted)
                                    .padding(.trailing, 12)
                            }
                        }
                        .buttonStyle(RowStyle())
                        .accessibilityHint("Opens its air wing")
                    }
                }
                .rowGroup()
            }
        }
    }
}
