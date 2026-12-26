import Combine
import Foundation
import LegatumEngineC
import Security
import UIKit

// Signing in and synced games on the native screens (plans/native-client.md, Phase 2b), against the website's own
// accounts server (infra/accounts). What to send and what an answer means is in Rust (crates/native/src/cloud.rs);
// this file sends it, and keeps the session token.
//
// The token is in the iOS Keychain and in this process's memory, nowhere else: never in UserDefaults, a file, a save,
// a game upload, a log or an address. Nothing here logs a request or an answer: a Keychain failure logs its number.

/// What the Account page, Settings' row and the title show (`Page` in cloud.rs).
struct AccountState: Decodable, Equatable {
    let email: String?
    let status: String
    let settings: String
    let listed: Bool
    let games: [SyncedGame]
    /// Games only this phone has, each with its Sync.
    let local: [LocalGame]
    let offer: Offer?
    /// A newer synced turn held back from Continue because this phone's newest game has orders not ended yet.
    let held_offer: String?
    /// What to say before another game is opened, when this phone's newest one could not be opened again here.
    let strands: String?

    struct SyncedGame: Decodable, Equatable {
        let campaign: String
        let name: String
        let turn: Int
        let detail: String
        /// What opening it costs on this phone, if anything.
        let forecast: String?
        /// It is this phone's newest game, so opening it takes that one's place.
        let newest_here: Bool
        /// It has other human players: it is hosted online (Multiplayer's Host a saved game), not opened.
        let host: Bool
        /// What the second tap on its × costs, when the row tells the player to remove it.
        let removal: String?
    }

    struct LocalGame: Decodable, Equatable {
        let campaign: String
        let turn: Int
        let name: String
    }

    /// A synced game newer than what this phone keeps, for the title's Continue.
    struct Offer: Decodable, Equatable {
        let campaign: String
        let name: String
        let turn: Int
    }
}

final class NativeAccount: ObservableObject {
    static let shared = NativeAccount()

    /// The accounts server, from the web build the app carries (`public/app-config.json`, written by
    /// tools/release/app-dist.sh from the same LEGATUM_ACCOUNTS_URL the website is built with). HTTPS only. Nil when
    /// the build has no accounts, as the web's `accountsEnabled()`: nothing is shown and nothing is sent.
    static let server: URL? = {
        guard let file = Bundle.main.url(forResource: "public", withExtension: nil)?
                .appendingPathComponent("app-config.json"),
              let data = try? Data(contentsOf: file),
              let config = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let text = config["accountsUrl"] as? String,
              let parts = URLComponents(string: text), parts.scheme == "https", parts.host?.isEmpty == false,
              parts.user == nil, parts.password == nil, parts.query == nil, parts.fragment == nil,
              parts.path.isEmpty else { return nil }
        return parts.url
    }()

    static var enabled: Bool { server != nil }

    enum Step { case email, code }

    /// What the player is waiting for.
    enum Work: Equatable {
        case sendingCode, signingIn, deleting
        case syncing(String)
        case removing(String)
        case opening(String)
    }

    @Published var state: AccountState? {
        didSet {
            // Disarm a row if a refresh removes it or changes its turn, name, or removal warning,
            // so a second tap never removes a different turn than the first tap announced.
            guard let key = armed, key != Self.deleteKey else { return }
            let before = oldValue?.games.first { $0.campaign == key }
            let after = state?.games.first { $0.campaign == key }
            if after == nil || before?.turn != after?.turn || before?.removal != after?.removal
                || before?.name != after?.name {
                armed = nil
            }
        }
    }
    @Published private(set) var step = Step.email
    @Published var email = ""
    @Published var code = ""
    @Published var work: Work?
    /// The wait can still be ended with nothing done (`cancel`).
    @Published var cancellable = false
    /// A newer code was sent from the code step.
    @Published private(set) var sentAgain = false
    @Published private(set) var refreshing = false
    /// Why the player's last action failed.
    @Published var problem: String?
    /// On the Account page: the synced game tapped, and what was tapped once and acts on a second tap (a campaign, or
    /// `deleteKey`).
    @Published var chosen: String?
    @Published var armed: String?
    /// What the title says about its Continue: it goes when the player signs in again or Continue offers a synced game
    /// again.
    var titleProblem: String?
    static let deleteKey = "delete account"

