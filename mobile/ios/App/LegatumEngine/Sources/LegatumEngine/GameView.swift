import SwiftUI

/// The game: the map full bleed, the turn's numbers on top, and at the foot one tray (the forecast strip, the
/// selected unit) above the turn button; your city or the turn report is a page over it. Everything shown comes
/// from the session's snapshot.
struct GameView: View {
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) var reduceMotion
    /// The Lens or world map sheet open over the map (NativeMapTools.swift).
    @State var mapTool: MapTool? = nil

    /// A page covers the map: everything under it leaves VoiceOver's reach.
    private var pageOpen: Bool {
        game.snapshot?.cityPage != nil || game.snapshot?.report != nil || game.snapshot?.rivals != nil
            || game.snapshot?.empire != nil || game.snapshot?.airPage != nil
            || game.snapshot?.deal != nil || game.snapshot?.ledger != nil
            || game.sidePage != nil || game.snapshot?.economy?.pageOpen == true
            || game.snapshot?.supply?.page != nil
            || game.snapshot?.citiesPage != nil || game.snapshot?.armyPage != nil
            || (game.onlineSeatsOpen && game.snapshot?.online != nil)
            || game.snapshot?.warPrompt != nil || game.snapshot?.unitPage != nil
            || game.snapshot?.gameReport != nil || momentOpen
            || game.snapshot?.team?.pageOpen == true
            || (game.watchPerspectivesOpen && game.snapshot?.online?.watch != nil)
    }

    /// A game moment covers everything, pages included (NativeMoments.swift), once the turn's fights are over.
    private var momentOpen: Bool { game.snapshot?.moment != nil && !game.fighting }
    /// The advisor's tip, unless How to Play or a game moment covers the game. It waits while the turn's summary shows, so the two
    /// never stack under the top bar.
    private var advice: AdvisorCard? {
        if game.guideOpen || momentOpen || !game.summary.isEmpty || game.strip != nil { return nil }
        // The turn's fights play first, then its summary: the tip comes after both.
        if game.fighting { return nil }
        // The Lens sheet and the world map are tools the player opened: the tip waits until they close.
        if mapTool != nil { return nil }
        // Aiming an aircraft, or the campaign offer, is the one surface at the foot: the tip waits.
        if game.snapshot?.airAim != nil || game.snapshot?.campaignOffer != nil { return nil }
        // A promotion being chosen takes the tray's place: the tip waits.
        if let selected = game.snapshot?.selected, selected.isUnit, selected.promotion?.open == true { return nil }
        return game.snapshot?.advisor
    }

    var body: some View {
        ZStack {
            MapView(game: game)
                .ignoresSafeArea()
                .accessibilityHidden(pageOpen)
            if let snapshot = game.snapshot, let watch = snapshot.online?.watch {
                // Your empire is out of this online game: the map is only watched (NativeOnlineWatch.swift).
                OnlineWatchHUD(watch: watch, snapshot: snapshot, game: game)
                    .accessibilityHidden(pageOpen)
            } else if let snapshot = game.snapshot {
                VStack(spacing: 8) {
                    TopBar(snapshot: snapshot, game: game)
                        .coversMap()
                    if let coins = snapshot.supply?.coins, !coins.isEmpty {
                        // The supply coins (NativeSupply.swift).
                        SupplyRail(coins: coins, game: game)
                    }
                    if let online = snapshot.online, !snapshot.finished {
                        let bar = OnlineSeatBar(status: online, open: game.openOnlineSeats)
                        if bar.shown { bar.coversMap() }
                    }
                    if let strip = game.strip, !pageOpen, !game.fighting {
                        MomentStrip(strip: strip, more: game.stripsMore, game: game)
                            .coversMap()
                            .transition(.opacity)
                    }
                    if !game.summary.isEmpty {
                        TurnSummary(lines: game.summary) {
                            game.dismissSummary()
                            game.openReport()
                        }
                        .coversMap()
                        .transition(.opacity)
                    }
                    // The advisor's tip (spec §6): above the foot, or under the top bar when what it points at is in
                    // the lower third of the screen.
                    if let card = advice, !pageOpen, game.adviceUp(card) {
                        AdvisorTipLine(card: card, game: game)
                            .transition(.opacity)
                    }
                    Spacer(minLength: 0)
                    if let card = advice, !pageOpen, !game.adviceUp(card) {
                        AdvisorTipLine(card: card, game: game)
                            .transition(.opacity)
                    }
                    MapToolsFoot(snapshot: snapshot, game: game, tool: $mapTool) {
                        Foot(snapshot: snapshot, game: game)
                    }
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 4)
                .animation(.easeOut(duration: 0.18), value: game.summary)
                .animation(.easeOut(duration: 0.18), value: game.stripsAt)
                .animation(.easeOut(duration: 0.18), value: advice)
                .animation(.easeOut(duration: 0.18), value: game.advisorTileLow)
                .onPreferenceChange(MapCoverKey.self) { game.mapCovered($0) }
                .accessibilityHidden(pageOpen)
            }
            if mapTool == .world, !pageOpen {
                WorldMapLayer(game: game, tool: $mapTool)
                    .transition(.opacity)
            }
            // A page covers the map: your city's, the turn report, the race or a rival's, Settings or Load an earlier
            // turn. Your city's dock carries the advisor's tip above its call to action (`PageFrame`).
            Group {
                if let side = game.sidePage {
                    switch side {
                    case .settings:
                        SettingsPage(game: game, leaveLabel: "Back to the map") { game.closeSidePage() }
                    case .earlierTurns(let list):
                        EarlierTurnsPage(list: list, game: game)
                    }
                } else if let snapshot = game.snapshot, let economy = snapshot.economy, economy.pageOpen {
                    // The goal plate, free technologies or a city to buy (NativeEconomy.swift); the research goal is
                    // pushed from the research picker (below).
                    if let plate = economy.goalPlate {
                        GoalPlateView(plate: plate, snapshot: snapshot, game: game)
                    } else if let free = economy.freeTechs {
                        GoalFreeTechPage(free: free, snapshot: snapshot, game: game)
                    } else if economy.goalTechs != nil {
                        EmptyView()
                    } else if let offer = economy.cityBuy {
                        EconomyCityBuyPage(offer: offer, snapshot: snapshot, game: game)
                    } else if let queued = economy.queued {
                        EconomyQueuedPageView(page: queued, game: game)
                    }
                } else if let snapshot = game.snapshot, let page = snapshot.cityPage {
                    // Only the city page (with its picker) carries the tip: its steps name that page's controls.
                    CityPageView(page: page, snapshot: snapshot, game: game)
                        .environment(\.advisorPageTip, advice.map { AnyView(AdvisorTipLine(card: $0, game: game)) })
                } else if let snapshot = game.snapshot, let page = snapshot.unitPage {
                    // What the unit tray's More opens (NativeUnitPage.swift).
                    UnitPageView(page: page, snapshot: snapshot, game: game)
                } else if let snapshot = game.snapshot, let report = snapshot.report {
                    ReportPage(report: report, snapshot: snapshot, game: game)
                } else if let report = game.snapshot?.gameReport {
                    GameReportPage(report: report, game: game)
                } else if game.onlineSeatsOpen, let online = game.snapshot?.online {
                    OnlineSeatsPage(status: online, game: game)
                } else if game.watchPerspectivesOpen, let watch = game.snapshot?.online?.watch {
                    // Whose eyes the online game is watched through.
                    PerspectivePage(rows: watch.perspectives, close: { game.watchPerspectivesOpen = false }) { who in
                        // The whole map is a null `who`.
                        let value: Any = who.map { $0 as Any } ?? NSNull()
                        game.send(["m": "watch_perspective", "who": value])
                    }
                } else if let snapshot = game.snapshot, let prompt = snapshot.warPrompt {
                    // Declare War, asked when a unit attacks an empire at Peace (UnitOrders.swift).
                    UnitOrderWarPage(prompt: prompt, snapshot: snapshot, game: game)
                } else if let page = game.snapshot?.supply?.page {
                    SupplyPageView(page: page, game: game)
                } else if let snapshot = game.snapshot, let page = snapshot.airPage {
                    AirWingPageView(page: page, snapshot: snapshot, game: game)
                } else if let snapshot = game.snapshot, let team = snapshot.team, team.pageOpen {
                    // A teammate's page and an Age card's Pay page (NativeTeam.swift).
                    TeamLayer(snapshot: snapshot, team: team, game: game)
                } else if let snapshot = game.snapshot, snapshot.rivals != nil || snapshot.empire != nil
                            || snapshot.deal != nil || snapshot.ledger != nil {
                    // The race and diplomacy pages (NativeRivals.swift).
                    RivalsLayer(snapshot: snapshot, game: game)
                } else if let snapshot = game.snapshot, snapshot.citiesPage != nil || snapshot.armyPage != nil {
                    // Your cities or your units (NativeLists.swift).
                    ListsLayer(snapshot: snapshot, game: game)
                }
            }
            .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            .accessibilityHidden(momentOpen)
            if let snapshot = game.snapshot, let techs = snapshot.economy?.goalTechs {
                // Pushed from the research picker: it enters from the side.
                EconomyResearchGoalPage(techs: techs, snapshot: snapshot, game: game)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                    .accessibilityHidden(momentOpen)
            }
            if momentOpen, let snapshot = game.snapshot, let moment = snapshot.moment {
                MomentView(moment: moment, waiting: snapshot.momentsWaiting ?? 0, game: game)
                    .transition(.opacity)
            }
            if game.guideOpen {
                GuideView(close: { game.closeGuide() })
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom))
            }
        }
        .animation(.easeOut(duration: 0.22), value: pageOpen)
        .animation(.easeOut(duration: 0.22), value: game.guideOpen)
        .animation(.easeOut(duration: 0.22), value: momentOpen ? game.snapshot?.moment?.id : nil)
        // The world map sheet comes and goes with a fade; a page over the map (a moment counts) puts the map tools away.
        .animation(.easeOut(duration: 0.18), value: mapTool)
        .onChange(of: pageOpen) { if $0 { mapTool = nil } }
        .onAppear { NativeSound.shared.playMusic(game.snapshot?.music) }
        .onChange(of: game.snapshot?.music) { NativeSound.shared.playMusic($0) }
        .modifier(FeedbackConsent(feedback: game.feedback))
        .modifier(OnlineAskDialog(game: game))
        // VoiceOver hears when the turn stops waiting and when a player drops.
        .onChange(of: game.snapshot?.online?.waitingFor.isEmpty ?? false) { done in
            if done, game.snapshot?.online?.ready == true { OnlineWords.announce("Everyone is Ready.") }
        }
        .onChange(of: game.snapshot?.online?.awayNames ?? []) { [before = game.snapshot?.online?.awayNames ?? []] now in
            let dropped = now.filter { !before.contains($0) }
            if !dropped.isEmpty {
                OnlineWords.announce("\(OnlineWords.names(dropped)) \(dropped.count == 1 ? "is" : "are") not connected.")
            }
        }
    }
}

