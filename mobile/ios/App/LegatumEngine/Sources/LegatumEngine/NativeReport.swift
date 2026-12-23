import SwiftUI

// The turn report (plans/native-client.md, Phase 2b): what the last turn did, in up to four sections, most
// important first. Opened from the game menu and from the end-of-turn summary; the session sends it as the snapshot's
// `report` while it is open (crates/native/src/report.rs).

struct TurnReport: Decodable {
    /// The turn that was resolved.
    let turn: Int
    let sections: [ReportSection]
}

struct ReportSection: Decodable {
    let title: String
    let rows: [ReportRow]
}

struct ReportRow: Decodable {
    /// A long line's first sentence. A line that shows a health change or opens with a unit's own name stays whole.
    let text: String
    /// The rest of a long line: it opens under the row.
    let more: String?
    /// "good", "bad" or "neutral".
    let tone: String
    /// Its emblem, by the web's name.
    let icon: String
    /// Where it happened, for Show on map.
    let at: HexPos?
}

/// A line of the end-of-turn summary: a row's text and its tone.
struct SummaryLine: Decodable, Equatable {
    let text: String
    let tone: String
}

/// One icon by the web's name for a line of news: a plain icon or a reward emblem, and what the web's `Glyph` draws
/// itself: a treaty's four-point star, an era's numeral and a natural wonder's painting.
struct NewsGlyph: View {
    let name: String
    let size: CGFloat

    private struct Star: Shape {
        func path(in rect: CGRect) -> Path {
            let unit = rect.width / 10
            let points: [(CGFloat, CGFloat)] = [(0, -5), (0.95, -0.95), (5, 0), (0.95, 0.95), (0, 5), (-0.95, 0.95),
                                                (-5, 0), (-0.95, -0.95)]
            return Path { path in
                path.addLines(points.map { CGPoint(x: rect.midX + $0.0 * unit, y: rect.midY + $0.1 * unit) })
                path.closeSubpath()
            }
        }
    }

    /// "wonder:MountFuji" is `wonders/mount-fuji-b-128.png`, beside the map's `terrain/`.
    private var wonder: String? {
        guard name.hasPrefix("wonder:") else { return nil }
        let slug = name.dropFirst(7).reduce(into: "") { out, letter in
            if letter.isUppercase, !out.isEmpty { out += "-" }
            out += letter.lowercased()
        }
        return "../wonders/\(slug)-b-128.png"
    }

