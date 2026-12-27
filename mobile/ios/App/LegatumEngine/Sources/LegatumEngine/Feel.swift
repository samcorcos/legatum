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

    private static func buzz(_ event: String, turnToken: UInt64? = nil, celebratesBeat: Bool = false) {
        for step in patterns[event] ?? [] {
            if step.at == 0 {
                give(step.pulse)
            } else if let token = turnToken {
                let work = DispatchWorkItem {
                    guard turnGeneration == token, (!celebratesBeat || celebrates) else { return }
                    give(step.pulse)
                }
                turnPulses.append(work)
                DispatchQueue.main.asyncAfter(deadline: .now() + step.at, execute: work)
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
    private static var turnPulses: [DispatchWorkItem] = []
    private static var turnGeneration: UInt64 = 0
    private static var celebrates = true

    /// What the new turn brought (`turn_sounds` in crates/native/src/sound.rs), after End turn's own tap: a beat every
    /// 0.12 s, or once the one before has finished. A newer turn takes the place of what is left of the last.
    static func turn(_ beats: [TurnSound]) {
        stopTurn()
        guard !beats.isEmpty else { return }
        celebrates = true
        next(beats[...], after: 0.12, token: turnGeneration)
    }

    /// The game was left, rewound, entered timelapse, or another opened: cancel pending beats and delayed pulses.
    static func stopTurn() {
        turnGeneration &+= 1
        turnBeat?.cancel()
        turnBeat = nil
        for pulse in turnPulses { pulse.cancel() }
        turnPulses.removeAll()
    }

    /// The player moves the map: the turn's celebrations are skipped, never its losses.
    static func skipCelebrations() { celebrates = false }

    private static func next(_ beats: ArraySlice<TurnSound>, after wait: TimeInterval, token: UInt64) {
        guard let beat = beats.first else {
            turnBeat = nil
            return
        }
        let work = DispatchWorkItem {
            guard turnGeneration == token else { return }
            guard celebrates || !beat.celebrates else {
                next(beats.dropFirst(), after: 0, token: token)
                return
            }
            NativeSound.shared.play(beat.sound)
            if beat.buzz { buzz(beat.feel, turnToken: token, celebratesBeat: beat.celebrates) }
            next(beats.dropFirst(), after: max(0.12, patterns[beat.feel]?.last?.at ?? 0), token: token)
        }
        turnBeat = work
        DispatchQueue.main.asyncAfter(deadline: .now() + wait, execute: work)
    }

    private static func impact(_ style: UIImpactFeedbackGenerator.FeedbackStyle, _ sound: String) {
        NativeSound.shared.play(sound)
        guard NativeSettingsStore.shared.vibration else { return }
        UIImpactFeedbackGenerator(style: style).impactOccurred()
    }

    // MARK: PageFrame Back / Close

    private static var inBackTap = false
    private static var backTapClaimed = false

    /// Run a page header's Back/Close action so only one path gives feedback: if the action sends a session request,
    /// `NativeGame.post` claims the tap and `Feel.after` plays either the response's cue (e.g. `sheet`) or `select`;
    /// otherwise (a pure-SwiftUI page or a no-op) `select` plays here.
    static func backTap(_ action: () -> Void) {
        let wasIn = inBackTap
        let wasClaimed = backTapClaimed
        inBackTap = true
        backTapClaimed = false
        action()
        let claimed = backTapClaimed
        inBackTap = wasIn
        backTapClaimed = wasClaimed
        if !claimed { select() }
    }

    /// Called by `NativeGame.post` when a session request is dispatched synchronously from a `PageFrame` back/close tap.
    static func claimBackTap() -> Bool {
        guard inBackTap, !backTapClaimed else { return false }
        backTapClaimed = true
        return true
    }

    /// The one haptic for what a tap or button did, read from the snapshot before and after it.
    /// When `fallbackSelect` is true (a `PageFrame` header Back/Close tap that sent a session request), an ordinary
    /// close with no other cue falls back to `select`, while a revealed sheet or other response cue plays only itself.
    static func after(_ before: Snapshot?, _ after: Snapshot, fallbackSelect: Bool = false) {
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
        } else if fallbackSelect {
            select()
        }
    }
}

/// The Atlas look (app/src/brand/tokens.css): paper, ink, hairlines, one accent.
enum Atlas {
    static let paper = Color(red: 0xF2 / 255, green: 0xEA / 255, blue: 0xD8 / 255)
    static let vellum = Color(red: 0xF7 / 255, green: 0xF1 / 255, blue: 0xE3 / 255)
    static let ink = Color(red: 0x2B / 255, green: 0x24 / 255, blue: 0x19 / 255)
    /// Secondary text and a disabled filled button's words (the web's `--ink-2`).
    static let ink2 = Color(red: 0x5B / 255, green: 0x50 / 255, blue: 0x3F / 255)
    static let muted = Color(red: 0x65 / 255, green: 0x58 / 255, blue: 0x44 / 255)
    static let rule = Color(red: 0xBC / 255, green: 0xAC / 255, blue: 0x8E / 255)
    /// A control's edge at rest (the web's `--rule-2`).
    static let rule2 = Color(red: 0x9D / 255, green: 0x8C / 255, blue: 0x6C / 255)
    /// A disabled filled button (the web's `--panel-3`).
    static let track = Color(red: 0xDF / 255, green: 0xD2 / 255, blue: 0xB5 / 255)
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

    // Type, in the game's own faces (NativeFonts.swift). A size is fixed, as the web phone's are, and never under 12.
    /// A heading: Cormorant, from 19 pt up. Below that its letters are too small to read, so a smaller heading is
    /// bold text, as on the web phone.
    static func title(_ size: CGFloat) -> Font { size < 19 ? strong(size) : GameFonts.font(.title, size) }
    /// A quotation or a motto: Cormorant italic, from 19 pt up.
    static func quote(_ size: CGFloat = 20) -> Font { GameFonts.font(.quote, size) }
    /// Text: Libre Franklin.
    static func body(_ size: CGFloat = 15) -> Font { GameFonts.font(.text, size) }
    /// Text that stands out: a row's name, a button.
    static func strong(_ size: CGFloat = 15) -> Font { GameFonts.font(.strong, size) }
    /// A figure. Libre Franklin's digits stand on the line; Cormorant's do not, so data never uses the title face.
    static func number(_ size: CGFloat = 15) -> Font { strong(size) }
}

/// A button on vellum, or the one ink-filled button of a screen, its words in the title face (the web phone's `.m-btn`
/// and `.m-go`): it answers a press within a frame (a little smaller and darker), and is at least 44 points tall.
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
            .font(filled ? Atlas.title(20) : Atlas.strong(15))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .padding(.horizontal, 16)
            .frame(minHeight: 44)
            .foregroundColor(isEnabled ? (filled ? Atlas.paper : Atlas.ink) : (filled ? Atlas.ink2 : Atlas.muted))
            .background(
                Capsule().fill(filled ? (isEnabled ? Atlas.ink : Atlas.track) : (isEnabled ? Atlas.vellum : Color.clear))
            )
            .overlay(
                Capsule().strokeBorder(isEnabled ? Atlas.ink : Atlas.rule2, lineWidth: 1)
            )
            .opacity(pressed ? 0.8 : 1)
            .scaleEffect(pressed && !reduceMotion ? 0.96 : 1)
            .animation(.easeOut(duration: 0.12), value: pressed)
            .contentShape(Capsule())
    }
}

/// A surface over the map, as the web phone draws its own (app/src/mobile/kit/mobile.css): an ink hairline and a short
/// ink shadow round vellum for a small floating plaque (`.m-fl`), or round paper for the tray at the foot (`.m-tray`).
struct Plaque: ViewModifier {
    var corner: CGFloat = 18
    var fill: Color = Atlas.vellum
    /// The hairline: ink, or Atlas.bad for a plaque that carries an alert.
    var edge: Color = Atlas.ink

    func body(content: Content) -> some View {
        content
            .background(
                RoundedRectangle(cornerRadius: corner)
                    .fill(fill)
                    // The CSS blur of 6 px is a radius of 3 here.
                    .shadow(color: Atlas.ink.opacity(0.35), radius: 3, x: 0, y: 2)
            )
            .overlay(RoundedRectangle(cornerRadius: corner).strokeBorder(edge, lineWidth: 1))
    }
}

extension View {
    /// The tray at the foot of the map: paper.
    func plaque() -> some View { modifier(Plaque(fill: Atlas.paper)) }
    /// A plaque that floats over the map: vellum.
    func plaque(corner: CGFloat, edge: Color = Atlas.ink) -> some View { modifier(Plaque(corner: corner, edge: edge)) }
}
