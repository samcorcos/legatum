import SwiftUI

// Aircraft on the native screens (plans/native-client.md, Phase 2b): the air wing page for one aircraft and its base
// (strike, scout, move to another city, upgrade, or keep it as it is), the bar shown while a strike or a recon is
// aimed on the map, and the city page's list of the aircraft based there. Everything comes from the session's
// snapshot (`air_page`, `air_aim`, `aircraft`; crates/native/src/air.rs); the rules are crates/client/src/air.rs.

struct AirWingPage: Decodable {
    let plane: UInt32
    let name: String
    let city: UInt32
    let cityName: String
    let hp: Int
    let fighter: Bool
    let status: String
    let reach: String
    let unsupplied: String?
    let ordered: Bool
    let held: Bool
    let hangar: [AirHangarRow]
    let targets: [AirTargetRow]
    let noTarget: String?
    let reconBlocker: String?
    let rebases: [AirRebaseRow]
    let upgrades: [AirUpgradeRow]
    let holdLabel: String?
}

struct AirHangarRow: Decodable {
    let id: UInt32
    let name: String
    let hp: Int
    let status: String
    let free: Bool
}

struct AirTargetRow: Decodable {
    let at: HexPos
    let name: String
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
    let blocker: String?
}

/// Aiming on the map (`air_aim`): the line to show, and the tapped strike's forecast.
struct AirAimState: Decodable {
    let plane: UInt32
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
}

/// One of your aircraft in a line (`aircraft`).
struct AirLine: Decodable {
    let id: UInt32
    let city: UInt32
    let name: String
    let hp: Int
    let status: String
}

extension NativeGame {
    func openAir(_ plane: UInt32) { send(["m": "open_air", "plane": Int(plane)]) }
    func aimAir(_ plane: UInt32, _ aim: String) { send(["m": "aim_air", "plane": Int(plane), "aim": aim]) }
    func stopAim() { send(["m": "stop_aim"]) }
    func airStrike(_ plane: UInt32, _ at: HexPos) {
        Feel.commitAttack()
        send(["m": "air_strike", "plane": Int(plane), "target": ["q": Int(at.q), "r": Int(at.r)]])
    }
    func rebase(_ plane: UInt32, to city: UInt32) { send(["m": "rebase", "plane": Int(plane), "to": Int(city)]) }
    func upgradeAircraft(_ plane: UInt32, to via: String) {
        send(["m": "upgrade_aircraft", "plane": Int(plane), "to": via])
    }
    func holdAir(_ plane: UInt32) { send(["m": "hold_air", "plane": Int(plane)]) }
    func cancelAirOrder(_ plane: UInt32) { send(["m": "cancel_air_order", "plane": Int(plane)]) }
}

/// What the player picked on the page, waiting for the button bottom right.
private enum AirChoice: Equatable {
    case target(HexPos)
    case rebase(UInt32)
    case upgrade(String)
}

