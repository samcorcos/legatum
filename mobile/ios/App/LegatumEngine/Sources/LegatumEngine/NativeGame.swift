import LegatumEngineC
import QuartzCore
import UIKit

/// What the native game screens show (plans/native-client.md, Phase 2a): the title, or a game.
///
/// The model lives on the main thread and only draws snapshots; every engine call goes through `EngineSide` on
/// `EngineThread`, and its answer comes back here. The session in Rust (crates/native/src/session.rs) owns the
/// selection, previews and this turn's orders.
final class NativeGame: ObservableObject {
    enum Screen {
        case title
        /// New game: your people, the game, opponents, AI level and map (`NativeSetup.swift`).
        case setup
        /// Online games: the list, hosting, the game room (OnlineScreens.swift). The game itself is `.game`.
        case online
        case game
        /// Watching a game in which every empire is AI (NativeObserver.swift).
        case watch
    }

    @Published private(set) var screen: Screen = .title
    @Published private(set) var factions: [FactionChoice] = []
    @Published var faction: String = "Switzerland"
    /// The New game page's lobby.
    let setup = NativeSetup()
    @Published private(set) var snapshot: Snapshot? { didSet { syncMapAdvisor() } }
    /// The game being watched, on the observer screen (NativeObserver.swift).
    @Published private(set) var watch: WatchSnapshot?
    /// The observer's Seen by page is open.
    @Published var watchPerspectivesOpen = false { didSet { syncMapAdvisor() } }
    /// While the watched game plays: its next turn, asked for when the turn on screen has had its time.
    private var watchTimer: DispatchWorkItem?
    /// Watching an online game this phone moves on, playing: Ready once the turn on screen has had its time, and the
    /// turn it is for.
    private var onlineWatchStep: (turn: Int, work: DispatchWorkItem)?
    /// A turn is resolving, or a game is starting: buttons wait. When it clears, Settings' queued advisor changes
    /// reach the game (after the answer that cleared it is drawn).
    @Published private(set) var busy = false {
        didSet {
            if !busy { DispatchQueue.main.async { [weak self] in self?.sendSettingsChanges() } }
        }
    }
    /// The last resolved turn's lines, shown for a moment.
    @Published private(set) var summary: [SummaryLine] = [] { didSet { syncMapAdvisor() } }
    /// The turn whose pictured news is playing, and how far it is (NativeStrips.swift).
    @Published var stripsAt: StripPlace? { didSet { syncMapAdvisor() } }
    /// Why starting a game failed, on the title.
    @Published var problem: String?
    /// The newest saved game, for Continue on the title (`NativeSaves`).
    @Published private(set) var saved: SaveRecord?
    /// The saved game Start game asks about before a new one takes its place (`mayReplaceSave`).
    @Published private(set) var replacing: SaveRecord?
    private var askedToReplaceAt = Date.distantPast
    /// Continue was pressed and the game is opening.
    @Published private(set) var continuing = false
    /// The last Continue failed: starting a new game is the way forward.
    @Published private(set) var continueFailed = false
    /// The title is still reading the newest save (at launch, or after the game just left was saved): it waits.
    @Published private(set) var refreshing = true
    /// How to Play is open (NativeGuide.swift), over the title or the game.
    @Published var guideOpen = false { didSet { syncMapAdvisor() } }
    /// The Lens or world map sheet open over the map (NativeMapTools.swift).
    @Published var mapTool: MapTool? = nil { didSet { syncMapAdvisor() } }
    /// The map tile the advisor rings is in the screen's lower third: its tip line moves under the top bar.
    @Published private(set) var advisorTileLow = false
    /// Last advisor state sent to the map (`syncMapAdvisor`), so redundant engine calls are skipped.
    private var advisorHiddenSent: Bool?
    private var advisorTileSent: HexPos?
    /// Your people's seal at the head of the advisor's tip line (white; tinted where it is drawn).
    @Published private(set) var advisorSeal: UIImage?
    private var advisorSealFaction: String?
    /// A snapshot is already asked for while the advisor's plan is worked out (`adviseAfter`).
    var advisorPolling = false
    /// Settings' advisor changes waiting for a turn to finish resolving (`settingsChange`).
    private var settingsQueue: [[String: Any]] = []
    /// Settings' advisor changes the session has not answered yet: snapshots until then carry an older memory.
    private(set) var settingsOpen = 0
    /// The orders given are unfolded in This turn (NativeTurnList.swift).
    @Published var turnOrdersOpen = false
    /// Settings or Load an earlier turn, over the title or the map (`NativeSaveFiles.swift`).
    @Published var sidePage: NativeSidePage? { didSet { syncMapAdvisor() } }
    /// Why the side page's action failed, said on that page.
    @Published var sideProblem: String?
    /// The earliest turn Load an earlier turn can go back to (0: none kept yet; nil: not known), for the menu.
    @Published var earliestKeptTurn: Int?
    /// This game already said once that a turn could not be saved.
    private var toldSaveFailed = false
    /// How long each End turn of this game took, from the tap to the new turn on screen: the map's first frame drawn
    /// from it and the panels showing it (plans/native-client.md, PR 7: under 1 s). The game menu shows the latest
    /// and the slowest.
    @Published private(set) var turnTimes: [TurnTime] = []
    /// The End turn being timed: when it was tapped, then when the panels and the map each showed the new turn.
    private var timing: TurnTiming?

    /// The map view the engine draws into. It lives as long as the model, so its Metal layer outlives the map.
    let mapView: GameMapView
    /// Live game feedback: the player's spoken notes for this game (LiveFeedback.swift).
    let feedback = LiveFeedback()
    /// Online games (OnlineGame.swift): the connection, the list and the room, then the game with other players.
    let online = OnlineModel()
    /// A host action that affects other players, waiting for the host to confirm it (`OnlineAskDialog`).
    @Published var onlineAsk: OnlineAsk?
    /// The online game's players page is open over the map (OnlineScreens.swift).
    @Published private(set) var onlineSeatsOpen = false { didSet { syncMapAdvisor() } }
    let engine = EngineSide()
    /// Asks the scene to go back to the classic (web) screens; the reason is shown there when the native side failed.
    let onClassic: (String?) -> Void
    private var summaryTurn: Int?
    private var summaryHide: DispatchWorkItem?
    private var observers: [NSObjectProtocol] = []
    /// The turn's fights are playing on the map: its summary and moments wait until they are over, or until the
    /// player touches the map.
    @Published private(set) var fighting = false { didSet { syncMapAdvisor() } }
    private var fightsEnd: DispatchWorkItem?
    /// Reduce Motion is on: the map shows the turn's end at once, so nothing waits for its fights.
    private var still = false
    /// When order taps count again (TapGuard.swift).
    var settledAt: CFTimeInterval = 0
    /// Taps the session has not answered yet: what a map tap would order may not be on screen.
    private var unanswered = 0
    /// What the panels cover of the map, last measured.
    private var cover = MapCover()