// MARK: Top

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
                        .font(Atlas.title(18))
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

/// What the turn that just ended did to you, for a few seconds (a tap opens the turn report).
struct TurnSummary: View {
    let lines: [SummaryLine]
    let open: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        ToneMark(tone: line.tone)
                        Text(line.text)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(ToneMark.said(line.tone, line.text))
                }
            }
            Spacer(minLength: 0)
            Image(systemName: "chevron.right")
                .font(.system(size: 12, weight: .semibold))
                .foregroundColor(Atlas.muted)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .plaque(corner: 14)
        .contentShape(Rectangle())
        .onTapGesture(perform: open)
        .accessibilityAddTraits(.isButton)
        .accessibilityHint("Opens the turn report")
    }
}

// MARK: Foot

/// The tray (picker, forecast strip, unit or city) and the turn button. Only one control is ink-filled: the
/// tray's lead when it has one (Move or Attack, Found city where it can), else the turn button. While decisions are
/// left the turn button leads to the first of them (the web's Next), with End turn anyway beside it.
struct Foot: View {
    let snapshot: Snapshot
    @ObservedObject var game: NativeGame

    private var trayLeads: Bool {
        // Once the game is over, Final standings leads.
        if snapshot.finished { return false }
        if snapshot.picker != nil || snapshot.preview != nil { return true }
        if snapshot.airAim?.target != nil || snapshot.campaignOffer != nil { return true }
        // The unit tray's filled orb (Found city, Ranged Attack) leads.
        if let selected = snapshot.selected, selected.isUnit, selected.actions?.contains(where: { $0.primary }) == true {
            return true
        }
        // The promotion chooser's Choose is the tray's call to action.
        if let selected = snapshot.selected, selected.isUnit, selected.promotion?.open == true { return true }
        return false
    }

