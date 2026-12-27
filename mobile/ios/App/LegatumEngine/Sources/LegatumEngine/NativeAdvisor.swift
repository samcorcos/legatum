import SwiftUI

// The advisor on the native screens (plans/native-client.md, Phase 2b; docs/design/phone-native/02-spec.md §6): one
// line of at most 8 words, headed by your people's seal and closed by ×, saying the tap to make now, with a gilt ring
// on the control it points at (or on the map tile, drawn by the map's overlay). The line has no body: VoiceOver
// reads the reason as its hint. What to say is worked out in Rust (crates/client/src/advisor.rs, from the
// session's Hard plan for your seat); this file only draws it. The ring is the call to action; × does what Got it
// (a lesson) or Not now (a decision) did; Settings turns the advisor off.

/// The advisor's suggestion (`AdvisorCard` in crates/native/src/session.rs).
struct AdvisorCard: Decodable, Equatable {
    let id: String
    let title: String
    let why: String
    let detail: String?
    let steps: [AdvisorStepTag]
    let current: Int
    let acknowledge: Bool
    /// The Production page's row the current step rings, when that page is open.
    let row: Int?

    var step: AdvisorStepTag? { steps.indices.contains(current) ? steps[current] : nil }

    /// The control the current step rings ("turn", "thisTurn", "research", "changeProduction", "found", "sleep",
    /// "confirm", "startResearch", "startBuild"; "build" rings `row`, "tech" its card on the Research page).
    var ringed: String? {
        guard let target = step?.target, target.kind == "control" else { return nil }
        return target.name
    }

    /// The tip's one line: the step to take now.
    var line: String { step?.instruction ?? title }

    /// Why, and how the rule works: read by VoiceOver, or shown when the line is tapped.
    var reason: String { [why, detail].compactMap { $0 }.joined(separator: " ") }

    /// The controls at the foot of the screen (the turn button, the tray's buttons): a tip
    /// pointing at one sits under the top bar instead of above the foot.
    static let lowControls: Set<String> = ["turn", "thisTurn", "found", "sleep", "explore", "heal", "upgrade", "aim", "confirm", "build", "tech", "startResearch", "startBuild", "changeProduction"]
}

struct AdvisorStepTag: Decodable, Equatable {
    let instruction: String
    let target: AdvisorTargetTag?
}

struct AdvisorTargetTag: Decodable, Equatable {
    /// "tile" or "control".
    let kind: String
    let name: String?
    /// The map tile a "tile" target rings.
    let hex: HexPos?
}

extension Atlas {
    /// The advisor's ring (`--gilt` on the web).
    static let gilt = Color(red: 0x8F / 255, green: 0x6F / 255, blue: 0x1C / 255)
}

/// What the advisor remembers between games (enabled, lessons seen, routines practised), kept on the phone as the
/// session's own JSON.
enum AdvisorStore {
    static let key = "legatum.native.advisor.v1"

    /// The memory to hand a new session; an empty object starts fresh (the advisor on).
    static func load() -> Any {
        guard let text = UserDefaults.standard.string(forKey: key),
              let object = try? JSONSerialization.jsonObject(with: Data(text.utf8)) else { return [String: Any]() }
        return object
    }

    static func save(_ memory: JSONValue) {
        guard let data = try? JSONSerialization.data(withJSONObject: memory.any),
              let text = String(data: data, encoding: .utf8) else { return }
        if UserDefaults.standard.string(forKey: key) != text {
            UserDefaults.standard.set(text, forKey: key)
        }
    }
}

extension NativeGame {
    /// An online-only modal page is open over the map.
    var onlinePageOpen: Bool {
        guard let online = snapshot?.online else { return false }
        return onlineSeatsOpen || (watchPerspectivesOpen && online.watch != nil)
    }

    /// A page of the session's own that carries the advisor's tip in its dock.
    static func hasAdvisorPage(_ s: Snapshot) -> Bool {
        s.cityPage != nil || s.researchPage != nil || s.productionPage != nil
    }

    /// A page of the session's own that covers the map without an advisor tip.
    static func hasSilentPage(_ s: Snapshot) -> Bool {
        if s.unitPage != nil || s.airPage != nil || s.warPrompt != nil { return true }
        if s.report != nil || s.gameReport != nil { return true }
        if s.rivals != nil || s.empire != nil || s.deal != nil || s.ledger != nil { return true }
        if s.citiesPage != nil || s.armyPage != nil || s.turnList?.page != nil { return true }
        if s.supply?.page != nil || s.top?.goldPage != nil { return true }
        return s.economy?.pageOpen == true || s.team?.pageOpen == true
    }

    /// A page of the session's own is open.
    static func hasPage(_ s: Snapshot) -> Bool {
        hasAdvisorPage(s) || hasSilentPage(s)
    }

    /// The advisor's tip currently shown on screen, or nil whenever another overlay or page hides it.
    /// Single source of truth for the tip line (`GameView`), UI control rings (`ringed`, `advisedRow`),
    /// and the map's tile ring (`syncMapAdvisor` -> `legatum_map_set_advisor_hidden`).
    var advice: AdvisorCard? {
        if guideOpen || fighting || !summary.isEmpty || strip != nil || mapTool != nil { return nil }
        if sidePage != nil || onlinePageOpen { return nil }
        guard let snapshot else { return nil }
        if snapshot.moment != nil { return nil }
        if snapshot.airAim != nil || snapshot.campaignOffer != nil { return nil }
        if snapshot.look?.open == true { return nil }
        if let selected = snapshot.selected, selected.isUnit, selected.promotion?.open == true { return nil }
        if Self.hasSilentPage(snapshot) { return nil }
        return snapshot.advisor
    }

