import SwiftUI

/// The previewed move or attack: when it arrives, what may stop it, and for an attack how the fight goes. Its
/// button (or a second tap on the same tile) gives the order.
struct ForecastStrip: View {
    let preview: Preview
    let game: NativeGame

    private var when: String {
        let again = preview.attack ? "tap the target again" : "tap the tile again"
        if preview.ranged == true { return "Fires this turn · \(again)" }
        if preview.turns <= 1 {
            return "\(preview.attack ? "Attacks" : "Arrives") this turn · \(again)"
        }
        return "\(preview.attack ? "Reaches it in" : "Takes") \(preview.turns) turns · \(again)"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(preview.ranged == true ? "Ranged Attack" : preview.attack ? "Attack" : "Move here")
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.deselect() }
            }
            if let f = preview.forecast {
                ForecastRows(forecast: f)
            }
            Text(when)
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
            if let risk = preview.riskText {
                Text(risk)
                    .font(Atlas.body(13))
                    .foregroundColor(preview.riskCalm == true ? Atlas.muted : Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if preview.ranged == true {
                // The strip's call to action, bottom right, like every native dock's.
                HStack {
                    Spacer(minLength: 0)
                    Button {
                        game.confirm(preview)
                    } label: {
                        Text("Ranged Attack").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .advisorRing(game.ringed == "confirm")
                }
                .padding(.trailing, 10)
            } else {
                Button {
                    game.confirm(preview)
                } label: {
                    Text(preview.attack ? "Attack" : "Move").frame(maxWidth: .infinity)
                }
                .buttonStyle(AtlasButtonStyle(filled: true))
                .advisorRing(game.ringed == "confirm")
                .padding(.trailing, 10)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

/// How a fight goes, as the forecast strip and the Declare War page show it: the outcome, both sides' health before
/// and after, and the warnings.
struct ForecastRows: View {
    let forecast: Forecast

    private var headline: (text: String, colour: Color) {
        switch (forecast.winChance >= 100, forecast.lossChance >= 100) {
        case (true, true): return ("Both sides are destroyed", Atlas.ink)
        case (true, false): return ("You win the fight", Atlas.good)
        case (false, true): return ("Your unit is destroyed", Atlas.bad)
        case (false, false): return ("Both sides survive", Atlas.ink)
        }
    }

    /// One row: who, health before → after, and the loss in red.
    private func health(_ label: String, _ hp: Int, _ after: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(label)
                .font(Atlas.body(13))
                .foregroundColor(Atlas.muted)
            Spacer(minLength: 4)
            Text("\(hp) → \(after)")
                .font(Atlas.number(14))
                .foregroundColor(Atlas.ink)
            Text(after < hp ? "−\(hp - after)" : "No damage")
                .font(Atlas.number(13))
                .foregroundColor(after < hp ? Atlas.bad : Atlas.muted)
        }
    }

    var body: some View {
        let f = forecast
        VStack(alignment: .leading, spacing: 6) {
            Text(headline.text)
                .font(.system(size: 16, weight: .semibold))
                .foregroundColor(headline.colour)
            health(f.cityFire > 0 ? "Your unit (city fire included)" : "Your unit", f.attackerHp, f.attackerHpAfter)
                .padding(.trailing, 10)
            health("The target", f.defenderHp, f.defenderHpAfter)
                .padding(.trailing, 10)
            ForEach([f.strike, f.risk].compactMap { $0 }, id: \.self) { line in
                Text(line)
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.bad)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
