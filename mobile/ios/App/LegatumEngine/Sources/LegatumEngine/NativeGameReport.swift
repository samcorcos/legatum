import SwiftUI

// The game report (the web phone's Game report, app/src/mobile/moments/GameReportPage.tsx): a page behind the end
// plate's Game report, in three parts: Summary, Over time and Battles. Every number and word is worked out in Rust
// (crates/client/src/postgame.rs); this file only draws them.

struct GameReportInfo: Decodable {
    /// The winning team's total, when it is more than one empire.
    let teamTotal: GameReportTeamTotal?
    let standings: [GameReportStanding]
    let story: [GameReportEntry]
    let measures: [GameReportMeasure]
    let tallies: [GameReportTally]
    let battles: [GameReportEntry]
}

struct GameReportTeamTotal: Decodable {
    /// "Your team".
    let name: String
    /// "20 VP" or "Score 1,240".
    let value: String
}

struct GameReportStanding: Decodable {
    let faction: String
    let name: String
    /// "Won the game" or "Fell on turn 140".
    let fate: String?
    /// "10 VP" or "Score 1,240".
    let value: String
    /// `value` is a score, not VP.
    let score: Bool
    let mine: Bool
    let alive: Bool
}

struct GameReportEntry: Decodable {
    let turn: Int
    /// By the web's name.
    let icon: String
    let text: String
    /// "mine", "against" or "neutral".
    let tone: String
    /// "good" (▲), "bad" (▼) or "".
    let mark: String
}

struct GameReportTally: Decodable {
    let faction: String
    let name: String
    /// "3 wars · 2 cities taken · 1 lost".
    let text: String
    let mine: Bool
}

/// One measure's chart, with its lines in the list's order (most at the end first).
struct GameReportMeasure: Decodable {
    let label: String
    /// By the web's name.
    let icon: String
    let note: String
    let firstTurn: Int
    let lastTurn: Int
    let target: Int?
    let low: Int
    let high: Int
    let lowLabel: String
    let highLabel: String
    /// The chart in words, for VoiceOver.
    let spoken: String
    let lines: [GameReportLine]

    /// The number at the top or the foot is so near the 0 line that the two would overlap: 0 is the one shown.
    func crowded(_ value: Int) -> Bool {
        low < 0 && Double(abs(value)) < 0.13 * Double(high - low)
    }
}

struct GameReportLine: Decodable {
    let name: String
    let mine: Bool
    /// 0 is your own unbroken line; every other empire has a dash pattern of its own.
    let style: Int
    /// "#rrggbb".
    let ink: String
    let values: [Int]
    let last: String

    var colour: Color {
        let hex = UInt32(ink.dropFirst(), radix: 16) ?? 0
        return Color(red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
                     blue: Double(hex & 0xFF) / 255)
    }

    /// The borders' dash patterns (`theme.ts::PLAYER_BORDER_DASH`), so lines differ by more than colour.
    var stroke: StrokeStyle {
        let dashes: [[CGFloat]] = [[], [6, 3], [2, 3], [8, 3, 2, 3], [10, 4], [4, 3, 4, 7], [8, 3, 2, 3, 2, 3], [2, 3, 2, 7]]
        return StrokeStyle(lineWidth: mine ? 3 : 2, lineJoin: .round, dash: dashes[style % dashes.count])
    }
}

enum GameReportPart: String, CaseIterable {
    case summary = "Summary"
    case time = "Over time"
    case battles = "Battles"

    /// The part the page opens on (the screenshot tour sets it).
    static var opening = GameReportPart.summary
    /// The empire whose line is picked out at first, by its `style` (the screenshot tour's too).
    static var picked: Int?
}

struct GameReportPage: View {
    let report: GameReportInfo
    let game: NativeGame
    @State private var part = GameReportPart.opening

