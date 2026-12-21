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
        case game
    }

    @Published private(set) var screen: Screen = .title
    @Published private(set) var factions: [FactionChoice] = []
    @Published var faction: String = "Switzerland"
    @Published private(set) var snapshot: Snapshot?
    /// A turn is resolving, or a game is starting: buttons wait.
    @Published private(set) var busy = false
    /// The last resolved turn's lines, shown for a moment.
    @Published private(set) var summary: [String] = []
    /// Why starting a game failed, on the title.
    @Published private(set) var problem: String?

    /// The map view the engine draws into. It lives as long as the model, so its Metal layer outlives the map.
    let mapView: GameMapView
    private let engine = EngineSide()
    /// Asks the scene to go back to the classic (web) screens; the reason is shown there when the native side failed.
    let onClassic: (String?) -> Void
    private var summaryTurn: Int?
    private var summaryHide: DispatchWorkItem?
    private var observers: [NSObjectProtocol] = []

    init(onClassic: @escaping (String?) -> Void) {
        self.onClassic = onClassic
        mapView = GameMapView()
        mapView.game = self
        let engine = self.engine
        engine.onMapFailure = { [weak self] reason in
            DispatchQueue.main.async { self?.onClassic(reason) }
        }
        EngineThread.shared.async {
            let choices = engine.factions()
            DispatchQueue.main.async { [weak self] in
                self?.factions = choices
            }
        }
        // No GPU work while the app is in the background.
        let center = NotificationCenter.default
        observers.append(center.addObserver(forName: UIApplication.willResignActiveNotification, object: nil, queue: .main) { _ in
            EngineThread.shared.async { engine.setPaused(true) }
        })
        observers.append(center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
            EngineThread.shared.async { engine.setPaused(false) }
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

    // MARK: Title

    func newGame() {
        guard !busy else { return }
        busy = true
        problem = nil
        Feel.commit()
        let faction = self.faction
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.startGame(faction: faction)
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.busy = false
                switch result {
                case .success(let snapshot):
                    self.snapshot = snapshot
                    self.summary = []
                    self.summaryTurn = snapshot.lastTurn?.turn
                    self.screen = .game
                case .failure(let error):
                    self.problem = error.message
                    Feel.invalid()
                }
            }
        }
    }

    func backToTitle() {
        guard !busy else { return }
        Feel.select()
        let engine = self.engine
        EngineThread.shared.async { engine.endGame() }
        snapshot = nil
        summary = []
        screen = .title
    }

    // MARK: Map

    /// The map view's size changed (pixels), or it first got one.
    func mapResized(width: UInt32, height: UInt32, scale: CGFloat) {
        let layer = mapView.metalLayer
        let engine = self.engine
        EngineThread.shared.async { engine.layout(layer: layer, width: width, height: height, scale: scale) }
    }

    func pan(dx: Float, dy: Float) {
        let engine = self.engine
        EngineThread.shared.async { engine.pan(dx: dx, dy: dy) }
    }

    func zoom(factor: Float, x: Float, y: Float) {
        let engine = self.engine
        EngineThread.shared.async { engine.zoom(factor: factor, x: x, y: y) }
    }

    /// A tap on the map at pixel (x, y): select, preview, or confirm on a second tap on the same target.
    func tap(x: Float, y: Float) {
        guard !busy, snapshot != nil else { return }
        let engine = self.engine
        EngineThread.shared.async {
            guard let result = engine.tap(x: x, y: y) else { return }
            DispatchQueue.main.async { [weak self] in self?.apply(result, haptic: true) }
        }
    }

    // MARK: Orders

    func found() { send(["m": "found"]) }
    func skip() { send(["m": "skip"]) }
    func sleep() { send(["m": "sleep"]) }
    func cancelOrder() { send(["m": "cancel_order"]) }
    func nextUnit() { send(["m": "next_unit"]) }
    func confirm() { send(["m": "confirm"]) }
    func deselect() { send(["m": "deselect"]) }
    func selectUnit(_ id: UInt32) { send(["m": "select_unit", "unit": Int(id)]) }
    func openProduction(_ city: UInt32) { send(["m": "open_production", "city": Int(city)]) }
    func openResearch() { send(["m": "open_research"]) }
    func closePicker() { send(["m": "close_picker"]) }

    /// Glide the map back to the selected unit.
    func recentre() {
        guard let pos = snapshot?.selected?.pos else { return }
        Feel.select()
        let engine = self.engine
        EngineThread.shared.async { engine.focus(pos) }
    }

    /// Choose a picker row: build it first in the picker's city, or research it next.
    func choose(_ row: PickerRow, in picker: PickerSnapshot) {
        if picker.isResearch {
            send(["m": "research", "tech": row.item.any])
        } else if let city = picker.city {
            send(["m": "build", "city": Int(city), "item": row.item.any])
        }
    }

    /// The turn button: the first decision left (as the web's Next), or End turn.
    func next() {
        guard let first = snapshot?.decisions.first else {
            endTurn()
            return
        }
        switch first.kind {
        case "city": if let id = first.id { openProduction(id) }
        case "research": openResearch()
        default:
            let inHand = snapshot?.selected?.isUnit == true && snapshot?.selected?.id == first.id
            if let id = first.id, !inHand {
                selectUnit(id)
            } else if (snapshot?.decisions.filter { $0.kind == "unit" }.count ?? 0) > 1 {
                // The first unit waiting is already in hand: go on to the next one, never re-select it.
                nextUnit()
            } else {
                // It is the only one left: show it again, as Civ's "Unit needs orders" does.
                recentre()
            }
        }
    }

    func endTurn() {
        guard !busy, snapshot != nil else { return }
        busy = true
        Feel.ready()
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.endTurn()
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.busy = false
                self.apply(result, haptic: false)
                if case .success = result { Feel.turnResolved() }
            }
        }
    }

    private func send(_ request: [String: Any]) {
        guard !busy, snapshot != nil else { return }
        let engine = self.engine
        EngineThread.shared.async {
            let result = engine.call(request)
            DispatchQueue.main.async { [weak self] in self?.apply(result, haptic: true) }
        }
    }

    private func apply(_ result: Result<Snapshot, EngineError>, haptic: Bool) {
        switch result {
        case .success(let next):
            if haptic { Feel.after(snapshot, next) }
            problem = nil
            snapshot = next
            showSummary(of: next)
        case .failure(let error):
            // A request the session could not read is a bug, not a refusal: say so rather than fail silently.
            Feel.invalid()
            problem = error.message
        }
    }

    private func showSummary(of snapshot: Snapshot) {
        guard let last = snapshot.lastTurn, last.turn != summaryTurn else { return }
        summaryTurn = last.turn
        summary = last.lines ?? []
        summaryHide?.cancel()
        let hide = DispatchWorkItem { [weak self] in self?.summary = [] }
        summaryHide = hide
        DispatchQueue.main.asyncAfter(deadline: .now() + 4, execute: hide)
    }

    func dismissSummary() {
        summaryHide?.cancel()
        summary = []
    }
}