    /// The control the advisor rings now, if any: shown and hidden together with `advice`.
    var ringed: String? { advice?.ringed }

    /// Got it: a lesson is learned.
    func advisorSeen(_ id: String) {
        Feel.select()
        send(["m": "advisor_seen", "id": id])
    }

    /// The tip's ×: a lesson is learned (Got it), a decision is left for this turn (Not now).
    func dismissAdvice(_ card: AdvisorCard) {
        if card.acknowledge { advisorSeen(card.id) } else { advisorSkip(card.id) }
    }

    /// The tip sits under the top bar, not above the foot: its target is in the lower third of the screen, or a tray
    /// (a unit, a forecast) fills the foot and a tip above it would stack two surfaces over the map.
    func adviceUp(_ card: AdvisorCard) -> Bool {
        if let snapshot, snapshot.preview != nil || snapshot.selected?.isUnit == true {
            return true
        }
        if let name = card.ringed { return AdvisorCard.lowControls.contains(name) }
        return card.step?.target?.kind == "tile" && advisorTileLow
    }

    /// Not now: leave this suggestion for this turn.
    func advisorSkip(_ id: String) {
        Feel.select()
        send(["m": "advisor_skip", "id": id])
    }

    func openGuide() {
        Feel.select()
        guideOpen = true
    }

    func closeGuide() { guideOpen = false }

    /// Keep what the advisor remembers, and while its plan is still being worked out ask again shortly.
    func adviseAfter(_ next: Snapshot) {
        if settingsOpen == 0, let memory = next.advisorMemory { AdvisorStore.save(memory) }
        guard next.advisorPending == true, !advisorPolling else { return }
        advisorPolling = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
            guard let self else { return }
            self.advisorPolling = false
            guard self.screen == .game, !self.busy else { return }
            self.pollAdvice()
        }
    }
}

/// The advisor's tip (spec §6): your seal, the step in one line of 38 points (two when a small phone would cut it), and
/// × (44 points). VoiceOver reads why as the hint.
struct AdvisorTipLine: View {
    let card: AdvisorCard
    @ObservedObject var game: NativeGame

    var body: some View {
        HStack(spacing: 0) {
            HStack(spacing: 8) {
                AdvisorSealMark(image: game.advisorSeal)
                Text(card.line)
                    .font(Atlas.strong(15))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(2)
                    .minimumScaleFactor(0.8)
                    .padding(.vertical, 6)
                Spacer(minLength: 0)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Advisor: \(card.line)")
            .accessibilityHint(card.reason)
            Button {
                game.dismissAdvice(card)
            } label: {
                Image(systemName: "xmark")
                    .font(Atlas.strong(13))
                    .foregroundColor(Atlas.muted)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            // 44 points to tap on a 38-point line: the target reaches 3 points past the plaque, top and bottom.
            .padding(.vertical, -3)
            .accessibilityLabel(card.acknowledge ? "Got it" : "Not now")
        }
        .frame(minHeight: 38)
        .padding(.leading, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque(corner: 12)
    }
}

/// Your people's seal at the head of the tip, tinted gilt; a gilt dot until it is drawn.
struct AdvisorSealMark: View {
    let image: UIImage?

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image)
                    .resizable()
                    .renderingMode(.template)
                    .scaledToFit()
                    .foregroundColor(Atlas.gilt)
            } else {
                Circle().fill(Atlas.gilt).padding(6)
            }
        }
        .frame(width: 22, height: 22)
        .accessibilityHidden(true)
    }
}

/// Where a page shows the advisor's tip: in its dock, above its call to action (`PageFrame`).
private struct AdvisorPageTipKey: EnvironmentKey {
    static let defaultValue: AnyView? = nil
}

extension EnvironmentValues {
    var advisorPageTip: AnyView? {
        get { self[AdvisorPageTipKey.self] }
        set { self[AdvisorPageTipKey.self] = newValue }
    }
}

/// The gilt ring on the control the advisor points at: it swells and settles (still under Reduce Motion).
struct AdvisorRingMark: ViewModifier {
    let on: Bool
    let corner: CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var swell = false

    func body(content: Content) -> some View {
        content.overlay(
            Group {
                if on {
                    RoundedRectangle(cornerRadius: corner)
                        .stroke(Atlas.gilt, lineWidth: 3)
                        .padding(-4)
                        .shadow(color: Atlas.gilt.opacity(0.55), radius: swell ? 9 : 3)
                        .scaleEffect(swell && !reduceMotion ? 1.05 : 1)
                        .onAppear {
                            guard !reduceMotion else { return }
                            withAnimation(.easeInOut(duration: 0.8).repeatForever(autoreverses: true)) { swell = true }
                        }
                        .onDisappear { swell = false }
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }
        )
    }
}

extension View {
    /// Ring this control while the advisor points at it.
    func advisorRing(_ on: Bool, corner: CGFloat = 22) -> some View {
        modifier(AdvisorRingMark(on: on, corner: corner))
    }
}
