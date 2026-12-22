import SwiftUI

/// The New game page's answers from the shared setup rules (`crates/client/src/lobby.rs::page`, a port of the web's
/// `lobby.ts`): the lobby and every line worked out from it.
struct LobbyPage: Decodable {
    struct State: Decodable {
        let slots: [Slot]
        let seed: String
        let difficulty: String
        let blitz: Bool?
    }

    struct Slot: Decodable {
        let kind: String
        let name: String
        let faction: String
        let team: Int
    }

    struct Seat: Decodable {
        let teamLabel: Int
        let teams: [Team]
    }

    struct Team: Decodable, Hashable {
        let team: Int
        let label: Int
        let isNew: Bool
    }

    let lobby: State
    let standardLine: String
    let blitzLine: String
    let blitzLines: [String]
    let notes: [String]
    let problems: [String]
    let empires: Int
    let mapLabel: String
    let opponents: String
    let sharedTeams: Bool
    let teamCount: Int
    /// Every empire is AI: the game is watched, not played (the first empire set to Watch).
    let watching: Bool?
    let seats: [Seat]
    let maxPlayers: Int
    let minSeats: Int

    var isBlitz: Bool { lobby.blitz == true }
    var isWatching: Bool { watching == true }
}

/// The lobby being set up. Each change goes through the shared rules and comes back as a new page; the lobby itself
/// is kept as the engine's JSON, so nothing is lost on the way through Swift.
final class NativeSetup: ObservableObject {
    @Published private(set) var page: LobbyPage?
    /// Teams are shown; on while two empires share a team.
    @Published var teamsOn = false
    private var lobby: Any?

    /// The AI level a new game starts with: the last one chosen.
    private static let levelKey = "nativeLobbyLevel"

    /// A game started since the page was last set up: the next New game is a new one.
    var stale = false

    /// Open the page: the lobby as the player left it, or a new one the first time and after a game started.
    func open(faction: String) {
        if page == nil || stale { reset(faction: faction) }
    }

    /// A new free-for-all with a new map, you as `faction`, at the last AI level.
    func reset(faction: String) {
        stale = false
        let level = UserDefaults.standard.string(forKey: Self.levelKey) ?? "Hard"
        let seed = String(UInt64.random(in: 1...UInt64.max))
        take(["m": "new", "mode": "solo", "seed": seed, "level": level])
        teamsOn = false
        change(["m": "set_slot", "seat": 0, "patch": ["faction": faction]])
    }

    func change(_ change: [String: Any]) {
        guard let lobby else { return }
        if change["m"] as? String == "set_difficulty", let level = change["level"] as? String {
            UserDefaults.standard.set(level, forKey: Self.levelKey)
        }
        take(["m": "apply", "lobby": lobby, "change": change])
    }

    /// The game to start, as GameSetup JSON for `legatum_client_new`, or the reason it cannot start.
    func setupJSON() -> Result<String, EngineError> {
        guard let lobby else { return .failure(EngineError("The game could not be set up.")) }
        return Self.call(["m": "setup", "lobby": lobby])
    }

    private func take(_ request: [String: Any]) {
        guard case .success(let text) = Self.call(request),
              let data = text.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let next = try? JSONDecoder().decode(LobbyPage.self, from: data) else { return }
        lobby = object["lobby"]
        page = next
        if next.sharedTeams { teamsOn = true }
    }

    /// The setup rules need no game: they answer on any thread.
    private static func call(_ request: [String: Any]) -> Result<String, EngineError> {
        guard let body = EngineSide.json(request), let args = EngineSide.json(["m": "lobby_call", "a": [body]]) else {
            return .failure(EngineError("The game could not be set up."))
        }
        return SnapshotDecoder.decode(String.self, from: LegatumEngine.call(args))
    }
}

/// A choice with one line under its name.
private struct Choice: Identifiable {
    let id: String
    let line: String
}