    /// Whether the foot shows a bottom surface: the picker, a previewed move or attack, an aim, a campaign offer or
    /// a selected unit's tray (`surface`'s chain). The goal strip is left out on purpose: the map tools stay above
    /// it. Anything that shows or hides by "nothing at the foot" (NativeMapTools.swift) asks this.
    static func hasSurface(_ s: Snapshot) -> Bool {
        if s.picker != nil || s.preview != nil || s.airAim != nil || s.campaignOffer != nil { return true }
        if let selected = s.selected, selected.isUnit { return true }
        return false
    }

    /// The one bottom surface, in `hasSurface`'s order.
    @ViewBuilder private var surface: some View {
        if let picker = snapshot.picker {
            PickerSheet(picker: picker, snapshot: snapshot, game: game)
        } else if let preview = snapshot.preview {
            ForecastStrip(preview: preview, game: game)
        } else if let aim = snapshot.airAim {
            AirAimBar(aim: aim, game: game)
        } else if let offer = snapshot.campaignOffer {
            CampaignOfferPlate(offer: offer, game: game)
        } else if let selected = snapshot.selected, selected.isUnit {
            // Your city opens its page (NativeCity.swift), not a tray. A waiting promotion is the tray; a campaign's
            // member shows its campaign.
            if let promotion = selected.promotion, promotion.open {
                UnitOrderPromotionTray(unit: selected, promotion: promotion, game: game)
            } else if let card = snapshot.campaign, card.member {
                CampaignCardView(card: card, unit: selected, game: game)
            } else {
                UnitTray(unit: selected, game: game, campaign: snapshot.campaign)
            }
        }
    }

