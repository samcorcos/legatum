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
                // The race and diplomacy pages cover the map (NativeRivals.swift).
                if snapshot.rivals != nil || snapshot.empire != nil {
                    RivalsLayer(snapshot: snapshot, game: game)
                }
            }
        }
    }
}

// MARK: Top

private func signed(_ n: Int) -> String { n >= 0 ? "+\(n)" : "−\(-n)" }

struct TopBar: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private func seconds(_ value: Double) -> String {
        String(format: "%.2f s", value)
    }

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
                Button { game.openResearch() } label: {
                    HStack(spacing: 4) {
                        Text(research)
                            .lineLimit(1)
                        Image(systemName: "chevron.right")
                            .font(.system(size: 10, weight: .semibold))
                    }
                    .font(Atlas.body(12))
                    .foregroundColor(snapshot.research.queue.isEmpty ? Atlas.accent : Atlas.science)
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .accessibilityHint("Choose research")
                // The victory race shares the research line, on the right (NativeRivals.swift).
                .modifier(RaceBeside(race: snapshot.race, game: game))
            }
            Spacer(minLength: 0)
            Menu {
                Button("Back to the title") { game.backToTitle() }
                Button("Classic screens") { game.useClassicScreens() }
                if let last = game.turnTimes.last, let slowest = game.turnTimes.max(by: { $0.seconds < $1.seconds }) {
                    // The test screens' turn timer (plans/native-client.md, PR 7).
                    Section("Turn times") {
                        Text("Latest turn: \(seconds(last.seconds)) (\(seconds(last.engineSeconds)) of it working out the turn)")
                        Text("Slowest turn: \(seconds(slowest.seconds)) (turn \(slowest.turn))")
                    }
                }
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

/// The tray (picker, forecast strip, unit or city) and the turn button. Only one control is ink-filled: the
/// tray's lead when it has one (Move or Attack, Found city where it can), else the turn button. While decisions are
/// left the turn button leads to the first of them (the web's Next), with End turn anyway beside it.
struct Foot: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var trayLeads: Bool {
        if snapshot.picker != nil || snapshot.preview != nil { return true }
        if let selected = snapshot.selected, selected.isUnit, selected.order == nil, selected.found?.ok == true {
            return true
        }
        // A city waiting for a build leads with Choose production.
        if let selected = snapshot.selected, !selected.isUnit, cityDecides(snapshot, selected.id) { return true }
        return false
    }

    /// The turn button's words: the first decision left, in the web's words, or End turn.
    private var turnLabel: (title: String, sub: String?) {
        if game.busy { return ("Ending turn…", nil) }
        guard let first = snapshot.decisions.first else { return ("End turn", nil) }
        switch first.kind {
        case "city":
            let name = snapshot.cities.first { $0.id == first.id }?.name
            return ("Choose production", name)
        case "research":
            return ("Choose research", nil)
        case "diplomacy":
            return ("Answer \(first.empire ?? "the offer")", first.what)
        default:
            let units = snapshot.decisions.filter { $0.kind == "unit" }.count
            return (units == 1 ? "1 unit needs orders" : "\(units) units need orders", nil)
        }
    }

    var body: some View {
        VStack(spacing: 8) {
            // A refusal inside the open picker is said there, under its title.
            if snapshot.picker == nil, let line = snapshot.notice ?? game.problem {
                NoticeLine(text: line)
            }
            if snapshot.finished {
                NoticeLine(text: "The game is over.")
            }
            if let picker = snapshot.picker {
                PickerSheet(picker: picker, snapshot: snapshot, game: game)
            } else if let preview = snapshot.preview {
                ForecastStrip(preview: preview, game: game)
            } else if let selected = snapshot.selected {
                if selected.isUnit {
                    UnitTray(unit: selected, game: game)
                } else {
                    CityTray(city: selected, game: game, decides: cityDecides(snapshot, selected.id))
                }
            }
            // The open picker is the decision: no turn row under it (its × puts it away).
            if snapshot.picker == nil {
                turnRow
            }
        }
        // An armed End turn anyway belongs to this turn's decisions: a new turn, or none left, disarms it (here on the
        // foot, which stays when the turn row hides), so a new turn always takes its own two taps.
        .onChange(of: snapshot.turn) { _ in armed = false }
        .onChange(of: snapshot.decisions.isEmpty) { _ in armed = false }
    }

    /// End turn anyway, armed by a first tap ("Tap again to end turn") and ended by a second within 4 s
    /// (docs/design/phone-native/02-spec.md §5), beside the turn button.
    @State private var armed = false
    /// Which arming the pending disarm belongs to: a later arming is not cut short by an earlier timer.
    @State private var arming = 0

    private var turnRow: some View {
        HStack(spacing: 8) {
            if !snapshot.decisions.isEmpty, !game.busy, !snapshot.finished {
                Button {
                    if armed {
                        armed = false
                        game.endTurn()
                    } else {
                        armed = true
                        arming += 1
                        let mine = arming
                        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
                            if arming == mine { armed = false }
                        }
                    }
                } label: {
                    Text(armed ? "Tap again to end turn" : "End turn anyway")
                        .foregroundColor(armed ? Atlas.accent : Atlas.ink)
                        .lineLimit(2)
                        .multilineTextAlignment(.center)
                }
                .buttonStyle(AtlasButtonStyle())
            }
            Spacer(minLength: 0)
            Button {
                game.next()
            } label: {
                HStack(spacing: 8) {
                    if game.busy { ProgressView().tint(trayLeads ? Atlas.ink : Atlas.paper) }
                    VStack(spacing: 0) {
                        Text(turnLabel.title)
                        if let sub = turnLabel.sub {
                            Text(sub)
                                .font(Atlas.body(12))
                                .lineLimit(1)
                        }
                    }
                }
                .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: !trayLeads))
            .disabled(game.busy || snapshot.finished)
        }
    }
}

