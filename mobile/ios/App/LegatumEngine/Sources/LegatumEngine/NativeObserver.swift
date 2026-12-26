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
    /// What the last stepped turn sounds and feels like, in order (`sound::observer_turn`).
    let feel: [TurnSound]?
}

/// Whose eyes the map is seen through: God view (no `who`), or one empire.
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
                    PerspectivePage(rows: watch.perspectives, close: { game.watchPerspectivesOpen = false }) { who in
                        // God view is a null `who`.
                        let value: Any = who.map { $0 as Any } ?? NSNull()
                        game.watchSend(["m": "perspective", "who": value])
                    }
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                }
            }
        }
        .animation(.easeOut(duration: 0.22), value: game.watchPerspectivesOpen)
        .onAppear { NativeSound.shared.playMusic(game.watch?.music) }
        .onChange(of: game.watch?.music) { NativeSound.shared.playMusic($0) }
    }
}

extension WatchSnapshot {
    /// The last turn of a finished game is on screen: nothing comes after it, and the filled button leaves.
    var atEnd: Bool { finished && !canForward }
}

/// The top plaque: leave (asked first while the game goes on), the turn, or how the game ended on its last turn, and
/// the empires with the most VP.
private struct ObserverTop: View {
    let watch: WatchSnapshot
    @ObservedObject var game: NativeGame
    @State private var asking = false
    /// Playback was on when the question opened: Keep watching turns it back on.
    @State private var resume = false

    var body: some View {
        HStack(alignment: .center, spacing: 4) {
            // At the end the filled Back to title leaves: no second way out up here.
            if !watch.atEnd {
                Button {
                    if watch.finished {
                        game.stopWatching()
                    } else {
                        Feel.select()
                        // Nothing moves while the question is open.
                        resume = watch.playing
                        if resume { game.watchSend(["m": "play", "on": false]) }
                        asking = true
                    }
                } label: {
                    Image(systemName: "chevron.left")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundColor(Atlas.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Stop watching")
            }
            VStack(alignment: .leading, spacing: 4) {
                // The end line names the turn already: the turn is never said twice.
                Text(watch.atEnd ? (watch.endLine ?? "Turn \(watch.turn)") : "Turn \(watch.turn)")
                    .font(Atlas.title(18))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if !watch.leaders.isEmpty {
                    LeaderGrid(leaders: watch.leaders)
                }
            }
            .padding(.vertical, 6)
            .padding(.leading, watch.atEnd ? 12 : 0)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
        }
        .padding(.trailing, 14)
        .padding(.leading, 2)
        .plaque(corner: 22)
        .confirmationDialog("Stop watching?", isPresented: $asking, titleVisibility: .visible) {
            Button("Stop", role: .destructive) { game.stopWatching() }
            Button("Keep watching", role: .cancel) {}
        } message: {
            Text("This game is not saved.")
        }
        // However the question closes (Keep watching, or a tap outside it), playback picks up again; after Stop there is
        // no watched game left to send to.
        .onChange(of: asking) { open in
            guard !open, resume else { return }
            resume = false
            game.watchSend(["m": "play", "on": true])
        }
    }
}

/// The leaders' VP, two to a line: a long name is cut, its number never is. The online watch screen shows them too
/// (NativeOnlineWatch.swift).
struct LeaderGrid: View {
    let leaders: [WatchLeader]

    var body: some View {
        LazyVGrid(columns: [GridItem(.flexible(), spacing: 12, alignment: .leading),
                            GridItem(.flexible(), spacing: 12, alignment: .leading)],
                  alignment: .leading, spacing: 2) {
            ForEach(leaders) { leader in
                HStack(spacing: 0) {
                    Text("\(leader.name):")
                        .lineLimit(1)
                        .truncationMode(.tail)
                    Text(" \(leader.vp) VP")
                        .fixedSize()
                }
                .font(Atlas.body(12))
                .foregroundColor(Atlas.muted)
                .accessibilityElement(children: .combine)
            }
        }
    }
}

/// The playback bar: step back, step forward, the speed and whose eyes, then Play or Pause (filled, bottom right).
/// A control that cannot act is hidden, not greyed. Once the game is over, the filled button goes back to the title.
private struct ObserverPlaybackBar: View {
    let watch: WatchSnapshot
    @ObservedObject var game: NativeGame

    var body: some View {
        HStack(spacing: 0) {
            // Step back keeps its slot when it cannot act, so step forward never slides under the thumb.
            control("backward.end.fill", label: "Step back 1 turn") { game.watchSend(["m": "back"]) }
                .opacity(watch.canBack ? 1 : 0)
                .disabled(!watch.canBack)
                .accessibilityHidden(!watch.canBack)
            if watch.canForward {
                control("forward.end.fill", label: "Step forward 1 turn") { game.watchSend(["m": "step"]) }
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
            Group {
                if watch.atEnd {
                    Button {
                        game.stopWatching()
                    } label: {
                        Text("Back to title").lineLimit(1).fixedSize()
                    }
                } else {
                    Button {
                        Feel.select()
                        game.watchSend(["m": "play", "on": !watch.playing])
                    } label: {
                        Label(watch.playing ? "Pause" : "Play", systemImage: watch.playing ? "pause.fill" : "play.fill")
                            .lineLimit(1)
                            .fixedSize()
                    }
                }
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .layoutPriority(1)
        }
        .padding(4)
        .plaque(corner: 22)
    }

    private func control(_ symbol: String, label: String, action: @escaping () -> Void) -> some View {
        Button {
            Feel.select()
            action()
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 17, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(label)
    }
}

/// Seen by: God view, or one empire's own view. A tap chooses (`pick`, nil for God view) and closes. The online watch
/// screen opens it too (NativeOnlineWatch.swift).
struct PerspectivePage: View {
    let rows: [WatchPerspective]
    let close: () -> Void
    let pick: (Int?) -> Void

    var body: some View {
        PageFrame(title: "Seen by", dismiss: .close, onBack: close) {
            VStack(spacing: 0) {
                ForEach(rows) { row in
                    Button {
                        Feel.select()
                        close()
                        pick(row.who)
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
                    if row.id != rows.last?.id {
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