    var signedIn: Bool { state?.email != nil }

    /// Everything below runs here, one exchange at a time, off the main and engine threads.
    private let queue = DispatchQueue(label: "legatum.account", qos: .utility)
    private let http = AccountHTTP()
    /// Rust's side, one call at a time (`cloudLock`): the engine thread marks a turn without waiting for a request.
    private var cloud: OpaquePointer?
    private let cloudLock = NSLock()
    // Used on `queue` only.
    private var token: String?
    // Main thread only.
    /// The number of the player's last request: a cancelled one's answer no longer counts.
    private var asked = 0
    /// The Keychain has been read for a session from before.
    private var loaded = false
    /// Sign out was pressed and is not finished: a page read before it is not shown.
    private var leaving = false

    /// Application Support/Cloud: what is synced, never who is signed in (`sync.json`).
    private static let folder = NativeSaves.folder.deletingLastPathComponent()
        .appendingPathComponent("Cloud", isDirectory: true)

    private init() {}

    /// Read what is synced and the session an earlier run kept, once. Before the phone's first unlock neither files,
    /// the Keychain nor UserDefaults can be read, so that waits until the app is next on screen.
    private func load() {
        guard !loaded, let server = Self.server, UIApplication.shared.isProtectedDataAvailable else { return }
        loaded = true
        queue.async { [self] in
            cloudLock.lock()
            cloud = NativeSaves.folder.path.withCString { saves in
                Self.folder.path.withCString { legatum_cloud_new(saves, $0) }
            }
            cloudLock.unlock()
            guard let kept = AccountKeychain.read(for: server) else { return }
            token = kept.token
            _ = ask(["m": "session", "account": ["id": kept.id, "email": kept.email]])
        }
        show()
    }

    // MARK: Syncing

    /// Read the account's synced games, then send what is due (TS `refreshCloudSaves`).
    func refresh() {
        guard Self.enabled, !refreshing else { return }
        load()
        refreshing = true
        show(syncing: true)
        queue.async { [self] in
            push(retryRefused: true)
            show { self.refreshing = false }
        }
    }

    /// A game was just kept in the autosaves (`EngineSide.cloudNote`): it goes up if it is this account's. Told signed
    /// out too, so that going back to an earlier turn still counts at the next sign-in. It is marked before the next
    /// autosave, not after a request under way: the autosaves drop an older game that is not marked.
    func kept(_ note: String?) {
        guard Self.enabled, let note else { return }
        let marked = !call(note).isEmpty
        queue.async { [self] in
            if !marked { _ = call(note) } // before `load`
            guard token != nil else { return }
            show(syncing: true)
            push()
            show()
        }
    }

    /// Send what could not be sent before.
    func resume() {
        guard Self.enabled else { return }
        load()
        queue.async { [self] in
            guard token != nil else { return }
            push()
            show()
        }
    }

    /// Read the account's list, then send every upload due, one by one, until there is none or the server cannot be
    /// reached. The list comes first every time: a game removed on another device must not go up again.
    private func push(retryRefused: Bool = false) {
        guard token != nil, let request = try? ask(["m": "list", "keep_held": !retryRefused]).get() else { return }
        let reply = send(request)
        let listed = ask(["m": "listed", "status": reply.status, "body": reply.text])
        finish(listed)
        guard case .success(let v) = listed, v["stop"] == nil else { return }
        while token != nil, let request = try? ask(["m": "next"]).get(), let campaign = request["campaign"] as? String {
            let reply = send(request)
            let answer = ask(["m": "sent", "campaign": campaign, "status": reply.status, "body": reply.text])
            finish(answer)
            guard case .success(let v) = answer, v["stop"] == nil else { return }
        }
    }

    // MARK: Signing in

    /// Send a code, or on the code step a newer one.
    func sendCode() {
        let email = self.email
        let again = step == .code
        sentAgain = false
        act(.sendingCode, done: {
            self.step = .code
            self.code = ""
            self.sentAgain = again
        }) { [self] _ in
            try exchange(["m": "send_code", "email": email], then: "code_sent")
        }
    }

