import SwiftUI
import UIKit

/// Haptics for the native screens, from the game-event map in docs/design/haptics.md (the same calls the web's
/// `app/src/feel/haptics.ts` makes in the app): one per action, at most, and none on pans or pinches. Each also
/// plays the event's sound (`NativeSound`), as the web's do; Settings turns either off.
enum Feel {
    static func select() { impact(.light, "select") }
    static func preview() { impact(.soft, "preview") }
    /// A long press opened a tile's card.
    static func longPress() { impact(.medium, "longPress") }
    static func commit() { impact(.medium, "commit") }
    static func commitAttack() { impact(.rigid, "commitAttack") }
    static func ready() { impact(.heavy, "ready") }
    static func unready() { impact(.light, "unready") }
    static func queue() { impact(.medium, "queue") }
    static func purchase() { feel("purchase") }
    static func sheet() { impact(.light, "sheet") }
    /// Something the player should know of, that they did not do wrong.
    static func warning() { feel("warning") }
    static func invalid() {
        NativeSound.shared.play("invalid")
        notify(.warning)
    }

    /// A moment's success, warning or error buzz, with no sound of its own.
    static func notify(_ type: UINotificationFeedbackGenerator.FeedbackType) {
        guard NativeSettingsStore.shared.vibration else { return }
        UINotificationFeedbackGenerator().notificationOccurred(type)
    }

    /// A moment's tap, with no sound of its own.
    static func thump(_ style: UIImpactFeedbackGenerator.FeedbackStyle) {
        guard NativeSettingsStore.shared.vibration else { return }
        UIImpactFeedbackGenerator(style: style).impactOccurred()
    }

    // MARK: Patterns

    private enum Pulse {
        case tap(UIImpactFeedbackGenerator.FeedbackStyle)
        case buzz(UINotificationFeedbackGenerator.FeedbackType)
    }

    /// The events with more to them than one tap, and those only a resolved turn brings (`PATTERNS` in haptics.ts):
    /// each pulse and when it comes, in seconds.
    private static let patterns: [String: [(at: TimeInterval, pulse: Pulse)]] = [
        "purchase": [(0, .tap(.medium)), (0.06, .buzz(.success))],
        "warning": [(0, .buzz(.warning))],
        "turnResolved": [(0, .tap(.soft))],
        "battleWon": [(0, .tap(.medium))],
        "battleLost": [(0, .tap(.heavy))],
        "cityFounded": [(0, .buzz(.success))],
        "cityCaptured": [(0, .buzz(.success)), (0.06, .tap(.heavy))],
        "cityLost": [(0, .buzz(.error))],
        "discovery": [(0, .tap(.light)), (0.06, .buzz(.success))],
        "techComplete": [(0, .buzz(.success))],
        "buildingComplete": [(0, .tap(.light))],
        "greatWork": [(0, .buzz(.success)), (0.06, .tap(.heavy))],
        "vpGained": [(0, .tap(.medium))],
        "vpLost": [(0, .buzz(.warning))],
        "warDeclared": [(0, .buzz(.error)), (0.12, .tap(.heavy))],
        "eliminated": [(0, .buzz(.error)), (0.06, .tap(.heavy))],
        "victory": [(0, .buzz(.success)), (0.18, .tap(.heavy)), (0.36, .tap(.rigid))],
        "defeat": [(0, .tap(.heavy))],
    ]

    private static func feel(_ event: String) {
        NativeSound.shared.play(event)
        buzz(event)
    }

    private static func buzz(_ event: String) {
        for step in patterns[event] ?? [] {
            if step.at == 0 {
                give(step.pulse)
            } else {
                DispatchQueue.main.asyncAfter(deadline: .now() + step.at) { give(step.pulse) }
            }
        }
    }

    private static func give(_ pulse: Pulse) {
        switch pulse {
        case .tap(let style): thump(style)
        case .buzz(let type): notify(type)
        }
    }

