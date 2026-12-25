import SwiftUI
import UIKit

// Settings on the native screens (plans/native-client.md, Phase 2b): the web's phone Settings page
// (app/src/mobile/pages/SettingsPage.tsx) less what means nothing here (Full screen, Install, campaigns and map
// animations, which the native screens do not have yet). Account (NativeAccountPage.swift), Sound, Play, then the
// version line.

/// The native screens' preferences, kept in UserDefaults. One store for every lane: a new preference is a new
/// property here and a row on `SettingsPage`. The advisor's switch and its "Show every step again" act on the
/// advisor's own memory (`advisorKey`, the JSON the session keeps) and tell an open game through `onAdvisor` and
/// `onAdvisorReset`; the rest never reach the engine.
final class NativeSettingsStore: ObservableObject {
    static let shared = NativeSettingsStore()

    private enum SettingsKey {
        static let sound = "legatum.native.sound"
        static let effects = "legatum.native.effects"
        static let music = "legatum.native.music"
        static let vibration = "legatum.native.vibration"
    }

    /// The advisor's memory between games (`AdvisorStore.key` on the Guide lane, `NativeAdvisor.swift`): the
    /// session's `AdvisorMemory` as JSON, `{"enabled", "seen", "practice"}`. Settings reads and writes `enabled`
    /// and clears `practice`; the session reads it when a game opens.
    static let advisorKey = "legatum.native.advisor.v1"
    /// An open game's advisor hears a change here (set by the game screens): the switch (`advisor_on`), and Show
    /// every step again (`advisor_reset`). Without them the change waits for the next game.
    static var onAdvisor: ((Bool) -> Void)?
    static var onAdvisorReset: (() -> Void)?

    // The web's defaults (app/src/feel/soundPreferences.ts): effects moderate, music on and quieter.
    static let effectsDefault = 0.7
    static let musicDefault = 0.4
    /// The web's master volume, which its phone page does not show.
    private static let master = 0.8

    private let defaults: UserDefaults

    /// Every sound, on or off.
    @Published var sound: Bool { didSet { defaults.set(sound, forKey: SettingsKey.sound) } }
    /// Effects and music volumes, slider positions from 0 to 1.
    @Published var effects: Double { didSet { defaults.set(effects, forKey: SettingsKey.effects) } }
    @Published var music: Double { didSet { defaults.set(music, forKey: SettingsKey.music) } }
    /// Haptics (the web's Vibration).
    @Published var vibration: Bool { didSet { defaults.set(vibration, forKey: SettingsKey.vibration) } }
    /// One-line tips as you play (the memory's `enabled`, on unless turned off).
    @Published private(set) var advisor: Bool
    /// The advisor has stopped showing steps the player knows (the memory's `practice` is not empty).
    @Published private(set) var advisorPractised: Bool

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        func flag(_ key: String, _ fallback: Bool) -> Bool {
            defaults.object(forKey: key) as? Bool ?? fallback
        }
        func unit(_ key: String, _ fallback: Double) -> Double {
            guard let value = defaults.object(forKey: key) as? Double, value.isFinite else { return fallback }
            return Swift.min(1, Swift.max(0, value))
        }
        sound = flag(SettingsKey.sound, true)
        effects = unit(SettingsKey.effects, Self.effectsDefault)
        music = unit(SettingsKey.music, Self.musicDefault)
        vibration = flag(SettingsKey.vibration, true)
        let memory = Self.advisorMemory(defaults)
        advisor = memory["enabled"] as? Bool ?? true
        advisorPractised = !((memory["practice"] as? [String: Any]) ?? [:]).isEmpty
    }

    private static func advisorMemory(_ defaults: UserDefaults) -> [String: Any] {
        guard let text = defaults.string(forKey: advisorKey),
              let object = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any] else { return [:] }
        return object
    }

    private func writeAdvisorMemory(_ change: (inout [String: Any]) -> Void) {
        var memory = Self.advisorMemory(defaults)
        change(&memory)
        guard let data = try? JSONSerialization.data(withJSONObject: memory, options: [.sortedKeys]),
              let text = String(data: data, encoding: .utf8) else { return }
        defaults.set(text, forKey: Self.advisorKey)
    }

    /// Read the advisor's memory again: a game may have changed it (lessons seen, routines practised).
    func refreshAdvisor() {
        let memory = Self.advisorMemory(defaults)
        advisor = memory["enabled"] as? Bool ?? true
        advisorPractised = !((memory["practice"] as? [String: Any]) ?? [:]).isEmpty
    }

    func setAdvisor(_ on: Bool) {
        advisor = on
        writeAdvisorMemory { $0["enabled"] = on }
        Self.onAdvisor?(on)
    }

    /// Show every step again: the steps the player knows show again (the web's `resetPractice`).
    func showEveryStepAgain() {
        advisorPractised = false
        writeAdvisorMemory { $0["practice"] = [String: Any]() }
        Self.onAdvisorReset?()
    }

    /// Slider position to loudness, as the web's `busGain`: squared, so half way sounds half as loud.
    private func gain(_ volume: Double) -> Float {
        guard sound else { return 0 }
        return Float(Self.master * Self.master * volume * volume)
    }

    var effectsGain: Float { gain(effects) }
    var musicGain: Float { gain(music) }
}

