import SwiftUI
import UIKit

// The online screens (OnlineGame.swift has the connection): Multiplayer (the list of games, with Host a game), the
// game room with its seats and Ready, and on the game screen one line on the other players that opens the players
// page. Words follow the web's (app/src/mobile/pregame/MultiplayerHome.tsx, GameRoom.tsx). Every page keeps the
// native page kit: one filled button, bottom right in the dock, with the notice above it.

/// The online page now: the list, joining, or the game room. The game itself is `GameView`.
struct OnlineScreen: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var online: OnlineModel

    var body: some View {
        Group {
            if let view = online.view {
                if let ended = view.ended, view.screen == "home" {
                    OnlineEnded(text: ended) { game.leaveOnlineGame() }
                } else if view.screen == "room" || view.screen == "joining", let room = view.room {
                    OnlineRoomPage(game: game, online: online, view: view, room: room)
                } else if view.screen == "joining" {
                    OnlineWaiting(title: "Joining") { game.leaveOnlineGame() }
                } else {
                    OnlineHome(game: game, online: online, view: view)
                }
            } else {
                OnlineWaiting(title: "Multiplayer") { game.closeOnline() }
            }
        }
        .modifier(OnlineAskDialog(game: game))
    }
}

// MARK: Kit

/// A dock: the notice (why the last tap did nothing) or a note above the buttons, the filled one on the right.
struct OnlineDock<Buttons: View>: View {
    var notice: String?
    var note: String?
    @ViewBuilder let buttons: () -> Buttons