    var body: some View {
        // Back leads to the result the report was opened from.
        PageFrame(title: "Game report", pinned: AnyView(segments), part: part.rawValue,
                  onBack: { game.send(["m": "show_end"]) }) {
            switch part {
            case .summary: summary
            case .time: GameReportOverTime(measures: report.measures)
            case .battles: battles
            }
        } dock: {
            HStack(spacing: 8) {
                Button("View the map") {
                    Feel.select()
                    game.closePage()
                }
                .buttonStyle(AtlasButtonStyle())
                .fixedSize()
                Spacer(minLength: 0)
                Button { game.backToTitle() } label: {
                    Text(game.isOnline ? "Leave game" : "Back to title").frame(minWidth: 100)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
            }
        }
    }

    private var segments: some View {
        HStack(spacing: 6) {
            ForEach(GameReportPart.allCases, id: \.self) { segment($0) }
        }
    }

    /// The chosen part is an ink outline: the one filled control is the dock's.
    private func segment(_ this: GameReportPart) -> some View {
        let on = this == part
        return Button {
            if !on { Feel.select() }
            part = this
        } label: {
            Text(this.rawValue)
                .font(Atlas.strong(15))
                .lineLimit(1)
                .minimumScaleFactor(0.85)
                .foregroundColor(on ? Atlas.ink : Atlas.muted)
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 12).fill(Atlas.vellum))
                .overlay(RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(on ? Atlas.ink : Atlas.rule, lineWidth: on ? 1.5 : 1))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    @ViewBuilder private var summary: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Final standings")
            if let total = report.teamTotal {
                // Only the figure is gold, as in the rows below.
                (Text(total.name + ": ").foregroundColor(Atlas.ink)
                    + Text(total.value).foregroundColor(report.standings.contains { $0.score } ? Atlas.ink : Atlas.vp))
                    .font(Atlas.strong(16))
                    .fixedSize(horizontal: false, vertical: true)
            }
            VStack(spacing: 0) {
                ForEach(Array(report.standings.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    HStack(spacing: 8) {
                        PeoplePortrait(faction: row.faction, size: 36)
                            .opacity(row.alive ? 1 : 0.6)
                        named(row.name, under: row.fate, mine: row.mine, muted: !row.alive)
                        Spacer(minLength: 4)
                        // VP is gold with its seal, as on the end plate; a score is ink, and has none.
                        HStack(spacing: 4) {
                            if !row.score { GameIcon(name: "vp", size: 16) }
                            Text(row.value).font(Atlas.number(15))
                        }
                        .foregroundColor(row.score ? Atlas.ink : Atlas.vp)
                        .fixedSize()
                    }
                    .modifier(GameReportRow())
                }
            }
            .rowGroup()
        }
        if !report.story.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Your story")
                entries(report.story)
            }
        }
    }

    @ViewBuilder private var battles: some View {
        if report.battles.isEmpty {
            Text("No wars were fought this game.")
                .font(Atlas.body(15))
                .foregroundColor(Atlas.muted)
        } else {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Wars and cities")
                VStack(spacing: 0) {
                    ForEach(Array(report.tallies.enumerated()), id: \.offset) { index, row in
                        if index > 0 { RowSeparator() }
                        HStack(spacing: 8) {
                            PeoplePortrait(faction: row.faction, size: 28)
                            named(row.name, under: row.text, mine: row.mine, muted: false)
                        }
                        .modifier(GameReportRow())
                    }
                }
                .rowGroup()
            }
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Turn by turn")
                entries(report.battles)
            }
        }
    }

    private func named(_ name: String, under: String?, mine: Bool, muted: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name)
                .font(mine ? Atlas.strong(16) : Atlas.body(16))
                .foregroundColor(muted ? Atlas.muted : Atlas.ink)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            if let under {
                Text(under)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    /// Dated lines, each with its emblem, marked as the turn report marks its own: ▲ a gain, ▼ a loss. Yours are in semibold.
    private func entries(_ rows: [GameReportEntry]) -> some View {
        LazyVStack(spacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { index, row in
                if index > 0 { RowSeparator() }
                HStack(alignment: .center, spacing: 10) {
                    NewsEmblem(icon: row.icon, tone: row.mark)
                    Text(row.text)
                        .font(row.tone == "neutral" ? Atlas.body(15) : Atlas.strong(15))
                        .foregroundColor(Atlas.ink)
                        .accessibilityLabel(ToneMark.said(row.mark, row.text))
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 8)
                    Text("Turn \(row.turn)")
                        .font(Atlas.body(13))
                        .foregroundColor(Atlas.muted)
                        .fixedSize()
                }
                .modifier(GameReportRow())
            }
        }
        .rowGroup()
    }
}

