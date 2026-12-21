import SwiftUI

// The online screens (OnlineGame.swift has the connection): the list of games with Host a game, the game room with
// its seats and Ready, and on the game screen the seat bar showing who is Ready. Words follow the web's online
// screens (app/src/mobile/pregame/MultiplayerHome.tsx, GameRoom.tsx).

/// The online page now: the list, joining, or the game room. The game itself is `GameView`.
struct OnlineScreen: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var online: OnlineModel

    var body: some View {
        if let view = online.view {
            if let ended = view.ended, view.screen == "home" {
                OnlineEnded(text: ended) { game.leaveOnlineGame() }
            } else if view.screen == "room" || view.screen == "joining", let room = view.room {
                OnlineRoomPage(game: game, online: online, view: view, room: room)
            } else if view.screen == "joining" {
                OnlineWaiting(title: "Joining", line: "Joining the game…") { game.leaveOnlineGame() }
            } else {
                OnlineHome(game: game, online: online, view: view)
            }
        } else {
            OnlineWaiting(title: "Play online", line: "Opening…") { game.closeOnline() }
        }
    }
}

/// A page with one line while something opens.
struct OnlineWaiting: View {
    let title: String
    let line: String
    let onBack: () -> Void

    var body: some View {
        PageFrame(title: title, onBack: onBack) {
            HStack(spacing: 10) {
                ProgressView()
                Text(line).font(Atlas.body(16)).foregroundColor(Atlas.muted)
            }
        } dock: {
            EmptyView()
        }
    }
}

/// The online game ended for this phone (removed, or the host closed the room): say why, then back to the list.
struct OnlineEnded: View {
    let text: String
    let onBack: () -> Void

    var body: some View {
        PageFrame(title: "The game ended", onBack: onBack) {
            Text(text)
                .font(Atlas.body(16))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
        } dock: {
            Button("Back to the games") { onBack() }
                .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}

// MARK: The list

/// Your name, the games you can join, and Host a game. When there is no game to join, hosting is the call to action.
struct OnlineHome: View {
    @ObservedObject var game: NativeGame
    @ObservedObject var online: OnlineModel
    let view: OnlineView
    @State private var name = OnlineSettings.name
    @State private var code = ""
    @FocusState private var typing: Bool

    var body: some View {
        PageFrame(title: "Play online", kicker: "Up to 8 players", onBack: { game.closeOnline() }) {
            if let notice = view.notice {
                NoticeLine(text: notice)
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Your name")
                TextField("A Legatum player", text: $name)
                    .font(Atlas.body(17))
                    .textInputAutocapitalization(.words)
                    .disableAutocorrection(true)
                    .submitLabel(.done)
                    .focused($typing)
                    .padding(.horizontal, 12)
                    .frame(minHeight: 48)
                    .rowGroup()
                    .onSubmit { online.setName(name) }
                    .onChange(of: typing) { focused in if !focused { online.setName(name) } }
                Text("Other players see this name.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Games to join")
                gameList
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Host a game")
                Text("Your game runs on this phone. Keep the app open while you play: other players lose the game if it closes.")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
                TextField("Private code (optional)", text: $code)
                    .font(Atlas.body(17))
                    .textInputAutocapitalization(.characters)
                    .disableAutocorrection(true)
                    .padding(.horizontal, 12)
                    .frame(minHeight: 48)
                    .rowGroup()
                    .onChange(of: code) { online.setCode($0) }
                Text(view.codeProblem ?? "With a code, only friends you tell it to can join.")
                    .font(Atlas.body(13))
                    .foregroundColor(view.codeProblem == nil ? Atlas.muted : Atlas.bad)
            }
        } dock: {
            Button {
                Feel.commit()
                online.setName(name)
                online.send(["m": "host"])
            } label: {
                VStack(spacing: 1) {
                    Text(view.hostBusy ? "Opening…" : "Host a game")
                    Text(view.hostLine).font(.system(size: 12)).opacity(0.8)
                }
            }
            .buttonStyle(AtlasButtonStyle(filled: view.hostLeads))
            .disabled(view.hostBusy || view.codeProblem != nil)
        }
    }

    @ViewBuilder private var gameList: some View {
        switch view.games.state {
        case "loading":
            HStack(spacing: 8) {
                ProgressView()
                Text("Looking for games…").font(Atlas.body(15)).foregroundColor(Atlas.muted)
            }
        case "failed":
            Text("The list of games could not be loaded. It tries again by itself.")
                .font(Atlas.body(15))
                .foregroundColor(Atlas.muted)
                .fixedSize(horizontal: false, vertical: true)
        default:
            if view.games.rows.isEmpty {
                Text("No games right now. Host one and tell a friend.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(view.games.rows.enumerated()), id: \.element.id) { index, row in
                        if index > 0 { RowSeparator() }
                        OnlineGameRowView(row: row, leads: !view.hostLeads && index == view.games.rows.firstIndex(where: { $0.canJoin })) {
                            Feel.commit()
                            online.setName(name)
                            online.send(["m": "join", "room": row.room, "playing": row.playing, "locked": row.locked])
                        }
                    }
                }
                .rowGroup()
            }
        }
    }
}

struct OnlineGameRowView: View {
    let row: OnlineGameRow
    let leads: Bool
    let onJoin: () -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(row.name).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                    if row.locked {
                        Image(systemName: "lock.fill")
                            .font(.system(size: 12))
                            .foregroundColor(Atlas.muted)
                            .accessibilityLabel("Private code needed")
                    }
                }
                Text(row.line).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                if let note = row.note {
                    Text(note)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 8)
            Button(row.joining ? "Joining…" : row.verb, action: onJoin)
                .buttonStyle(AtlasButtonStyle(filled: leads))
                .disabled(!row.canJoin || row.joining)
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