/// Everything that touches the engine. Used on `EngineThread` only: the session and the map live there.
final class EngineSide: NSObject {
    private var client: OpaquePointer?
    private var map: OpaquePointer?
    private var link: CADisplayLink?
    private var paused = false
    private var mapFailed = false
    /// The unit the last snapshot had selected, to tell when the session selects another.
    private var selectedUnit: UInt32?
    /// The city whose production picker was open, to glide to a city when its picker opens.
    private var pickerCity: UInt32?
    /// A unit to centre the map on once the map exists (a game starts before its screen is laid out).
    private var pendingFocus: HexPos?
    var onMapFailure: ((String) -> Void)?

    // MARK: Engine

    /// The factions to choose from (`factions` in crates/native/src/lib.rs).
    func factions() -> [FactionChoice] {
        let answer = LegatumEngine.call(#"{"m":"factions"}"#)
        return (try? SnapshotDecoder.decode([FactionChoice].self, from: answer).get()) ?? []
    }

    /// Start a game like the web's quick start for one player, as `faction`, with a new seed.
    func startGame(faction: String) -> Result<Snapshot, EngineError> {
        let seed = String(UInt64.random(in: 1...UInt64.max))
        guard let request = Self.json(["m": "solo_setup", "a": [seed, faction]]) else {
            return .failure(EngineError("The game could not be set up."))
        }
        let setup: String
        switch SnapshotDecoder.decode(String.self, from: LegatumEngine.call(request)) {
        case .success(let text): setup = text
        case .failure(let reason): return .failure(reason)
        }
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
        client = made
        // The AI plans its turn on a background thread while the player plans (on by default; asked for anyway).
        _ = call(["m": "plan_ahead", "on": true])
        showGame()
        // Start with the first unit waiting for orders selected, and the map on it.
        return call(["m": "next_unit"])
    }

    func endGame() {
        if let client { legatum_client_free(client) }
        client = nil
        selectedUnit = nil
        pickerCity = nil
        pendingFocus = nil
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
        let result = SnapshotDecoder.decode(Snapshot.self, from: reply)
        if case .success(let snapshot) = result {
            follow(snapshot, tapped: tapped)
        }
        return result
    }

    func endTurn() -> Result<Snapshot, EngineError> {
        let ended = call(["m": "end_turn"])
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

    /// A tap at pixel (x, y): nil if it missed the map.
    func tap(x: Float, y: Float) -> Result<Snapshot, EngineError>? {
        guard let map, client != nil else { return nil }
        var q: Int32 = 0
        var r: Int32 = 0
        guard legatum_map_pick(map, x, y, &q, &r) != 0 else { return nil }
        let hex = HexPos(q: q, r: r)
        return call(["m": "tap", "hex": ["q": Int(q), "r": Int(r)]], tapped: hex)
    }

    /// Centre the map on a unit the session selected by itself (Next unit, the next unit after an order, a new
    /// turn), not on one the player just tapped where it stands.
    private func follow(_ snapshot: Snapshot, tapped: HexPos?) {
        // A city's production picker opened (from the turn button, say): show the city it is for.
        let city = snapshot.picker.flatMap { $0.isResearch ? nil : $0.city }
        if let id = city, id != pickerCity, let pos = snapshot.cities.first(where: { $0.id == id })?.pos {
            focus(pos)
        }
        pickerCity = city
        let selected = snapshot.selected.flatMap { $0.isUnit ? $0 : nil }
        defer { selectedUnit = selected?.id }
        guard let unit = selected, unit.id != selectedUnit, unit.pos != tapped else { return }
        focus(unit.pos)
    }

    func focus(_ hex: HexPos) {
        if let map {
            legatum_map_focus(map, hex.q, hex.r, 1)
        } else {
            pendingFocus = hex
        }
    }

    // MARK: Map

    func layout(layer: CAMetalLayer, width: UInt32, height: UInt32, scale: CGFloat) {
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
        guard let map, client != nil else { return }
        _ = legatum_map_show(map, UInt32(LEGATUM_CLIENT_OWNER))
        if let hex = pendingFocus {
            legatum_map_focus(map, hex.q, hex.r, 0)
            pendingFocus = nil
        }
    }

    func pan(dx: Float, dy: Float) {
        guard let map else { return }
        legatum_map_pan(map, dx, dy)
    }

    func zoom(factor: Float, x: Float, y: Float) {
        guard let map else { return }
        legatum_map_zoom(map, factor, x, y)
    }

    func setPaused(_ paused: Bool) {
        self.paused = paused
        link?.isPaused = paused
    }

    @objc private func tick(_ link: CADisplayLink) {
        guard let map, client != nil, legatum_map_showing(map) != 0 else { return }
        // The readout (frames per second and frame times) is for the test screen; PR 7 measures turn times.
        _ = legatum_map_frame(map, link.timestamp)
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
