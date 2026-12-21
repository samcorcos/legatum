import SwiftUI

/// The game: the map full bleed, the turn's numbers on top, and at the foot one tray (the forecast strip, the
/// selected unit or city) above the turn button. Everything shown comes from the session's snapshot.
struct GameView: View {
    @ObservedObject var game: NativeGame

    var body: some View {
        ZStack {
            MapView(game: game)
                .ignoresSafeArea()
            if let snapshot = game.snapshot {
                VStack(spacing: 8) {
                    TopBar(snapshot: snapshot, game: game)
                    if !game.summary.isEmpty {
                        TurnSummary(lines: game.summary) { game.dismissSummary() }
                            .transition(.opacity)
                    }
                    Spacer(minLength: 0)
                    Foot(snapshot: snapshot, game: game)
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 4)
                .animation(.easeOut(duration: 0.18), value: game.summary)
            }
        }
    }
}

// MARK: Top

private func signed(_ n: Int) -> String { n >= 0 ? "+\(n)" : "−\(-n)" }

struct TopBar: View {
    let snapshot: Snapshot
    let game: NativeGame

    private var research: String {
        guard let tech = snapshot.research.queue.first else { return "No research chosen" }
        guard let turns = snapshot.research.turnsLeft else { return tech.name }
        return "\(tech.name) · \(turns) \(turns == 1 ? "turn" : "turns")"
    }

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 12) {
                    Text("Turn \(snapshot.turn)")
                        .font(Atlas.title(18))
                        .foregroundColor(Atlas.ink)
                    Text("\(snapshot.gold) Gold (\(signed(snapshot.goldPerTurn)))")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.gold)
                    Text("\(signed(snapshot.sciencePerTurn)) Science")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.science)
                }
                .lineLimit(1)
                .minimumScaleFactor(0.75)
                Text(research)
                    .font(Atlas.body(12))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(1)
            }
            Spacer(minLength: 0)
            Menu {
                Button("Back to the title") { game.backToTitle() }
                Button("Classic screens") { game.useClassicScreens() }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Menu")
        }
        .padding(.leading, 14)
        .padding(.trailing, 2)
        .padding(.vertical, 2)
        .plaque(corner: 22)
    }
}

/// What the turn that just ended did to you, for a few seconds (tap to put it away).
struct TurnSummary: View {
    let lines: [String]
    let dismiss: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                Text(line)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .plaque(corner: 14)
        .onTapGesture(perform: dismiss)
        .accessibilityAddTraits(.isButton)
    }
}

// MARK: Foot

/// The tray (forecast strip, unit or city) and the turn button. Only one control is ink-filled: the tray's lead
/// when it has one (Move or Attack, Found city where it can), else the turn button.
struct Foot: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var unitsWaiting: Bool { !snapshot.unitsNeedingOrders.isEmpty }

    private var trayLeads: Bool {
        if snapshot.preview != nil { return true }
        if let selected = snapshot.selected, selected.isUnit, selected.order == nil, selected.found?.ok == true {
            return true
        }
        return false
    }

    private var turnLabel: String {
        if game.busy { return "Ending turn…" }
        return unitsWaiting ? "Next unit" : "End turn"
    }

    var body: some View {
        VStack(spacing: 8) {
            if let line = snapshot.notice ?? game.problem {
                NoticeLine(text: line)
            }
            if snapshot.finished {
                NoticeLine(text: "The game is over.")
            }
            if let preview = snapshot.preview {
                ForecastStrip(preview: preview, game: game)
            } else if let selected = snapshot.selected {
                if selected.isUnit {
                    UnitTray(unit: selected, game: game)
                } else {
                    CityTray(city: selected, game: game)
                }
            }
            HStack {
                Spacer()
                Button {
                    if unitsWaiting { game.nextUnit() } else { game.endTurn() }
                } label: {
                    HStack(spacing: 8) {
                        if game.busy { ProgressView().tint(trayLeads ? Atlas.ink : Atlas.paper) }
                        Text(turnLabel)
                    }
                    .frame(minWidth: 132)
                }
                .buttonStyle(AtlasButtonStyle(filled: !trayLeads))
                .disabled(game.busy || snapshot.finished)
            }
        }
    }
}

/// One line saying why the last tap or button did nothing.
struct NoticeLine: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .plaque(corner: 14)
    }
}

/// The × at a tray's top right: puts the selection down.
struct CloseButton: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 15, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel("Close")
    }
}

// MARK: Unit tray

struct UnitTray: View {
    let unit: Selected
    let game: NativeGame