/// The city still waits for a build this turn (one of the turn's decisions).
private func cityDecides(_ snapshot: Snapshot, _ city: UInt32) -> Bool {
    snapshot.decisions.contains { $0.kind == "city" && $0.id == city }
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

/// Your city: what it makes and when, and the way to the production picker.
struct CityTray: View {
    let city: Selected
    let game: NativeGame
    /// The city is one of the turn's decisions: Choose production leads.
    var decides = false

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
            Button(city.queue?.isEmpty == false ? "Change production" : "Choose production") {
                game.openProduction(city.id)
            }
            .buttonStyle(AtlasButtonStyle(filled: decides))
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

// MARK: Pickers

/// The production picker for a city, or the research picker: what can be chosen first, with its turns, then what
/// cannot yet, greyed with the reason. A tap chooses; a refusal is said under the title and the picker stays open.
struct PickerSheet: View {
    let picker: PickerSnapshot
    let snapshot: Snapshot
    let game: NativeGame

    private var title: String {
        if picker.isResearch { return "Choose research" }
        let name = snapshot.cities.first { $0.id == picker.city }?.name
        return name.map { "Choose what \($0) builds" } ?? "Choose production"
    }

    /// The row's right-hand figure: its turns, nothing for a project (it runs until changed), "—" when unknown.
    private func turns(_ row: PickerRow) -> String {
        if row.isProject { return "" }
        guard let n = row.turns else { return "—" }
        return n == 1 ? "1 turn" : "\(n) turns"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(title)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                Spacer()
                CloseButton { game.closePicker() }
            }
            if let line = snapshot.notice ?? game.problem {
                Text(line)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(picker.rows.enumerated()), id: \.offset) { index, row in
                        let current = index == picker.current
                        Button {
                            game.choose(row, in: picker)
                        } label: {
                            HStack(alignment: .firstTextBaseline, spacing: 8) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(row.name)
                                        .font(Atlas.body(16))
                                        .foregroundColor(row.blocked == nil ? Atlas.ink : Atlas.muted)
                                    if let reason = row.blocked {
                                        Text(reason)
                                            .font(Atlas.body(12))
                                            .foregroundColor(Atlas.muted)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                }
                                Spacer(minLength: 8)
                                if current {
                                    let now = picker.isResearch ? "Researching now" : "Building now"
                                    let left = turns(row)
                                    Label(left.isEmpty ? now : "\(now) · \(left)", systemImage: "checkmark")
                                        .font(Atlas.body(13))
                                        .foregroundColor(Atlas.good)
                                } else if row.blocked == nil {
                                    Text(turns(row))
                                        .font(Atlas.number(14))
                                        .foregroundColor(Atlas.muted)
                                }
                            }
                            .padding(.vertical, 10)
                            .padding(.trailing, 10)
                            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(RowStyle())
                        .disabled(row.blocked != nil)
                        Divider().opacity(0.4)
                    }
                }
            }
            // About five and a half rows: the cut row says the list scrolls, and the map stays in view.
            .frame(maxHeight: 250)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}
