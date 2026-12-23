import Foundation
import LegatumEngineC
import QuartzCore

// Online games on the native screens (plans/native-client.md, Phase 2b; crates/native/src/online.rs). Rust keeps the
// lobby, the room, the seats and the protocol; this file only moves bytes (one WebSocket, a few web requests), keeps
// the player's name and held seat between launches, and hands the views to the screens (OnlineScreens.swift).

// MARK: What Rust answers

/// What the online screens draw (`OnlineView`), and the socket and web requests Rust wants.
struct OnlineView: Decodable {
    /// "home", "room", "joining" or "game".
    let screen: String
    let name: String
    let code: String
    let codeProblem: String?
    let games: OnlineGames
    let hostLine: String
    let hostBusy: Bool
    /// Hosting again would be refused the same way: Host a game waits.
    let hostBlocked: Bool
    /// A muted status line for the dock (never a refusal).
    let note: String?
    let hostLeads: Bool
    /// The saved game chosen to host ("Switzerland & Byzantium · Turn 40"): the dock says Host this save.
    let hostSave: String?
    let room: OnlineRoom?
    let connection: String?
    let notice: String?
    let ended: String?
    let socket: OnlineSocketWant?
    let http: [OnlineHttpWant]
    let gameVersion: UInt64
    let kept: OnlineKeptSeat?
}

struct OnlineGames: Decodable {
    /// "loading", "ready" or "failed".
    let state: String
    let rows: [OnlineGameRow]
}

struct OnlineGameRow: Decodable, Identifiable {
    let room: String
    let name: String
    let line: String
    let note: String?
    let locked: Bool
    let playing: Bool
    let full: Bool
    let canJoin: Bool
    let verb: String
    let joining: Bool
    var id: String { room }
}

struct OnlineRoom: Decodable {
    let title: String
    let host: Bool
    let inviteCode: String?
    let seats: [OnlineRoomSeat]
    let settingsLine: String
    let mapSize: String?
    let level: String?
    let canAdd: Bool
    let startProblem: String?
    let startLine: String
    let mySeat: Int?
    let myReady: Bool
    let myPeople: String?
    let readySub: String
    let leaveNote: String?
    let needCode: Bool
    let codeWrong: Bool
    let codeHint: String
    let gameSeats: [OnlineGameSeat]?
    let waiting: String?
}

struct OnlineRoomSeat: Decodable, Identifiable {
    let index: Int
    let title: String
    let who: String
    let team: String
    let teamId: Int
    /// "you", "human", "ai" or "closed".
    let kind: String
    let faction: String?
    let ready: Bool
    let mine: Bool
    let open: Bool
    let canTake: Bool
    let canRemove: Bool
    let canOpen: Bool
    let occupant: String?
    var id: Int { index }
}

struct OnlineGameSeat: Decodable, Identifiable {
    let seat: Int
    let name: String
    let people: String
    /// "Mongol", "Swiss": the singular word for the seat ("Take the Mongol seat").
    let peopleAdjective: String
    var id: Int { seat }
}

struct OnlineSocketWant: Decodable, Equatable {
    let gen: UInt32
    let url: String
    let binary: Bool
}

struct OnlineHttpWant: Decodable {
    let id: UInt32
    let method: String
    let url: String
    let body: String?
}

struct OnlineKeptSeat: Codable, Equatable {
    let room: String
    let seat: Int
    let name: String
    let token: String
}

/// The seats and Ready on the game screen (`online` in the session's snapshot).
struct OnlineTurnStatus: Decodable {
    let seats: [OnlineSeatLine]
    let ready: Bool
    let waitingFor: [String]
    let away: String?
    let awayNames: [String]
    /// "connecting", "open", "reconnecting", "closed" or "taken".
    let connection: String
    let host: Bool
    let secondsLeft: Int?
    /// This seat's empire is out of the game: the watch screen (NativeOnlineWatch.swift).
    let watch: OnlineWatchStatus?
}

/// An online game this seat's empire is out of (`OnlineWatch` in crates/native/src/online.rs).
struct OnlineWatchStatus: Decodable {
    /// The turn the map shows (a finished game's: the one it ended on).
    let turn: Int
    let endLine: String?
    let leaders: [WatchLeader]
    /// Whose eyes the map is seen through, and every choice: none until the whole team is out.
    let perspective: WatchPerspective?
    let perspectives: [WatchPerspective]
    /// This phone moves the game on: every human empire has fallen and it is the first connected seat.
    let paces: Bool
    let playing: Bool
    let ready: Bool
    /// Who the turn waits for, or who moves the game on.
    let line: String?
    /// While playing: how long this turn stays before Ready goes by itself.
    let nextInMs: Int?
    /// The map's handle for this view: the map is shown again when it changes.
    let map: UInt32
}