/// The Settings page, from the title or the game menu. Every change applies at once, so the dock's one filled
/// button goes back where the player came from (`leaveLabel`: "Back to the map" or "Back to the title").
struct SettingsPage: View {
    @ObservedObject var settings = NativeSettingsStore.shared
    let game: NativeGame
    let leaveLabel: String
    let onClose: () -> Void
    /// Show every step again was pressed: the row says so for a moment.
    @State private var resetDone = false
    /// The Account page is open over this one.
    @State private var accountOpen = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// Show every step again (shown once the advisor has stopped showing a step), then its confirmation.
    private var resetRow: some View {
        Group {
            if resetDone {
                Text("Every step will show again.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.good)
                    .padding(.horizontal, 16)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            } else {
                Button {
                    Feel.select()
                    settings.showEveryStepAgain()
                    resetDone = true
                    UIAccessibility.post(notification: .announcement, argument: "Every step will show again.")
                    DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { resetDone = false }
                } label: {
                    HStack(spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Show every step again").font(Atlas.body(17)).foregroundColor(Atlas.ink)
                            Text("Steps you know stop showing after a few turns")
                                .font(Atlas.body(13)).foregroundColor(Atlas.muted)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundColor(Atlas.muted)
                            .accessibilityHidden(true)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
            }
        }
    }

    /// The web build's Playtest label when the app carries it (`buildLabel` in `public/app-config.json`), as the
    /// web's Settings shows it; else the app's version.
    private var version: String {
        if let url = Bundle.main.url(forResource: "public", withExtension: nil)?.appendingPathComponent("app-config.json"),
           let data = try? Data(contentsOf: url),
           let config = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let label = config["buildLabel"] as? String, !label.isEmpty {
            return label
        }
        let info = Bundle.main.infoDictionary
        let short = info?["CFBundleShortVersionString"] as? String ?? "?"
        let build = info?["CFBundleVersion"] as? String
        return build.map { "Version \(short) (\($0))" } ?? "Version \(short)"
    }

    var body: some View {
        ZStack {
            page.accessibilityHidden(accountOpen)
            if accountOpen {
                AccountPage(game: game, leaveLabel: leaveLabel, onLeave: onClose) { accountOpen = false }
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
            }
        }
        .animation(.easeOut(duration: 0.22), value: accountOpen)
    }

    private var page: some View {
        PageFrame(title: "Settings", dismiss: .close, onBack: onClose) {
            // First: on a small phone the page looks finished before its end.
            SettingsAccountSection { accountOpen = true }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Sound")
                VStack(spacing: 0) {
                    SettingsSwitchRow(label: "Sound", on: $settings.sound)
                    RowSeparator()
                    SettingsSliderRow(label: "Effects", value: $settings.effects, enabled: settings.sound) {
                        NativeSound.shared.play("commit")
                    }
                    RowSeparator()
                    SettingsSliderRow(label: "Music", value: $settings.music, enabled: settings.sound) {}
                }
                .rowGroup()
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Play")
                VStack(spacing: 0) {
                    SettingsSwitchRow(label: "Show the advisor", sub: "One-line tips as you play",
                                      on: Binding(get: { settings.advisor }, set: { settings.setAdvisor($0) }))
                    RowSeparator()
                    if settings.advisorPractised || resetDone {
                        resetRow
                        RowSeparator()
                    }
                    SettingsSwitchRow(label: "Vibration", on: $settings.vibration)
                }
                .rowGroup()
            }
            Text(version)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
                .frame(maxWidth: .infinity, alignment: .center)
        } dock: {
            Button {
                Feel.select()
                onClose()
            } label: {
                Text(leaveLabel).frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
        .onAppear { settings.refreshAdvisor() }
    }
}

/// A switch row: the label (and a line under it), the switch at the right.
struct SettingsSwitchRow: View {
    let label: String
    var sub: String?
    @Binding var on: Bool

    var body: some View {
        Toggle(isOn: Binding(get: { on }, set: { value in
            on = value
            Feel.select()
        })) {
            VStack(alignment: .leading, spacing: 2) {
                Text(label).font(Atlas.body(17)).foregroundColor(Atlas.ink)
                if let sub {
                    Text(sub).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                }
            }
        }
        .tint(Atlas.accent)
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 44)
    }
}

/// A volume row: the label and the volume as a number, the slider under them. `onRelease` runs when the finger
/// lifts (Effects plays a sound at the new volume).
struct SettingsSliderRow: View {
    let label: String
    @Binding var value: Double
    let enabled: Bool
    let onRelease: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                // The slider says its own name to VoiceOver.
                Text(label).font(Atlas.body(17)).foregroundColor(enabled ? Atlas.ink : Atlas.muted).accessibilityHidden(true)
                Spacer()
                Text("\(Int((value * 100).rounded()))")
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
            }
            Slider(value: $value, in: 0...1) { editing in
                if !editing { onRelease() }
            }
            .tint(enabled ? Atlas.ink : Atlas.rule2)
            .accessibilityLabel("\(label) volume")
            .accessibilityValue("\(Int((value * 100).rounded())) percent")
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 44)
        .disabled(!enabled)
    }
}
