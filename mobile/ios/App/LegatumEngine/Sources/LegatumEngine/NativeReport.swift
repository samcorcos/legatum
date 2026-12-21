import SwiftUI

// The turn report (plans/native-client.md, Phase 2b): what the last turn did, in three sections, most important
// first. Opened from the game menu and from the end-of-turn summary; the session sends it as the snapshot's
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
    let text: String
    /// "good", "bad" or "neutral".
    let tone: String
    /// Where it happened: a tap shows it on the map.
    let at: HexPos?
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

    private func mark(_ tone: String) -> (String, Color) {
        switch tone {
        case "good": return ("arrow.up.circle.fill", Atlas.good)
        case "bad": return ("exclamationmark.circle.fill", Atlas.bad)
        default: return ("circle.fill", Atlas.rule)
        }
    }

    var body: some View {
        PageFrame(
            title: "Turn \(report.turn) report",
            kicker: nil,
            close: { game.closePage() },
            content: {
                if report.sections.isEmpty {
                    Text("Nothing happened to your empire last turn.")
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                }
                ForEach(Array(report.sections.enumerated()), id: \.offset) { _, section in
                    VStack(alignment: .leading, spacing: 0) {
                        PageHeading(text: section.title)
                            .padding(.bottom, 4)
                        ForEach(Array(section.rows.enumerated()), id: \.offset) { _, row in
                            line(row)
                            Divider().opacity(0.4)
                        }
                    }
                }
            },
            foot: {
                HStack {
                    Spacer(minLength: 0)
                    Button {
                        game.closePage()
                    } label: {
                        Text("Back to the map").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                }
            }
        )
    }

    private func line(_ row: ReportRow) -> some View {
        let mark = self.mark(row.tone)
        let label = HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: mark.0)
                .font(.system(size: 12))
                .foregroundColor(mark.1)
            Text(row.text)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if row.at != nil {
                Image(systemName: "map")
                    .font(.system(size: 13))
                    .foregroundColor(Atlas.muted)
            }
        }
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
        .contentShape(Rectangle())
        return Group {
            if let at = row.at {
                Button { game.showOnMap(at) } label: { label }
                    .buttonStyle(RowStyle())
                    .accessibilityHint("Shows it on the map")
            } else {
                label
            }
        }
    }
}