    /// The turn button's words: the first decision left, in the web's words, or End turn.
    private var turnLabel: (title: String, sub: String?) {
        if game.busy { return ("Ending turn…", nil) }
        if snapshot.finished { return ("Final standings", nil) }
        if let online = snapshot.online, online.ready {
            // Ready: the button takes it back. It says who the turn waits for.
            let waiting = online.waitingFor.count
            return ("Keep planning", waiting == 0 ? "Ending the turn…" : waiting == 1 ? "Waiting for \(online.waitingFor[0])" : "Waiting for \(waiting) players")
        }
        guard let first = snapshot.decisions.first else {
            return snapshot.online == nil ? ("End turn", nil) : ("Ready", "End planning")
        }
        switch first.kind {
        case "city":
            let name = snapshot.cities.first { $0.id == first.id }?.name
            return ("Choose production", name)
        case "research":
            return ("Choose research", nil)
        case "air":
            return ("Aircraft ready", first.label)
        case "free_techs":
            return ("Choose free technologies", nil)
        case "diplomacy":
            return ("Answer \(first.empire ?? "the offer")", first.what)
        default:
            let units = snapshot.decisions.filter { $0.kind == "unit" }.count
            return (units == 1 ? "1 unit needs orders" : "\(units) units need orders", nil)
        }
    }

