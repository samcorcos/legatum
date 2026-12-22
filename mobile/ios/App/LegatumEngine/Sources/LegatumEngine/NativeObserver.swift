import SwiftUI

// Watching a game in which every empire is AI (plans/native-client.md, Phase 2b; the web phone's `PlaybackBar.tsx`).
// The session is crates/native/src/observer.rs: it has no seat and no orders. This screen draws its snapshot: the map
// full bleed, the turn and the leading empires on top, and the playback bar at the foot (step back, step forward, the
// speed, whose eyes the map is seen through, and Play or Pause as the one filled button). The model's side is
// `NativeGame`'s watching extension (NativeGame.swift).

/// The observer session's snapshot (`WatchSnapshot` in crates/native/src/observer.rs).
struct WatchSnapshot: Decodable {
    let turn: Int
    let finished: Bool
    let endLine: String?
    let playing: Bool
    let speed: String
    let nextSpeed: String
    let canBack: Bool
    let canForward: Bool
    /// While playing: how long this turn stays before the next is asked for.
    let nextInMs: Int?
    let perspective: WatchPerspective
    let perspectives: [WatchPerspective]
    let leaders: [WatchLeader]
    /// The map's handle for the view shown: the map is shown again when it changes.
    let map: UInt32
    let notice: String?
    let music: MusicChoice?
}

/// Whose eyes the map is seen through: Everything (no `who`), or one empire.
struct WatchPerspective: Decodable, Identifiable {
    let who: Int?
    let name: String
    let sub: String
    let faction: String?
    let on: Bool

    var id: Int { who ?? -1 }
}

struct WatchLeader: Decodable, Identifiable {
    let id: Int
    let name: String
    let faction: String
    let vp: Int
}

/// The observer screen.
struct ObserverView: View {
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) var reduceMotion

    var body: some View {
        ZStack {
            MapView(game: game)
                .ignoresSafeArea()
                .accessibilityHidden(game.watchPerspectivesOpen)
            if let watch = game.watch {
                VStack(spacing: 8) {
                    ObserverTop(watch: watch, game: game)
                        .coversMap()
                    Spacer(minLength: 0)
                    VStack(spacing: 8) {
                        if let line = watch.notice ?? game.problem {
                            NoticeLine(text: line)
                        }
                        ObserverPlaybackBar(watch: watch, game: game)
                    }
                    .coversMap(foot: true)
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 4)
                .onPreferenceChange(MapCoverKey.self) { game.mapCovered($0) }
                .accessibilityHidden(game.watchPerspectivesOpen)
                if game.watchPerspectivesOpen {
                    PerspectivePage(watch: watch, game: game)
                        .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                }
            }
        }
        .animation(.easeOut(duration: 0.22), value: game.watchPerspectivesOpen)
        .onAppear { NativeSound.shared.playMusic(game.watch?.music) }
        .onChange(of: game.watch?.music) { NativeSound.shared.playMusic($0) }
    }
}

/// The top plaque: leave, the turn (and how the game ended), and the empires with the most VP.
private struct ObserverTop: View {
    let watch: WatchSnapshot
    @ObservedObject var game: NativeGame

    private var leaders: String {
        watch.leaders.map { "\($0.name) \($0.vp)" }.joined(separator: " · ")
    }

    var body: some View {
        HStack(alignment: .center, spacing: 4) {
            Button {
                game.stopWatching()
            } label: {
                Image(systemName: "chevron.left")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Back to title")
            VStack(alignment: .leading, spacing: 2) {
                Text("Turn \(watch.turn)")
                    .font(Atlas.title(18))
                    .foregroundColor(Atlas.ink)
                if let end = watch.endLine {
                    Text(end)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.ink)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if !watch.leaders.isEmpty {
                    Text("VP: \(leaders)")
                        .font(Atlas.body(12))
                        .foregroundColor(Atlas.muted)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .padding(.vertical, 6)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
        }
        .padding(.trailing, 14)
        .padding(.leading, 2)
        .plaque(corner: 22)
    }
}

/// The playback bar: step back, step forward, the speed and whose eyes, then Play or Pause (filled, bottom right).
/// Once the game is over, the filled button goes back to the title.
private struct ObserverPlaybackBar: View {
    let watch: WatchSnapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        HStack(spacing: 2) {
            control("backward.end.fill", label: "Step back 1 turn", enabled: watch.canBack && !game.busy) {
                game.watchSend(["m": "back"])
            }
            control("forward.end.fill", label: "Step forward 1 turn", enabled: watch.canForward && !game.busy) {
                game.watchSend(["m": "step"])
            }
            Button {
                Feel.select()
                game.watchSend(["m": "speed"])
            } label: {
                Text(watch.speed)
                    .font(Atlas.number(16))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Speed \(watch.speed)")
            .accessibilityHint("Changes it to \(watch.nextSpeed)")
            Button {
                Feel.select()
                game.watchPerspectivesOpen = true
            } label: {
                Group {
                    if let faction = watch.perspective.faction {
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
            .accessibilityLabel("Seen by: \(watch.perspective.name)")
            Spacer(minLength: 4)
            if watch.finished && !watch.canForward {
                Button {
                    game.stopWatching()
                } label: {
                    Text("Back to title")
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            } else {
                Button {
                    Feel.select()
                    game.watchSend(["m": "play", "on": !watch.playing])
                } label: {
                    Label(watch.playing ? "Pause" : "Play", systemImage: watch.playing ? "pause.fill" : "play.fill")
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(!watch.canForward)
            }
        }
        .padding(4)
        .plaque(corner: 22)
    }

    private func control(_ symbol: String, label: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button {
            Feel.select()
            action()
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .semibold))
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .foregroundColor(enabled ? Atlas.ink : Atlas.rule)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}

/// Seen by: Everything, or one empire's own view. A tap chooses and closes.
private struct PerspectivePage: View {
    let watch: WatchSnapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        PageFrame(title: "Seen by", dismiss: .close, onBack: { game.watchPerspectivesOpen = false }) {
            VStack(spacing: 0) {
                ForEach(watch.perspectives) { row in
                    Button {
                        Feel.select()
                        game.watchPerspectivesOpen = false
                        // Everything is a null `who`.
                        let who: Any = row.who.map { $0 as Any } ?? NSNull()
                        game.watchSend(["m": "perspective", "who": who])
                    } label: {
                        HStack(spacing: 12) {
                            Group {
                                if let faction = row.faction {
                                    PeoplePortrait(faction: faction, size: 44)
                                } else {
                                    Image(systemName: "globe")
                                        .font(.system(size: 26))
                                        .foregroundColor(Atlas.ink)
                                        .frame(width: 44, height: 44)
                                }
                            }
                            .padding(.vertical, 6)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(row.name).font(Atlas.body(17)).foregroundColor(Atlas.ink)
                                Text(row.sub).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                            }
                            Spacer()
                            if row.on {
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
                    .accessibilityAddTraits(row.on ? .isSelected : [])
                    if row.id != watch.perspectives.last?.id {
                        RowSeparator().padding(.leading, 16)
                    }
                }
            }
            .rowGroup()
        } dock: {
            EmptyView()
        }
    }
}