    func changeEmail() {
        step = .email
        code = ""
        sentAgain = false
        problem = nil
    }

    func signIn() {
        guard let server = Self.server else { return }
        let (email, code) = (self.email, self.code)
        act(.signingIn) { [self] number in
            let v = try exchange(["m": "verify", "email": email, "code": code], then: "verified")
            guard let token = v["token"] as? String, let id = v["id"] as? String,
                  let address = v["email"] as? String else { throw EngineError("Unexpected reply from the accounts service.") }
            self.token = token
            // Cancel and this take turns on the main thread, so either the session is ended here, never kept, or it is
            // too late to cancel.
            let wanted: Bool = DispatchQueue.main.sync {
                guard self.asked == number else { return false }
                self.cancellable = false
                return true
            }
            guard wanted else {
                http.begin(0)
                return endSession()
            }
            guard AccountKeychain.keep(.init(server: server.absoluteString, token: token, id: id, email: address)) else {
                endSession()
                // The code is used up, so trying again starts from a new one.
                DispatchQueue.main.async { self.changeEmail() }
                throw EngineError("This phone could not save your sign-in. Try again.")
            }
            DispatchQueue.main.async {
                self.code = ""
                self.email = ""
                self.step = .email
                self.sentAgain = false
                self.refresh()
            }
        }
    }

    /// Forget the account at once, then tell the server (TS `signOut`): if it cannot be reached, its side of the
    /// session ends by itself after 90 days.
    func signOut() {
        AccountKeychain.clear()
        leaving = true
        state = nil
        problem = nil
        // Exchanges under way end now, as if unanswered.
        http.close()
        queue.async { [self] in
            http.reopen()
            endSession()
            show { self.leaving = false }
        }
    }

    private func endSession() {
        let request = ask(["m": "sign_out"])
        if token != nil, case .success(let v) = request { _ = send(v) }
        token = nil
    }

    func deleteAccount() {
        act(.deleting) { [self] _ in
            try exchange(["m": "delete_account"], then: "account_deleted")
        }
    }

    // MARK: Synced games

    /// Sync a game that only this phone has.
    func syncLocal(_ campaign: String) {
        act(.syncing(campaign)) { [self] _ in
            _ = try ask(["m": "sync_local", "campaign": campaign]).get()
            push()
            _ = try ask(["m": "local_synced", "campaign": campaign]).get()
        }
    }

    func remove(_ campaign: String) {
        act(.removing(campaign)) { [self] _ in
            try exchange(["m": "remove", "campaign": campaign], then: "removed", ["campaign": campaign])
        }
    }

    /// Download a synced game and open it in place of any game open (kept first in the autosaves), as Open a saved
    /// file does. `fromTitle`: Continue asked for it, so a failure is said on the title. Until the download is in, `cancel` leaves everything as it was.
    func open(_ campaign: String, in game: NativeGame, fromTitle: Bool = false) {
        guard !game.busy, !game.refreshing, !game.isOnline, work == nil else { return }
        let id = start(.opening(campaign), cancellable: true)
        // Trying again: what the title said about the last try goes.
        if let old = titleProblem {
            titleProblem = nil
            if game.problem == old { game.problem = nil }
        }
        let failed: (String) -> Void = { [self] why in
            guard asked == id else { return }
            finishWork()
            if fromTitle {
                game.problem = why
                titleProblem = why
            } else {
                problem = why
            }
        }
        queue.async { [self] in
            do {
                http.begin(id)
                defer { http.begin(0) }
                let request = try ask(["m": "download", "campaign": campaign]).get()
                let reply = send(request)
                let answer = ask(["m": "downloaded", "status": reply.status])
                finish(answer)
                let v = try answer.get()
                if let ended = v["error"] as? String {
                    throw EngineError(fromTitle ? v["title"] as? String ?? ended : ended)
                }
                DispatchQueue.main.async {
                    guard self.asked == id else { return }
                    self.cancellable = false
                    game.launch(then: { error in
                        if let error {
                            failed(error.message)
                        } else {
                            self.finishWork()
                            game.sidePage = nil
                        }
                    }) { engine in
                        let result = engine.openSynced(reply.data, campaign: campaign)
                        // Before the game's own first save is noted (`kept`), so that goes on from this revision.
                        var opened = false
                        if case .success = result { opened = true }
                        self.opened(campaign, ok: opened)
                        return result
                    }
                }
            } catch {
                let instead = fromTitle && !http.left(id) ? opened(campaign, ok: false) : nil
                let why = instead ?? (error as? EngineError)?.message ?? ""
                DispatchQueue.main.async {
                    // A game that did not open has its haptic from `launch`.
                    if self.asked == id { Feel.invalid() }
                    failed(why)
                }
            }
        }
    }

