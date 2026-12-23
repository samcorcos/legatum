import SwiftUI

// Watching an online game once your empire is out of it (plans/native-client.md, Phase 2b; the web's spectator mode:
// "Watch the rest of the game", `ObserverBar`, `SeatBar`'s Observing). The session stays the online game's
// (crates/native/src/session.rs); its snapshot's `online.watch` (`OnlineWatch` in crates/native/src/online.rs) says
// what to draw. The map is only looked at. On top: leave, the turn (or how the game ended) and the empires with the
// most VP, and the menu (the host's Save to file, the Guide, Settings, Players, the way out), with the seat bar's
// timer and connection line under it while it shows. At the
// foot: whose eyes the map is seen through, once the whole team is out; who the turn waits for; and, when this phone
// moves the game on (every human has fallen), the next turn and Play or Pause as the one filled button. A foot with
// nothing to show is hidden. The AI-only observer (NativeObserver.swift) lends its leader grid and Seen by page.

struct OnlineWatchHUD: View {
    let watch: OnlineWatchStatus
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// The seat bar, with only the timer and the connection: the foot line already says who the turn waits for.
    private var seatBar: OnlineSeatBar? {
        guard let online = snapshot.online, !snapshot.finished else { return nil }
        let bar = OnlineSeatBar(status: online, watching: true, open: game.openOnlineSeats)
        return bar.shown ? bar : nil
    }

    /// The foot has something to show: whose eyes, a line, the turn's controls or the end.
    private var footShown: Bool {
        watch.paces || snapshot.finished || watch.line != nil || watch.perspective != nil
    }

    var body: some View {
        let bar = seatBar
        VStack(spacing: 8) {
            if let online = snapshot.online {
                OnlineWatchTop(watch: watch, online: online, game: game)
                    .coversMap()
            }
            if let bar { bar.coversMap() }
            Spacer(minLength: 0)
            VStack(spacing: 8) {
                if let line = snapshot.notice ?? game.problem {
                    NoticeLine(text: line)
                }
                if footShown {
                    OnlineWatchBar(watch: watch, snapshot: snapshot, game: game)
                }
            }
            .coversMap(foot: true)
        }
        .padding(.horizontal, 8)
        .padding(.bottom, 4)
        .onPreferenceChange(MapCoverKey.self) { game.mapCovered($0) }
    }
}

/// The top plaque: leave (a host is asked first: its leaving ends the game for everyone), the turn or how the game
/// ended, the leaders, and the menu. It replaces the TopBar, so its menu keeps what the TopBar's offers a seat that
/// is out of the game: the host's Save to file, How to Play, Settings, feedback, Players and the way out.
private struct OnlineWatchTop: View {
    let watch: OnlineWatchStatus
    let online: OnlineTurnStatus
    @ObservedObject var game: NativeGame

    var body: some View {
        HStack(alignment: .center, spacing: 4) {
            Button {
                game.backToTitle()
            } label: {
                Image(systemName: "chevron.left")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Leave game")
            VStack(alignment: .leading, spacing: 4) {
                // The end line names the turn already: the turn is never said twice.
                Text(watch.endLine ?? "Turn \(watch.turn)")
                    .font(Atlas.title(18))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if !watch.leaders.isEmpty {
                    LeaderGrid(leaders: watch.leaders)
                }
            }
            .padding(.vertical, 6)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            FeedbackIndicator(feedback: game.feedback)
            Menu {
                if online.host {
                    // The host keeps an online game: its file is hosted again later (Multiplayer's Host a saved game).
                    Section {
                        Button("Save to file") { game.saveHostedGameToFile() }
                    }
                }
                Section {
                    Button("How to Play") { game.openGuide() }
                    Button("Settings") { game.openSettings() }
                    FeedbackMenuItems(feedback: game.feedback)
                }
                Section {
                    OnlineMenuItems(status: online, game: game)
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
        .padding(.horizontal, 2)
        .plaque(corner: 22)
    }
}

/// The foot: whose eyes (once the whole team is out), the next turn while this phone moves the game on, and the one
/// filled button: Play or Pause then, Final standings once the game is over. Otherwise the line says who the turn
/// waits for. Next turn is hidden while it cannot act (Ready, playing or offline) and greyed for the moment a call is
/// busy, so the foot does not jump; Play stays, greyed, while offline, where the seat bar's connection line says why.
private struct OnlineWatchBar: View {
    let watch: OnlineWatchStatus
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    /// The turn button needs the host.
    private var offline: Bool { snapshot.online?.connection != "open" }

    var body: some View {
        HStack(spacing: 0) {
            if let seen = watch.perspective {
                Button {
                    Feel.select()
                    game.watchPerspectivesOpen = true
                } label: {
                    Group {
                        if let faction = seen.faction {
                            PeoplePortrait(faction: faction, size: 34)
                        } else {
                            Image(systemName: "globe")
                                .font(.system(size: 22, weight: .regular))
                                .foregroundColor(Atlas.ink)
                        }
                    }
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
                }
                .accessibilityLabel("Seen by: \(seen.name)")
            }
            if watch.paces, !watch.playing, !watch.ready, !snapshot.finished, !offline {
                Button {
                    Feel.select()
                    game.send(["m": "end_turn"])
                } label: {
                    Image(systemName: "forward.end.fill")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Next turn")
                .disabled(game.busy)
            }
            if let line = watch.line {
                Text(line)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 8)
                    .frame(minHeight: 44)
            }
            Spacer(minLength: 4)
            if snapshot.finished {
                Button {
                    game.momentShowEnd()
                } label: {
                    Text("Final standings").lineLimit(1).fixedSize()
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .layoutPriority(1)
            } else if watch.paces {
                Button {
                    Feel.select()
                    game.send(["m": "watch_play", "on": !watch.playing])
                } label: {
                    Label(watch.playing ? "Pause" : "Play", systemImage: watch.playing ? "pause.fill" : "play.fill")
                        .lineLimit(1)
                        .fixedSize()
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .layoutPriority(1)
                .disabled(offline)
            }
        }
        .padding(4)
        .frame(minHeight: 52)
        .plaque(corner: 22)
    }
}