struct AirWingPageView: View {
    let page: AirWingPage
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame
    @State private var choice: AirChoice?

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
            kicker: "Based in \(page.cityName) · Health \(page.hp)",
            dismiss: .close,
            onBack: { game.closePage() }
        ) {
            status
            if page.hangar.count > 1 { hangar }
            if !page.ordered {
                strike
                scout
                if !page.rebases.isEmpty { rebases }
                if !page.upgrades.isEmpty { upgrades }
            }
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
                    if page.held, choice == nil, !page.ordered {
                        Button("Give orders") { game.holdAir(page.plane) }
                            .buttonStyle(AtlasButtonStyle())
                    }
                    primary
                }
            }
        }
        .onChange(of: page.plane) { _ in choice = nil }
        .onChange(of: page.ordered) { _ in choice = nil }
    }

    /// The one filled button: the chosen row's order, Cancel order, or keeping it as it is.
    @ViewBuilder private var primary: some View {
        if page.ordered {
            Button("Cancel order") { game.cancelAirOrder(page.plane) }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(over)
        } else if let choice, let chosen = action(for: choice) {
            Button {
                chosen.act()
            } label: {
                Text(chosen.label).lineLimit(2).multilineTextAlignment(.center).frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(over)
        } else if page.held {
            Button("Done") { game.closePage() }
                .buttonStyle(AtlasButtonStyle(filled: true))
        } else if let hold = page.holdLabel {
            Button(hold) { game.holdAir(page.plane) }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(over)
        }
    }

    private func action(for choice: AirChoice) -> (label: String, act: () -> Void)? {
        switch choice {
        case .target(let at):
            guard let row = page.targets.first(where: { $0.at == at }), !row.peace else { return nil }
            return ("Strike", { game.airStrike(page.plane, at) })
        case .rebase(let city):
            guard let row = page.rebases.first(where: { $0.city == city }), row.available else { return nil }
            return ("Move to \(row.name)", { game.rebase(page.plane, to: city) })
        case .upgrade(let via):
            guard let row = page.upgrades.first(where: { $0.via == via }), row.blocker == nil else { return nil }
            return ("Upgrade · \(row.cost) Gold", { game.upgradeAircraft(page.plane, to: via) })
        }
    }

    // MARK: Sections

    private var status: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(page.status)
                .font(.system(size: 16, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: 8) {
                Meter(value: page.hp, max: 100, colour: Atlas.health(Double(page.hp) / 100))
                    .frame(width: 80)
                Text("Health \(page.hp)")
                    .font(Atlas.number(13))
                    .foregroundColor(Atlas.muted)
            }
            Text(page.reach)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if let unsupplied = page.unsupplied {
                Text(unsupplied)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var hangar: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "In this hangar")
            VStack(spacing: 0) {
                ForEach(Array(page.hangar.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    Button {
                        if row.id != page.plane { game.openAir(row.id) }
                    } label: {
                        AirRowLabel(title: row.name, sub: row.status, trailing: "\(row.hp)",
                                    chosen: row.id == page.plane, dim: false)
                    }
                    .buttonStyle(RowStyle())
                    .accessibilityHint(row.free ? "Its order this turn is free" : "Its order this turn is given")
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
            if !page.targets.isEmpty {
                VStack(spacing: 0) {
                    ForEach(Array(page.targets.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        Button {
                            Feel.select()
                            choice = .target(row.at)
                            game.focus(row.at)
                        } label: {
                            AirRowLabel(title: row.name, sub: "\(row.place) · \(row.result)",
                                        trailing: row.peace ? "Peace" : nil,
                                        chosen: choice == .target(row.at), dim: row.peace,
                                        warn: row.kill)
                        }
                        .buttonStyle(RowStyle())
                        .disabled(row.peace || over)
                    }
                }
                .rowGroup()
                Button("Aim on the map") { game.aimAir(page.plane, "strike") }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(over || page.targets.allSatisfy(\.peace))
            }
        }
    }

    private var scout: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Scout")
            Text(page.reconBlocker ?? "Choose a tile on the map: you see 2 tiles around it next turn. It still uses this turn's order.")
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
            if page.reconBlocker == nil {
                Button("Choose a tile") { game.aimAir(page.plane, "recon") }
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
                                    trailing: nil, chosen: choice == .rebase(row.city), dim: !row.available)
                    }
                    .buttonStyle(RowStyle())
                    .disabled(!row.available || over)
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
                        AirRowLabel(title: "To \(row.name)", sub: row.blocker ?? row.effect,
                                    trailing: "\(row.cost) Gold", chosen: choice == .upgrade(row.via),
                                    dim: row.blocker != nil)
                    }
                    .buttonStyle(RowStyle())
                    .disabled(row.blocker != nil || over)
                }
            }
            .rowGroup()
        }
    }
}

/// A row on the air wing page: what, a line under it, a figure on the right, a check when chosen.
private struct AirRowLabel: View {
    let title: String
    let sub: String
    let trailing: String?
    let chosen: Bool
    let dim: Bool
    var warn: Bool = false

    var body: some View {
        HStack(alignment: .center, spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(Atlas.body(15))
                    .foregroundColor(dim ? Atlas.muted : Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                Text(sub)
                    .font(Atlas.body(12))
                    .foregroundColor(warn ? Atlas.good : Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 8)
            if let trailing {
                Text(trailing)
                    .font(Atlas.number(14))
                    .foregroundColor(Atlas.muted)
            }
            if chosen {
                Image(systemName: "checkmark")
                    .foregroundColor(Atlas.ink)
            }
        }
        .padding(.vertical, 8)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// While a strike or a recon is aimed on the map: what to tap, and for a tapped target the strike's forecast with
/// Strike bottom right. The × goes back to the air wing page.
struct AirAimBar: View {
    let aim: AirAimState
    let game: NativeGame

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(aim.target == nil ? aim.title : "Strike")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.stopAim() }
            }
            if let t = aim.target {
                Text(t.name)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                Text(t.result)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                if t.defenderHp > 0 {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text("The target")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                        Spacer(minLength: 4)
                        Text("\(t.defenderHp) → \(t.defenderHpAfter)")
                            .font(Atlas.number(14))
                            .foregroundColor(Atlas.ink)
                    }
                    .padding(.trailing, 10)
                }
                Text(t.intercept ?? "It can't hit back · tap the target again")
                    .font(Atlas.body(13))
                    .foregroundColor(t.intercept == nil ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
                HStack {
                    Spacer(minLength: 0)
                    Button("Strike") { game.airStrike(aim.plane, t.at) }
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
                                AirRowLabel(title: plane.name, sub: plane.status, trailing: "\(plane.hp)",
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