    /// Download a synced game with other players and host it: Multiplayer opens with it chosen, as a picked file. It
    /// is not opened here, so the account is not told it was (an online game is not synced: its host keeps it).
    func host(_ campaign: String, in game: NativeGame) {
        guard !game.busy, !game.refreshing, !game.isOnline, work == nil else { return }
        let id = start(.opening(campaign), cancellable: true)
        queue.async { [self] in
            do {
                http.begin(id)
                defer { http.begin(0) }
                let request = try ask(["m": "download", "campaign": campaign]).get()
                let reply = send(request)
                let answer = ask(["m": "downloaded", "status": reply.status])
                finish(answer)
                let v = try answer.get()
                if let ended = v["error"] as? String { throw EngineError(ended) }
                DispatchQueue.main.async {
                    guard self.asked == id else { return }
                    self.finishWork()
                    game.sidePage = nil
                    game.hostSavedFile(reply.data)
                }
            } catch {
                let why = (error as? EngineError)?.message ?? ""
                DispatchQueue.main.async {
                    guard self.asked == id else { return }
                    Feel.invalid()
                    self.finishWork()
                    self.problem = why
                }
            }
        }
    }

    /// What Continue does instead, once the synced game would not download twice.
    @discardableResult
    private func opened(_ campaign: String, ok: Bool) -> String? {
        let answer = try? ask(["m": "opened", "campaign": campaign, "ok": ok]).get()
        show()
        return answer?["instead"] as? String
    }

    // MARK: Plumbing

    private func start(_ kind: Work, cancellable: Bool) -> Int {
        asked += 1
        work = kind
        self.cancellable = cancellable
        problem = nil
        return asked
    }

    private func finishWork() {
        work = nil
        cancellable = false
    }

    /// Stop waiting for a code, a sign-in or a download: its request ends now, and nothing it brings is used.
    func cancel() {
        guard cancellable else { return }
        http.leave(asked)
        asked += 1
        finishWork()
    }

    /// Run one thing the player asked for (`body` gets its number), then `done`; a failure is said on the page. The
    /// button that asked gave its own haptic.
    private func act(_ kind: Work, done: (() -> Void)? = nil, _ body: @escaping (Int) throws -> Void) {
        guard work == nil else { return }
        let id = start(kind, cancellable: kind == .sendingCode || kind == .signingIn)
        queue.async { [self] in
            var failure: String?
            http.begin(id)
            do { try body(id) } catch { failure = (error as? EngineError)?.message }
            http.begin(0)
            show {
                guard self.asked == id else { return }
                self.finishWork()
                if let failure {
                    self.problem = failure
                    Feel.invalid()
                } else {
                    done?()
                }
            }
        }
    }

    /// Ask Rust for a request, send it, and tell Rust the answer. Throws the player's line.
    @discardableResult
    private func exchange(_ request: [String: Any], then answer: String,
                          _ extra: [String: Any] = [:]) throws -> [String: Any] {
        let reply = send(try ask(request).get())
        let result = ask(extra.merging(["m": answer, "status": reply.status, "body": reply.text,
                                        "never_left": reply.neverLeft]) { $1 })
        finish(result)
        let v = try result.get()
        if let ended = v["error"] as? String { throw EngineError(ended) }
        return v
    }

    /// The server ended the session (or the account is gone): drop the token.
    private func finish(_ answer: Result<[String: Any], EngineError>) {
        guard case .success(let v) = answer, v["signed_out"] as? Bool == true else { return }
        token = nil
        AccountKeychain.clear()
        let why = v["error"] as? String
        DispatchQueue.main.async { self.problem = why }
    }

