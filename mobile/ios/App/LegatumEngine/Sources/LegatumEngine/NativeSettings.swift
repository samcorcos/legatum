import SwiftUI

// Settings on the native screens (plans/native-client.md, Phase 2b): the web's phone Settings page
// (app/src/mobile/pages/SettingsPage.tsx) less what means nothing here (Full screen, Install, campaigns and map
// animations, which the native screens do not have yet). Sound, then Play, then the version line.

/// The native screens' preferences, kept in UserDefaults. One store for every lane: a new preference is a new
/// property here and a row on `SettingsPage`. None of them reaches the engine yet; one that does goes through the
/// session as a request.
final class NativeSettingsStore: ObservableObject {
    static let shared = NativeSettingsStore()

    private enum SettingsKey {
        static let sound = "legatum.native.sound"
        static let effects = "legatum.native.effects"
        static let music = "legatum.native.music"
        static let vibration = "legatum.native.vibration"
        static let advisor = "legatum.native.advisor"
    }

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
    /// One-line tips as you play. Shown on the page once the native screens have an advisor
    /// (`advisorAvailable`, set by the Guide and advisor lane).
    @Published var advisor: Bool { didSet { defaults.set(advisor, forKey: SettingsKey.advisor) } }
    static var advisorAvailable = false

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
        advisor = flag(SettingsKey.advisor, true)
    }

    /// Slider position to loudness, as the web's `busGain`: squared, so half way sounds half as loud.
    private func gain(_ volume: Double) -> Float {
        guard sound else { return 0 }
        return Float(Self.master * Self.master * volume * volume)
    }

    var effectsGain: Float { gain(effects) }
    var musicGain: Float { gain(music) }
}

/// The Settings page, from the title or the game menu. Nothing on it is the next action, so it has no filled
/// button: it closes with the × top left.
struct SettingsPage: View {
    @ObservedObject var settings = NativeSettingsStore.shared
    let onClose: () -> Void

    private var version: String {
        let info = Bundle.main.infoDictionary
        let short = info?["CFBundleShortVersionString"] as? String ?? "?"
        let build = info?["CFBundleVersion"] as? String
        return build.map { "Version \(short) (\($0))" } ?? "Version \(short)"
    }

    var body: some View {
        PageFrame(title: "Settings", dismiss: .close, showsDock: false, onBack: onClose) {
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
                    if NativeSettingsStore.advisorAvailable {
                        SettingsSwitchRow(label: "Advisor", sub: "One-line tips as you play", on: $settings.advisor)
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
            EmptyView()
        }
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
                Text(label).font(Atlas.body(17)).foregroundColor(Atlas.ink)
                Spacer()
                Text("\(Int((value * 100).rounded()))")
                    .font(Atlas.number(15))
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
            }
            Slider(value: $value, in: 0...1) { editing in
                if !editing { onRelease() }
            }
            .tint(Atlas.ink)
            .accessibilityLabel("\(label) volume")
            .accessibilityValue("\(Int((value * 100).rounded())) percent")
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .frame(minHeight: 44)
        .opacity(enabled ? 1 : 0.5)
        .disabled(!enabled)
    }
}