/// One line under an AI level, as on the web's phone setup.
private let levelLines = [
    Choice(id: "Easy", line: "Timid. Misses some of its best moves."),
    Choice(id: "Normal", line: "The standard AI."),
    Choice(id: "Hard", line: "Plans ahead. No bonuses: it just decides better."),
]

/// New game: your people, Standard or Blitz, opponents, AI level and map, with Start game in the bottom-right slot
/// (the web's phone setup, `app/src/mobile/pregame/SoloSetup.tsx`, in the native screens' pattern).
struct SetupView: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var setup: NativeSetup
    @State private var picking: Int?
    @State private var opponentsOpen = false
    @State private var howBlitz = false
    @State private var more = false
    @State private var seedText = ""
    @FocusState private var seedFocused: Bool

    var body: some View {
        if let seat = picking, let page = setup.page {
            PeoplePicker(game: game, title: page.isWatching ? "Choose an empire" : seat == 0 ? "Your people" : "Choose an opponent",
                         allowsRandom: seat != 0, chosen: page.lobby.slots[seat].faction) { faction in
                if seat == 0, !page.isWatching { game.faction = faction }
                setup.change(["m": "set_slot", "seat": seat, "patch": ["faction": faction]])
                picking = nil
            } onClose: { picking = nil }
        } else if opponentsOpen {
            OpponentsView(game: game, setup: setup, picking: $picking) { opponentsOpen = false }
        } else {
            form
        }
    }

    private var form: some View {
        PageFrame(title: "New game", onBack: { game.closeSetup() }) {
            if let page = setup.page {
                content(page)
            }
        } dock: {
            dock
        }
        .onAppear { seedText = setup.page?.lobby.seed ?? "" }
    }

    @ViewBuilder
    private func content(_ page: LobbyPage) -> some View {
        let you = page.lobby.slots[0]
        Button {
            Feel.select()
            picking = 0
        } label: {
            VStack(spacing: 0) {
                PeopleBanner(faction: you.faction)
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(page.isWatching ? "An AI plays this empire" : "You play")
                            .font(Atlas.body(13)).foregroundColor(Atlas.muted)
                        Text(game.name(of: you.faction)).font(Atlas.title(22)).foregroundColor(Atlas.ink)
                    }
                    Spacer()
                    Image(systemName: "chevron.right").foregroundColor(Atlas.muted)
                }
                .padding(16)
            }
            .rowGroup()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)

        SetupSection(title: "Game") {
            Segments(options: [Choice(id: "Standard", line: page.standardLine), Choice(id: "Blitz", line: page.blitzLine)],
                     chosen: page.isBlitz ? "Blitz" : "Standard") { id in
                setup.change(["m": "set_blitz", "on": id == "Blitz"])
            }
            if page.isBlitz {
                Disclosure(title: "How Blitz works", open: $howBlitz)
                if howBlitz {
                    ForEach(page.blitzLines, id: \.self) { Hint(text: $0) }
                }
            }
        }

        SetupSection(title: page.isWatching ? "Other empires" : "Opponents", trailing: AnyView(
            CountStepper(value: page.lobby.slots.count - 1,
                    canLower: page.lobby.slots.count > page.minSeats,
                    canRaise: page.lobby.slots.count < page.maxPlayers, noun: page.isWatching ? "empire" : "opponent") { up in
                setup.change(up ? ["m": "add_slot"] : ["m": "remove_slot", "seat": page.lobby.slots.count - 1])
            })) {
            Row(title: page.opponents) {
                Feel.select()
                opponentsOpen = true
            }
        }

        SetupSection(title: "AI level") {
            VStack(spacing: 0) {
                ForEach(levelLines) { level in
                    RadioRow(title: level.id, line: level.line, on: page.lobby.difficulty == level.id) {
                        setup.change(["m": "set_difficulty", "level": level.id])
                    }
                    if level.id != levelLines.last?.id {
                        RowSeparator().padding(.leading, 16)
                    }
                }
            }
            .rowGroup()
        }

        SetupSection(title: "Map") {
            Segments(options: [Choice(id: "Small", line: "2–4 empires"), Choice(id: "Standard", line: "5–8 empires"),
                               Choice(id: "Large", line: "8 empires")],
                     chosen: page.mapLabel) { id in
                setup.change(["m": "set_map_size", "size": id])
            }
            ForEach(page.notes, id: \.self) { Hint(text: $0) }
        }

        Disclosure(title: "More options", sub: page.isWatching ? "Watching every AI · map seed" : "Watch the AI play · map seed", open: $more)
        if more {
            // Reachable while watching too, so nothing here says "your" (legatum-ui).
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "First empire")
                Segments(options: [Choice(id: "Play", line: "A person leads it"), Choice(id: "Watch", line: "Every empire is AI")],
                         chosen: page.isWatching ? "Watch" : "Play") { id in
                    setup.change(["m": "set_slot", "seat": 0, "patch": ["kind": id == "Watch" ? "ai" : "you"]])
                }
                SectionHeading(title: "Map seed")
            }
            HStack(spacing: 8) {
                TextField("Map seed", text: $seedText)
                    .keyboardType(.numberPad)
                    .focused($seedFocused)
                    .font(Atlas.body(16))
                    .padding(.horizontal, 12)
                    .frame(minHeight: 44)
                    .background(RoundedRectangle(cornerRadius: 10).fill(Atlas.vellum))
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(Atlas.rule, lineWidth: 1))
                    .onChange(of: seedText) { text in
                        if text != page.lobby.seed { setup.change(["m": "set_seed", "seed": text]) }
                    }
                // The number pad has no return key, and a keyboard toolbar needs a navigation view on iOS 15.
                if seedFocused {
                    Button("Done") { seedFocused = false }
                        .buttonStyle(AtlasButtonStyle())
                } else {
                    Button("New map") {
                        Feel.select()
                        seedText = String(UInt64.random(in: 1...UInt64.max))
                    }
                    .buttonStyle(AtlasButtonStyle())
                }
            }
        }
    }

    private var dock: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let problem = setup.page?.problems.first ?? game.problem {
                Text(problem)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Button {
                game.newGame()
            } label: {
                VStack(spacing: 1) {
                    Text(game.busy ? "Starting…" : setup.page?.isWatching == true ? "Watch AI vs AI" : "Start game")
                    if let page = setup.page {
                        Text("\(page.isBlitz ? "Blitz · " : "")\(page.empires) empires · \(page.mapLabel.lowercased()) map")
                            .font(.system(size: 12))
                            .minimumScaleFactor(1)
                            .fixedSize(horizontal: false, vertical: true)
                            .opacity(0.8)
                    }
                }
                .padding(.vertical, 4)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .disabled(game.busy || setup.page?.problems.isEmpty != true)
        }
    }
}

