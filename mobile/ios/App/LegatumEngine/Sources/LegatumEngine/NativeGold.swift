import SwiftUI

// Where the Gold comes from and goes (the web phone's treasury tip, app/src/mobile/shell/Hud.tsx): opened by the
// treasury on the top bar. The sums and words are the session's (crates/native/src/this_turn.rs).

/// The open page (`GoldPage`).
struct GoldPage: Decodable {
    let title: String
    let kicker: String
    let warning: String?
    let reserve: ReserveInfo?
    let sums: [GoldSum]
    let notes: [String]
}

struct ReserveInfo: Decodable {
    let vp: Int
    let rule: String
    let status: String
    let value: Int
    let target: Int
}

struct GoldSum: Decodable {
    let title: String
    let rows: [GoldSumRow]
    let total: GoldSumRow
}

struct GoldSumRow: Decodable {
    let label: String
    let value: String
    let bad: Bool
}

extension NativeGame {
    func openGold() { send(["m": "open_gold"]) }
}

/// A sum's rows over its total; the Research page shows its Science in one too.
struct GoldSumTable: View {
    let sum: GoldSum

    private func line(_ row: GoldSumRow, total: Bool = false) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(row.label)
                .font(total ? Atlas.number(15) : Atlas.body(15))
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            Text(row.value)
                .font(Atlas.number(15))
                .foregroundColor(row.bad ? Atlas.bad : Atlas.ink)
                .fixedSize()
        }
        .foregroundColor(Atlas.ink)
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(sum.rows.enumerated()), id: \.offset) { _, row in
                line(row)
                RowSeparator()
            }
            line(sum.total, total: true)
        }
        .rowGroup()
    }
}

struct GoldPageView: View {
    let page: GoldPage
    @ObservedObject var game: NativeGame

    private func note(_ text: String) -> some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.muted)
            .fixedSize(horizontal: false, vertical: true)
    }

    var body: some View {
        PageFrame(title: page.title, kicker: page.kicker, dismiss: .close, onBack: { game.closePage() }) {
            if let warning = page.warning {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    GameIcon(name: "ui-alert", size: 16)
                    Text(warning)
                        .font(Atlas.number(15))
                        .fixedSize(horizontal: false, vertical: true)
                }
                .foregroundColor(Atlas.bad)
                .accessibilityElement(children: .combine)
            }
            if let reserve = page.reserve {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        SectionHeading(title: "The Reserve")
                        Text("+\(reserve.vp) VP")
                            .font(Atlas.number(14))
                            .foregroundColor(Atlas.vp)
                    }
                    note(reserve.rule)
                    Meter(value: reserve.value, max: reserve.target,
                          colour: reserve.value >= reserve.target ? Atlas.good : Atlas.gold)
                    Text(reserve.status)
                        .font(Atlas.number(14))
                        .foregroundColor(reserve.value >= reserve.target ? Atlas.good : Atlas.ink)
                }
            }
            ForEach(Array(page.sums.enumerated()), id: \.offset) { _, sum in
                VStack(alignment: .leading, spacing: 8) {
                    SectionHeading(title: sum.title)
                    GoldSumTable(sum: sum)
                }
            }
            ForEach(page.notes, id: \.self) { note($0) }
        } dock: {
            Button {
                Feel.select()
                game.closePage()
            } label: {
                Text("Back to the map").frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
        }
    }
}
