import SwiftUI

/// The game: the map full bleed, the turn's numbers on top, and at the foot one tray (the forecast strip, the
/// selected unit) above the turn button; your city or the turn report is a page over it. Everything shown comes
/// from the session's snapshot.
struct GameView: View {
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) var reduceMotion
    /// The Lens or world map sheet open over the map (NativeMapTools.swift).
    @State var mapTool: MapTool? = nil
    /// The Undo notice whose timer has finished: `turnList.undo` stays set in the snapshot for the rest of the turn,
    /// so tracking dismissal here lets the news strip wait while Undo is on screen and then appear once it hides.
    @State private var undoGone: Int? = nil
    /// The Undo notice already spoken to VoiceOver, kept here so tapping Ready then Keep planning on the same turn
    /// does not re-announce the same notice ID.
    @State private var undoAnnounced: Int? = nil

    /// The Undo notice currently visible over the map, shared between the Undo line and the waiting news strip.
    private func shownUndo(_ snapshot: Snapshot) -> UndoNotice? {
        guard let undo = snapshot.turnList?.undo, game.summary.isEmpty, snapshot.online?.ready != true,
              undoGone != undo.id else {
            return nil
        }
        return undo
    }

    /// A page covers the map: everything under it leaves VoiceOver's reach. (In parts, which the compiler checks fast.)
    private var pageOpen: Bool {
        game.sidePage != nil || momentOpen || onlinePageOpen || (game.snapshot.map(Self.hasPage) ?? false)
    }

    private var onlinePageOpen: Bool {
        guard let online = game.snapshot?.online else { return false }
        return game.onlineSeatsOpen || (game.watchPerspectivesOpen && online.watch != nil)
    }

    /// A page of the session's own is open.
    private static func hasPage(_ s: Snapshot) -> Bool {
        if s.cityPage != nil || s.researchPage != nil || s.productionPage != nil { return true }
        if s.unitPage != nil || s.airPage != nil || s.warPrompt != nil { return true }
        if s.report != nil || s.gameReport != nil { return true }
        if s.rivals != nil || s.empire != nil || s.deal != nil || s.ledger != nil { return true }
        if s.citiesPage != nil || s.armyPage != nil || s.turnList?.page != nil { return true }
        if s.supply?.page != nil || s.top?.goldPage != nil { return true }
        return s.economy?.pageOpen == true || s.team?.pageOpen == true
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
        // Looking at a tile, a rival's city or their unit: the tip waits.
        if game.snapshot?.look?.open == true { return nil }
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
                    let undo = shownUndo(snapshot)
                    // After the turn's summary and any visible Undo notice: stacking them with the supply coins and an
                    // alarm pushes a small screen's top bar and turn button off it, or overlaps the Undo line.
                    if let strip = game.strip, game.summary.isEmpty, undo == nil, !pageOpen, !game.fighting {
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
                    if let undo {
                        // What the last order did, with Undo (NativeTurnList.swift).
                        UndoNoticeLine(
                            notice: undo,
                            covered: pageOpen || game.guideOpen,
                            gone: $undoGone,
                            announced: $undoAnnounced,
                            game: game
                        )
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
            Group { page }
            .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
            .accessibilityHidden(momentOpen || game.snapshot?.productionPage != nil)
            if let snapshot = game.snapshot, let page = snapshot.productionPage {
                // What a city builds and its queue (NativeProduction.swift), over the city's page when it opened from there.
                ProductionPageView(page: page, snapshot: snapshot, game: game)
                    .environment(\.advisorPageTip, advice.map { AnyView(AdvisorTipLine(card: $0, game: game)) })
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                    .accessibilityHidden(momentOpen)
            }
            if let snapshot = game.snapshot, let page = snapshot.researchPage {
                // Every technology and the queue (NativeResearch.swift).
                ResearchPageView(page: page, snapshot: snapshot, game: game)
                    .environment(\.advisorPageTip, advice.map { AnyView(AdvisorTipLine(card: $0, game: game)) })
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                    .accessibilityHidden(momentOpen || snapshot.economy?.goalTechs != nil)
            }
            if let snapshot = game.snapshot, let techs = snapshot.economy?.goalTechs {
                // Pushed from the Research page: it enters from the side.
                EconomyResearchGoalPage(techs: techs, snapshot: snapshot, game: game)
                    .transition(reduceMotion ? .opacity : .move(edge: .trailing))
                    .accessibilityHidden(momentOpen)
            }
            MomentTapGuard(open: momentOpen)
            if momentOpen, let snapshot = game.snapshot, let moment = snapshot.moment {
                MomentView(moment: moment, waiting: snapshot.momentsWaiting ?? 0, game: game)
                    .transition(.opacity)
            }
            if game.guideOpen {
                GuideView(close: { game.closeGuide() })
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom))
            }
        }
        // Text that names no font of its own is still in the game's.
        .font(Atlas.body(17))
        .animation(.easeOut(duration: 0.22), value: pageOpen)
        .animation(.easeOut(duration: 0.22), value: game.snapshot?.productionPage != nil)
        .animation(.easeOut(duration: 0.22), value: game.guideOpen)
        .animation(.easeOut(duration: 0.22), value: momentOpen ? game.snapshot?.moment?.id : nil)
        // The world map sheet comes and goes with a fade; a page over the map (a moment counts) puts the map tools away.
        .animation(.easeOut(duration: 0.18), value: mapTool)
        .onChange(of: pageOpen) { if $0 { mapTool = nil } }
        .onChange(of: game.snapshot?.turnList?.undo?.id) {
            if $0 == nil {
                undoGone = nil
                undoAnnounced = nil
            }
        }
        .modifier(SettlesUnderPages(game: game, covers: [pageOpen, game.guideOpen, mapTool != nil]))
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

    /// The page over the map, if any.
    @ViewBuilder private var page: some View {
        if let side = game.sidePage {
            switch side {
            case .settings:
                SettingsPage(game: game, leaveLabel: "Back to the map") { game.closeSidePage() }
            case .earlierTurns(let list):
                EarlierTurnsPage(list: list, game: game)
            }
        } else if let snapshot = game.snapshot, let economy = snapshot.economy, economy.pageOpen {
            // The goal plate, free technologies or a city to buy (NativeEconomy.swift); the research goal is
            // pushed from the Research page (above).
            if let plate = economy.goalPlate {
                GoalPlateView(plate: plate, snapshot: snapshot, game: game)
            } else if let free = economy.freeTechs {
                GoalFreeTechPage(free: free, snapshot: snapshot, game: game)
            } else if economy.goalTechs != nil {
                EmptyView()
            } else if let offer = economy.cityBuy {
                EconomyCityBuyPage(offer: offer, snapshot: snapshot, game: game)
            }
        } else if let snapshot = game.snapshot, let page = snapshot.cityPage {
            // The city page carries the tip, as the Production and Research pages do: while it is open the engine gives
            // only that city's.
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
        } else if let snapshot = game.snapshot {
            laterPage(snapshot)
        }
    }

    /// The rest of the pages, on their own so that the compiler checks each half fast.
    @ViewBuilder private func laterPage(_ snapshot: Snapshot) -> some View {
        if let prompt = snapshot.warPrompt {
            // Declare War, asked when a unit attacks an empire at Peace (UnitOrders.swift).
            UnitOrderWarPage(prompt: prompt, snapshot: snapshot, game: game)
        } else if let page = snapshot.supply?.page {
            SupplyPageView(page: page, game: game)
        } else if let page = snapshot.turnList?.page {
            // What needs you and the orders given (NativeTurnList.swift).
            TurnListPageView(page: page, snapshot: snapshot, game: game)
        } else if let page = snapshot.top?.goldPage {
            // Where the Gold comes from (NativeGold.swift).
            GoldPageView(page: page, game: game)
        } else if let page = snapshot.airPage {
            AirWingPageView(page: page, snapshot: snapshot, game: game)
        } else if let team = snapshot.team, team.pageOpen {
            // A teammate's page and an Age card's Pay page (NativeTeam.swift).
            TeamLayer(snapshot: snapshot, team: team, game: game)
        } else if snapshot.rivals != nil || snapshot.empire != nil
                    || snapshot.deal != nil || snapshot.ledger != nil {
            // The race and diplomacy pages (NativeRivals.swift).
            RivalsLayer(snapshot: snapshot, game: game)
        } else if snapshot.citiesPage != nil || snapshot.armyPage != nil {
            // Your cities or your units (NativeLists.swift).
            ListsLayer(snapshot: snapshot, game: game)
        }
    }
}
