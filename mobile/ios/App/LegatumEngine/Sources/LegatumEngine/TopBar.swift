import SwiftUI

// The top bar (#2730), as the web phone's (app/src/mobile/shell/Hud.tsx): Gold, the victory race and research as
// plaques floating over the map, with the menu, and under them a chip for a city under attack. The figures and words are
// the session's (crates/native/src/this_turn.rs), so a headless test reads them.

/// The top bar's part of the snapshot, and what the turn button is about (`TopSnapshot`).
struct TopSnapshot: Decodable {
    /// A score game's last turn.
    let turnLimit: Int?
    let treasury: TreasuryInfo
    let race: RaceMark
    let research: ResearchMark
    let next: NextCard?
    let goldPage: GoldPage?
}

struct TreasuryInfo: Decodable {
    /// "gold", or "science" for the Inca, who keep no Gold.
    let unit: String
    let figure: String
    let income: String?
    let incomeBad: Bool
    let warn: Bool
    let reserve: ReserveMark?
    let spoken: String
}

/// Switzerland's Reserve on the plaque: how full, as a hairline.
struct ReserveMark: Decodable {
    let percent: Int
    let held: Bool
}

struct RaceMark: Decodable {
    let you: String
    let of: String
    let rival: RivalMark?
    /// Someone holds the target: the countdown, in the figures' place.
    let hold: HoldMark?
    let card: Bool
    let spoken: String
}

/// "wins" over "in 4 turns".
struct HoldMark: Decodable {
    let who: String
    let when: String
}

struct RivalMark: Decodable {
    /// Its people's glyph; nil for an empire not met yet.
    let seal: String?
    let vp: Int
}

struct ResearchMark: Decodable {
    let picture: PictureInfo?
    let percent: Int
    let badge: String?
    /// "turns", "paused", "choose", "goal" or "free".
    let state: String
    let spoken: String
}

/// What the turn button is about (`NextCard`).
struct NextCard: Decodable {
    let kicker: String
    let what: String
    let picture: PictureInfo
}

// MARK: Shapes

/// The floating plaque (`plaque`), round at its ends: vellum, or a colour of its own.
struct FloatingCapsule: ViewModifier {
    var fill: Color = Atlas.vellum
    var edge: Color = Atlas.ink
    /// An edge that says something.
    var thick = false

    func body(content: Content) -> some View {
        content
            .background(Capsule().fill(fill))
            .plaque(corner: 27, edge: edge)
            .overlay {
                if thick { Capsule().strokeBorder(edge, lineWidth: 2) }
            }
    }
}

/// A round control over the map, with the engraved double ring: 40 points drawn, 44 to tap.
struct Medallion: ViewModifier {
    var size: CGFloat = 40

    func body(content: Content) -> some View {
        content
            .frame(width: size, height: size)
            .modifier(FloatingCapsule())
            .overlay(Circle().inset(by: 2.5).stroke(Atlas.rule, lineWidth: 1))
            .contentShape(Circle().inset(by: min(0, (size - 44) / 2)))
    }
}

/// A plaque or medallion answers a press within a frame.
struct FloatingStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .opacity(configuration.isPressed ? 0.8 : 1)
            .scaleEffect(configuration.isPressed && !UIAccessibility.isReduceMotionEnabled ? 0.96 : 1)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
    }
}

/// The small count on a medallion's edge.
struct MedallionBadge: View {
    let text: String
    var fill: Color = Atlas.ink

    var body: some View {
        Text(text)
            .font(Atlas.number(12))
            .foregroundColor(Atlas.vellum)
            .padding(.horizontal, 5)
            .frame(minWidth: 18, minHeight: 18)
            .background(Capsule().fill(fill))
            .fixedSize()
    }
}

// MARK: The bar