    init(onClassic: @escaping (String?) -> Void) {
        self.onClassic = onClassic
        mapView = GameMapView()
        mapView.game = self
        let engine = self.engine
        engine.onMapFailure = { [weak self] reason in
            DispatchQueue.main.async { self?.onClassic(reason) }
        }
        engine.onAdvisorLow = { [weak self] low in
            DispatchQueue.main.async { self?.advisorTileLow = low }
        }
        // Settings' Show the advisor and Show every step again reach an open game (they also write the memory the
        // next game reads).
        NativeSettingsStore.onAdvisor = { [weak self] on in self?.settingsChange(["m": "advisor_on", "on": on]) }
        NativeSettingsStore.onAdvisorReset = { [weak self] in self?.settingsChange(["m": "advisor_reset"]) }
        engine.onSounds = { sounds in
            let asked = CACurrentMediaTime()
            DispatchQueue.main.async { NativeSound.shared.hear(sounds, asked: asked) }
        }
        engine.onGameEnded = {
            DispatchQueue.main.async {
                Feel.stopTurn()
                NativeSound.shared.stopMap()
            }
        }
        engine.onTurnShown = { [weak self] at in
            DispatchQueue.main.async {
                self?.timing?.mapShown = at
                self?.recordTurn()
            }
        }
        EngineThread.shared.async {
            let choices = engine.factions()
            DispatchQueue.main.async { [weak self] in
                self?.factions = choices
            }
        }
        refreshSaved()
        wireFeedback()
        wireOnline()
        // Games that could not be sent before (no connection) go now.
        NativeUploads.flush()
        NativeAccount.shared.resume()
        // No GPU work while the app is in the background.
        let center = NotificationCenter.default
        let feedback = self.feedback
        observers.append(center.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { _ in
            feedback.setPaused(true)
            EngineThread.shared.async { engine.setPaused(true) }
        })
        observers.append(center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
            feedback.setPaused(false)
            NativeUploads.flush()
            NativeAccount.shared.resume()
            EngineThread.shared.async { engine.setPaused(false) }
        })
        // Reduce Motion, before the map is made and whenever the setting changes.
        reduceMotion(UIAccessibility.isReduceMotionEnabled)
        observers.append(center.addObserver(forName: UIAccessibility.reduceMotionStatusDidChangeNotification, object: nil, queue: .main) { [weak self] _ in
            self?.reduceMotion(UIAccessibility.isReduceMotionEnabled)
        })
        // Keep this turn's orders when the app leaves the screen: it may not come back.
        observers.append(center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
            guard self?.screen == .game else { return }
            let task = UIApplication.shared.beginBackgroundTask(withName: "Autosave")
            EngineThread.shared.async {
                _ = engine.autosave()
                DispatchQueue.main.async { UIApplication.shared.endBackgroundTask(task) }
            }
        })
    }

    deinit {
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
        let engine = self.engine
        let view = mapView
        EngineThread.shared.async {
            engine.close()
            // The map is gone; let the view go on the main thread.
            DispatchQueue.main.async { withExtendedLifetime(view) {} }
        }
    }

    /// Keep the map's advisor ring and low-tile tracking in lockstep with `advice` (one single source of truth).
    func syncMapAdvisor() {
        let card = advice
        let hidden = card == nil
        let tile = card?.step?.target?.hex
        guard hidden != advisorHiddenSent || tile != advisorTileSent else { return }
        advisorHiddenSent = hidden
        advisorTileSent = tile
        let engine = self.engine
        EngineThread.shared.async {
            engine.advisorTile = tile
            engine.setAdvisorHidden(hidden)
        }
    }

    /// Draw your people's seal once per game, for the advisor's tip line.
    private func trackAdvisor(_ next: Snapshot) {
        guard let faction = next.faction, faction != advisorSealFaction else { return }
        advisorSealFaction = faction
        let engine = self.engine
        EngineThread.shared.async {
            let image = engine.seal(faction: faction, px: 66)
            DispatchQueue.main.async { [weak self] in self?.advisorSeal = image }
        }
    }

    // MARK: Title

    /// Open the New game page with a new map, as your people.
    func openSetup() {
        guard !busy else { return }
        Feel.select()
        problem = nil
        setup.open(faction: faction)
        screen = .setup
    }

    func closeSetup() {
        guard !busy else { return }
        replacing = nil
        problem = nil
        screen = .title
    }

    /// The saved game a new one would leave with nothing on the title to open it, as the title opens only the newest: an
    /// unfinished one the Account page can't open again either (`strands`).
    private var lostToNewGame: SaveRecord? {
        guard let saved, saved.finished != true else { return nil }
        if !saved.hasOtherPlayers, let account = NativeAccount.shared.state, account.strands == nil { return nil }
        return saved
    }

    /// Ask for a second tap within 5 seconds, as the web's phone setup does; one within a double tap's reach does nothing.
    /// True once the player may start.
    private func mayReplaceSave() -> Bool {
        if replacing != nil {
            guard Date().timeIntervalSince(askedToReplaceAt) > TapGuard.seconds else { return false }
            replacing = nil
            return true
        }
        guard let save = lostToNewGame else { return true }
        Feel.select()
        let now = Date()
        (replacing, askedToReplaceAt) = (save, now)
        UIAccessibility.post(notification: .announcement,
                             argument: "Tap again to replace the saved game: \(describe(save))")
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
            if self?.askedToReplaceAt == now { self?.replacing = nil }
        }
        return false
    }

    /// A saved game's peoples (or its players' names) and turn: "Switzerland, turn 40".
    func describe(_ save: SaveRecord) -> String {
        "\(who(save)), turn \(save.turn)"
    }

    func who(_ save: SaveRecord) -> String {
        let peoples = save.faction?.components(separatedBy: " & ").map(name(of:)).joined(separator: " & ")
        return (peoples?.isEmpty == false ? peoples : nil) ?? save.label
    }

    /// Start the game the New game page describes: played, or watched when every empire is AI. A watched game is not
    /// saved, so it replaces nothing.
    func newGame() {
        guard !busy else { return }
        switch setup.setupJSON() {
        case .success(let json):
            if setup.page?.watching == true {
                startWatching(setup: json)
                return
            }
            guard mayReplaceSave() else { return }
            launch { $0.startGame(setup: json) }
        case .failure(let error):
            // The page already says what blocks Start game; anything else is the rules' own reason.
            NSLog("New game: %@", error.message)
            problem = "The game could not be set up."
            Feel.invalid()
        }
    }

    /// A people's name, as the engine gives it.
    func name(of faction: String) -> String {
        factions.first { $0.id == faction }?.name ?? faction
    }

    /// Continue the newest saved game (the native screens' or the classic screens').
    func continueGame() {
        guard !busy, !refreshing, let save = saved, !save.hasOtherPlayers else { return }
        continuing = true
        launch(expecting: save.turn, sync: false) { $0.continueGame() }
    }

    /// Open a game on the engine thread. `expecting` is the turn Continue named, to say so if an older one opened.
    /// `sync`: mark the game as having progress to send to the account (`false` on Continue, which only reopens a kept
    /// turn and must not re-upload an already-synced turn against a newer turn from another device).
    /// With `then`, a failure goes to it (nil on success) instead of the title's problem line.
    func launch(expecting: Int? = nil, sync: Bool = true, then done: ((EngineError?) -> Void)? = nil,
                _ start: @escaping (EngineSide) -> Result<Snapshot, EngineError>) {
        guard !busy, !refreshing else {
            done?(EngineError("Could not open this game right now. Try again in a moment."))
            return
        }
        busy = true
        problem = nil
        toldSaveFailed = false
        let engine = self.engine
        EngineThread.shared.async {
            let result = start(engine)
            let noted: (on: Bool, notes: Int, last: String?)
            var earliest: Int?
            if case .success = result {
                if engine.autosave(), sync { NativeAccount.shared.kept(engine.cloudNote()) }
                engine.queueUpload()
                noted = engine.feedbackState()
                earliest = engine.earliestKeptTurn()
            } else {
                noted = (false, 0, nil)
            }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.busy = false
                if case .success = result { self.feedback.opened(on: noted.on, notes: noted.notes, last: noted.last) }
                let continued = self.continuing
                self.continuing = false
                switch result {
                case .success(let snapshot):
                    Feel.commit()
                    self.earliestKeptTurn = earliest
                    self.continueFailed = false
                    self.turnTimes = []
                    self.timing = nil
                    self.watchFights(0)
                    self.mapTool = nil
                    self.snapshot = snapshot
                    self.summary = []
                    self.summaryTurn = snapshot.lastTurn?.turn
                    self.screen = .game
                    // The next New game starts from a new map.
                    self.setup.stale = true
                    self.adviseAfter(snapshot)
                    self.trackAdvisor(snapshot)
                    if let named = expecting, snapshot.turn < named {
                        self.problem = "Your latest save (turn \(named)) could not be opened. Continue opened turn \(snapshot.turn) instead."
                    }
                    done?(nil)
                case .failure(let error):
                    if let done {
                        done(error)
                        Feel.invalid()
                        return
                    }
                    self.problem = error.message
                    if continued {
                        // The save that failed no longer leads: a new game is the way forward.
                        self.continueFailed = true
                        self.refreshSaved()
                    }
                    Feel.invalid()
                }
            }
        }
    }

    /// Live game feedback talks to the game on the engine thread; the counts come back here.
    private func wireFeedback() {
        let engine = self.engine
        let feedback = self.feedback
        feedback.persist = { on in EngineThread.shared.async { engine.setFeedback(on) } }
        feedback.keep = { [weak feedback] line in
            EngineThread.shared.async {
                let notes = engine.addNote(line)
                let last = engine.lastNote()
                DispatchQueue.main.async { feedback?.counted(notes, last: last) }
            }
        }
        feedback.dropLast = { [weak feedback] in
            Feel.commit()
            EngineThread.shared.async {
                let notes = engine.dropLastNote()
                let last = engine.lastNote()
                DispatchQueue.main.async { feedback?.counted(notes, last: last) }
            }
        }
        // Listening that stops by itself is said once, with a warning, in the game's notice line.
        feedback.onStopped = { [weak self] why in
            guard let self, self.screen == .game else { return }
            Feel.warning()
            self.problem = LiveFeedback.notice(for: why)
        }
        feedback.onListening = { [weak self] in
            guard let self, let shown = self.problem else { return }
            if shown == LiveFeedback.stoppedNotice || shown == LiveFeedback.refused { self.problem = nil }
        }
    }

    /// Time the End turn once both the panels and the map show the new turn.
    private func recordTurn() {
        guard let timing, let next = timing.snapshot, let panels = timing.panelsShown, let map = timing.mapShown else {
            return
        }
        self.timing = nil
        let time = TurnTime(
            turn: next.lastTurn?.turn ?? next.turn - 1,
            seconds: max(panels, map) - timing.tapped,
            engineSeconds: (next.lastTurn?.ms?.total ?? 0) / 1000,
            waitSeconds: (next.lastTurn?.ms?.wait ?? 0) / 1000
        )
        turnTimes.append(time)
        NSLog("Turn %d: %.0f ms on screen (engine %.0f ms, waiting for the AI %.0f ms)", time.turn,
              time.seconds * 1000, time.engineSeconds * 1000, time.waitSeconds * 1000)
    }

    /// Say once per game that a turn could not be saved; the game goes on.
    private func saveFailed() {
        guard !toldSaveFailed, screen == .game else { return }
        toldSaveFailed = true
        problem = "This turn could not be saved. Your game goes on."
    }

    func backToTitle() {
        guard !busy else { return }
        Feel.select()
        if isOnline {
            // The end plate's and a fallen empire's Leave game: a host's leaving stops the game for everyone, so it asks.
            if snapshot?.online?.host == true { askEndOnlineGame() } else { leaveOnlineGame() }
            return
        }
        // The title waits for the save of the game just left, so Continue names it from its first frame.
        refreshing = true
        continueFailed = false
        // The game's notices stay with the game.
        problem = nil
        feedback.closed()
        let engine = self.engine
        EngineThread.shared.async {
            // Keep this turn's orders, so Continue comes back to them.
            let kept = engine.autosave()
            engine.endGame()
            DispatchQueue.main.async { [weak self] in
                if !kept { self?.problem = "This turn could not be saved." }
                self?.refreshSaved()
            }
        }
        watchFights(0)
        mapTool = nil
        snapshot = nil
        summary = []
        sidePage = nil
        sideProblem = nil
        screen = .title
    }

    private func refreshSaved() {
        NativeSaves.queue.async {
            let latest = NativeSaves.latest()
            DispatchQueue.main.async { [weak self] in
                self?.saved = latest
                self?.refreshing = false
            }
        }
    }

    // MARK: Online

    /// The game on screen is an online game.
    var isOnline: Bool { snapshot?.online != nil }

    /// Open the online games: the list of games to join, and hosting one.
    func openOnline() {
        guard !busy else { return }
        Feel.select()
        problem = nil
        guard online.start() else {
            problem = "This version of the app cannot play online."
            Feel.invalid()
            return
        }
        screen = .online
    }

    /// Host a saved game with other players, as the web's Multiplayer → Host a saved game: Multiplayer opens with the
    /// save chosen, and its dock hosts it. A save that cannot be hosted is refused there.
    func hostSavedFile(_ data: Data) {
        openOnline(choosing: { $0.chooseSave(data) })
    }

    /// Host the title's saved game with other players (one of the phone's autosaves).
    func hostAutosave(_ save: SaveRecord) {
        openOnline(choosing: { $0.chooseAutosave(save) })
    }

    private func openOnline(choosing choose: (OnlineModel) -> Void) {
        // A game on screen (Account from its menu) is kept with this turn's orders first, as Back to title keeps it.
        if screen == .game, !isOnline { backToTitle() }
        if screen != .online {
            openOnline()
            guard screen == .online else { return }
        }
        choose(online)
    }

    /// Back from the online games to the title: any game room is left.
    /// Its callers fire the haptic (the page's leave control does).
    func closeOnline() {
        let engine = self.engine
        let side = online.side
        online.stop()
        EngineThread.shared.async {
            engine.endGame()
            side.call(["m": "leave"])
            side.close()
        }
        mapTool = nil
        snapshot = nil
        screen = .title
    }

    /// Leave the online game for the list of games: a guest keeps its seat to come back to; the host's leaving
    /// ends the game for everyone.
    /// Its callers fire the haptic (the page's leave control does).
    func leaveOnlineGame() {
        problem = nil
        onlineSeatsOpen = false
        watchPerspectivesOpen = false
        onlineAsk = nil
        sidePage = nil
        sideProblem = nil
        feedback.closed()
        let engine = self.engine
        let side = online.side
        EngineThread.shared.async {
            // The screen lets go of the game before the online object drops it.
            engine.endGame()
            side.call(["m": "leave"])
            side.call(["m": "list", "on": true])
        }
        watchFights(0)
        mapTool = nil
        snapshot = nil
        summary = []
        screen = .online
    }

    /// Ask before ending the game for every player, or before closing a finished one.
    func askEndOnlineGame() {
        onlineAsk = .endGame(over: snapshot?.finished == true)
    }

    /// Ask before taking a player out of the game or the room.
    /// `empire` ("Mongol") is set in a game under way: the dialog says that empire gets no orders.
    func askRemove(seat: Int, name: String, empire: String?) {
        Feel.select()
        onlineAsk = .remove(seat: seat, name: name, empire: empire)
    }

    /// The players page: every seat, Ready or away, and the host's Remove and Open seat.
    func openOnlineSeats() {
        Feel.select()
        onlineSeatsOpen = true
    }

    func closeOnlineSeats() {
        onlineSeatsOpen = false
    }

    /// The host: take a player out of an online game, or open a seat whose player left for someone else.
    /// `name` is the player the host saw there: if someone else has the seat by now, nothing happens.
    func onlineSeat(_ seat: Int, name: String, remove: Bool) {
        Feel.commit()
        online.send(["m": remove ? "remove" : "open_seat", "seat": seat, "name": name])
    }

    /// The online game started (its session, which the online object keeps) or ended for this phone (nil).
    private func wireOnline() {
        let engine = self.engine
        let side = online.side
        side.onGame = { [weak self] client in
            guard client != nil else {
                engine.endGame()
                DispatchQueue.main.async {
                    guard let self, self.screen == .game, self.isOnline else { return }
                    self.watchFights(0)
                    self.mapTool = nil
                    self.snapshot = nil
                    self.summary = []
                    self.onlineSeatsOpen = false
                    self.watchPerspectivesOpen = false
                    self.onlineAsk = nil
                    self.sidePage = nil
                    self.sideProblem = nil
                    self.screen = .online
                }
                return
            }
            let result = engine.adoptOnline(lent: { [weak side] in side?.client }, afterCall: { [weak side] in side?.pump() })
            DispatchQueue.main.async {
                guard let self else { return }
                switch result {
                case .success(let snapshot):
                    // Start, Join or Take seat already gave the haptic.
                    self.problem = nil
                    self.turnTimes = []
                    self.timing = nil
                    self.watchFights(0)
                    self.mapTool = nil
                    self.snapshot = snapshot
                    self.summary = []
                    self.summaryTurn = snapshot.lastTurn?.turn
                    self.screen = .game
                case .failure(let error):
                    self.problem = error.message
                }
            }
        }
        // The host sent a new view, the seats changed, or a forecast came: draw the game again.
        side.onGameChanged = { [weak self] in
            EngineThread.shared.async {
                guard engine.hasGame else { return }
                let result = engine.call(["m": "snapshot"])
                let fights = engine.fightsAhead()
                DispatchQueue.main.async {
                    guard let self, self.screen == .game else { return }
                    if case .success(let next) = result, let before = self.snapshot, next.turn != before.turn {
                        self.watchFights(fights)
                        // After a gap the answer may still carry an older turn, already heard.
                        if next.lastTurn?.turn != before.lastTurn?.turn { Feel.turn(next.lastTurn?.feel ?? []) }
                    }
                    self.apply(result, haptic: false)
                }
            }
        }
    }

    // MARK: Map

    /// The map view's size changed (pixels), or it first got one.
    func mapResized(width: UInt32, height: UInt32, scale: CGFloat) {
        let layer = mapView.metalLayer
        let engine = self.engine
        EngineThread.shared.async { engine.layout(layer: layer, width: width, height: height, scale: scale) }
        mapCovered(cover)
    }

    /// The panels over the map changed: the camera brings a fight into the part they leave clear.
    func mapCovered(_ cover: MapCover) {
        self.cover = cover
        let height = mapView.bounds.height
        guard height > 0 else { return }
        let origin = mapView.convert(CGPoint.zero, to: nil).y
        let top = Float((cover.top - origin) * mapView.contentScaleFactor)
        let foot = Float((origin + height - (cover.foot ?? origin + height)) * mapView.contentScaleFactor)
        let engine = self.engine
        EngineThread.shared.async { engine.cover(top: top, foot: foot) }
    }

    /// Reduce Motion was turned on or off. On, it ends the fights on the map, so what waited for them shows now.
    func reduceMotion(_ on: Bool) {
        still = on
        let engine = self.engine
        EngineThread.shared.async { engine.setStill(on) }
        if on { fightsOver() }
    }

    /// Hold the turn's summary and moments for the `seconds` its fights take. The engine may have counted them just
    /// before Reduce Motion came on: then they no longer play.
    private func watchFights(_ seconds: Double) {
        fightsEnd?.cancel()
        fighting = seconds > 0 && !still
        guard fighting else { return }
        let end = DispatchWorkItem { [weak self] in self?.fightsOver() }
        fightsEnd = end
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: end)
    }

    func fightsOver() {
        guard fighting else { return }
        watchFights(0)
        if let snapshot { showSummary(of: snapshot) }
    }

    /// Pressed on with a moment waiting for the fights: they all play now, and the moment opens. False if none waits.
    private func showWaitingMoment() -> Bool {
        guard fighting, snapshot?.moment != nil else { return false }
        let engine = self.engine
        EngineThread.shared.async { engine.touchMap() }
        fightsOver()
        return true
    }

    func pan(dx: Float, dy: Float) {
        fightsOver()
        let engine = self.engine
        EngineThread.shared.async { engine.pan(dx: dx, dy: dy) }
    }

    func zoom(factor: Float, x: Float, y: Float) {
        fightsOver()
        let engine = self.engine
        EngineThread.shared.async { engine.zoom(factor: factor, x: x, y: y) }
    }

    /// A tap on the map at pixel (x, y): select, preview, or confirm on a second tap on the same target.
    func tap(x: Float, y: Float) { touch("tap", x: x, y: y) }

    /// A long press on the map at pixel (x, y): that tile's card (NativeLook.swift).
    func hold(x: Float, y: Float) { touch("look", x: x, y: y) }

    private func touch(_ request: String, x: Float, y: Float) {
        guard !busy, snapshot != nil else { return }
        fightsOver()
        let engine = self.engine
        // It may still select or preview; it gives no order.
        let settling = isSettling || unanswered > 0
        unanswered += 1
        EngineThread.shared.async {
            let result = engine.touch(request, x: x, y: y, settling: settling)
            DispatchQueue.main.async { [weak self] in
                self?.unanswered -= 1
                if let result { self?.apply(result, haptic: true) }
            }
        }
    }

    // MARK: Orders

    func nextUnit() { send(["m": "next_unit"]) }
    /// Give the previewed order: the one on screen, or nothing happens.
    func confirm(_ preview: Preview) {
        send(["m": "confirm", "unit": Int(preview.unit), "target": ["q": Int(preview.to.q), "r": Int(preview.to.r)],
              "ranged": preview.ranged == true])
    }
    func deselect() { send(["m": "deselect"]) }
    func selectUnit(_ id: UInt32) { send(["m": "select_unit", "unit": Int(id)]) }
    func openProduction(_ city: UInt32) { send(["m": "open_production", "city": Int(city)]) }
    func openResearch() { send(["m": "open_research"]) }
    func closePicker() { send(["m": "close_picker"]) }

    /// Glide the map back to the selected unit.
    func recentre() {
        guard let pos = snapshot?.selected?.pos else { return }
        Feel.select()
        focus(pos)
    }

    /// The turn button: the first decision left (as the web's Next; the session chooses, so that Next reaches every
    /// waiting unit), or End turn. With the only waiting unit already in hand, the map glides back to it.
    func next() {
        guard !isSettling else { return }
        guard let snapshot, let first = snapshot.decisions.first else {
            endTurn()
            return
        }
        let units = snapshot.decisions.filter { $0.kind == "unit" }
        if first.kind == "unit", units.count == 1, snapshot.selected?.isUnit == true, snapshot.selected?.id == first.id {
            // From This turn, the list goes first: the unit is on the map under it.
            if snapshot.turnList?.page != nil { send(["m": "next_decision"]) }
            recentre()
        } else {
            send(["m": "next_decision"])
        }
    }

    func endTurn() {
        // No turn ends under a moment the player has not seen.
        guard !busy, !isSettling, snapshot != nil, !showWaitingMoment() else { return }
        if isOnline {
            // Online, End turn is Ready (again to keep planning): the turn ends when every player is Ready.
            // The state wanted is sent, so a second tap changes nothing.
            let ready = snapshot?.online?.ready != true
            if ready { Feel.ready() } else { Feel.unready() }
            send(["m": "end_turn", "ready": ready])
            return
        }
        busy = true
        timing = TurnTiming(tapped: CACurrentMediaTime())
        Feel.ready()
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.endTurn()
            let fights = engine.fightsAhead()
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.busy = false
                self.watchFights(fights)
                self.apply(result, haptic: false)
                guard case .success(let next) = result else {
                    self.timing = nil
                    return
                }
                Feel.turn(next.lastTurn?.feel ?? [])
                self.timing?.snapshot = next
                // SwiftUI commits the new turn at the end of this pass; it is drawn with the next display refresh.
                DispatchQueue.main.async { [weak self] in
                    self?.timing?.panelsShown = CACurrentMediaTime()
                    self?.recordTurn()
                }
                // The new turn is on screen first; then it is kept, and sent at the web's checkpoints.
                EngineThread.shared.async {
                    let kept = engine.autosave()
                    if kept { NativeAccount.shared.kept(engine.cloudNote()) }
                    engine.queueUpload()
                    let earliest = engine.earliestKeptTurn()
                    DispatchQueue.main.async { [weak self] in
                        self?.earliestKeptTurn = earliest
                        if !kept { self?.saveFailed() }
                    }
                }
            }
        }
    }

    /// The player asks for a tile: glide the map there. Like a drag, it ends the wait for the fights.
    func focus(_ pos: HexPos) {
        fightsOver()
        let engine = self.engine
        // Reduce Motion: the map jumps there instead of gliding.
        let animate = !UIAccessibility.isReduceMotionEnabled
        EngineThread.shared.async {
            engine.touchMap()
            engine.focus(pos, animate: animate)
        }
    }

    /// One request to the session; the answer is drawn. (Also used by the race and diplomacy pages, NativeRivals.swift.)
    /// A tap that gives an order is ignored while the buttons under it have just changed (TapGuard.swift).
    func send(_ request: [String: Any]) {
        if isSettling, TapGuard.givesOrder(request) { return }
        post(request)
    }

    /// A request no tap asked for, or one that may always go.
    private func post(_ request: [String: Any]) {
        guard !busy, snapshot != nil else { return }
        let fallbackSelect = Feel.claimBackTap()
        _ = showWaitingMoment()
        let engine = self.engine
        unanswered += 1
        EngineThread.shared.async {
            let result = engine.call(request)
            DispatchQueue.main.async { [weak self] in
                self?.unanswered -= 1
                self?.apply(result, haptic: true, fallbackSelect: fallbackSelect)
            }
        }
    }

    /// The advisor's poll while its plan is worked out (`adviseAfter`): a snapshot drawn with no haptic or sound,
    /// leaving any problem line as it is.
    func pollAdvice() {
        guard !busy, snapshot != nil else { return }
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.call(["m": "snapshot"])
            DispatchQueue.main.async { [weak self] in self?.apply(result, haptic: false, keepsProblem: true) }
        }
    }

    /// A Settings change for the open game's advisor (`advisor_on`, `advisor_reset`). While a turn resolves it waits
    /// in a queue, never dropped; until the session has answered it, snapshots do not write the advisor's memory
    /// back over what Settings stored.
    func settingsChange(_ request: [String: Any]) {
        guard snapshot != nil else { return }
        settingsQueue.append(request)
        settingsOpen += 1
        sendSettingsChanges()
    }

    private func sendSettingsChanges() {
        guard !settingsQueue.isEmpty else { return }
        guard snapshot != nil else {
            settingsOpen -= settingsQueue.count
            settingsQueue = []
            return
        }
        guard !busy else { return }
        let requests = settingsQueue
        settingsQueue = []
        let engine = self.engine
        EngineThread.shared.async {
            let results = requests.map { engine.call($0) }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.settingsOpen -= requests.count
                if let last = results.last { self.apply(last, haptic: false, keepsProblem: true) }
            }
        }
    }

    private func apply(_ result: Result<Snapshot, EngineError>, haptic: Bool, keepsProblem: Bool = false,
                       fallbackSelect: Bool = false) {
        switch result {
        case .success(let next):
            if haptic { Feel.after(snapshot, next, fallbackSelect: fallbackSelect) }
            if !keepsProblem { problem = nil }
            // The last turn resolved under "End the game for everyone?": its words no longer fit.
            if next.finished, case .endGame(over: false)? = onlineAsk { onlineAsk = nil }
            if let before = snapshot, before.place != next.place { settle() }
            snapshot = next
            showSummary(of: next)
            adviseAfter(next)
            trackAdvisor(next)
            scheduleOnlineWatchStep(next)
        case .failure(let error):
            // A background answer (the advisor's poll, a Settings change) that failed changes nothing on screen.
            if keepsProblem { return }
            // A request the session could not read is a bug, not a refusal: say so rather than fail silently.
            Feel.invalid()
            problem = error.message
        }
    }

    /// Watching an online game this phone moves on, playing: the turn on screen stays its time (its fights, or the
    /// observer's 1x interval), then Ready goes, once a turn.
    private func scheduleOnlineWatchStep(_ next: Snapshot) {
        guard let ms = next.online?.watch?.nextInMs else {
            onlineWatchStep?.work.cancel()
            onlineWatchStep = nil
            return
        }
        guard onlineWatchStep?.turn != next.turn else { return }
        onlineWatchStep?.work.cancel()
        let turn = next.turn
        let work = DispatchWorkItem { [weak self] in
            guard let self, self.snapshot?.turn == turn, self.snapshot?.online?.watch?.nextInMs != nil else { return }
            self.post(["m": "end_turn", "ready": true])
        }
        onlineWatchStep = (turn, work)
        DispatchQueue.main.asyncAfter(deadline: .now() + Double(ms) / 1000, execute: work)
    }

    /// The turn's lines stay 4 seconds, counted from when no game moment covers them.
    private func showSummary(of snapshot: Snapshot) {
        guard !fighting else { return }
        if let last = snapshot.lastTurn, last.turn != summaryTurn {
            summaryTurn = last.turn
            summary = last.lines ?? []
            stripsAt = last.turn.map { StripPlace(turn: $0, next: 0) }
            summaryHide?.cancel()
            summaryHide = nil
        }
        guard !summary.isEmpty, summaryHide == nil, snapshot.moment == nil else { return }
        let hide = DispatchWorkItem { [weak self] in self?.summary = [] }
        summaryHide = hide
        DispatchQueue.main.asyncAfter(deadline: .now() + 4, execute: hide)
    }

    func dismissSummary() {
        summaryHide?.cancel()
        summary = []
    }
}