struct OnlineSeatLine: Decodable, Identifiable {
    let seat: Int
    let name: String
    let people: String
    /// "Mongol", "Swiss": names the empire ("The Mongol empire gets no orders").
    let peopleAdjective: String
    let me: Bool
    let ready: Bool
    let connected: Bool
    let status: String
    let canOpen: Bool
    let canRemove: Bool
    var id: Int { seat }
}

// MARK: The engine thread's side

/// The online object and its connections. Used on `EngineThread` only (the game session it holds lives there);
/// URLSession's callbacks hop onto it.
final class OnlineSide: NSObject, URLSessionWebSocketDelegate {
    private var online: OpaquePointer?
    private var task: URLSessionWebSocketTask?
    private var want: OnlineSocketWant?
    /// Each socket's generation, until its close is reported.
    private var generations: [ObjectIdentifier: UInt32] = [:]
    private var opened: Set<UInt32> = []
    private var lastVersion: UInt64?
    private var inGame = false
    private lazy var session = URLSession(configuration: .default, delegate: self, delegateQueue: nil)
    /// Each view, on the engine thread.
    var onView: ((OnlineView) -> Void)?
    /// The game started (its session, owned by the online object) or ended (nil), on the engine thread.
    var onGame: ((OpaquePointer?) -> Void)?
    /// The game screen has something new to draw, on the engine thread.
    var onGameChanged: (() -> Void)?

    static var now: Double { CACurrentMediaTime() * 1000 }

    var isOpen: Bool { online != nil }

    func start(config: [String: Any]) {
        close()
        guard let text = EngineSide.json(config) else { return }
        online = text.withCString { legatum_online_new($0) }
        call(["m": "view"])
    }

    /// The game session, while a game is on.
    var client: OpaquePointer? {
        guard let online else { return nil }
        return legatum_online_client(online)
    }

    func call(_ request: [String: Any]) {
        guard let online, let text = EngineSide.json(request) else { return }
        let answer = text.withCString { legatum_online_call(online, $0, Self.now) }
        after(answer)
    }

    /// Choose a save file's bytes to host (Multiplayer's Host a saved game); one that cannot be hosted is the notice.
    func chooseSave(_ data: Data) {
        guard let online else { return }
        let answer = data.withUnsafeBytes { raw in
            legatum_online_choose_save(online, raw.bindMemory(to: UInt8.self).baseAddress, raw.count, Self.now)
        }
        after(answer)
    }

    /// The hosted game as a save file's text (the host's Save to file), or why there is none.
    func hostedSave() -> Result<String, EngineError> {
        guard let online else { return .failure(EngineError("There is no game to save yet.")) }
        var error: UnsafeMutablePointer<CChar>?
        guard let text = legatum_online_save(online, NativeSaves.nowMs, &error) else {
            let reason = error.map { String(cString: $0) } ?? "There is no game to save yet."
            if let error { legatum_engine_free(error) }
            return .failure(EngineError(reason))
        }
        defer { legatum_engine_free(text) }
        return .success(String(cString: text))
    }

    /// Send what the game screen queued (its orders, Ready, forecasts) after a session call.
    func pump() {
        call(["m": "pump"])
    }

    private func received(_ bytes: Data, gen: UInt32) {
        guard let online else { return }
        let answer = bytes.withUnsafeBytes { raw in
            legatum_online_receive(online, gen, raw.bindMemory(to: UInt8.self).baseAddress, raw.count, Self.now)
        }
        after(answer)
    }

    private func after(_ answer: UnsafeMutablePointer<CChar>?) {
        guard let answer else { return }
        let text = String(cString: answer)
        legatum_engine_free(answer)
        guard case .success(let view) = SnapshotDecoder.decode(OnlineView.self, from: text) else {
            // Never log the answer: it holds the seat's reconnect token and the invite code.
            NSLog("Online: the engine's answer could not be read")
            return
        }
        flush()
        reconcile(view.socket)
        for want in view.http { fetch(want) }
        let playing = client != nil
        if playing != inGame {
            inGame = playing
            onGame?(client)
        } else if playing, view.gameVersion != lastVersion {
            onGameChanged?()
        }
        lastVersion = view.gameVersion
        onView?(view)
    }