struct TopBar: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private func seconds(_ value: Double) -> String {
        String(format: "%.2f s", value)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            GeometryReader { geo in
                // Up to a 393 point screen the plaques tighten. At 320 points they have 208 beside the two medallions:
                // "8,888" Gold and 18 of 20 VP against 17 fill them.
                row(narrow: geo.size.width < 380)
            }
            .frame(height: 44)
            TopChips(alarms: snapshot.world?.alarms ?? [], feedback: game.feedback, game: game)
        }
    }

    private func row(narrow: Bool) -> some View {
        HStack(alignment: .center, spacing: narrow ? 4 : 6) {
            if let top = snapshot.top {
                TreasuryPlaque(treasury: top.treasury, narrow: narrow, game: game)
                RacePlaque(race: top.race, narrow: narrow, game: game)
            }
            Spacer(minLength: 0)
            if let top = snapshot.top {
                ResearchMedallion(research: top.research, game: game)
            }
            Menu {
                Section {
                    ListMenuItems(game: game)
                }
                if snapshot.lastTurn != nil {
                    Section {
                        Button("Turn report") { game.openReport() }
                    }
                }
                if snapshot.online == nil {
                    Section {
                        // How far back the game can go is said on the page; with nothing kept the entry waits.
                        Button("Load an earlier turn") { game.openEarlierTurns() }
                            .disabled(game.earliestKeptTurn == 0)
                        Button("Save to file") { game.saveToFile() }
                    }
                } else if snapshot.online?.host == true {
                    // The host keeps an online game: its file is hosted again later (Multiplayer's Host a saved game).
                    Section {
                        Button("Save to file") { game.saveHostedGameToFile() }
                    }
                }
                if let goal = snapshot.economy?.goalMenu {
                    // The faction goal's standing switch (NativeEconomy.swift).
                    Section("Faction goal") {
                        Button(goal) { game.openGoal() }
                    }
                }
                Section {
                    Button("How to Play") { game.openGuide() }
                    Button("Settings") { game.openSettings() }
                    FeedbackMenuItems(feedback: game.feedback)
                }
                Section {
                    if let online = snapshot.online {
                        OnlineMenuItems(status: online, game: game)
                    } else {
                        Button("Back to title") { game.backToTitle() }
                        Button("Classic screens") { game.useClassicScreens() }
                    }
                }
                if let last = game.turnTimes.last, let slowest = game.turnTimes.max(by: { $0.seconds < $1.seconds }) {
                    // The test screens' turn timer (plans/native-client.md, PR 7).
                    Section("Turn times") {
                        Text("Latest turn: \(seconds(last.seconds)) (\(seconds(last.engineSeconds)) of it working out the turn)")
                        Text("Slowest turn: \(seconds(slowest.seconds)) (turn \(slowest.turn))")
                    }
                }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundColor(Atlas.ink)
                    .modifier(Medallion())
            }
            .advisorRing(game.ringed == "menu")
            .accessibilityLabel("Menu")
        }
        .frame(height: 44)
    }
}

/// The treasury: its coin, what is left to spend and the change a turn. A tap says where it comes from.
private struct TreasuryPlaque: View {
    let treasury: TreasuryInfo
    let narrow: Bool
    @ObservedObject var game: NativeGame

    private var figure: some View {
        Text(treasury.figure)
            .font(Atlas.number(narrow ? 14 : 15))
            .foregroundColor(treasury.warn ? Atlas.bad : Atlas.ink)
    }

    @ViewBuilder private var income: some View {
        if let income = treasury.income {
            Text(income)
                .font(Atlas.number(12))
                .foregroundColor(treasury.incomeBad ? Atlas.bad : Atlas.good)
        }
    }

    private var edge: Color {
        if treasury.warn { return Atlas.bad }
        return treasury.reserve?.held == true ? Atlas.good : Atlas.ink
    }