    /// Read the page again and show it on the main thread, with `then` in the same step.
    private func show(syncing: Bool = false, then: (() -> Void)? = nil) {
        queue.async { [self] in
            let page = call(EngineSide.json([
                "m": "page", "now_ms": NativeSaves.nowMs, "syncing": syncing,
                "utc_offset_s": TimeZone.current.secondsFromGMT(),
            ]) ?? "")
            struct PageAnswer: Decodable { let v: AccountState }
            let next = try? JSONDecoder().decode(PageAnswer.self, from: Data(page.utf8)).v
            DispatchQueue.main.async {
                if let next, !(self.leaving && next.email != nil) { self.state = next }
                then?()
            }
        }
    }

    private func call(_ request: String) -> String {
        cloudLock.lock()
        defer { cloudLock.unlock() }
        guard let cloud, let answer = request.withCString({ legatum_cloud_call(cloud, $0) }) else { return "" }
        defer { legatum_engine_free(answer) }
        return String(cString: answer)
    }

    private func ask(_ request: [String: Any]) -> Result<[String: Any], EngineError> {
        guard let text = EngineSide.json(request),
              let answer = try? JSONSerialization.jsonObject(with: Data(call(text).utf8)) as? [String: Any] else {
            return .failure(EngineError("Something went wrong. Try again."))
        }
        if answer["ok"] as? Bool == true { return .success(answer["v"] as? [String: Any] ?? [:]) }
        return .failure(EngineError(answer["e"] as? String ?? "Something went wrong. Try again."))
    }

    /// Send one request (`Http` in cloud.rs) to the accounts server, the token added when it asks for it.
    private func send(_ http: [String: Any]) -> AccountHTTP.Reply {
        guard let server = Self.server, let path = http["path"] as? String, path.hasPrefix("/v1/"),
              let url = URL(string: server.absoluteString + path), url.host == server.host,
              let limit = http["max_bytes"] as? Int else { return .unsent }
        var request = URLRequest(url: url)
        request.httpMethod = http["method"] as? String
        for (name, value) in http["headers"] as? [String: String] ?? [:] {
            request.setValue(value, forHTTPHeaderField: name)
        }
        if http["auth"] as? Bool == true {
            guard let token else { return .unsent }
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        if let body = http["body"] as? String {
            request.httpBody = Data(body.utf8)
        } else if let file = http["body_file"] as? String {
            guard let data = try? Data(contentsOf: URL(fileURLWithPath: file)) else { return .unsent }
            request.httpBody = data
        }
        return self.http.send(request, limit: limit)
    }
}

/// One request at a time to the accounts server: nothing cached, no cookies, no redirects followed (the token goes to
/// the one server only), and no more of an answer read than the caller allows.
private final class AccountHTTP: NSObject, URLSessionDataDelegate {
    struct Reply {
        /// 0: no answer, or one that was cut off or too big.
        let status: Int
        let data: Data
        /// The request cannot have reached the server.
        var neverLeft = false
        var text: String { String(decoding: data, as: UTF8.self) }
        static let none = Reply(status: 0, data: Data())
        static let unsent = Reply(status: 0, data: Data(), neverLeft: true)
    }

    private let lock = NSLock()
    private var task: URLSessionTask?
    private var data = Data()
    private var limit = 0
    private var reply = Reply.none
    private var closed = false
    /// The player's request being sent (0: none), and the last one he left.
    private var asking = 0
    private var leftOne = 0
    private let done = DispatchSemaphore(value: 0)

    private lazy var session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 30
        config.timeoutIntervalForResource = 120
        config.waitsForConnectivity = false
        config.httpCookieStorage = nil
        config.httpShouldSetCookies = false
        config.urlCache = nil
        config.urlCredentialStorage = nil
        config.tlsMinimumSupportedProtocolVersion = .TLSv12
        return URLSession(configuration: config, delegate: self, delegateQueue: nil)
    }()