    var body: some View {
        VStack(spacing: 8) {
            // A refusal inside the open picker is said there, under its title.
            if snapshot.picker == nil, let line = snapshot.notice ?? game.problem {
                NoticeLine(text: line)
            }
            // One bottom surface: an offer that asks a question takes the tray's place, never stacks above it.
            if Foot.hasSurface(snapshot) {
                surface
            } else if let rows = snapshot.economy?.strip, !snapshot.finished, GoalStrip.shows(rows) {
                // The faction goal's action and the queued orders, over the turn button (NativeEconomy.swift).
                GoalStrip(rows: rows, game: game)
            }
            // The open picker is the decision: no turn row under it (its × puts it away).
            if snapshot.picker == nil {
                turnRow
            }
        }
        // An armed End turn anyway belongs to this turn's decisions: a new turn, or none left, disarms it (here on the
        // foot, which stays when the turn row hides), so a new turn always takes its own two taps.
        .onChange(of: snapshot.turn) { _ in
            armed = false
            confirmingAway = false
        }
        .onChange(of: snapshot.decisions.isEmpty) { _ in armed = false }
    }

    /// End turn anyway, armed by a first tap ("Tap again to end turn") and ended by a second within 4 s
    /// (docs/design/phone-native/02-spec.md §5), beside the turn button.
    @State private var armed = false
    /// Which arming the pending disarm belongs to: a later arming is not cut short by an earlier timer.
    @State private var arming = 0

    private var turnRow: some View {
        HStack(spacing: 8) {
            if !snapshot.decisions.isEmpty, !game.busy, !snapshot.finished, snapshot.online?.ready != true {
                Button {
                    if armed {
                        armed = false
                        // Two taps already confirmed it: no away question on top.
                        game.endTurn()
                    } else {
                        armed = true
                        arming += 1
                        let mine = arming
                        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
                            if arming == mine { armed = false }
                        }
                    }
                } label: {
                    Text(armed ? (snapshot.online == nil ? "Tap again to end turn" : "Tap again to be Ready")
                         : (snapshot.online == nil ? "End turn anyway" : "Ready anyway"))
                        .foregroundColor(armed ? Atlas.accent : Atlas.ink)
                        .lineLimit(2)
                        .multilineTextAlignment(.center)
                }
                .buttonStyle(AtlasButtonStyle())
            }
            Spacer(minLength: 0)
            Button {
                // After the game ends, the filled button shows the end again (NativeMoments.swift).
                if snapshot.finished {
                    game.momentShowEnd()
                } else if snapshot.online?.ready == true || snapshot.decisions.isEmpty {
                    endTurn()
                } else {
                    game.next()
                }
            } label: {
                HStack(spacing: 8) {
                    if game.busy { ProgressView().tint(trayLeads ? Atlas.ink : Atlas.paper) }
                    VStack(spacing: 0) {
                        Text(turnLabel.title)
                        if let sub = turnLabel.sub {
                            Text(sub)
                                .font(Atlas.body(12))
                                .lineLimit(1)
                        }
                    }
                }
                .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: !trayLeads && (snapshot.finished || snapshot.online?.ready != true)))
            .advisorRing(game.ringed == "turn")
            .disabled(game.busy || (needsHost && (snapshot.online.map { $0.connection != "open" } ?? false)))
        }
        .confirmationDialog(awayTitle, isPresented: $confirmingAway, titleVisibility: .visible) {
            Button("End the turn") { game.endTurn() }
            Button(awayWait, role: .cancel) {}
        } message: {
            Text(snapshot.online?.away ?? "")
        }
    }

    /// The turn button is Ready or Keep planning, which only the host can take. Planning and Final standings work offline.
    private var needsHost: Bool {
        !snapshot.finished && (snapshot.online?.ready == true || snapshot.decisions.isEmpty)
    }

    /// Online, a Ready that would end the turn while players are away asks first (the web's End turn confirmation).
    @State private var confirmingAway = false

    private var awayNames: String {
        let names = snapshot.online?.awayNames ?? []
        guard let last = names.last else { return "" }
        return names.count == 1 ? last : names.dropLast().joined(separator: ", ") + " and " + last
    }

    private var awayTitle: String { "End the turn without \(awayNames)?" }

    private var awayWait: String {
        (snapshot.online?.awayNames.count ?? 0) == 1 ? "Wait for \(awayNames)" : "Wait for them"
    }

    private func endTurn() {
        if let online = snapshot.online, !online.ready, !online.awayNames.isEmpty,
           online.waitingFor.allSatisfy({ online.awayNames.contains($0) }) {
            confirmingAway = true
            return
        }
        game.endTurn()
    }
}