    var body: some View {
        VStack(alignment: .trailing, spacing: 8) {
            if let notice {
                Text(notice)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if let note {
                Text(note)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            HStack(spacing: 8) {
                buttons()
            }
        }
    }
}

/// A text field in an outlined group.
struct OnlineField: View {
    let placeholder: String
    @Binding var text: String
    var characters = false

    var body: some View {
        TextField(placeholder, text: $text)
            .font(Atlas.body(17))
            .textInputAutocapitalization(characters ? .characters : .words)
            .disableAutocorrection(true)
            .padding(.horizontal, 12)
            .frame(minHeight: 48)
            .rowGroup()
    }
}

/// A host action that affects other players, asked first (`NativeGame.onlineAsk`).
enum OnlineAsk {
    /// `over`: the game has already ended, and leaving closes it: the others are still looking at the result.
    case endGame(over: Bool)
    /// `empire` is set in a game under way: the adjective ("Mongol") of the empire that gets no orders.
    case remove(seat: Int, name: String, empire: String?)

    var title: String {
        switch self {
        case .endGame(let over): return over ? "Close the game for everyone?" : "End the game for everyone?"
        case .remove(_, let name, _): return "Remove \(name)?"
        }
    }

    var message: String {
        switch self {
        case .endGame(let over):
            return over ? "The other players lose the result and the game report." : "Every player leaves and the game stops."
        case .remove(_, _, let empire):
            if let empire { return "The \(empire) empire gets no orders until you open the seat." }
            return "Their seat stays closed until you open it."
        }
    }
}

/// The host's confirmation: the safe choice is the cancel button.
struct OnlineAskDialog: ViewModifier {
    @ObservedObject var game: NativeGame

    func body(content: Content) -> some View {
        content.confirmationDialog(
            game.onlineAsk?.title ?? "",
            isPresented: Binding(get: { game.onlineAsk != nil }, set: { if !$0 { game.onlineAsk = nil } }),
            titleVisibility: .visible,
            presenting: game.onlineAsk
        ) { ask in
            switch ask {
            case .endGame(let over):
                Button(over ? "Close the game" : "End the game", role: .destructive) {
                    Feel.select()
                    game.leaveOnlineGame()
                }
                Button(over ? "Stay" : "Keep playing", role: .cancel) {}
            case .remove(let seat, let name, _):
                Button("Remove", role: .destructive) { game.onlineSeat(seat, name: name, remove: true) }
                Button("Keep \(name)", role: .cancel) {}
            }
        } message: { ask in
            Text(ask.message)
        }
    }
}

/// A page with only a spinner while something opens; Cancel goes back.
struct OnlineWaiting: View {
    let title: String
    let onCancel: () -> Void

    var body: some View {
        PageFrame(title: title, onBack: onCancel) {
            ProgressView()
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityLabel("Opening")
        } dock: {
            Button {
                Feel.select()
                onCancel()
            } label: { Text("Cancel").frame(minWidth: 132) }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

/// The online game is over for this phone (its seat was lost, or the host closed the room), though the others may play
/// on: say why, then back to the list.
struct OnlineEnded: View {
    let text: String
    let onBack: () -> Void

    var body: some View {
        PageFrame(title: "You're no longer in this game", onBack: onBack) {
            Text(text)
                .font(Atlas.body(16))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
        } dock: {
            Button {
                Feel.select()
                onBack()
            } label: { Text("Back to the games").frame(minWidth: 132) }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

// MARK: The list

/// Your name, the games you can join, and Host a game. The dock joins the first game open to you, with Host a game
/// beside it; with none, hosting is the call to action.
struct OnlineHome: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var online: OnlineModel
    let view: OnlineView
    @State private var name = OnlineSettings.name
    @State private var code = ""
    @FocusState private var typing: Bool

    /// The row the dock answers.
    private var lead: OnlineGameRow? {
        view.games.rows.first { $0.canJoin && !$0.full && !$0.joining }
    }

    private var codeHint: String {
        if let problem = view.codeProblem { return problem }
        return view.code.isEmpty ? "Add a code to lock your game." : "Friends type this code to take a seat."
    }

    var body: some View {
        PageFrame(title: "Multiplayer", onBack: { game.closeOnline() }) {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Your name")
                OnlineField(placeholder: "A Legatum player", text: $name)
                    .submitLabel(.done)
                    .focused($typing)
                    .onSubmit { online.setName(name) }
                    .onChange(of: typing) { focused in if !focused { online.setName(name) } }
                Text("Other players see this name.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Games you can join")
                gameList
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Your game")
                Text("Keep the app open while you play: if it closes, the game stops for everyone.")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                OnlineField(placeholder: "Private code (optional)", text: $code, characters: true)
                    .onChange(of: code) { online.setCode($0) }
                Text(codeHint)
                    .font(Atlas.body(13))
                    .foregroundColor(view.codeProblem == nil ? Atlas.muted : Atlas.bad)
                // With a game to join in the dock, hosting is the quiet choice here, as on the web.
                if joinLeads {
                    hostButton(filled: false)
                }
                savedGameRow
            }
        } dock: {
            // The note (when hosting works again, or the saved game hosted) only when no refusal is showing, and not
            // while the button itself says Opening….
            OnlineDock(notice: view.notice,
                       note: view.notice == nil && !view.hostBusy && !online.choosing
                           && (view.hostBlocked || view.hostSave != nil) ? view.hostLine : nil) {
                if let row = lead, joinLeads {
                    Button { join(row) } label: { Text("Join").frame(minWidth: 132) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .accessibilityLabel("Join \(row.name)")
                } else {
                    // Refused for now (the relay's limit): still there, but quiet, as the web's cannotRetry.
                    hostButton(filled: !view.hostBlocked)
                }
            }
        }
    }

    /// The dock joins a game rather than hosting one (never while a chosen save is being read).
    private var joinLeads: Bool { lead != nil && !view.hostLeads && !online.choosing }

    /// Hosting is under way, or a chosen save is still being read: the host controls wait.
    private var opening: Bool { view.hostBusy || online.choosing }

    private func hostButton(filled: Bool) -> some View {
        Button {
            Feel.commit()
            online.setName(name)
            online.send(["m": "host"])
        } label: {
            Text(opening ? "Opening…" : view.hostSave != nil ? "Host this save" : "Host a game")
                .frame(minWidth: filled ? 132 : nil)
        }
        .buttonStyle(AtlasButtonStyle(filled: filled))
        .disabled(opening || view.codeProblem != nil)
    }

    /// Host a saved game (a file on this phone), or, with one chosen, a new game instead: the web's quiet row.
    private var savedGameRow: some View {
        Button {
            Feel.select()
            online.setName(name)
            if view.hostSave != nil {
                online.send(["m": "drop_save"])
            } else {
                let online = self.online
                SaveFileSharing.pick { online.chooseSave($0) }
            }
        } label: {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(view.hostSave != nil ? "Host a new game instead" : "Host a saved game")
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.ink)
                    if view.hostSave == nil {
                        Text("From a file on this phone")
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.muted)
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                // It opens the file picker; with a save chosen it only switches back to a new game.
                if view.hostSave == nil {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(Atlas.muted)
                        .accessibilityHidden(true)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .rowGroup()
        .disabled(opening)
    }

    private func join(_ row: OnlineGameRow) {
        guard !online.choosing else { return }
        Feel.commit()
        online.setName(name)
        online.send(["m": "join", "room": row.room, "playing": row.playing, "locked": row.locked])
    }

    @ViewBuilder private var gameList: some View {
        switch view.games.state {
        case "loading":
            ProgressView()
                .accessibilityLabel("Looking for games")
        case "failed":
            Text("The list of games could not be loaded. Trying again…")
                .font(Atlas.body(15))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        default:
            if view.games.rows.isEmpty {
                Text("No games are being hosted right now. Host one, or ask a friend to.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(view.games.rows.enumerated()), id: \.element.id) { index, row in
                        if index > 0 { RowSeparator() }
                        OnlineGameRowView(row: row, answered: !view.hostLeads && row.room == lead?.room) { join(row) }
                    }
                }
                .rowGroup()
            }
        }
    }
}

/// One hosted game: its name, Locked, its line, and Join (outlined; the dock's own game in the accent).
struct OnlineGameRowView: View {
    let row: OnlineGameRow
    let answered: Bool
    let onJoin: () -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                if row.locked {
                    Label("Locked", systemImage: "lock.fill")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                }
                Text(row.line).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                if let note = row.note {
                    Text(note)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .accessibilityElement(children: .combine)
            Spacer(minLength: 8)
            if !row.full {
                Button(row.joining ? "Joining…" : row.verb, action: onJoin)
                    .buttonStyle(AtlasButtonStyle())
                    .overlay(Capsule().stroke(answered ? Atlas.accent : Color.clear, lineWidth: 2))
                    .disabled(!row.canJoin || row.joining)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 56)
    }
}

// MARK: The game room

/// The room before the game: its seats, your people, Ready, and for the host the settings and Start game.
struct OnlineRoomPage: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var online: OnlineModel
    let view: OnlineView
    let room: OnlineRoom
    @State private var pickingPeople = false
    @State private var code = ""

    private static let mapSizes = ["Small", "Standard", "Large"]
    private static let levels = ["Easy", "Normal", "Hard"]

    /// Other players sit in the room: the host's leaving ends it for them, so it asks first.
    private var hasGuests: Bool {
        room.seats.contains { $0.kind == "human" && $0.occupant != nil && !$0.mine }
    }

    private var firstOpen: OnlineRoomSeat? {
        room.seats.first { $0.canTake }
    }

    var body: some View {
        Group {
            if pickingPeople, canPickPeople {
                PeoplePicker(game: game, title: "Your people", chosen: room.myPeople ?? "Random", own: true) { faction in
                    online.send(["m": "room_people", "faction": faction])
                    pickingPeople = false
                } onClose: {
                    pickingPeople = false
                }
            } else {
                page
            }
        }
        .onChange(of: canPickPeople) { can in
            if !can { pickingPeople = false }
        }
    }

    /// Your people can change until you are Ready (from any of your devices) or leave your seat.
    private var canPickPeople: Bool { room.mySeat != nil && !room.myReady }

    private func back() {
        if room.host, hasGuests {
            game.askEndOnlineGame()
        } else {
            game.leaveOnlineGame()
        }
    }

    /// Ready stands where Take seat was, and Ready ✓ where Ready was.
    private var dockAnswers: String {
        if let open = room.gameSeats { return "game seat \(open.first?.seat ?? -1)" }
        if room.host { return "start \(room.startProblem == nil)" }
        if let mine = room.mySeat { return "seat \(mine) \(room.myReady)" }
        return "take \(firstOpen?.index ?? -1)"
    }

    private var page: some View {
        PageFrame(title: room.title, kicker: room.host ? "You are hosting" : room.settingsLine, answers: dockAnswers, onBack: back) {
            if let waiting = room.waiting {
                HStack(spacing: 10) {
                    ProgressView()
                    Text(waiting).font(Atlas.body(15)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
                }
            }
            if let invite = room.inviteCode {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Private code: \(invite)").font(Atlas.body(16)).foregroundColor(Atlas.ink)
                    Text("Friends type this code to take a seat.").font(Atlas.body(13)).foregroundColor(Atlas.muted)
                }
            }
            if room.needCode {
                VStack(alignment: .leading, spacing: 6) {
                    SectionHeading(title: "Private code")
                    OnlineField(placeholder: "The host's code", text: $code, characters: true)
                        .onChange(of: code) { online.setCode($0) }
                    Text(room.codeHint)
                        .font(Atlas.body(13))
                        .foregroundColor(room.codeWrong ? Atlas.bad : Atlas.muted)
                }
            }
            if let open = room.gameSeats {
                gameSeats(open)
            } else if !room.seats.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: "Seats")
                    VStack(spacing: 0) {
                        ForEach(Array(room.seats.enumerated()), id: \.element.id) { index, seat in
                            if index > 0 { RowSeparator() }
                            seatRow(seat)
                        }
                    }
                    .rowGroup()
                    if room.host, room.canAdd {
                        Button("Add an AI empire") { change(["m": "add_slot"]) }
                            .buttonStyle(AtlasButtonStyle())
                    }
                }
                if room.host {
                    settings
                }
                if let note = room.leaveNote {
                    Text(note).font(Atlas.body(13)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
                }
            }
        } dock: {
            dock
        }
    }

    @ViewBuilder private var dock: some View {
        if let open = room.gameSeats {
            OnlineDock(notice: view.notice) {
                if let seat = open.first {
                    Button { takeGameSeat(seat) } label: { Text("Take seat").frame(minWidth: 132) }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .disabled(room.needCode && code.isEmpty)
                        .accessibilityLabel("Take the \(seat.peopleAdjective) seat")
                } else {
                    cancel
                }
            }
        } else if room.host {
            OnlineDock(notice: view.notice, note: view.note ?? room.startProblem) {
                Button {
                    Feel.commit()
                    online.send(["m": "start"])
                } label: { Text("Start game").frame(minWidth: 132) }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(room.startProblem != nil)
            }
        } else if room.mySeat != nil {
            OnlineDock(notice: view.notice, note: room.readySub) {
                if !room.myReady {
                    Button("Leave seat") {
                        Feel.select()
                        online.send(["m": "room_leave"])
                    }
                    // The pair fits 288 pt: the quiet one shrinks first.
                    .minimumScaleFactor(0.8)
                    .buttonStyle(AtlasButtonStyle())
                }
                Button {
                    if room.myReady { Feel.select() } else { Feel.ready() }
                    online.send(["m": "room_ready", "ready": !room.myReady])
                } label: { Text(room.myReady ? "Ready ✓" : "Ready").frame(minWidth: 132) }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        } else if let seat = firstOpen {
            OnlineDock(notice: view.notice, note: "Take an open seat to play.") {
                Button {
                    Feel.commit()
                    online.send(["m": "room_take", "seat": seat.index])
                } label: { Text("Take seat").frame(minWidth: 132) }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(room.needCode && code.isEmpty)
            }
        } else {
            OnlineDock(notice: view.notice) { cancel }
        }
    }

    private var cancel: some View {
        Button {
            Feel.select()
            back()
        } label: { Text("Cancel").frame(minWidth: 132) }
            .buttonStyle(AtlasButtonStyle(filled: true))
    }

    private func takeGameSeat(_ seat: OnlineGameSeat) {
        Feel.commit()
        online.send(["m": "game_take", "seat": seat.seat])
    }

    /// One seat: at most one button besides the host's ⋯ (it fits at 320 pt). Your own seat's row opens the people
    /// picker until you are Ready.
    @ViewBuilder private func seatRow(_ seat: OnlineRoomSeat) -> some View {
        if seat.mine, !room.myReady {
            Button {
                Feel.select()
                pickingPeople = true
            } label: {
                HStack(spacing: 10) {
                    PeoplePortrait(faction: seat.faction)
                    seatText(seat, chevron: true)
                    Spacer(minLength: 8)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .frame(minHeight: 56)
                .contentShape(Rectangle())
            }
            .buttonStyle(RowStyle())
            .accessibilityHint("Choose your people")
        } else {
            HStack(alignment: .center, spacing: 10) {
                PeoplePortrait(faction: seat.faction)
                seatText(seat, chevron: false)
                Spacer(minLength: 8)
                if seat.ready {
                    Image(systemName: "checkmark")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundColor(Atlas.good)
                        .accessibilityLabel("Ready")
                }
                if seat.canTake {
                    Button("Take seat") {
                        Feel.commit()
                        online.send(["m": "room_take", "seat": seat.index])
                    }
                    .buttonStyle(AtlasButtonStyle())
                    .overlay(Capsule().stroke(seat.index == firstOpen?.index && room.mySeat == nil && !(room.needCode && code.isEmpty) ? Atlas.accent : Color.clear, lineWidth: 2))
                    .disabled(room.needCode && code.isEmpty)
                }
                if room.host, !seat.mine {
                    seatMenu(seat)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .frame(minHeight: 56)
        }
    }

    private func seatText(_ seat: OnlineRoomSeat, chevron: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 4) {
                Text(seat.title).font(Atlas.body(16)).foregroundColor(seat.kind == "closed" ? Atlas.muted : Atlas.ink)
                if chevron {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundColor(Atlas.muted)
                }
            }
            Text("\(seat.who) · \(seat.team)").font(Atlas.body(13)).foregroundColor(Atlas.muted)
        }
        .accessibilityElement(children: .combine)
    }

    /// The host's seat menu: remove its player or open it, its kind, and its team (the teams in use, or a new one).
    private func seatMenu(_ seat: OnlineRoomSeat) -> some View {
        let name = seat.occupant ?? "this player"
        let teams = room.seats.filter { $0.kind != "closed" }.reduce(into: [(Int, String)]()) { list, s in
            if !list.contains(where: { $0.0 == s.teamId }) { list.append((s.teamId, s.team)) }
        }
        let newTeam = (room.seats.map(\.teamId).max() ?? 0) + 1
        return Menu {
            if seat.canRemove {
                Button("Remove \(name)", role: .destructive) { game.askRemove(seat: seat.index, name: name, empire: nil) }
            }
            if seat.canOpen {
                Button("Open \(name)’s seat") { game.onlineSeat(seat.index, name: name, remove: false) }
            }
            if seat.occupant == nil || seat.kind == "ai" {
                Section("Who plays it") {
                    choice("Online player", on: seat.kind == "human") { setSlot(seat.index, ["kind": "human"]) }
                    choice("AI", on: seat.kind == "ai") { setSlot(seat.index, ["kind": "ai"]) }
                    choice("Closed", on: seat.kind == "closed") { setSlot(seat.index, ["kind": "closed"]) }
                }
            }
            if seat.kind != "closed" {
                Section("Team") {
                    ForEach(teams.indices, id: \.self) { i in
                        choice(teams[i].1, on: teams[i].0 == seat.teamId) { setSlot(seat.index, ["team": teams[i].0]) }
                    }
                    Button("New") { setSlot(seat.index, ["team": newTeam]) }
                }
            }
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 18, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Change \(seat.title)")
    }

    /// A menu choice, with a checkmark on the current one.
    @ViewBuilder private func choice(_ title: String, on: Bool, action: @escaping () -> Void) -> some View {
        if on {
            Button(action: action) { Label(title, systemImage: "checkmark") }
        } else {
            Button(title, action: action)
        }
    }

    private var settings: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Game settings")
            VStack(spacing: 0) {
                settingRow("Map", value: room.mapSize ?? "Standard") {
                    ForEach(Self.mapSizes, id: \.self) { size in
                        choice(size, on: size == room.mapSize) { change(["m": "set_map_size", "size": size]) }
                    }
                }
                RowSeparator()
                settingRow("AI level", value: room.level ?? "Hard") {
                    ForEach(Self.levels, id: \.self) { level in
                        choice(level, on: level == room.level) { change(["m": "set_difficulty", "level": level]) }
                    }
                }
            }
            .rowGroup()
        }
    }

    private func settingRow<Items: View>(_ title: String, value: String, @ViewBuilder items: () -> Items) -> some View {
        Menu {
            items()
        } label: {
            HStack {
                Text(title).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                Spacer()
                Text(value).font(Atlas.body(15)).foregroundColor(Atlas.muted)
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 12)).foregroundColor(Atlas.muted)
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
    }

    private func gameSeats(_ open: [OnlineGameSeat]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Seats you can take")
            if open.isEmpty {
                // While the host is away, the waiting line above says so instead.
                if room.waiting == nil {
                    Text("Every seat in this game is taken. Ask the host to open one for you.")
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(open.enumerated()), id: \.element.id) { index, seat in
                        if index > 0 { RowSeparator() }
                        HStack(spacing: 10) {
                            PeoplePortrait(faction: seat.faction)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(seat.people).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                                    .lineLimit(1).minimumScaleFactor(0.8)
                                Text(seat.name).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                            }
                            .accessibilityElement(children: .combine)
                            Spacer(minLength: 0)
                            Button("Take seat") { takeGameSeat(seat) }
                                .buttonStyle(AtlasButtonStyle())
                                .fixedSize()
                                .overlay(Capsule().stroke(index == 0 && !(room.needCode && code.isEmpty) ? Atlas.accent : Color.clear, lineWidth: 2))
                                .disabled(room.needCode && code.isEmpty)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .frame(minHeight: 56)
                    }
                }
                .rowGroup()
            }
        }
    }

    private func change(_ change: [String: Any]) {
        Feel.select()
        online.send(["m": "room_change", "change": change])
    }

    private func setSlot(_ seat: Int, _ patch: [String: Any]) {
        change(["m": "set_slot", "seat": seat, "patch": patch])
    }
}

// MARK: On the game screen

/// The other players on the map: one hairline line ("1:23 · 2 planning · Ada away"), shown only while someone is
/// still planning or away, the timer runs, or the connection is down. A tap opens the players page. On the watch
/// screen (`watching`), whose foot line already names who the turn waits for, only the timer and the connection.
struct OnlineSeatBar: View {
    let status: OnlineTurnStatus
    var watching = false
    let open: () -> Void

    private var planning: Int {
        if watching { return 0 }
        return status.seats.filter { !$0.me && $0.connected && !$0.ready && $0.status != "Out of the game" }.count
    }

    private var connectionLine: String? {
        switch status.connection {
        case "open": return nil
        case "taken": return "Your seat is open on another device. Leave and rejoin to play here."
        case "closed": return status.host ? "Other players cannot reach your game right now." : "Disconnected from the game."
        default: return status.host ? "Other players cannot reach your game right now. Reconnecting…" : "Reconnecting…"
        }
    }

    var shown: Bool {
        (status.ready && planning > 0) || awayText != nil || status.secondsLeft != nil || connectionLine != nil
    }

    private var awayText: String? {
        guard !watching, !status.awayNames.isEmpty else { return nil }
        return "\(OnlineWords.names(status.awayNames)) away"
    }

    var body: some View {
        Button(action: open) {
            HStack(spacing: 6) {
                if let line = connectionLine {
                    Text(line).foregroundColor(Atlas.bad).lineLimit(2)
                } else {
                    if let seconds = status.secondsLeft {
                        Image(systemName: "clock").foregroundColor(Atlas.ink)
                        Text(OnlineWords.clock(seconds)).font(Atlas.number(13))
                    }
                    if planning > 0 {
                        if status.secondsLeft != nil { Text("·") }
                        Text("\(planning) planning")
                    }
                    if let away = awayText {
                        if planning > 0 || status.secondsLeft != nil { Text("·") }
                        Text(away).foregroundColor(Atlas.accent).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundColor(Atlas.muted)
            }
            .font(Atlas.body(13))
            .foregroundColor(Atlas.ink)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .plaque(corner: 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(accessibility)
        .accessibilityHint("Shows the players")
    }

    private var accessibility: String {
        if let line = connectionLine { return line }
        var parts: [String] = []
        if let seconds = status.secondsLeft { parts.append(OnlineWords.timeLeft(seconds)) }
        if planning > 0 { parts.append("\(planning) still planning") }
        if let away = awayText { parts.append(away) }
        return parts.joined(separator: ", ")
    }
}

/// The players page over the map: each seat with Ready or away, and the host's Remove and Open seat.
struct OnlineSeatsPage: View {
    let status: OnlineTurnStatus
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: "Players", dismiss: .close, onBack: { game.closeOnlineSeats() }) {
            VStack(spacing: 0) {
                ForEach(Array(status.seats.enumerated()), id: \.element.id) { index, seat in
                    if index > 0 { RowSeparator() }
                    HStack(spacing: 10) {
                        PeoplePortrait(faction: seat.faction)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(seat.me ? "You" : seat.name).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                                .lineLimit(2).minimumScaleFactor(0.8)
                            Text(seat.people)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                            Text(seat.status)
                                .font(Atlas.body(13))
                                .foregroundColor(seat.connected ? Atlas.muted : Atlas.accent)
                        }
                        .fixedSize(horizontal: false, vertical: true)
                        .accessibilityElement(children: .combine)
                        Spacer(minLength: 8)
                        if seat.canRemove {
                            Button("Remove") { game.askRemove(seat: seat.seat, name: seat.name, empire: seat.peopleAdjective) }
                                .buttonStyle(AtlasButtonStyle())
                                .fixedSize()
                                .accessibilityLabel("Remove \(seat.name)")
                        } else if seat.canOpen {
                            Button("Open seat") { game.onlineSeat(seat.seat, name: seat.name, remove: false) }
                                .buttonStyle(AtlasButtonStyle())
                                .fixedSize()
                                .accessibilityLabel("Open \(seat.name)’s seat")
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .frame(minHeight: 56)
                }
            }
            .rowGroup()
        } dock: {
            Button { game.closeOnlineSeats() } label: { Text("Back to the map").frame(minWidth: 132) }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

/// The game menu's online part: the players, and ending or leaving the game.
struct OnlineMenuItems: View {
    let status: OnlineTurnStatus
    let game: NativeGame

    var body: some View {
        Button("Players") { game.openOnlineSeats() }
        if status.host {
            Button(game.snapshot?.finished == true ? "Close the game for everyone" : "End the game for everyone", role: .destructive) {
                Feel.select()
                game.askEndOnlineGame()
            }
        } else {
            Button("Leave the game") {
                Feel.select()
                game.leaveOnlineGame()
            }
        }
    }
}

enum OnlineWords {
    /// "Ada", "Ada and Bo", "Ada, Bo and Cy".
    static func names(_ names: [String]) -> String {
        guard let last = names.last else { return "" }
        return names.count == 1 ? last : names.dropLast().joined(separator: ", ") + " and " + last
    }

    /// "1:35".
    static func clock(_ seconds: Int) -> String {
        String(format: "%ld:%02ld", seconds / 60, seconds % 60)
    }

    /// "1 minute 35 seconds left this turn".
    static func timeLeft(_ seconds: Int) -> String {
        let m = seconds / 60
        let s = seconds % 60
        var parts: [String] = []
        if m > 0 { parts.append(m == 1 ? "1 minute" : "\(m) minutes") }
        if s > 0 || m == 0 { parts.append(s == 1 ? "1 second" : "\(s) seconds") }
        return parts.joined(separator: " ") + " left this turn"
    }

    /// Say a change on the game screen to VoiceOver.
    static func announce(_ text: String) {
        UIAccessibility.post(notification: .announcement, argument: text)
    }
}
