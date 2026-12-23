import SwiftUI

/// The production picker for a city, or the research picker: what can be chosen first, with its turns, then what
/// cannot yet, greyed with the reason. A tap chooses; a refusal is said under the title and the picker stays open.
struct PickerSheet: View {
    let picker: PickerSnapshot
    let snapshot: Snapshot
    let game: NativeGame

    private var title: String {
        if picker.isResearch { return "Choose research" }
        let name = snapshot.cities.first { $0.id == picker.city }?.name
        return name.map { "Choose what \($0) builds" } ?? "Choose production"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(title)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                Spacer()
                CloseButton { game.closePicker() }
            }
            if let line = snapshot.notice ?? game.problem {
                Text(line)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if picker.isResearch, let options = snapshot.economy?.conversion {
                // Every technology is known: the Science conversion takes the list's place (NativeEconomy.swift).
                EconomyConversionPanel(options: options, game: game)
                    .padding(.trailing, 10)
            } else {
                AdvisedRowReveal(game: game) {
                    ScrollView {
                        VStack(spacing: 0) {
                            PickerList(picker: picker, game: game)
                            if picker.isResearch, let economy = snapshot.economy {
                                // The research goal, the list's last row (NativeEconomy.swift).
                                if !picker.rows.isEmpty { RowSeparator() }
                                EconomyResearchGoalRow(goal: economy.researchGoal, art: economy.researchGoalArt, game: game)
                            }
                        }
                        .rowGroup()
                    }
                    // About four and a half rows: the cut row says the list scrolls, and the map stays in view.
                    .frame(maxHeight: 250)
                }
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}