/// Opponents: the Teams switch, then one row per empire with its people and, with Teams on, its team.
struct OpponentsView: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var setup: NativeSetup
    @Binding var picking: Int?
    let onDone: () -> Void

    var body: some View {
        PageFrame(title: setup.page?.isWatching == true ? "Other empires" : "Opponents", onBack: onDone) {
            if let page = setup.page {
                VStack(spacing: 0) {
                    Toggle(isOn: Binding(get: { setup.teamsOn }, set: { on in
                        Feel.select()
                        if !on { setup.change(["m": "teams_off"]) }
                        setup.teamsOn = on
                    })) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Teams").font(Atlas.body(17)).foregroundColor(Atlas.ink)
                            Text(!setup.teamsOn ? "Everyone for themselves"
                                 : page.sharedTeams ? "\(page.teamCount) teams · teammates share vision and win together"
                                 : "Tap a team to group empires")
                                .font(Atlas.body(13)).foregroundColor(Atlas.muted)
                        }
                    }
                    .tint(Atlas.accent)
                    .padding(16)
                }
                .rowGroup()

                VStack(spacing: 0) {
                    ForEach(seats(page), id: \.self) { i in
                        row(page, i)
                        if i != seats(page).last {
                            RowSeparator().padding(.leading, 16)
                        }
                    }
                }
                .rowGroup()
            }
        } dock: {
            Button {
                Feel.select()
                onDone()
            } label: {
                Text("Done").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    private func seats(_ page: LobbyPage) -> [Int] {
        setup.teamsOn ? Array(page.lobby.slots.indices) : Array(page.lobby.slots.indices.dropFirst())
    }

    private func row(_ page: LobbyPage, _ i: Int) -> some View {
        let slot = page.lobby.slots[i]
        return HStack(spacing: 8) {
            Button {
                Feel.select()
                picking = i
            } label: {
                HStack(spacing: 10) {
                    PeoplePortrait(faction: slot.faction == "Random" ? nil : slot.faction)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(slot.faction == "Random" ? "Random people" : game.name(of: slot.faction))
                            .font(Atlas.body(17).weight(.semibold)).foregroundColor(Atlas.ink)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                        HStack(spacing: 4) {
                            Text(page.isWatching ? "Empire \(i + 1)" : i == 0 ? "You" : "Opponent \(i)").font(Atlas.body(13))
                            // At 320 pt the name has no room for it beside the team button.
                            if setup.teamsOn {
                                Image(systemName: "chevron.right")
                                    .font(.system(size: 12, weight: .semibold))
                                    .accessibilityHidden(true)
                            }
                        }
                        .foregroundColor(Atlas.muted)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if !setup.teamsOn {
                        Image(systemName: "chevron.right").foregroundColor(Atlas.muted)
                    }
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if setup.teamsOn {
                Menu {
                    ForEach(page.seats[i].teams, id: \.self) { team in
                        Button(team.isNew ? "New team" : "Team \(team.label)") {
                            Feel.select()
                            setup.change(["m": "set_slot", "seat": i, "patch": ["team": team.team]])
                        }
                    }
                } label: {
                    HStack(spacing: 4) {
                        Text("Team \(page.seats[i].teamLabel)")
                        Image(systemName: "chevron.down").font(.system(size: 12, weight: .semibold))
                    }
                    .font(Atlas.body(14).weight(.semibold))
                    .foregroundColor(Atlas.ink)
                    .padding(.horizontal, 12)
                    .frame(minHeight: 36)
                    .background(Capsule().stroke(Atlas.rule, lineWidth: 1))
                    // Drawn 36 pt high; tapped across 44.
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .frame(minHeight: 60)
    }
}

/// Every people, plus Random for an opponent.
struct PeoplePicker: View {
    @ObservedObject var game: NativeGame
    let title: String
    let allowsRandom: Bool
    let chosen: String
    let onPick: (String) -> Void
    let onClose: () -> Void

    var body: some View {
        PageFrame(title: title, onBack: onClose) {
            VStack(spacing: 0) {
                let choices = (allowsRandom ? [FactionChoice(id: "Random", name: "Random people")] : []) + game.factions
                ForEach(choices) { choice in
                    Button {
                        Feel.select()
                        onPick(choice.id)
                    } label: {
                        HStack(spacing: 12) {
                            PeoplePortrait(faction: choice.id == "Random" ? nil : choice.id, size: 56)
                                .padding(.vertical, 6)
                            Text(choice.name).font(Atlas.body(17)).foregroundColor(Atlas.ink)
                            Spacer()
                            if chosen == choice.id {
                                Image(systemName: "checkmark")
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundColor(Atlas.accent)
                            }
                        }
                        .padding(.horizontal, 16)
                        .frame(minHeight: 48)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(RowStyle())
                    .accessibilityAddTraits(chosen == choice.id ? .isSelected : [])
                    if choice.id != choices.last?.id {
                        RowSeparator().padding(.leading, 16)
                    }
                }
            }
            .rowGroup()
        } dock: {
            // A tap on a people chooses it and closes the page; Done keeps the one with the checkmark.
            Button {
                Feel.select()
                onClose()
            } label: {
                Text("Done").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

private struct SetupSection<Content: View>: View {
    let title: String
    var trailing: AnyView?
    @ViewBuilder let content: () -> Content

    init(title: String, trailing: AnyView? = nil, @ViewBuilder content: @escaping () -> Content) {
        self.title = title
        self.trailing = trailing
        self.content = content
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                SectionHeading(title: title)
                Spacer()
                if let trailing { trailing }
            }
            content()
        }
    }
}

/// Two or three choices side by side, each with a line under its name.
private struct Segments: View {
    let options: [Choice]
    let chosen: String
    let onPick: (String) -> Void

    var body: some View {
        HStack(spacing: 6) {
            ForEach(options) { option in
                let on = option.id == chosen
                Button {
                    if !on { Feel.select() }
                    onPick(option.id)
                } label: {
                    VStack(spacing: 2) {
                        Text(option.id).font(Atlas.body(15).weight(.semibold))
                        Text(option.line).font(Atlas.body(12)).multilineTextAlignment(.center)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .foregroundColor(on ? Atlas.ink : Atlas.muted)
                    .frame(maxWidth: .infinity, minHeight: 56)
                    .padding(.vertical, 6)
                    .padding(.horizontal, 4)
                    .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                    // The one filled control is Start game: a chosen option is an ink outline.
                    .overlay(RoundedRectangle(cornerRadius: 12)
                        .strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 1.5 : 1))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
    }
}

private struct RadioRow: View {
    let title: String
    let line: String
    let on: Bool
    let onPick: () -> Void

    var body: some View {
        Button {
            if !on { Feel.select() }
            onPick()
        } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(Atlas.body(16).weight(.semibold)).foregroundColor(Atlas.ink)
                    Text(line).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer()
                if on {
                    Image(systemName: "checkmark")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                }
            }
            .padding(.horizontal, 16)
            .frame(minHeight: 56)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

private struct Row: View {
    let title: String
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            HStack {
                Text(title).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer()
                Image(systemName: "chevron.right").foregroundColor(Atlas.muted)
            }
            .padding(.horizontal, 16)
            .frame(minHeight: 52)
            .rowGroup()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct CountStepper: View {
    let value: Int
    let canLower: Bool
    let canRaise: Bool
    /// "opponent", or "empire" while every empire is AI.
    var noun = "opponent"

    /// "1 other empire", "5 opponents": the count as VoiceOver says it.
    private var spokenCount: String {
        let one = noun == "empire" ? "other empire" : "opponent"
        return value == 1 ? "1 \(one)" : "\(value) \(one)s"
    }
    let onStep: (Bool) -> Void

    var body: some View {
        HStack(spacing: 0) {
            step("minus", up: false, enabled: canLower, label: "One fewer \(noun)")
            Text("\(value)").font(Atlas.number(16)).foregroundColor(Atlas.ink).frame(minWidth: 28)
                .accessibilityLabel(spokenCount)
            step("plus", up: true, enabled: canRaise, label: "One more \(noun)")
        }
        .background(Capsule().fill(Atlas.vellum))
        .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
    }

    private func step(_ symbol: String, up: Bool, enabled: Bool, label: String) -> some View {
        Button {
            Feel.select()
            onStep(up)
        } label: {
            Image(systemName: symbol).font(.system(size: 14, weight: .semibold)).frame(width: 44, height: 44)
        }
        .foregroundColor(enabled ? Atlas.ink : Atlas.rule)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}

private struct Disclosure: View {
    let title: String
    var sub: String?
    @Binding var open: Bool

    var body: some View {
        Button {
            Feel.select()
            open.toggle()
        } label: {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(Atlas.body(15)).foregroundColor(Atlas.ink)
                    if let sub { Text(sub).font(Atlas.body(12)).foregroundColor(Atlas.muted) }
                }
                Spacer()
                Image(systemName: open ? "chevron.up" : "chevron.down").foregroundColor(Atlas.muted)
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(open ? "Expanded" : "Collapsed")
    }
}

private struct Hint: View {
    let text: String

    var body: some View {
        Text(text).font(Atlas.body(13)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
    }
}