/// A row's padding and least height; VoiceOver reads it as one.
private struct GameReportRow: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(.vertical, 8)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
            .accessibilityElement(children: .combine)
    }
}

/// One measure at a time, full width: every empire's line, yours drawn heavier, and the final values under it. A tap
/// on an empire highlights its line.
private struct GameReportOverTime: View {
    let measures: [GameReportMeasure]
    @State private var chosen = 0
    /// The picked empire, by its line's `style` (one per empire).
    @State private var focus = GameReportPart.picked

    var body: some View {
        // Tight, so the first empires of the list, the chart's key, show on the first screen of a small phone.
        VStack(alignment: .leading, spacing: 12) {
            if measures.indices.contains(chosen) {
                let measure = measures[chosen]
                Menu {
                    Picker("Measure", selection: $chosen) {
                        // The system's menu draws no picture of ours: the chosen measure's icon is on the button.
                        ForEach(measures.indices, id: \.self) { Text(measures[$0].label).tag($0) }
                    }
                } label: {
                    HStack(spacing: 6) {
                        GameIcon(name: measure.icon, size: 18)
                        Text(measure.label).font(Atlas.title(19))
                        Image(systemName: "chevron.down").font(.system(size: 12, weight: .semibold))
                    }
                    .foregroundColor(Atlas.ink)
                    .padding(.horizontal, 16)
                    .frame(minHeight: 44)
                    .background(Capsule().fill(Atlas.vellum))
                    .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
                    .contentShape(Rectangle())
                }
                .accessibilityLabel("Measure: \(measure.label)")
                .onChange(of: chosen) { _ in Feel.select() }
                VStack(spacing: 6) {
                    HStack(spacing: 6) {
                        // Each number is centred on its line: half its 16 pt inside the chart's inset.
                        VStack(alignment: .trailing, spacing: 0) {
                            Text(measure.highLabel).frame(height: 16).opacity(measure.crowded(measure.high) ? 0 : 1)
                            Spacer(minLength: 0)
                            Text(measure.lowLabel).frame(height: 16).opacity(measure.crowded(measure.low) ? 0 : 1)
                        }
                        .padding(.top, GameReportChart.top(measure) - 8)
                        .overlay(GeometryReader { geo in
                            // A treasury below 0: 0 is named on its own line too.
                            if measure.low < 0 {
                                Text("0")
                                    .frame(width: geo.size.width, height: 16, alignment: .trailing)
                                    .offset(y: GameReportChart.y(0, of: measure, in: geo.size.height) - 8)
                            }
                        })
                        GameReportChart(measure: measure, focus: focus)
                    }
                    // 160 pt high across a 320 pt phone, 199 across a 390 pt one.
                    .aspectRatio(1.8, contentMode: .fit)
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("Turn \(measure.firstTurn)").fixedSize()
                        Text(measure.note)
                            .multilineTextAlignment(.center)
                            .frame(maxWidth: .infinity)
                            .fixedSize(horizontal: false, vertical: true)
                        Text("Turn \(measure.lastTurn)").fixedSize()
                    }
                }
                .font(Atlas.body(12))
                .foregroundColor(Atlas.muted)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(measure.spoken)
                .accessibilityAddTraits(.isImage)
                // Each row's hint says it to VoiceOver.
                Text("Tap an empire to highlight its line.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .accessibilityHidden(true)
                VStack(spacing: 0) {
                    ForEach(Array(measure.lines.enumerated()), id: \.offset) { index, line in
                        if index > 0 { RowSeparator() }
                        row(line, vp: measure.label == "VP")
                    }
                }
                .rowGroup()
                .accessibilityElement(children: .contain)
                .accessibilityLabel("At the end")
            }
        }
    }

