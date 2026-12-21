import Metal
import SwiftUI
import UIKit

/// The native game screens behind the iOS Settings switch "New game screens (test)" (plans/native-client.md,
/// Phase 2a; docs/design/decisions/2026-12/21-native-2a-turn-loop.md). With the switch on, the app opens these
/// SwiftUI screens and never creates the web view, so the game plays with Lockdown Mode on.
public enum NativeScreens {
    /// The Settings.bundle switch (UserDefaults), off unless the player turns it on.
    public static let settingKey = "nativeUI"

    public static var isOn: Bool { UserDefaults.standard.bool(forKey: settingKey) }

    /// Why the native screens cannot start on this phone, or nil if they can.
    public static func startProblem() -> String? {
        if MTLCreateSystemDefaultDevice() == nil {
            return "The new game screens need a graphics chip this phone does not have."
        }
        if LegatumEngine.protocolVersion() == nil {
            return "The game stopped working."
        }
        return nil
    }

    /// The native screens' root. `onClassic` is called on the main thread to go back to the classic screens, with
    /// the reason when the native side failed (nil when the player chose to).
    public static func makeRoot(onClassic: @escaping (String?) -> Void) -> UIViewController {
        let game = NativeGame(onClassic: onClassic)
        return UIHostingController(rootView: NativeGameRoot(game: game))
    }
}

struct NativeGameRoot: View {
    @ObservedObject var game: NativeGame

    var body: some View {
        switch game.screen {
        case .title:
            TitleView(game: game)
        case .game:
            GameView(game: game)
        }
    }
}

extension NativeGame {
    /// Turn the switch off and open the classic screens.
    func useClassicScreens() {
        Feel.select()
        UserDefaults.standard.set(false, forKey: NativeScreens.settingKey)
        onClassic(nil)
    }
}

/// The title: Continue the newest saved game (the native screens' or the classic screens'), or choose your people and
/// start a game like the web's quick start (you and five AI empires on the Standard map). As on the web's title,
/// carrying on a game is the one primary when there is one, and Continue is left out when there is none.
struct TitleView: View {
    @ObservedObject var game: NativeGame
    /// "New game" was pressed with a game to carry on: the people list shows, and Start game leads.
    @State private var choosing = false

    private var factionName: String {
        name(of: game.faction)
    }

    private func name(of faction: String) -> String {
        game.factions.first { $0.id == faction }?.name ?? faction
    }

    /// "Switzerland · Turn 12": the game by its people, as the web's title names it.
    private func describe(_ save: SaveRecord) -> String {
        let peoples = save.faction?.components(separatedBy: " & ").map(name(of:)).joined(separator: " & ")
        let who = (peoples?.isEmpty == false ? peoples : nil) ?? save.label
        return "\(who) · Turn \(save.turn)"
    }

    /// A save this screen can continue.
    private var continuable: SaveRecord? {
        game.saved.flatMap { $0.hasOtherPlayers ? nil : $0 }
    }

    /// Continue leads while there is a game to carry on, until a new game is being chosen or Continue failed.
    private var continueLeads: Bool {
        continuable != nil && !choosing && !game.continueFailed
    }

    /// The people list shows when a new game is the way forward.
    private var showPeople: Bool {
        !continueLeads
    }

    private var waiting: Bool { game.busy || game.refreshing }

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: 4) {
                Text("Legatum")
                    .font(Atlas.title(44))
                    .foregroundColor(Atlas.ink)
                Text("New game screens (test)")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.top, 24)
            .padding(.bottom, 12)

            if showPeople {
                peopleList
            } else {
                Spacer()
            }

            VStack(spacing: 10) {
                if let problem = game.problem {
                    Text(problem)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if let save = game.saved {
                    Button {
                        game.continueGame()
                    } label: {
                        VStack(spacing: 1) {
                            Text(game.continuing ? "Opening…" : "Continue")
                            Text(save.hasOtherPlayers ? "This game has other players" : describe(save))
                                .font(.system(size: 12))
                                .minimumScaleFactor(1)
                                .fixedSize(horizontal: false, vertical: true)
                                .opacity(0.8)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: continueLeads))
                    .disabled(waiting || save.hasOtherPlayers)
                }
                if showPeople {
                    Button {
                        game.newGame()
                    } label: {
                        VStack(spacing: 1) {
                            Text(game.busy && !game.continuing ? "Starting…" : "Start game")
                            Text("\(factionName) · 6 empires · Standard map")
                                .font(.system(size: 12))
                                .minimumScaleFactor(1)
                                .fixedSize(horizontal: false, vertical: true)
                                .opacity(0.8)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(waiting)
                } else {
                    // With a game to carry on, choosing a people for a new one is a step away.
                    Button("New game") {
                        Feel.select()
                        choosing = true
                    }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(waiting)
                }

                Button("Classic screens") { game.useClassicScreens() }
                    .buttonStyle(AtlasButtonStyle())
            }
            .padding(16)
            .background(Atlas.paper)
            .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
        }
        .background(Atlas.paper.ignoresSafeArea())
    }

    private var peopleList: some View {
        VStack(spacing: 0) {
            Text("Choose your people")
                .font(Atlas.title(20))
                .foregroundColor(Atlas.ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 20)
                .padding(.bottom, 6)
            Rectangle().fill(Atlas.rule).frame(height: 1)
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(game.factions) { choice in
                        Button {
                            if game.faction != choice.id { Feel.select() }
                            game.faction = choice.id
                        } label: {
                            HStack {
                                Text(choice.name)
                                    .font(Atlas.body(17))
                                    .foregroundColor(Atlas.ink)
                                Spacer()
                                if game.faction == choice.id {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 16, weight: .semibold))
                                        .foregroundColor(Atlas.accent)
                                }
                            }
                            .padding(.horizontal, 20)
                            .frame(minHeight: 48)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(RowStyle())
                        .accessibilityAddTraits(game.faction == choice.id ? .isSelected : [])
                        Rectangle().fill(Atlas.rule.opacity(0.6)).frame(height: 1).padding(.leading, 20)
                    }
                }
            }
        }
    }
}

/// A list row: a light wash while pressed.
struct RowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Atlas.rule.opacity(0.35) : Color.clear)
    }
}
