import SwiftUI

private func signed(_ n: Int) -> String { n >= 0 ? "+\(n)" : "−\(-n)" }

struct TopBar: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private func seconds(_ value: Double) -> String {
        String(format: "%.2f s", value)
    }

    private var research: String {
        guard let tech = snapshot.research.queue.first else { return "No research chosen" }
        guard let turns = snapshot.research.turnsLeft else { return tech.name }
        return "\(tech.name) · \(turns) \(turns == 1 ? "turn" : "turns")"
    }

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 12) {
                    Text("Turn \(snapshot.shownTurn)")
                        .font(Atlas.strong(16))
                        .foregroundColor(Atlas.ink)
                    Text("\(snapshot.gold) Gold (\(signed(snapshot.goldPerTurn)))")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.gold)
                    Text("\(signed(snapshot.sciencePerTurn)) Science")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.science)
                }
                .lineLimit(1)
                .minimumScaleFactor(0.75)
                Button { game.openResearch() } label: {
                    VStack(alignment: .leading, spacing: 0) {
                        HStack(spacing: 4) {
                            Text(research)
                                .lineLimit(1)
                            Image(systemName: "chevron.right")
                                .font(.system(size: 10, weight: .semibold))
                                .accessibilityHidden(true)
                        }
                        .foregroundColor(snapshot.research.queue.isEmpty ? Atlas.accent : Atlas.science)
                        if let goal = snapshot.economy?.researchGoal {
                            // The research goal's trace (NativeEconomy.swift).
                            Text("Research goal: \(goal.name)")
                                .font(Atlas.body(12))
                                .foregroundColor(Atlas.muted)
                                .lineLimit(1)
                        }
                    }
                    .font(Atlas.body(12))
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .advisorRing(game.ringed == "research", corner: 10)
                .accessibilityHint("Choose research")
                // The victory race shares the research line, on the right (NativeRivals.swift).
                .modifier(RaceBeside(race: snapshot.race, game: game))
            }
            Spacer(minLength: 0)
            FeedbackIndicator(feedback: game.feedback)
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
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .advisorRing(game.ringed == "menu")
            .accessibilityLabel("Menu")
        }
        .padding(.leading, 14)
        .padding(.trailing, 2)
        .padding(.vertical, 2)
        .plaque(corner: 22)
    }
}