    // MARK: A resolved turn

    private static var turnBeat: DispatchWorkItem?
    private static var celebrates = true

    /// What the new turn brought (`turn_sounds` in crates/native/src/sound.rs), after End turn's own tap: a beat every
    /// 0.12 s, or once the one before has finished. A newer turn takes the place of what is left of the last.
    static func turn(_ beats: [TurnSound]) {
        stopTurn()
        celebrates = true
        next(beats[...], after: 0.12)
    }

    /// The game was left, or another opened.
    static func stopTurn() {
        turnBeat?.cancel()
        turnBeat = nil
    }

    /// The player moves the map: the turn's celebrations are skipped, never its losses.
    static func skipCelebrations() { celebrates = false }

    private static func next(_ beats: ArraySlice<TurnSound>, after wait: TimeInterval) {
        guard let beat = beats.first else {
            turnBeat = nil
            return
        }
        let work = DispatchWorkItem {
            guard celebrates || !beat.celebrates else {
                next(beats.dropFirst(), after: 0)
                return
            }
            NativeSound.shared.play(beat.sound)
            if beat.buzz { buzz(beat.feel) }
            next(beats.dropFirst(), after: max(0.12, patterns[beat.feel]?.last?.at ?? 0))
        }
        turnBeat = work
        DispatchQueue.main.asyncAfter(deadline: .now() + wait, execute: work)
    }

    private static func impact(_ style: UIImpactFeedbackGenerator.FeedbackStyle, _ sound: String) {
        NativeSound.shared.play(sound)
        guard NativeSettingsStore.shared.vibration else { return }
        UIImpactFeedbackGenerator(style: style).impactOccurred()
    }

    /// The one haptic for what a tap or button did, read from the snapshot before and after it.
    static func after(_ before: Snapshot?, _ after: Snapshot) {
        if after.notice != nil {
            invalid()
        } else if after.orders != before?.orders || (after.feel != nil && after.feel != "sheet") {
            // An order was given, changed or cancelled: the session says which kind (`order_feel`). Confirming a
            // previewed attack, or declaring War from the prompt, is the firmest.
            if (before?.warPrompt?.attacks == true && after.warPrompt == nil)
                || (before?.preview?.attack == true && after.preview == nil) {
                commitAttack()
            } else {
                switch after.feel {
                case "commitAttack": commitAttack()
                case "purchase": purchase()
                case "queue": queue()
                default: commit()
                }
            }
        } else if after.feel == "sheet" {
            sheet()
        } else if let before, before.turn == after.turn, before.decisions.count != after.decisions.count {
            // A decision answered without an order (an aircraft kept as it is).
            commit()
        } else if let tile = after.look?.tile, tile.hex != before?.look?.tile?.hex {
            longPress()
        } else if let look = after.look?.id, look != before?.look?.id {
            select()
        } else if let preview = after.preview, preview.to != before?.preview?.to {
            Feel.preview()
        } else if after.selected?.id != before?.selected?.id || after.selected?.kind != before?.selected?.kind {
            select()
        }
    }
}