/// An End turn being timed (`NativeGame.timing`). The map's time is the display refresh its first frame drawn from
/// the new turn is shown at; the panels' is the main thread's next pass after SwiftUI was given the new turn.
private struct TurnTiming {
    let tapped: CFTimeInterval
    var snapshot: Snapshot?
    var panelsShown: CFTimeInterval?
    var mapShown: CFTimeInterval?
}

/// One End turn, timed from the tap to the new turn on screen.
struct TurnTime {
    let turn: Int
    let seconds: Double
    /// The engine's part (`last_turn.ms.total`), and the wait for the AI's plan within it.
    let engineSeconds: Double
    let waitSeconds: Double
}

/// Everything that touches the engine. Used on `EngineThread` only: the session and the map live there.
final class EngineSide: NSObject {
    /// A game this side made and frees.
    private var ownClient: OpaquePointer?
    /// A game being watched (crates/native/src/observer.rs), which this side made and frees.
    private var watcher: OpaquePointer?
    /// The handle of the watched game's view the map shows: a new perspective is shown again.
    private var watchMap: UInt32?
    /// The same for an online game this seat is out of (`online.watch.map`).
    private var onlineWatchMap: UInt32?
    /// An online game's session, which the online object keeps (and may drop): asked for at each use.
    private var lent: (() -> OpaquePointer?)?
    /// Run after each session call of an online game: its orders and Ready go to the host.
    private var afterCall: (() -> Void)?
    private var client: OpaquePointer? {
        if let lent { return lent() }
        return ownClient
    }
    var hasGame: Bool { client != nil }
    /// Read by the map tools (NativeMapTools.swift).
    private(set) var map: OpaquePointer?
    private var link: CADisplayLink?
    private var paused = false
    private var mapFailed = false
    /// Reduce Motion.
    private var still = false
    /// Whether the screens are currently hiding the advisor's tip (and thus the map's advisor ring).
    private var advisorHidden = false
    /// The unit the last snapshot had selected, to tell when the session selects another.
    private var selectedUnit: UInt32?
    /// The city whose Production page was open, to glide to a city when its page opens.
    private var productionCity: UInt32?
    /// A unit to centre the map on once the map exists (a game starts before its screen is laid out).
    private var pendingFocus: HexPos?
    var onMapFailure: ((String) -> Void)?
    /// The display refresh at which the map's first frame drawn after an End turn is shown (`tick`).
    var onTurnShown: ((CFTimeInterval) -> Void)?
    /// What the map asks to hear: its fights, and the land under it.
    var onSounds: ((MapSounds) -> Void)?
    /// The game on the map was let go.
    var onGameEnded: (() -> Void)?
    /// Frames the map had presented when the last End turn changed the game; nil once its first frame is out.
    private var turnPresented: UInt64?
    /// The tile the advisor rings, if any: `tick` says when it is in the lower third of the screen.
    var advisorTile: HexPos? {
        didSet { if advisorTile != oldValue { advisorLow = nil } }
    }
    private var advisorLow: Bool?
    var onAdvisorLow: ((Bool) -> Void)?
    private var layerHeight: Float = 0