    /// Send what the online object has for the socket.
    private func flush() {
        guard let online else { return }
        while true {
            var len = 0
            guard let bytes = legatum_online_take_out(online, &len) else { return }
            let data = Data(bytes: bytes, count: len)
            legatum_online_free_bytes(bytes, len)
            guard let task, let want, opened.contains(want.gen) else { continue }
            let message: URLSessionWebSocketTask.Message
            if want.binary {
                message = .data(data)
            } else {
                message = .string(String(decoding: data, as: UTF8.self))
            }
            task.send(message) { error in
                if let error { NSLog("Online send: %@", error.localizedDescription) }
            }
        }
    }

    /// Open the socket Rust wants, closing any other.
    private func reconcile(_ next: OnlineSocketWant?) {
        guard next != want else { return }
        if let task {
            task.cancel(with: .normalClosure, reason: nil)
            generations[ObjectIdentifier(task)] = nil
        }
        if let old = want { opened.remove(old.gen) }
        task = nil
        want = next
        guard let next, let url = URL(string: next.url) else { return }
        let made = session.webSocketTask(with: url)
        // A whole turn's view for a big map can be several megabytes before the host splits it.
        made.maximumMessageSize = 64 << 20
        generations[ObjectIdentifier(made)] = next.gen
        task = made
        made.resume()
        listen(made, gen: next.gen)
    }

    private func listen(_ task: URLSessionWebSocketTask, gen: UInt32) {
        task.receive { [weak self] result in
            EngineThread.shared.async {
                guard let self else { return }
                switch result {
                case .success(let message):
                    switch message {
                    case .data(let data): self.received(data, gen: gen)
                    case .string(let text): self.received(Data(text.utf8), gen: gen)
                    @unknown default: break
                    }
                    if self.task === task { self.listen(task, gen: gen) }
                case .failure:
                    self.report(task, code: task.closeCode.rawValue, reason: task.closeReason)
                }
            }
        }
    }

    /// Tell the online object a socket closed, once.
    private func report(_ task: URLSessionWebSocketTask, code: Int, reason: Data?) {
        guard let gen = generations.removeValue(forKey: ObjectIdentifier(task)) else { return }
        opened.remove(gen)
        if self.task === task { self.task = nil; want = nil }
        let why = reason.map { String(decoding: $0, as: UTF8.self) } ?? ""
        // 1006: the connection dropped without a close message.
        call(["m": "closed", "gen": Int(gen), "code": code == 0 ? 1006 : code, "reason": why])
    }

    private func fetch(_ want: OnlineHttpWant) {
        guard let url = URL(string: want.url) else {
            call(["m": "http_done", "id": Int(want.id), "status": 0])
            return
        }
        var request = URLRequest(url: url, timeoutInterval: 15)
        request.httpMethod = want.method
        request.cachePolicy = .reloadIgnoringLocalCacheData
        if let body = want.body {
            request.httpBody = Data(body.utf8)
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        }
        let id = Int(want.id)
        URLSession.shared.dataTask(with: request) { [weak self] data, response, _ in
            let http = response as? HTTPURLResponse
            var done: [String: Any] = [
                "m": "http_done",
                "id": id,
                "status": http?.statusCode ?? 0,
                "body": data.map { String(decoding: $0, as: UTF8.self) } ?? "",
            ]
            if let retry = http?.value(forHTTPHeaderField: "Retry-After") { done["retry_after"] = retry }
            EngineThread.shared.async { self?.call(done) }
        }.resume()
    }

    // MARK: URLSessionWebSocketDelegate (on URLSession's queue)

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask, didOpenWithProtocol chosen: String?) {
        EngineThread.shared.async { [weak self] in
            guard let self, let gen = self.generations[ObjectIdentifier(webSocketTask)] else { return }
            self.opened.insert(gen)
            self.call(["m": "opened", "gen": Int(gen)])
        }
    }

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask,
                    didCloseWith closeCode: URLSessionWebSocketTask.CloseCode, reason: Data?) {
        EngineThread.shared.async { [weak self] in
            self?.report(webSocketTask, code: closeCode.rawValue, reason: reason)
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let socket = task as? URLSessionWebSocketTask else { return }
        EngineThread.shared.async { [weak self] in
            self?.report(socket, code: socket.closeCode.rawValue, reason: socket.closeReason)
        }
    }

    /// Close the socket and free the online object (and its game). The game screen lets go of the session first.
    func close() {
        task?.cancel(with: .goingAway, reason: nil)
        task = nil
        want = nil
        generations = [:]
        opened = []
        lastVersion = nil
        inGame = false
        if let online { legatum_online_free(online) }
        online = nil
    }
}

// MARK: The app's settings for online play

enum OnlineSettings {
    private static let nameKey = "onlineName"
    private static let keptKey = "onlineKeptSeat"