/// One line saying why the last tap or button did nothing.
struct NoticeLine: View {
    let text: String

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(Atlas.bad)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .plaque(corner: 14)
    }
}

/// The × at a tray's top right: puts the selection down (or, with its own `label`, what that says).
struct CloseButton: View {
    /// What VoiceOver says it does.
    var label = "Close"
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 15, weight: .semibold))
                .foregroundColor(Atlas.ink)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .accessibilityLabel(label)
    }
}

// MARK: Unit tray

struct UnitTray: View {
    let unit: Selected
    let game: NativeGame
    /// A unit sent at an enemy city can start (or join) a campaign against it (NativeCampaign.swift).
    var campaign: CampaignCard? = nil

    private var stats: String {
        let hp = unit.hp ?? 0
        let moves = unit.movesLeft ?? 0
        let max = unit.maxMoves ?? 0
        return "Health \(hp) · \(moves) of \(max) \(max == 1 ? "move" : "moves")"
    }

    private func orderLine(_ order: OrderTag) -> String {
        switch order.type {
        case "MoveUnit", "MoveUnitPath": return "Ordered to move: its route is on the map"
        case "FoundCity": return "Founds a city when you end the turn"
        case "SkipUnit": return "Skips this turn"
        case "SleepUnit": return "Sleeping until you wake it"
        default: return "Has an order this turn"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(unit.name)
                    .font(Atlas.title(22))
                    .foregroundColor(Atlas.ink)
                Spacer()
                CloseButton { game.deselect() }
            }
            Text(campaign.map { "Headed for \($0.cityName)" } ?? unit.status ?? unit.order.map(orderLine) ?? stats)
                .font(Atlas.body(14))
                .foregroundColor(campaign == nil && unit.status == nil && unit.order == nil ? Atlas.ink : Atlas.muted)
            if let campaign, !campaign.member, unit.order != nil {
                Button(campaign.joining ? "Join campaign" : "Start campaign") {
                    game.setCampaign([unit.id], city: campaign.city)
                }
                .buttonStyle(AtlasButtonStyle())
                .accessibilityHint("Joins the campaign against \(campaign.cityName)")
            }
            // A founder in hand brings the Settle lens: its key (NativeMapTools.swift).
            if let lens = game.snapshot?.lens, lens.settle {
                SettleTrayKey(lens: lens)
            }
            if unit.addingStops == true {
                Text("Tap where the route goes next. Tap its end to finish.")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            // One row of orbs; Found city is the first of them for a founder.
            UnitOrderButtons(unit: unit, game: game)
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .plaque()
    }
}

// MARK: Forecast strip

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
                        game.confirm()
                    } label: {
                        Text("Ranged Attack").frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .advisorRing(game.ringed == "confirm")
                }
                .padding(.trailing, 10)
            } else {
                Button {
                    game.confirm()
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

// MARK: Pickers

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
                                EconomyResearchGoalRow(goal: economy.researchGoal, game: game)
                            }
                        }
                        .rowGroup()
                    }
                    // About five and a half rows: the cut row says the list scrolls, and the map stays in view.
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