    // MARK: Engine

    /// The factions to choose from (`factions` in crates/native/src/lib.rs).
    func factions() -> [FactionChoice] {
        let answer = LegatumEngine.call(#"{"m":"factions"}"#)
        return (try? SnapshotDecoder.decode([FactionChoice].self, from: answer).get()) ?? []
    }

    /// Start the game `setup` (GameSetup JSON from the New game page's lobby) describes.
    func startGame(setup: String) -> Result<Snapshot, EngineError> {
        endGame()
        var error: UnsafeMutablePointer<CChar>?
        let created = setup.withCString { legatum_client_new($0, &error) }
        guard let made = created else {
            var reason = "The game could not start."
            if let error {
                reason = String(cString: error)
                legatum_engine_free(error)
            }
            return .failure(EngineError(reason))
        }
        return adopt(made)
    }

    /// Watch the game `setup` (GameSetup JSON with every seat AI) describes.
    func startWatching(setup: String) -> Result<WatchSnapshot, EngineError> {
        endGame()
        var error: UnsafeMutablePointer<CChar>?
        let created = setup.withCString { legatum_observer_new($0, &error) }
        guard let made = created else {
            // The engine's reason names the setup: it goes to the log, and the player gets a plain sentence.
            if let error {
                NSLog("Watch: %@", String(cString: error))
                legatum_engine_free(error)
            }
            return .failure(EngineError("The game could not start."))
        }
        watcher = made
        return watchCall(["m": "still", "on": still])
    }

    /// One request to the watched game; the map shows its view again when the perspective changed.
    func watchCall(_ request: [String: Any]) -> Result<WatchSnapshot, EngineError> {
        guard let watcher else { return .failure(EngineError("There is no game open.")) }
        guard let text = Self.json(request),
              let answer = text.withCString({ legatum_observer_call(watcher, $0) }) else {
            return .failure(EngineError("The game stopped working."))
        }
        let reply = String(cString: answer)
        legatum_engine_free(answer)
        let result = SnapshotDecoder.decode(WatchSnapshot.self, from: reply)
        if case .success(let watch) = result, watch.map != watchMap {
            watchMap = watch.map
            showGame()
        }
        return result
    }

    /// Continue the newest saved game in `NativeSaves.folder`, at its newest turn that loads.
    func continueGame() -> Result<Snapshot, EngineError> {
        endGame()
        var error: UnsafeMutablePointer<CChar>?
        let made = NativeSaves.folder.path.withCString { legatum_client_continue($0, &error) }
        guard let made else {
            // The engine's reason names files and formats: it goes to the log, and the player gets a plain sentence.
            if let error {
                NSLog("Continue failed: %@", String(cString: error))
                legatum_engine_free(error)
            }
            return .failure(EngineError("The saved game could not be opened."))
        }
        return adopt(made)
    }

    /// Show an online game's session (`legatum_online_client`), lent by the online object.
    func adoptOnline(lent: @escaping () -> OpaquePointer?, afterCall: @escaping () -> Void) -> Result<Snapshot, EngineError> {
        endGame()
        self.lent = lent
        self.afterCall = afterCall
        showGame()
        return call(["m": "snapshot"])
    }

    /// This game's kept turns before this one ("Load an earlier turn"), or nil if they could not be read.
    func earlierTurns() -> EarlierTurnsList? {
        guard let client else { return nil }
        let offset = Int32(TimeZone.current.secondsFromGMT())
        guard let answer = NativeSaves.folder.path.withCString({
            legatum_client_earlier_turns(client, $0, NativeSaves.nowMs, offset)
        }) else { return nil }
        defer { legatum_engine_free(answer) }
        return try? JSONDecoder().decode(EarlierTurnsList.self, from: Data(String(cString: answer).utf8))
    }

    /// The earliest kept turn before this one (0 if there is none), or nil if the saves could not be read.
    func earliestKeptTurn() -> Int? {
        guard let list = earlierTurns() else { return nil }
        return list.turns.map(\.turn).min() ?? 0
    }

    /// Go back to the start of this game's kept turn `turn`; this game stays open if that fails.
    func loadEarlier(turn: Int) -> Result<Snapshot, EngineError> {
        guard let client, turn > 0 else { return .failure(EngineError("There is no game open.")) }
        var error: UnsafeMutablePointer<CChar>?
        let made = NativeSaves.folder.path.withCString {
            legatum_client_load_earlier(client, $0, UInt32(turn), NativeSaves.nowMs, &error)
        }
        return replace(with: made, error: error, fallback: "Turn \(turn) could not be opened. Choose another turn.")
    }

    /// Open a save file's bytes in place of any game open (kept first in the autosaves); it stays if that fails.
    func openFile(_ data: Data) -> Result<Snapshot, EngineError> {
        var error: UnsafeMutablePointer<CChar>?
        let made = data.withUnsafeBytes { bytes in
            legatum_client_open_file(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &error)
        }
        if made != nil { _ = autosave() }
        return replace(with: made, error: error, fallback: "This file could not be opened.")
    }

    /// Open a downloaded synced game under its campaign id in place of any game open, as `openFile`.
    func openSynced(_ data: Data, campaign: String) -> Result<Snapshot, EngineError> {
        var error: UnsafeMutablePointer<CChar>?
        let made = data.withUnsafeBytes { bytes in
            campaign.withCString {
                legatum_client_open_synced(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, $0, &error)
            }
        }
        if made != nil { _ = autosave() }
        return replace(with: made, error: error, fallback: "Your synced game could not be read. Try the device you last played it on.")
    }

    /// What to tell the synced games now that this game is kept (`NativeAccount.kept`).
    func cloudNote() -> String? {
        guard let client, let text = legatum_client_cloud_note(client) else { return nil }
        defer { legatum_engine_free(text) }
        return String(cString: text)
    }

    /// The game as save-file text (the web's `legatum-save` envelope, this turn's orders included).
    func saveText() -> String? {
        guard let client, let text = legatum_client_save(client, NativeSaves.nowMs) else { return nil }
        defer { legatum_engine_free(text) }
        return String(cString: text)
    }

    /// Put a newly made session in place of the open game, or say why there is none (the engine's words are the
    /// player's here: `savefile.rs`).
    private func replace(with made: OpaquePointer?, error: UnsafeMutablePointer<CChar>?,
                         fallback: String) -> Result<Snapshot, EngineError> {
        var reason = fallback
        if let error {
            reason = String(cString: error)
            legatum_engine_free(error)
        }
        guard let made else { return .failure(EngineError(reason)) }
        endGame()
        return adopt(made)
    }

    private func adopt(_ made: OpaquePointer) -> Result<Snapshot, EngineError> {
        ownClient = made
        // The AI plans its turn on a background thread while the player plans (on by default; asked for anyway).
        _ = call(["m": "plan_ahead", "on": true])
        // The advisor remembers what this player has learned, across games.
        _ = call(["m": "advisor_memory", "memory": AdvisorStore.load()])
        showGame()
        // Start with the first unit waiting for orders selected, and the map on it.
        return call(["m": "next_unit"])
    }

    /// Keep this moment, this turn's orders included, in the app's autosaves (crates/native/src/saves.rs). False if
    /// it could not be kept (true with no game open: there is nothing to keep).
    func autosave() -> Bool {
        guard let client else { return true }
        return NativeSaves.folder.path.withCString { legatum_client_autosave(client, $0, NativeSaves.nowMs) } == 1
    }

    /// Queue this moment's record for upload when it is a checkpoint (`NativeUploads`), and start sending.
    func queueUpload() {
        guard let client, NativeUploads.enabled else { return }
        let queued = NativeUploads.folder.path.withCString { legatum_client_queue_upload(client, $0) }
        if queued == 1 { NativeUploads.flush() }
    }

    /// Whether live game feedback is on for this game, how many notes it has, and the last one's text.
    func feedbackState() -> (on: Bool, notes: Int, last: String?) {
        guard let client else { return (false, 0, nil) }
        let on = legatum_client_feedback(client, -1) == 1
        return (on, Int(legatum_client_add_note(client, nil, NativeSaves.nowMs)), lastNote())
    }

    /// The last note's text, if the game has one.
    func lastNote() -> String? {
        guard let client, let text = legatum_client_last_note(client) else { return nil }
        defer { legatum_engine_free(text) }
        return String(cString: text)
    }

    func setFeedback(_ on: Bool) {
        guard let client else { return }
        _ = legatum_client_feedback(client, on ? 1 : 0)
    }

    /// Keep one spoken note; returns how many the game has.
    func addNote(_ text: String) -> Int {
        guard let client else { return 0 }
        return Int(text.withCString { legatum_client_add_note(client, $0, NativeSaves.nowMs) })
    }

    func dropLastNote() -> Int {
        guard let client else { return 0 }
        return Int(legatum_client_drop_last_note(client))
    }

    func endGame() {
        // An online game's session is the online object's to free.
        if let ownClient { legatum_client_free(ownClient) }
        ownClient = nil
        if let watcher { legatum_observer_free(watcher) }
        watcher = nil
        watchMap = nil
        onlineWatchMap = nil
        lent = nil
        afterCall = nil
        selectedUnit = nil
        productionCity = nil
        pendingFocus = nil
        onGameEnded?()
    }

    /// One request to the session; the map is centred on a unit the session selected by itself.
    func call(_ request: [String: Any], tapped: HexPos? = nil) -> Result<Snapshot, EngineError> {
        guard let client else { return .failure(EngineError("There is no game open.")) }
        guard let text = Self.json(request) else { return .failure(EngineError("The game stopped working.")) }
        guard let answer = text.withCString({ legatum_client_call(client, $0) }) else {
            return .failure(EngineError("The game stopped working."))
        }
        let reply = String(cString: answer)
        legatum_engine_free(answer)
        afterCall?()
        let result = SnapshotDecoder.decode(Snapshot.self, from: reply)
        if case .success(let snapshot) = result {
            follow(snapshot, tapped: tapped)
        }
        return result
    }

    func endTurn() -> Result<Snapshot, EngineError> {
        let ended = call(["m": "end_turn"])
        // Any frame presented from here on looks for the change first, so it shows the new turn.
        if case .success = ended, let map { turnPresented = legatum_map_presented(map) }
        guard case .success(let snapshot) = ended, !snapshot.finished, !snapshot.unitsNeedingOrders.isEmpty else {
            return ended
        }
        // The new turn opens on the first unit waiting for orders, as the web's Next does.
        if case .success(let next) = call(["m": "next_unit"]) {
            // Keep the resolved turn's lines: they are on every snapshot until the next End turn.
            return .success(next)
        }
        return ended
    }

    /// A tap ("tap") or a long press ("look") at pixel (x, y): nil if it missed the map.
    func touch(_ request: String, x: Float, y: Float, settling: Bool) -> Result<Snapshot, EngineError>? {
        guard let map, client != nil else { return nil }
        legatum_map_touch(map)
        var q: Int32 = 0
        var r: Int32 = 0
        let found = request == "tap" ? legatum_map_tap(map, x, y, &q, &r) : legatum_map_pick(map, x, y, &q, &r)
        guard found != 0 else { return nil }
        let hex = HexPos(q: q, r: r)
        return call(["m": request, "hex": ["q": Int(q), "r": Int(r)], "settling": settling], tapped: hex)
    }

    /// Centre the map on a unit the session selected by itself (Next unit, the next unit after an order, a new
    /// turn), not on one the player just tapped where it stands.
    private func follow(_ snapshot: Snapshot, tapped: HexPos?) {
        // Watching an online game through other eyes: the map shows the new view, on that empire's capital.
        if let shown = snapshot.online?.watch?.map {
            if let before = onlineWatchMap, before != shown { showGame() }
            onlineWatchMap = shown
        }
        // A city's Production page opened (from the turn button, say): the map behind it shows that city.
        let city = snapshot.productionPage?.city
        if let id = city, id != productionCity, let pos = snapshot.cities.first(where: { $0.id == id })?.pos {
            focus(pos)
        }
        productionCity = city
        let selected = snapshot.selected.flatMap { $0.isUnit ? $0 : nil }
        defer { selectedUnit = selected?.id }
        guard let unit = selected, unit.id != selectedUnit, unit.pos != tapped else { return }
        focus(unit.pos)
    }

    func focus(_ hex: HexPos, animate: Bool = true) {
        if let map {
            legatum_map_focus(map, hex.q, hex.r, animate ? 1 : 0)
        } else {
            pendingFocus = hex
        }
    }

    // MARK: Map

    func layout(layer: CAMetalLayer, width: UInt32, height: UInt32, scale: CGFloat) {
        layerHeight = Float(height)
        if let map {
            legatum_map_resize(map, width, height)
            return
        }
        guard !mapFailed else { return }
        let pointer = Unmanaged.passUnretained(layer).toOpaque()
        guard let made = legatum_map_new(pointer, width, height) else {
            mapFailed = true
            onMapFailure?("The map needs a graphics chip this phone does not have.")
            return
        }
        map = made
        legatum_map_set_still(made, still ? 1 : 0)
        legatum_map_set_advisor_hidden(made, advisorHidden ? 1 : 0)
        // The web build's own paintings, bundled with the app (Capacitor copies app/dist to public/).
        if let web = Bundle.main.url(forResource: "public", withExtension: nil) {
            _ = legatum_map_set_art(made, web.appendingPathComponent("terrain").path, Double(scale))
        }
        showGame()
        let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.isPaused = paused
        link.add(to: RunLoop.current, forMode: .default)
        self.link = link
    }

    /// Show the session's game, if there is a map and a game.
    private func showGame() {
        guard let map, client != nil || watcher != nil else { return }
        _ = legatum_map_show(map, UInt32(LEGATUM_CLIENT_OWNER))
        if let hex = pendingFocus {
            legatum_map_focus(map, hex.q, hex.r, 0)
            pendingFocus = nil
        }
    }

    /// The panels cover `top` and `foot` pixels of the map.
    func cover(top: Float, foot: Float) {
        guard let map else { return }
        legatum_map_cover(map, top, foot)
    }

    /// Right after a turn ends: how many seconds more its fights play one after another, 0 if none do.
    func fightsAhead() -> Double {
        guard let map else { return 0 }
        return legatum_map_fights(map)
    }

    /// Every fight still waiting its turn plays now.
    func touchMap() {
        guard let map else { return }
        legatum_map_touch(map)
    }

    func pan(dx: Float, dy: Float) {
        guard let map else { return }
        legatum_map_pan(map, dx, dy)
    }

    func zoom(factor: Float, x: Float, y: Float) {
        guard let map else { return }
        legatum_map_zoom(map, factor, x, y)
    }

    /// Reduce Motion: the map shows how the turn's fights ended, with no motion, and its camera jumps.
    func setStill(_ still: Bool) {
        self.still = still
        if watcher != nil { _ = watchCall(["m": "still", "on": still]) }
        guard let map else { return }
        legatum_map_set_still(map, still ? 1 : 0)
    }

    /// Hide or restore the map's advisor ring to match `NativeGame.advice`.
    func setAdvisorHidden(_ hidden: Bool) {
        advisorHidden = hidden
        guard let map else { return }
        legatum_map_set_advisor_hidden(map, hidden ? 1 : 0)
    }

    func setPaused(_ paused: Bool) {
        self.paused = paused
        link?.isPaused = paused
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let map, client != nil || watcher != nil, legatum_map_showing(map) != 0 else { return }
        // The readout (frames per second and frame times) is for the test screen; PR 7 measures turn times.
        _ = legatum_map_frame(map, link.timestamp)
        if let told = legatum_map_sounds(map),
           let sounds = try? JSONDecoder().decode(MapSounds.self, from: Data(String(cString: told).utf8)) {
            onSounds?(sounds)
        }
        if let before = turnPresented, legatum_map_presented(map) > before {
            turnPresented = nil
            onTurnShown?(link.targetTimestamp)
        }
        placeAdvisor(map)
    }

    /// Say when the advisor's tile crosses into the screen's lower third (or there is no tile any more).
    private func placeAdvisor(_ map: OpaquePointer) {
        var low = false
        if let tile = advisorTile, layerHeight > 0 {
            var x: Float = 0
            var y: Float = 0
            guard legatum_map_place(map, tile.q, tile.r, &x, &y) != 0 else { return }
            low = y > layerHeight * 2 / 3
        }
        if low != advisorLow {
            advisorLow = low
            onAdvisorLow?(low)
        }
    }

    /// Your people's seal as a template image, written once per people and size (`legatum_client_seal`).
    func seal(faction: String, px: UInt32) -> UIImage? {
        guard let client, let web = Bundle.main.url(forResource: "public", withExtension: nil) else { return nil }
        let out = FileManager.default.temporaryDirectory.appendingPathComponent("seal-\(faction)-\(px).png")
        if !FileManager.default.fileExists(atPath: out.path) {
            let terrain = web.appendingPathComponent("terrain").path
            let made = terrain.withCString { dir in
                out.path.withCString { path in legatum_client_seal(client, dir, px, path) }
            }
            guard made == 1 else { return nil }
        }
        return UIImage(contentsOfFile: out.path)?.withRenderingMode(.alwaysTemplate)
    }

    func close() {
        link?.invalidate()
        link = nil
        endGame()
        if let map { legatum_map_free(map) }
        map = nil
    }

    static func json(_ object: [String: Any]) -> String? {
        guard let data = try? JSONSerialization.data(withJSONObject: object) else { return nil }
        return String(data: data, encoding: .utf8)
    }
}

// MARK: Watching

extension NativeGame {
    /// Watch the game the New game page describes (every empire AI) on the observer screen.
    func startWatching(setup json: String) {
        guard !busy, !refreshing else { return }
        busy = true
        problem = nil
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.startWatching(setup: json)
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.busy = false
                switch result {
                case .success(let next):
                    Feel.commit()
                    self.watchFights(0)
                    self.mapTool = nil
                    self.snapshot = nil
                    self.summary = []
                    self.watchPerspectivesOpen = false
                    self.watch = next
                    self.screen = .watch
                    // The next New game starts from a new map.
                    self.setup.stale = true
                    self.scheduleWatchStep(next)
                case .failure(let error):
                    self.problem = error.message
                    Feel.invalid()
                }
            }
        }
    }

    /// One request to the watched game (play, step, back, speed, perspective); the answer is drawn.
    func watchSend(_ request: [String: Any]) {
        guard watch != nil else { return }
        let method = request["m"] as? String
        if method == "back" || (method == "speed" && watch?.nextSpeed == "8×") {
            Feel.stopTurn()
        }
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.watchCall(request)
            DispatchQueue.main.async { [weak self] in self?.applyWatch(result, method: method) }
        }
    }

    private func applyWatch(_ result: Result<WatchSnapshot, EngineError>, method: String?) {
        guard screen == .watch else { return }
        switch result {
        case .success(let next):
            let before = watch
            problem = nil
            watch = next
            if let feel = next.feel, !feel.isEmpty {
                Feel.turn(feel)
            } else if method == "back"
                || next.speed == "8×"
                || before?.turn != next.turn
                || before?.map != next.map
                || before?.finished != next.finished {
                Feel.stopTurn()
            }
            scheduleWatchStep(next)
        case .failure(let error):
            // A request the session could not read is a bug, not a refusal: say so, and stop playing.
            watchTimer?.cancel()
            watchTimer = nil
            Feel.stopTurn()
            Feel.invalid()
            NSLog("Watch: %@", error.message)
            problem = "The game stopped working."
        }
    }

    /// While playing, ask for the next turn once this one has had its time (the session says how long).
    private func scheduleWatchStep(_ watch: WatchSnapshot) {
        watchTimer?.cancel()
        watchTimer = nil
        guard watch.playing, let ms = watch.nextInMs else { return }
        let step = DispatchWorkItem { [weak self] in self?.watchSend(["m": "step"]) }
        watchTimer = step
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms), execute: step)
    }

    /// Stop watching: the game closes and the title opens.
    func stopWatching() {
        Feel.stopTurn()
        Feel.select()
        watchTimer?.cancel()
        watchTimer = nil
        let engine = self.engine
        EngineThread.shared.async { engine.endGame() }
        watch = nil
        watchPerspectivesOpen = false
        problem = nil
        screen = .title
    }
}