    var body: some View {
        Group {
            if name.hasPrefix("era-numeral:") {
                Text(name.dropFirst(12))
                    .font(Atlas.strong(max(12, (size * 0.7).rounded())))
                    .lineLimit(1)
                    .fixedSize()
            } else if let wonder {
                GamePicture(art: wonder, icon: "ruin", size: size, frame: .plain)
            } else if name.hasPrefix("treaty-") {
                Star().frame(width: size * 0.8, height: size * 0.8)
            } else {
                GameIcon(name: name, size: size)
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// What a line of news is about, in a ring: red for a loss and green for a gain, with ▼ or ▲ on its edge, so the colour
/// never says it alone.
struct NewsEmblem: View {
    let icon: String
    /// "good", "bad" or anything else.
    let tone: String

    private var ink: Color { tone == "good" ? Atlas.good : tone == "bad" ? Atlas.bad : Atlas.ink }

    var body: some View {
        NewsGlyph(name: icon, size: 18)
            .foregroundColor(ink)
            .frame(width: 30, height: 30)
            .background(Circle().fill(Atlas.paper))
            .overlay(Circle().strokeBorder(tone == "good" || tone == "bad" ? ink : Atlas.rule, lineWidth: 1))
            .overlay(alignment: .bottomTrailing) {
                if tone == "good" || tone == "bad" {
                    ToneMark(tone: tone)
                        .padding(1)
                        .background(Circle().fill(Atlas.vellum))
                        .offset(x: 4, y: 4)
                }
            }
            .accessibilityHidden(true)
    }
}

/// News is marked good with ▲ and bad with ▼ (and said so to VoiceOver); the rest has a small dot.
struct ToneMark: View {
    let tone: String

    var body: some View {
        Image(systemName: tone == "good" ? "arrowtriangle.up.fill" : tone == "bad" ? "arrowtriangle.down.fill" : "circle.fill")
            .font(.system(size: tone == "good" || tone == "bad" ? 12 : 7))
            .foregroundColor(tone == "good" ? Atlas.good : tone == "bad" ? Atlas.bad : Atlas.rule)
            .frame(width: 12)
            .accessibilityHidden(true)
    }

    /// A line for VoiceOver: its tone in words, and "200 to 120 health" for "200 → 120 health".
    static func said(_ tone: String, _ text: String) -> String {
        let mark = tone == "good" ? "Good: " : tone == "bad" ? "Bad: " : ""
        return mark + text.replacingOccurrences(of: " → ", with: " to ")
    }
}

extension NativeGame {
    func openReport() { send(["m": "open_report"]) }

    /// Put the report away and glide the map to where a line happened.
    func showOnMap(_ at: HexPos) {
        closePage()
        focus(at)
    }
}

struct ReportPage: View {
    let report: TurnReport
    let snapshot: Snapshot
    let game: NativeGame

    /// The rows whose rest is open, by section and row ("0.2").
    @State var opened: Set<String> = []

    var body: some View {
        PageFrame(title: "Turn \(report.turn) report", dismiss: .close, onBack: { game.closePage() }) {
            if report.sections.isEmpty {
                Text("Nothing happened to your empire last turn.")
                    .font(Atlas.body(15))
                    .foregroundColor(Atlas.muted)
            }
            ForEach(Array(report.sections.enumerated()), id: \.offset) { part, section in
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: section.title)
                    VStack(spacing: 0) {
                        ForEach(Array(section.rows.enumerated()), id: \.offset) { index, row in
                            if index > 0 { RowSeparator() }
                            line(row, id: "\(part).\(index)")
                        }
                    }
                    .rowGroup()
                }
            }
        } dock: {
            Button {
                game.closePage()
            } label: {
                Text("Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }

    /// A row with more to say opens it; any other shows its place on the map.
    @ViewBuilder
    private func line(_ row: ReportRow, id: String) -> some View {
        if let more = row.more {
            let open = opened.contains(id)
            VStack(alignment: .leading, spacing: 0) {
                Button {
                    Feel.select()
                    if open { opened.remove(id) } else { opened.insert(id) }
                } label: {
                    label(row, glyph: open ? "minus" : "plus")
                }
                .buttonStyle(RowStyle())
                .accessibilityHint(open ? "Hides the rest" : "Shows the rest")
                if open {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(more)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.bottom, 10)
                            .accessibilityLabel(ToneMark.said("neutral", more))
                        if let at = row.at {
                            Button { game.showOnMap(at) } label: {
                                Label("Show on map", systemImage: "map")
                                    .font(Atlas.body(15))
                                    .foregroundColor(Atlas.ink)
                                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                                    .contentShape(Rectangle())
                            }
                            .buttonStyle(RowStyle())
                        }
                    }
                    // Under the sentence: past the emblem and its gap.
                    .padding(.leading, 52)
                    .padding(.trailing, 12)
                }
            }
        } else if let at = row.at {
            Button { game.showOnMap(at) } label: { label(row, glyph: "map") }
                .buttonStyle(RowStyle())
                .accessibilityHint("Shows it on the map")
        } else {
            label(row, glyph: nil)
        }
    }

    private func label(_ row: ReportRow, glyph: String?) -> some View {
        HStack(alignment: .center, spacing: 10) {
            NewsEmblem(icon: row.icon, tone: row.tone)
            Text(row.text)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if let glyph {
                Image(systemName: glyph)
                    .font(.system(size: 13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.vertical, 8)
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ToneMark.said(row.tone, row.text))
    }
}