    var body: some View {
        if pickingPeople {
            PeoplePicker(game: game, title: "Your people", allowsRandom: true, chosen: room.myPeople ?? "Random") { faction in
                online.send(["m": "room_people", "faction": faction])
                pickingPeople = false
            } onClose: {
                pickingPeople = false
            }
        } else {
            page
        }
    }

    /// The dock: Start game for the host, Ready for a seated guest, a line for a guest still choosing.
    private var hasDock: Bool {
        room.gameSeats == nil && (room.host || !room.seats.isEmpty)
    }

    private var page: some View {
        PageFrame(title: room.title, kicker: room.host ? "You are hosting" : room.settingsLine, showsDock: hasDock,
                  onBack: { game.leaveOnlineGame() }) {
            if let notice = view.notice {
                NoticeLine(text: notice)
            }
            if let waiting = room.waiting {
                HStack(spacing: 10) {
                    ProgressView()
                    Text(waiting).font(Atlas.body(15)).foregroundColor(Atlas.muted).fixedSize(horizontal: false, vertical: true)
                }
            }
            if let invite = room.inviteCode {
                Text("Private code: \(invite). Friends need it to join.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.ink)
            }
            if room.needCode {
                VStack(alignment: .leading, spacing: 6) {
                    SectionHeading(title: "Private code")
                    TextField("The host's code", text: $code)
                        .font(Atlas.body(17))
                        .textInputAutocapitalization(.characters)
                        .disableAutocorrection(true)
                        .padding(.horizontal, 12)
                        .frame(minHeight: 48)
                        .rowGroup()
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
                } else {
                    Text(room.settingsLine).font(Atlas.body(14)).foregroundColor(Atlas.muted)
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
        if !hasDock {
            EmptyView()
        } else if room.host {
            HStack(spacing: 8) {
                if let problem = room.startProblem {
                    Text(problem)
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Button {
                    Feel.commit()
                    online.send(["m": "start"])
                } label: {
                    VStack(spacing: 1) {
                        Text("Start game")
                        Text(room.startLine).font(.system(size: 12)).opacity(0.8)
                    }
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(room.startProblem != nil)
            }
        } else if room.mySeat != nil {
            Button {
                Feel.ready()
                online.send(["m": "room_ready", "ready": !room.myReady])
            } label: {
                VStack(spacing: 1) {
                    Text(room.myReady ? "Not ready" : "Ready")
                    Text(room.readySub).font(.system(size: 12)).opacity(0.8)
                }
            }
            .buttonStyle(AtlasButtonStyle(filled: !room.myReady))
        } else {
            Text("Pick an open seat to play.").font(Atlas.body(14)).foregroundColor(Atlas.muted)
        }
    }

    private func seatRow(_ seat: OnlineRoomSeat) -> some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(seat.title).font(Atlas.body(16)).foregroundColor(seat.kind == "closed" ? Atlas.muted : Atlas.ink)
                Text("\(seat.who) · \(seat.team)").font(Atlas.body(13)).foregroundColor(Atlas.muted)
            }
            Spacer(minLength: 8)
            if seat.ready {
                Label("Ready", systemImage: "checkmark").font(Atlas.body(13)).foregroundColor(Atlas.good)
            }
            if seat.mine, !room.myReady {
                Button("People") { pickingPeople = true }
                    .buttonStyle(AtlasButtonStyle())
            }
            if seat.mine, !room.host {
                Button("Leave seat") { online.send(["m": "room_leave"]) }
                    .buttonStyle(AtlasButtonStyle())
            }
            if seat.canTake {
                Button("Take seat") {
                    Feel.commit()
                    online.send(["m": "room_take", "seat": seat.index])
                }
                .buttonStyle(AtlasButtonStyle(filled: room.mySeat == nil))
            }
            if room.host, seat.canRemove {
                Button("Remove") { online.send(["m": "remove", "seat": seat.index]) }
                    .buttonStyle(AtlasButtonStyle())
            }
            if room.host, seat.canOpen {
                Button("Open seat") { online.send(["m": "open_seat", "seat": seat.index]) }
                    .buttonStyle(AtlasButtonStyle())
            }
            if room.host, !seat.mine, seat.occupant == nil || seat.kind == "ai" {
                seatMenu(seat)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .frame(minHeight: 56)
    }

    /// The host sets a seat: a player's seat, an AI empire or closed, and its team.
    private func seatMenu(_ seat: OnlineRoomSeat) -> some View {
        Menu {
            Button("A player's seat") { setSlot(seat.index, ["kind": "human"]) }
            Button("AI empire") { setSlot(seat.index, ["kind": "ai"]) }
            Button("Closed") { setSlot(seat.index, ["kind": "closed"]) }
            Section("Team") {
                ForEach(0..<8, id: \.self) { team in
                    Button("Team \(team + 1)") { setSlot(seat.index, ["team": team]) }
                }
            }
        } label: {
            Image(systemName: "ellipsis.circle")
                .font(.system(size: 20))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Change seat")
    }

    private var settings: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Game")
            VStack(spacing: 0) {
                settingRow("Map", value: room.mapSize ?? "Standard") {
                    ForEach(Self.mapSizes, id: \.self) { size in
                        Button(size) { change(["m": "set_map_size", "size": size]) }
                    }
                }
                RowSeparator()
                settingRow("AI level", value: room.level ?? "Hard") {
                    ForEach(Self.levels, id: \.self) { level in
                        Button(level) { change(["m": "set_difficulty", "level": level]) }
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
                Text("Every seat in this game is taken. Ask the host to open one for you.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(open.enumerated()), id: \.element.id) { index, seat in
                        if index > 0 { RowSeparator() }
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(seat.people).font(Atlas.body(16)).foregroundColor(Atlas.ink)
                                Text(seat.name).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                            }
                            Spacer()
                            Button("Take seat") {
                                Feel.commit()
                                online.send(["m": "game_take", "seat": seat.seat])
                            }
                            .buttonStyle(AtlasButtonStyle(filled: index == 0))
                        }
                        .padding(.horizontal, 12)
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

/// Who is Ready this turn: one chip per player, then who is away and what happens to their empire.
struct OnlineSeatBar: View {
    let status: OnlineTurnStatus

    private var connectionLine: String? {
        switch status.connection {
        case "open": return nil
        case "taken": return "This seat was opened on another device. Leave the game to play here again."
        case "closed": return status.host ? "Other players cannot reach your game right now." : "Disconnected from the game."
        default: return status.host ? "Other players cannot reach your game right now. Reconnecting…" : "Reconnecting…"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    if let seconds = status.secondsLeft {
                        Text(String(format: "%ld:%02ld", seconds / 60, seconds % 60))
                            .font(Atlas.number(13))
                            .foregroundColor(Atlas.ink)
                            .accessibilityLabel("\(seconds) seconds left this turn")
                    }
                    ForEach(status.seats) { seat in
                        HStack(spacing: 4) {
                            Image(systemName: seat.ready ? "checkmark.circle.fill" : seat.connected ? "circle" : "wifi.slash")
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundColor(seat.ready ? Atlas.good : Atlas.muted)
                            Text(seat.me ? "You" : seat.name)
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.ink)
                                .lineLimit(1)
                        }
                        .padding(.horizontal, 8)
                        .frame(minHeight: 28)
                        .background(Capsule().fill(Atlas.vellum))
                        .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("\(seat.me ? "You" : seat.name), \(seat.people): \(seat.status)")
                    }
                }
            }
            if let line = connectionLine ?? status.away {
                Text(line)
                    .font(Atlas.body(12))
                    .foregroundColor(status.connection == "open" ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque(corner: 14)
    }
}

/// The game menu's online part: the seats, and for the host who to remove or whose seat to open.
struct OnlineMenuItems: View {
    let status: OnlineTurnStatus
    let game: NativeGame

    var body: some View {
        if status.host {
            let actions = status.seats.filter { $0.canRemove || $0.canOpen }
            if !actions.isEmpty {
                Section("Players") {
                    ForEach(actions) { seat in
                        if seat.canRemove {
                            Button("Remove \(seat.name)", role: .destructive) { game.onlineSeat(seat.seat, remove: true) }
                        }
                        if seat.canOpen {
                            Button("Open \(seat.name)’s seat for another player") { game.onlineSeat(seat.seat, remove: false) }
                        }
                    }
                }
            }
            Button("End the game for everyone", role: .destructive) { game.leaveOnlineGame() }
        } else {
            Button("Leave the game") { game.leaveOnlineGame() }
        }
    }
}
