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
        // Every way off these screens passes here: the native music, land loop, battle sounds and queued turn beats
        // stop immediately, so the classic screens' audio plays alone and the app-return and interruption observers
        // find nothing to resume.
        let game = NativeGame(onClassic: { reason in
            Feel.stopTurn()
            NativeSound.shared.stopMap()
            NativeSound.shared.stopMusic()
            onClassic(reason)
        })
        return UIHostingController(rootView: NativeGameRoot(game: game))
    }
}

struct NativeGameRoot: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ObservedObject var game: NativeGame

    var body: some View {
        switch game.screen {
        case .title:
            ZStack {
                TitleView(game: game)
                if game.guideOpen {
                    GuideView(close: { game.closeGuide() })
                        .transition(reduceMotion ? .opacity : .move(edge: .bottom))
                }
            }
            .animation(.easeOut(duration: 0.22), value: game.guideOpen)
        case .setup:
            SetupView(game: game, setup: game.setup)
        case .online:
            OnlineScreen(game: game, online: game.online)
        case .game:
            GameView(game: game)
        case .watch:
            ObserverView(game: game)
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

/// The title: Continue the newest saved game (the native screens' or the classic screens'), or New game, which opens
/// the setup page. As on the web's title, carrying on a game is the one primary when there is one, and Continue is
/// left out when there is none.
struct TitleView: View {
    @ObservedObject var game: NativeGame
    @ObservedObject private var account = NativeAccount.shared
    @Environment(\.accessibilityReduceMotion) var reduceMotion

    /// Settings covers the title: the title leaves VoiceOver's reach.
    private var settingsOpen: Bool { game.sidePage == .settings }

    /// "Switzerland · Turn 12": the game by its people, as the web's title names it.
    private func describe(_ save: SaveRecord) -> String {
        "\(game.who(save)) · Turn \(save.turn)"
    }

    /// Continue leads while there is a game to carry on (continued, or hosted when it has other players), unless
    /// Continue failed.
    private var continueLeads: Bool {
        account.state?.offer != nil || (game.saved != nil && !game.continueFailed)
    }

    private var waiting: Bool { game.busy || game.refreshing || account.work != nil }

    var body: some View {
        ZStack {
            titleStack
                .accessibilityHidden(settingsOpen)
            if settingsOpen {
                SettingsPage(game: game, leaveLabel: "Back to the title") { game.closeSidePage() }
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.easeOut(duration: 0.22), value: settingsOpen)
        .onAppear {
            NativeSound.shared.playMusic(.title)
            account.refresh()
        }
        .onChange(of: account.state?.offer?.campaign) { if $0 != nil { answered() } }
        .onChange(of: account.signedIn) { if $0 { answered() } }
    }

    /// What the title said about its Continue is dealt with.
    private func answered() {
        guard let old = account.titleProblem else { return }
        account.titleProblem = nil
        if game.problem == old { game.problem = nil }
    }

    private var titleStack: some View {
        VStack(spacing: 0) {
            Text("Legatum")
                .font(Atlas.title(44))
                .foregroundColor(Atlas.ink)
            .padding(.top, 24)
            .padding(.bottom, 12)

            Spacer()

            VStack(spacing: 10) {
                if let problem = game.problem {
                    Text(problem)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                }
                // A synced game newer than what this phone keeps takes Continue's place, as on the web's title.
                if let offer = account.state?.offer {
                    // Above Continue: the menu stands at the foot of the screen, so nothing under it moves as Cancel
                    // comes and goes, and a late tap on it starts nothing.
                    CancelButton(account: account)
                    Button {
                        account.open(offer.campaign, in: game, fromTitle: true)
                    } label: {
                        VStack(spacing: 1) {
                            Text(account.work == .opening(offer.campaign) ? "Loading synced game…" : "Continue")
                            Text("Synced · \(offer.name) · Turn \(offer.turn)")
                                .font(Atlas.body(12))
                                .minimumScaleFactor(1)
                                .fixedSize(horizontal: false, vertical: true)
                                .opacity(0.8)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(waiting)
                } else if let save = game.saved {
                    if !save.hasOtherPlayers, let held = account.state?.held_offer {
                        Text(held)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    // A game with other players carries on online: hosting it opens Multiplayer with it chosen.
                    Button {
                        if save.hasOtherPlayers { game.hostAutosave(save) } else { game.continueGame() }
                    } label: {
                        VStack(spacing: 1) {
                            Text(game.continuing ? "Opening…" : save.hasOtherPlayers ? "Host online" : "Continue")
                            Text(describe(save))
                                .font(Atlas.body(12))
                                .minimumScaleFactor(1)
                                .fixedSize(horizontal: false, vertical: true)
                                .opacity(0.8)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: continueLeads))
                    .disabled(waiting)
                }
                Button {
                    game.openSetup()
                } label: {
                    Text("New game").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle(filled: !continueLeads))
                .disabled(waiting)

                Button {
                    game.openOnline()
                } label: {
                    Text("Multiplayer").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle())
                .disabled(waiting)

                Button {
                    game.openGuide()
                } label: {
                    Text("How to Play").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle())
                .disabled(waiting)

                Button {
                    game.openSavedFile()
                } label: {
                    Text("Open a saved file").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle())
                .disabled(waiting)

                Button {
                    game.openSettings()
                } label: {
                    Text("Settings").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle())
                .disabled(waiting)

                Button("Classic screens") { game.useClassicScreens() }
                    .buttonStyle(AtlasButtonStyle())
            }
            .padding(16)
            .background(Atlas.paper)
            .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
        }
        .background(Atlas.paper.ignoresSafeArea())
    }
}

/// A list row: a light wash while pressed.
struct RowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Atlas.rule.opacity(0.35) : Color.clear)
    }
}