    private func row(_ line: GameReportLine, vp: Bool) -> some View {
        let on = focus == line.style
        return Button {
            Feel.select()
            focus = on ? nil : line.style
        } label: {
            HStack(spacing: 10) {
                Path { path in
                    path.move(to: CGPoint(x: 0, y: 6))
                    path.addLine(to: CGPoint(x: 36, y: 6))
                }
                .stroke(line.colour, style: line.stroke)
                .frame(width: 36, height: 12)
                .accessibilityHidden(true)
                Text(line.name)
                    .font(line.mine ? Atlas.strong(16) : Atlas.body(16))
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                if on {
                    Image(systemName: "checkmark")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundColor(Atlas.accent)
                        .accessibilityHidden(true)
                }
                Text(line.last)
                    .font(Atlas.number(15))
                    .foregroundColor(vp ? Atlas.vp : Atlas.ink)
            }
            .foregroundColor(Atlas.ink)
            .modifier(GameReportRow())
        }
        .buttonStyle(RowStyle())
        .accessibilityAddTraits(on ? .isSelected : [])
        .accessibilityHint("Highlights this line on the chart")
    }
}

/// The lines, the baseline, and the VP target, which is solid (the empires' lines are dashed) and named above its right
/// end; without one, a hairline at the highest value.
private struct GameReportChart: View {
    let measure: GameReportMeasure
    let focus: Int?

    /// Where the highest value is drawn: half its number below the top, or lower when the target's name goes above it.
    static func top(_ measure: GameReportMeasure) -> CGFloat { measure.target == nil ? 8 : 20 }

    /// How far down a chart this high a value is drawn: the lowest 8 pt from the foot, half its number.
    static func y(_ value: Int, of measure: GameReportMeasure, in height: CGFloat) -> CGFloat {
        let above = Self.top(measure)
        return above + (height - above - 8) * CGFloat(measure.high - value) / CGFloat(max(1, measure.high - measure.low))
    }

    var body: some View {
        GeometryReader { geo in
            let turns = CGFloat(max(1, measure.lastTurn - measure.firstTurn))
            let y = { (value: Int) -> CGFloat in Self.y(value, of: measure, in: geo.size.height) }
            let level = { (value: Int) -> Path in
                Path { path in
                    path.move(to: CGPoint(x: 0, y: y(value)))
                    path.addLine(to: CGPoint(x: geo.size.width, y: y(value)))
                }
            }
            level(0).stroke(Atlas.rule, lineWidth: 1)
            if let target = measure.target {
                level(target).stroke(Atlas.vp, lineWidth: 1)
                Text("Target \(target)")
                    .foregroundColor(Atlas.vp)
                    .frame(width: geo.size.width, height: 16, alignment: .trailing)
                    .offset(y: y(target) - 17)
            } else {
                level(measure.high).stroke(Atlas.rule, lineWidth: 1)
            }
            // Your team's over the others, your own last.
            let lines: [GameReportLine] = measure.lines.filter { !$0.mine } + measure.lines.filter { $0.mine && $0.style != 0 }
                + measure.lines.filter { $0.style == 0 }
            ForEach(lines, id: \.style) { line in
                Path { path in
                    path.addLines(line.values.enumerated().map { turn, value in
                        CGPoint(x: geo.size.width * CGFloat(turn) / turns, y: y(value))
                    })
                }
                .stroke(line.colour, style: line.stroke)
                .opacity(focus == nil || focus == line.style ? 1 : 0.2)
            }
        }
    }
}
