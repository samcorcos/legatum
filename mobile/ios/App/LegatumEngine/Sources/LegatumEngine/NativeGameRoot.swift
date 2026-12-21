import Metal
import SwiftUI
import UIKit

/// The native game screens behind the iOS Settings switch "Native game screens (test)" (plans/native-client.md,
/// Phase 2a; docs/design/decisions/2026-12/21-native-2a-turn-loop.md). With the switch on, the app opens these
/// SwiftUI screens and never creates the web view, so the game plays with Lockdown Mode on.
public enum NativeScreens {
    /// The Settings.bundle switch (UserDefaults), off unless the player turns it on.
    public static let settingKey = "nativeUI"

    public static var isOn: Bool { UserDefaults.standard.bool(forKey: settingKey) }

    /// Why the native screens cannot start on this phone, or nil if they can.
    public static func startProblem() -> String? {
        if MTLCreateSystemDefaultDevice() == nil {
            return "The native game screens need a GPU this phone does not offer."
        }
        if LegatumEngine.protocolVersion() == nil {
            return "The game engine did not answer."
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

/// The title: choose your people and start a game like the web's quick start (you and five AI empires on the
/// Standard map). Continue comes with native saves (PR 6).
struct TitleView: View {
    @ObservedObject var game: NativeGame

    private var factionName: String {
        game.factions.first { $0.id == game.faction }?.name ?? game.faction
    }

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: 4) {
                Text("Legatum")
                    .font(Atlas.title(44))
                    .foregroundColor(Atlas.ink)
                Text("Native game screens (test)")
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
            }
            .padding(.top, 24)
            .padding(.bottom, 12)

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

            VStack(spacing: 10) {
                if let problem = game.problem {
                    Text(problem)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.bad)
                        .fixedSize(horizontal: false, vertical: true)
                }
                Button {
                    game.newGame()
                } label: {
                    VStack(spacing: 1) {
                        Text(game.busy ? "Starting…" : "Start game")
                        Text("\(factionName) · 6 empires · Standard map")
                            .font(.system(size: 12))
                            .opacity(0.8)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .disabled(game.busy)

                HStack(spacing: 10) {
                    Button("Continue") {}
                        .buttonStyle(AtlasButtonStyle())
                        .disabled(true)
                    Button("Classic screens") { game.useClassicScreens() }
                        .buttonStyle(AtlasButtonStyle())
                }
                Text("Continue comes in a later test build. A game in progress is in the classic screens.")
                    .font(.system(size: 12))
                    .foregroundColor(Atlas.muted)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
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