    var body: some View {
        Button { game.openGold() } label: {
            HStack(spacing: narrow ? 4 : 6) {
                GameIcon(name: "yield-\(treasury.unit)", size: 18)
                    .foregroundColor(Atlas.yield(treasury.unit))
                if narrow {
                    // The change stands under the figure, so both show in full on the narrowest phone.
                    VStack(alignment: .leading, spacing: -2) {
                        figure
                        income
                    }
                } else {
                    figure
                    income
                }
            }
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, narrow ? 8 : 10)
            .frame(height: 40)
            .modifier(FloatingCapsule(edge: edge, thick: edge != Atlas.ink))
            .overlay(alignment: .bottom) {
                if let reserve = treasury.reserve {
                    GeometryReader { geo in
                        ZStack(alignment: .leading) {
                            Capsule().fill(Atlas.rule)
                            Capsule().fill(reserve.held ? Atlas.good : Atlas.gold)
                                .frame(width: geo.size.width * CGFloat(reserve.percent) / 100)
                        }
                    }
                    .frame(height: 2)
                    .padding(.horizontal, 16)
                    .padding(.bottom, 2)
                }
            }
            .frame(height: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(FloatingStyle())
        .accessibilityLabel(treasury.spoken)
        .accessibilityHint(treasury.unit == "gold" ? "Shows your Gold and upkeep" : "Shows your Science")
    }
}

/// The victory race: the VP seal and yours of your target, then the rival to watch by its seal. While someone holds
/// the target it is filled and counts down.
private struct RacePlaque: View {
    let race: RaceMark
    let narrow: Bool
    @ObservedObject var game: NativeGame

    private var figure: Font { Atlas.number(narrow ? 14 : 15) }

    private func seal(_ rival: RivalMark) -> some View {
        ZStack {
            Circle().fill(Atlas.paper)
            if let name = rival.seal {
                GameIcon(name: name, size: 15)
            } else {
                Text("?").font(Atlas.number(13))
            }
        }
        .foregroundColor(Atlas.ink)
        .frame(width: 22, height: 22)
    }