    /// Send and wait. Not on the main thread.
    func send(_ request: URLRequest, limit: Int) -> Reply {
        let task = session.dataTask(with: request)
        lock.lock()
        if closed || asking != 0 && asking <= leftOne {
            lock.unlock()
            task.cancel()
            return .unsent
        }
        self.task = task
        self.limit = limit
        data = Data()
        reply = .none
        lock.unlock()
        task.resume()
        done.wait()
        lock.lock()
        defer { lock.unlock() }
        self.task = nil
        data = Data()
        return reply
    }

    /// End the exchange under way, and any before `reopen`, as unanswered.
    func close() {
        lock.lock()
        defer { lock.unlock() }
        closed = true
        task?.cancel()
    }

    func reopen() {
        lock.lock()
        defer { lock.unlock() }
        closed = false
    }

    /// What is sent from here on is for the player's request `id`.
    func begin(_ id: Int) {
        lock.lock()
        defer { lock.unlock() }
        asking = id
    }

    /// The player no longer waits for `id`: it ends as unanswered, and nothing else does.
    func leave(_ id: Int) {
        lock.lock()
        defer { lock.unlock() }
        leftOne = id
        if asking == id { task?.cancel() }
    }

    func left(_ id: Int) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        return id <= leftOne
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }

    // The bytes arrive unpacked, so a small answer that unpacks to a huge one stops here too.
    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive chunk: Data) {
        lock.lock()
        defer { lock.unlock() }
        if data.count + chunk.count > limit {
            dataTask.cancel()
        } else {
            data.append(chunk)
        }
    }

    // Comes before `didCompleteWithError`. Not one try (URLSession may make several) got as far as sending: only then is
    // it certain that the server never saw the request.
    func urlSession(_ session: URLSession, task: URLSessionTask, didFinishCollecting metrics: URLSessionTaskMetrics) {
        lock.lock()
        defer { lock.unlock() }
        let tries = metrics.transactionMetrics
        if task === self.task, !tries.isEmpty, tries.allSatisfy({ $0.requestStartDate == nil }) { reply = .unsent }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        // One never waited for (`closed`) signals nobody.
        guard task === self.task else {
            lock.unlock()
            return
        }
        if error == nil, let status = (task.response as? HTTPURLResponse)?.statusCode {
            reply = Reply(status: status, data: data)
        }
        lock.unlock()
        done.signal()
    }
}

/// The session in the iOS Keychain: readable only while the phone is unlocked, only on this phone (never synced to
/// iCloud Keychain, and of no use in a backup restored to another phone).
private enum AccountKeychain {
    struct Session: Codable {
        /// The server that gave the token: it is never sent to another.
        let server: String
        let token: String
        let id: String
        let email: String
    }

    private static let item: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "legatum.account",
        kSecAttrAccount as String: "session",
        kSecAttrSynchronizable as String: false,
    ]
    /// The Keychain outlives the app; UserDefaults do not. Without this mark the app was just installed, or the item
    /// could not be deleted when it should have been: what is there is cleared, not read.
    private static let ownKey = "legatum.native.account.own"

    static func read(for server: URL) -> Session? {
        guard UserDefaults.standard.bool(forKey: ownKey) else {
            clear()
            return nil
        }
        var query = item
        query[kSecReturnData as String] = true
        var found: CFTypeRef?
        guard done("read", SecItemCopyMatching(query as CFDictionary, &found)), let data = found as? Data else {
            return nil
        }
        guard let session = try? JSONDecoder().decode(Session.self, from: data),
              session.server == server.absoluteString else {
            clear()
            return nil
        }
        return session
    }

    static func keep(_ session: Session) -> Bool {
        guard let data = try? JSONEncoder().encode(session) else { return false }
        clear()
        var add = item
        add[kSecValueData as String] = data
        add[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        return done("add", SecItemAdd(add as CFDictionary, nil))
    }

    static func clear() {
        UserDefaults.standard.set(done("delete", SecItemDelete(item as CFDictionary)), forKey: ownKey)
    }

    /// Whether it worked (no item to read or delete is no failure). A failure goes in the phone's log as its number
    /// only: -34018, for one, is an app signed without the Keychain entitlement.
    private static func done(_ what: String, _ status: OSStatus) -> Bool {
        if status == errSecSuccess || status == errSecItemNotFound { return true }
        NSLog("Sign-in: Keychain %@ failed (%d)", what, status)
        return false
    }
}
