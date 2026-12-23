import Metal
import SwiftUI
import UIKit

/// The app's game screens, in SwiftUI around the natively drawn map: the app's only screens since the end of
/// Phase 2b (plans/native-client.md; docs/design/decisions/2026-12/22-native-screens-default.md). No web view is
/// created to play, so the game plays with Lockdown Mode on.
public enum NativeScreens {
    /// Why the game cannot start on this phone, or nil if it can.
    static func startProblem() -> String? {
        if MTLCreateSystemDefaultDevice() == nil {
            return "This phone can't draw Legatum's map. You can play on the website instead."
        }
        if LegatumEngine.protocolVersion() == nil {
            return "The game could not start. Close Legatum and open it again."
        }
        return nil
    }

    /// The app's root: the title, or a page that says why the game cannot start. On the first launch after the
    /// update, the old web-view screens' autosaves are brought across (`ClassicSavesImport`), and the title's
    /// Continue is read again once they are in.
    public static func makeRoot() -> UIViewController {
        if let problem = startProblem() {
            return UIHostingController(rootView: StartProblemView(problem: problem))
        }
        let game = NativeGame()
        let root = UIHostingController(rootView: NativeGameRoot(game: game))
        ClassicSavesImport.runOnce(in: root.view, started: { game.importing = true }) { imported in
            game.importing = false
            if imported > 0 { game.refreshSaved() }
        }
        return root
    }
}

/// The game cannot start on this phone: what is wrong, on the title's paper.
struct StartProblemView: View {
    let problem: String

    var body: some View {
        VStack(spacing: 16) {
            Text("Legatum")
                .font(Atlas.title(44))
                .foregroundColor(Atlas.ink)
            Text(problem)
                .font(Atlas.body(16))
                .foregroundColor(Atlas.bad)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Atlas.paper.ignoresSafeArea())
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

/// The title: Continue the newest saved game, or New game, which opens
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
        let peoples = save.faction?.components(separatedBy: " & ").map(game.name(of:)).joined(separator: " & ")
        let who = (peoples?.isEmpty == false ? peoples : nil) ?? save.label
        return "\(who) · Turn \(save.turn)"
    }

    /// Continue's second line while the old screens' saves are brought across: only Continue waits for them.
    static let importingLine = "Bringing your saves across…"

    /// The one filled button on the title. Nothing is filled while the map is broken (every game would open it).
    private enum Lead { case synced, host, carryOn, newGame, none }

    private var lead: Lead {
        if game.mapBroken { return .none }
        if account.state?.offer != nil { return .synced }
        // `otherPlayersSave` is only set when it is newer than the game Continue opens: the newer game leads.
        if game.otherPlayersSave != nil { return .host }
        if game.saved != nil && !game.continueFailed { return .carryOn }
        return .newGame
    }

    /// The title's buttons wait while a game opens or the title reads its saves.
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

    /// On a small phone the menu, with a problem and the other-players line, can be taller than the screen: it
    /// scrolls then, and otherwise stands at the foot.
    private var titleStack: some View {
        GeometryReader { screen in
            ScrollView {
                titleColumn.frame(minHeight: screen.size.height)
            }
        }
        .background(Atlas.paper.ignoresSafeArea())
    }

    private var titleColumn: some View {
        VStack(spacing: 0) {
            Text("Legatum")
                .font(Atlas.title(44))
                .foregroundColor(Atlas.ink)
            .padding(.top, 24)
            .padding(.bottom, 12)

            Spacer(minLength: 12)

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
                                .font(.system(size: 12))
                                .minimumScaleFactor(1)
                                .fixedSize(horizontal: false, vertical: true)
                                .opacity(0.8)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: lead == .synced))
                    .disabled(waiting)
                }
                if account.state?.offer == nil {
                    // A newer game with other players carries on online: hosting it opens Multiplayer with it chosen.
                    if let other = game.otherPlayersSave {
                        Button {
                            game.hostAutosave(other)
                        } label: {
                            VStack(spacing: 1) {
                                Text("Host online")
                                Text(describe(other))
                                    .font(.system(size: 12))
                                    .minimumScaleFactor(1)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .opacity(0.8)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 4)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: lead == .host))
                        .disabled(waiting)
                    }
                    if let save = game.saved {
                        Button {
                            game.continueGame()
                        } label: {
                            VStack(spacing: 1) {
                                Text(game.continuing ? "Opening…" : "Continue")
                                Text(game.importing ? Self.importingLine : describe(save))
                                    .font(.system(size: 12))
                                    .minimumScaleFactor(1)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .opacity(0.8)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 4)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: lead == .carryOn))
                        .disabled(waiting || game.importing)
                    } else if game.importing {
                        // No save yet: the old screens' saves may bring one.
                        Text(Self.importingLine)
                            .font(Atlas.body(13))
                            .foregroundColor(Atlas.ink.opacity(0.75))
                    }
                }
                Button {
                    game.openSetup()
                } label: {
                    Text("New game").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle(filled: lead == .newGame))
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
            }
            .padding(16)
            .background(Atlas.paper)
            .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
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