/// The Atlas look (app/src/brand/tokens.css): paper, ink, hairlines, one accent.
enum Atlas {
    static let paper = Color(red: 0xF2 / 255, green: 0xEA / 255, blue: 0xD8 / 255)
    static let vellum = Color(red: 0xF7 / 255, green: 0xF1 / 255, blue: 0xE3 / 255)
    static let ink = Color(red: 0x2B / 255, green: 0x24 / 255, blue: 0x19 / 255)
    static let muted = Color(red: 0x65 / 255, green: 0x58 / 255, blue: 0x44 / 255)
    static let rule = Color(red: 0xBC / 255, green: 0xAC / 255, blue: 0x8E / 255)
    static let accent = Color(red: 0x9A / 255, green: 0x33 / 255, blue: 0x22 / 255)
    static let good = Color(red: 0x3D / 255, green: 0x64 / 255, blue: 0x27 / 255)
    static let bad = Color(red: 0xA3 / 255, green: 0x39 / 255, blue: 0x2A / 255)
    static let gold = Color(red: 0x80 / 255, green: 0x62 / 255, blue: 0x0D / 255)
    /// VP, gold as everywhere in the game (web `--y-gold`).
    static let vp = gold
    static let science = Color(red: 0x23 / 255, green: 0x6B / 255, blue: 0x92 / 255)
    /// Food (the web's `--y-food`).
    static let food = Color(red: 0x4E / 255, green: 0x76 / 255, blue: 0x2E / 255)
    /// A health bar by how full it is (the web's `theme.ts::healthColor`): green above 60%, amber above 30%, red.
    static func health(_ fraction: Double) -> Color {
        let f = Swift.max(0, Swift.min(1, fraction))
        if f > 0.6 { return Color(red: 0x3F / 255, green: 0x9B / 255, blue: 0x3A / 255) }
        if f > 0.3 { return Color(red: 0xE0 / 255, green: 0xA5 / 255, blue: 0x26 / 255) }
        return Color(red: 0xD6 / 255, green: 0x36 / 255, blue: 0x2B / 255)
    }
    /// A Walls bar (`map/siegeMark.ts` `WALLS_STONE`).
    static let stone = Color(red: 0xA3 / 255, green: 0x9A / 255, blue: 0x8A / 255)

    static func title(_ size: CGFloat) -> Font { .system(size: size, weight: .semibold, design: .serif) }
    static func body(_ size: CGFloat = 15) -> Font { .system(size: size) }
    static func number(_ size: CGFloat = 15) -> Font { .system(size: size, weight: .semibold).monospacedDigit() }
}

/// A button on paper, or the one ink-filled button of a screen: it answers a press within a frame (a little
/// smaller and darker), and is at least 44 points tall.
struct AtlasButtonStyle: ButtonStyle {
    var filled = false

    func makeBody(configuration: Configuration) -> some View {
        AtlasButtonBody(configuration: configuration, filled: filled)
    }
}

private struct AtlasButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let filled: Bool
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        let pressed = configuration.isPressed
        let reduceMotion = UIAccessibility.isReduceMotionEnabled
        return configuration.label
            .font(.system(size: 16, weight: .semibold))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .padding(.horizontal, 16)
            .frame(minHeight: 44)
            .foregroundColor(filled ? Atlas.paper : Atlas.ink)
            .background(
                Capsule().fill(filled ? Atlas.ink : Atlas.vellum)
            )
            .overlay(
                Capsule().strokeBorder(Atlas.ink, style: StrokeStyle(lineWidth: 1, dash: isEnabled ? [] : [4, 3]))
            )
            .opacity(isEnabled ? (pressed ? 0.8 : 1) : 0.5)
            .scaleEffect(pressed && !reduceMotion ? 0.96 : 1)
            .animation(.easeOut(duration: 0.12), value: pressed)
            .contentShape(Capsule())
    }
}

/// A floating paper surface with an ink hairline (the spec's plaque and tray).
struct Plaque: ViewModifier {
    var corner: CGFloat = 18
    /// The hairline: ink, or Atlas.bad for a plaque that carries an alert.
    var edge: Color = Atlas.ink.opacity(0.85)

    func body(content: Content) -> some View {
        content
            .background(RoundedRectangle(cornerRadius: corner).fill(Atlas.paper))
            .overlay(RoundedRectangle(cornerRadius: corner).stroke(edge, lineWidth: 1))
            .shadow(color: Color.black.opacity(0.18), radius: 6, x: 0, y: 2)
    }
}

extension View {
    func plaque(corner: CGFloat = 18) -> some View { modifier(Plaque(corner: corner)) }
    func plaque(corner: CGFloat = 18, edge: Color) -> some View { modifier(Plaque(corner: corner, edge: edge)) }
}