    var body: some View {
        Button { game.openRivals() } label: {
            HStack(spacing: narrow ? 4 : 6) {
                if let hold = race.hold {
                    if let rival = race.rival {
                        seal(rival)
                    } else {
                        GameIcon(name: "vp", size: 16)
                    }
                    VStack(alignment: .leading, spacing: -1) {
                        Text(hold.who)
                        Text(hold.when)
                    }
                    .font(Atlas.number(narrow ? 12 : 13))
                    .fixedSize()
                } else {
                    GameIcon(name: "vp", size: 16).foregroundColor(Atlas.vp)
                    (Text(race.you).font(figure) + Text(race.of).font(Atlas.body(narrow ? 13 : 14)).foregroundColor(Atlas.muted))
                        .fixedSize()
                    if let rival = race.rival {
                        Rectangle().fill(Atlas.rule).frame(width: 1, height: 18)
                        seal(rival)
                        Text("\(rival.vp)").font(figure).fixedSize()
                    }
                }
            }
            .lineLimit(1)
            .foregroundColor(race.hold == nil ? Atlas.ink : Atlas.vellum)
            .padding(.leading, race.hold == nil ? 8 : 6)
            .padding(.trailing, narrow ? 8 : 10)
            .frame(height: 40)
            .modifier(FloatingCapsule(fill: race.hold == nil ? Atlas.vellum : Atlas.accent,
                                      edge: race.hold == nil ? Atlas.ink : Atlas.accent))
            .overlay(alignment: .topTrailing) {
                if race.card {
                    // An Age card can be paid now: the race page has it.
                    Circle().fill(Atlas.accent).frame(width: 10, height: 10)
                        .overlay(Circle().stroke(Atlas.paper, lineWidth: 1.5))
                }
            }
            .frame(height: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(FloatingStyle())
        .accessibilityLabel(race.spoken)
        .accessibilityHint("Open the race and diplomacy")
    }
}

/// Research: the technology's painting in a ring that fills with its Science, and the turns left.
private struct ResearchMedallion: View {
    let research: ResearchMark
    @ObservedObject var game: NativeGame

    private var badgeFill: Color {
        switch research.state {
        case "free": return Atlas.gold
        case "choose": return Atlas.accent
        default: return Atlas.ink
        }
    }

    var body: some View {
        Button {
            if research.state == "free" { game.openFreeTechs() } else { game.openResearch() }
        } label: {
            ZStack {
                if let picture = research.picture {
                    GamePicture(picture, size: 28, frame: .plain)
                } else {
                    GameIcon(name: "milestone-six-techs", size: 20).foregroundColor(Atlas.ink)
                }
            }
            .modifier(Medallion())
            .overlay {
                if research.picture != nil {
                    ZStack {
                        Circle().inset(by: 1.5).stroke(Atlas.rule.opacity(0.6), lineWidth: 3)
                        Circle().inset(by: 1.5)
                            .trim(from: 0, to: CGFloat(research.percent) / 100)
                            .stroke(research.state == "paused" ? Atlas.muted : Atlas.science, lineWidth: 3)
                            .rotationEffect(.degrees(-90))
                    }
                }
            }
            .overlay(alignment: research.state == "choose" ? .topTrailing : .bottomTrailing) {
                if let badge = research.badge {
                    MedallionBadge(text: badge, fill: badgeFill)
                        .offset(x: 4, y: research.state == "choose" ? -4 : 4)
                } else if research.state == "paused" {
                    MedallionBadge(text: "–", fill: Atlas.muted).offset(x: 4, y: 4)
                }
            }
        }
        .buttonStyle(FloatingStyle())
        .advisorRing(game.ringed == "research")
        .accessibilityLabel(research.spoken)
        .accessibilityHint("Choose research")
    }
}

/// Under the bar: the city under attack, or with an army closing on it (a tap moves the map there), and the sign that
/// the game is listening for feedback.
private struct TopChips: View {
    let alarms: [WorldAlarm]
    @ObservedObject var feedback: LiveFeedback
    let game: NativeGame
    /// How many times the chip was tapped: each tap goes to the next city.
    @State private var taps = 0

    /// The cities under attack first.
    private var cities: [WorldAlarm] { alarms.filter(\.attack) + alarms.filter { !$0.attack } }

    var body: some View {
        if !alarms.isEmpty || feedback.on {
            HStack(spacing: 8) {
                if !cities.isEmpty {
                    // It names the city a tap goes to.
                    let city = cities[taps % cities.count]
                    AlarmChip(alarm: city, more: alarms.count - 1) {
                        Feel.select()
                        taps += 1
                        game.focus(city.pos)
                    }
                    .onChange(of: cities) { _ in taps = 0 }
                }
                Spacer(minLength: 0)
                if feedback.on {
                    FeedbackIndicator(feedback: feedback)
                        .modifier(Medallion())
                }
            }
        }
    }
}

private struct AlarmChip: View {
    let alarm: WorldAlarm
    /// How many other cities have one.
    let more: Int
    let go: () -> Void

    private var ink: Color {
        // An army closing is amber (the web's `--y-production`).
        alarm.attack ? Atlas.accent : Color(red: 0x96 / 255, green: 0x50 / 255, blue: 0x20 / 255)
    }

    private var words: String { alarm.attack ? "\(alarm.name) under attack" : "Army closing on \(alarm.name)" }

    var body: some View {
        Button(action: go) {
            HStack(spacing: 6) {
                GameIcon(name: "ui-alert", size: 15)
                Text(words)
                    .truncationMode(.tail)
                if more > 0 {
                    // A long city name gives way; the count never does.
                    Text("· +\(more)").fixedSize()
                }
            }
            .font(Atlas.number(13))
            .lineLimit(1)
            .foregroundColor(Atlas.vellum)
            .padding(.leading, 8)
            .padding(.trailing, 12)
            .frame(height: 32)
            .modifier(FloatingCapsule(fill: ink, edge: ink))
            .frame(height: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(FloatingStyle())
        .accessibilityLabel(more > 0 ? "\(words), and \(more) more" : words)
        .accessibilityHint("Moves the map there")
    }
}