    private var stats: String {
        let hp = unit.hp ?? 0
        let moves = unit.movesLeft ?? 0
        let max = unit.maxMoves ?? 0
        return "Health \(hp) · \(moves) of \(max) \(max == 1 ? "move" : "moves")"
    }

    private func orderLine(_ order: OrderTag) -> String {
        switch order.type {
        case "MoveUnit", "MoveUnitPath": return "Ordered to move: its route is on the map"
        case "FoundCity": return "Founds a city when you end the turn"
        case "SkipUnit": return "Skips this turn"
        case "SleepUnit": return "Sleeping until you wake it"
        default: return "Has an order this turn"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(unit.name)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.deselect() }
            }
            Text(unit.order.map(orderLine) ?? stats)
                .font(Atlas.body(14))
                .foregroundColor(unit.order == nil ? Atlas.ink : Atlas.muted)
            HStack(spacing: 8) {
                if unit.order != nil {
                    Button("Cancel order") { game.cancelOrder() }
                        .buttonStyle(AtlasButtonStyle())
                } else {
                    if let found = unit.found {
                        Button("Found city") { game.found() }
                            .buttonStyle(AtlasButtonStyle(filled: found.ok))
                            .disabled(!found.ok)
                    }
                    Button("Skip") { game.skip() }
                        .buttonStyle(AtlasButtonStyle())
                    Button("Sleep") { game.sleep() }
                        .buttonStyle(AtlasButtonStyle())
                }
            }
            if unit.order == nil, let found = unit.found, !found.ok, let blocker = found.blocker {
                Text(blocker)
                    .font(Atlas.body(13))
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

// MARK: City tray

/// Your city, until the city tray and its pickers come (PR 5): what it makes and when.
struct CityTray: View {
    let city: Selected
    let game: NativeGame

    private var making: String {
        guard let first = city.queue?.first else { return "Building nothing" }
        guard let turns = city.turnsToComplete else { return "Making \(first.name)" }
        return "Making \(first.name) · \(turns) \(turns == 1 ? "turn" : "turns")"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(city.name)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.deselect() }
            }
            Text("Population \(city.population ?? 0)")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.ink)
            Text(making)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

// MARK: Forecast strip

/// The previewed move or attack: when it arrives, what may stop it, and for an attack how the fight goes. Its
/// button (or a second tap on the same tile) gives the order.
struct ForecastStrip: View {
    let preview: Preview
    let game: NativeGame

    private var when: String {
        let again = preview.attack ? "tap the target again" : "tap the tile again"
        if preview.turns <= 1 {
            return "\(preview.attack ? "Attacks" : "Arrives") this turn · \(again)"
        }
        return "\(preview.attack ? "Reaches it in" : "Takes") \(preview.turns) turns · \(again)"
    }

    private func headline(_ f: Forecast) -> (text: String, colour: Color) {
        switch (f.winChance >= 100, f.lossChance >= 100) {
        case (true, true): return ("Both sides are destroyed", Atlas.ink)
        case (true, false): return ("You win the fight", Atlas.good)
        case (false, true): return ("Your unit is destroyed", Atlas.bad)
        case (false, false): return ("Both sides survive", Atlas.ink)
        }
    }

    /// One row: who, health before → after, and the loss in red.
    private func health(_ label: String, _ hp: Int, _ after: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(label)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
            Spacer(minLength: 4)
            Text("\(hp) → \(after)")
                .font(Atlas.number(14))
                .foregroundColor(Atlas.ink)
            Text(after < hp ? "−\(hp - after)" : "No damage")
                .font(Atlas.number(13))
                .foregroundColor(after < hp ? Atlas.bad : Atlas.muted)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(preview.attack ? "Attack" : "Move here")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.deselect() }
            }
            if let f = preview.forecast {
                let line = headline(f)
                Text(line.text)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundColor(line.colour)
                health(f.cityFire > 0 ? "Your unit (city fire included)" : "Your unit", f.attackerHp, f.attackerHpAfter)
                    .padding(.trailing, 10)
                health("The target", f.defenderHp, f.defenderHpAfter)
                    .padding(.trailing, 10)
                ForEach([f.strike, f.risk].compactMap { $0 }, id: \.self) { line in
                    Text(line)
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Text(when)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
            if let risk = preview.riskText {
                Text(risk)
                    .font(Atlas.body(13))
                    .foregroundColor(preview.riskCalm == true ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Button {
                game.confirm()
            } label: {
                Text(preview.attack ? "Attack" : "Move").frame(maxWidth: .infinity)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .padding(.trailing, 10)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}