    /// The relay and this build's label, from the web build the app carries (`public/app-config.json`, written by
    /// tools/release/app-dist.sh). Nil when the build has no online play.
    static let relay: (url: String, build: String)? = {
        guard let file = Bundle.main.url(forResource: "public", withExtension: nil)?
                .appendingPathComponent("app-config.json"),
              let data = try? Data(contentsOf: file),
              let config = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let relay = config["relayUrl"] as? String, relay.hasPrefix("https://"),
              let build = config["buildLabel"] as? String, !build.isEmpty else { return nil }
        return (relay, build)
    }()

    static var name: String {
        get { UserDefaults.standard.string(forKey: nameKey) ?? "" }
        set { UserDefaults.standard.set(newValue, forKey: nameKey) }
    }

    /// The seat this phone holds in a game, so it can go back to it after the app was closed.
    static var kept: OnlineKeptSeat? {
        get {
            UserDefaults.standard.data(forKey: keptKey).flatMap { try? JSONDecoder().decode(OnlineKeptSeat.self, from: $0) }
        }
        set {
            if let newValue, let data = try? JSONEncoder().encode(newValue) {
                UserDefaults.standard.set(data, forKey: keptKey)
            } else {
                UserDefaults.standard.removeObject(forKey: keptKey)
            }
        }
    }

    static func config() -> [String: Any]? {
        guard let relay else { return nil }
        var config: [String: Any] = ["relay": relay.url, "build": relay.build, "name": name]
        if let kept, let data = try? JSONEncoder().encode(kept),
           let object = try? JSONSerialization.jsonObject(with: data) {
            config["kept"] = object
        }
        return config
    }
}

// MARK: The screens' model

/// The online screens' state on the main thread: the latest view from Rust, and the requests the screens send.
final class OnlineModel: ObservableObject {
    @Published private(set) var view: OnlineView?
    /// A save chosen to host is being read: until its view arrives the dock holds a disabled "Opening…", so no tap
    /// hosts or joins another game in the gap.
    @Published private(set) var choosing = false
    /// Each choice's number: only the latest one's answer ends `choosing`, so an earlier choice answered late does not
    /// free the dock while a newer one is still being read.
    private var choice = 0
    let side = OnlineSide()
    private var timer: Timer?

    /// Start online play: connect nothing yet, show the list. False when this build has no relay.
    func start() -> Bool {
        guard timer == nil else { return true }
        guard let config = OnlineSettings.config() else { return false }
        let side = self.side
        side.onView = { [weak self] view in
            DispatchQueue.main.async { self?.show(view) }
        }
        EngineThread.shared.async {
            if !side.isOpen { side.start(config: config) }
            side.call(["m": "list", "on": true])
        }
        // Reconnects, keepalives, the list's refresh and a hosted game's timers all run from this clock.
        timer = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { _ in
            EngineThread.shared.async { side.call(["m": "tick"]) }
        }
        return true
    }

    /// Stop the clock and forget the view; the caller closes the connection on the engine thread.
    func stop() {
        timer?.invalidate()
        timer = nil
        view = nil
        choice += 1
        choosing = false
    }

    func send(_ request: [String: Any]) {
        let side = self.side
        EngineThread.shared.async { side.call(request) }
    }

    func setName(_ name: String) {
        OnlineSettings.name = name
        send(["m": "name", "name": name])
    }

    func setCode(_ code: String) {
        send(["m": "code", "code": code])
    }

    /// Choose a save file to host: a picked file or a downloaded synced game.
    func chooseSave(_ data: Data) {
        choose { $0.chooseSave(data) }
    }

    /// Choose one of the phone's autosaves to host (the title's game with other players).
    func chooseAutosave(_ save: SaveRecord) {
        let request: [String: Any] = [
            "m": "choose_autosave", "dir": NativeSaves.folder.path, "campaign": save.campaign, "turn": save.turn,
        ]
        choose { $0.call(request) }
    }

    /// Run the choice on the engine thread. Views reach the main queue in order, so `choosing` ends just after the view
    /// that answers the choice (its save line, or the refusal) is shown.
    private func choose(_ act: @escaping (OnlineSide) -> Void) {
        choice += 1
        let mine = choice
        choosing = true
        let side = self.side
        EngineThread.shared.async {
            act(side)
            DispatchQueue.main.async { [weak self] in
                guard let self, self.choice == mine else { return }
                self.choosing = false
            }
        }
    }

    private func show(_ next: OnlineView) {
        guard timer != nil else { return }
        if next.kept != OnlineSettings.kept { OnlineSettings.kept = next.kept }
        if let before = view, before.notice != next.notice, next.notice != nil { Feel.invalid() }
        view = next
    }
}
