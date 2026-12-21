import Foundation
import Security

/// Game uploads from the native game screens, as the website sends them (app/src/platform/gameUpload.ts): the engine
/// queues each checkpoint's record, gzipped, as `<game id>.json.gz` in `folder` (`legatum_client_queue_upload`), and
/// this sends the files one by one to the same games server, deleting each once the server has it (or never will).
/// A file that could not be sent (no connection, server down) stays and is sent the next time: after the next
/// checkpoint, at launch, or when the app comes back to the screen. URLSession works with Lockdown Mode on.
enum NativeUploads {
    /// Application Support/Uploads: records waiting to be sent.
    static let folder: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return base.appendingPathComponent("Uploads", isDirectory: true)
    }()

    /// Each game's upload key (see `uploadKey`), kept beside the folder so emptying it keeps the keys.
    private static let keysFile: URL = folder.deletingLastPathComponent().appendingPathComponent("upload-keys.json")
    private static let maxKeys = 200

    /// Sending touches no game: its own queue, off the main and engine threads. One send at a time.
    static let queue = DispatchQueue(label: "legatum.uploads", qos: .utility)

    /// The games server, from the web build the app carries (`public/app-config.json`, written by
    /// tools/release/app-dist.sh from the same LEGATUM_GAMES_URL the website is built with). Nil when the build
    /// uploads nothing, as the web's `uploadsGames()`.
    static let gamesURL: URL? = {
        guard let file = Bundle.main.url(forResource: "public", withExtension: nil)?
                .appendingPathComponent("app-config.json"),
              let data = try? Data(contentsOf: file),
              let config = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              var text = config["gamesUrl"] as? String else { return nil }
        while text.hasSuffix("/") { text.removeLast() }
        guard text.hasPrefix("https://"), let url = URL(string: text) else { return nil }
        return url
    }()

    static var enabled: Bool { gamesURL != nil }

    /// The page's origin: the games server takes uploads only from the sites and apps it lists, the iPhone app's
    /// web screens (`capacitor://localhost`) among them.
    private static let origin = "capacitor://localhost"

    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 30
        config.waitsForConnectivity = false
        return URLSession(configuration: config)
    }()

    /// Send every waiting record, oldest first. Stops at the first that could not be sent, to try again later.
    static func flush() {
        guard enabled else { return }
        queue.async { sendAll() }
    }

    private static func sendAll() {
        let files = (try? FileManager.default.contentsOfDirectory(
            at: folder, includingPropertiesForKeys: [.contentModificationDateKey], options: [.skipsHiddenFiles]
        )) ?? []
        // A send the app was closed in the middle of goes back in the queue, unless a newer checkpoint took its place.
        for aside in files where aside.pathExtension == "sending" {
            let file = aside.deletingPathExtension()
            if FileManager.default.fileExists(atPath: file.path) {
                try? FileManager.default.removeItem(at: aside)
            } else {
                try? FileManager.default.moveItem(at: aside, to: file)
            }
        }
        let waiting = files
            .map { $0.pathExtension == "sending" ? $0.deletingPathExtension() : $0 }
            .filter { $0.lastPathComponent.hasSuffix(".json.gz") }
            .sorted { modified($0) < modified($1) }
        for file in waiting {
            guard send(file) else { return }
        }
    }

    private static func modified(_ url: URL) -> Date {
        (try? url.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
    }

    /// Send one record. True once it is done with (sent, or refused for good); false to keep it for later.
    private static func send(_ file: URL) -> Bool {
        guard let base = gamesURL else { return false }
        let id = String(file.lastPathComponent.dropLast(".json.gz".count))
        // The engine may queue a newer checkpoint of this game while this one is on its way: send a copy taken
        // aside, so the newer file is never the one deleted.
        let sending = file.appendingPathExtension("sending")
        try? FileManager.default.removeItem(at: sending)
        guard (try? FileManager.default.moveItem(at: file, to: sending)) != nil,
              let body = try? Data(contentsOf: sending) else { return true }
        let done = put(body, id: id, base: base)
        if done || FileManager.default.fileExists(atPath: file.path) {
            // Sent, refused for good, or replaced by a newer checkpoint that will be sent instead.
            try? FileManager.default.removeItem(at: sending)
        } else {
            try? FileManager.default.moveItem(at: sending, to: file)
        }
        return done
    }

    /// PUT the gzipped record as `uploadGameHistory` does. True when the server has it, or answered that it never
    /// will (400, 404, 409, 413, 422); false otherwise (no connection, server down, 403, 429).
    private static func put(_ body: Data, id: String, base: URL) -> Bool {
        guard let escaped = id.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-"))),
              let url = URL(string: "\(base.absoluteString)/v1/games/\(escaped)") else { return true }
        var request = URLRequest(url: url)
        request.httpMethod = "PUT"
        request.httpBody = body
        request.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        request.setValue(origin, forHTTPHeaderField: "Origin")
        if let key = uploadKey(for: id) {
            request.setValue(key, forHTTPHeaderField: "X-Upload-Key")
        }
        let answer = UploadAnswer()
        let task = session.dataTask(with: request) { _, response, _ in
            answer.status = (response as? HTTPURLResponse)?.statusCode
            answer.done.signal()
        }
        task.resume()
        answer.done.wait()
        guard let status = answer.status else { return false }
        if (200..<300).contains(status) { return true }
        return [400, 404, 409, 413, 422].contains(status)
    }

    /// The game's upload key (`uploadKey` in gameUpload.ts): a random secret made on this phone the first time the
    /// game is sent, and sent with each of its checkpoints, so no one else can replace the record. It names a game,
    /// never a player. The newest `maxKeys` games keep theirs. Nil if it cannot be kept (sent without one).
    private static func uploadKey(for id: String) -> String? {
        var kept: [[String]] = []
        if let data = try? Data(contentsOf: keysFile),
           let list = try? JSONSerialization.jsonObject(with: data) as? [[String]] {
            kept = list.filter { $0.count == 2 }
        }
        if let found = kept.first(where: { $0[0] == id }) { return found[1] }
        var bytes = [UInt8](repeating: 0, count: 16)
        guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else { return nil }
        let key = bytes.map { String(format: "%02x", $0) }.joined()
        kept.append([id, key])
        kept = Array(kept.suffix(maxKeys))
        guard let data = try? JSONSerialization.data(withJSONObject: kept),
              (try? FileManager.default.createDirectory(at: keysFile.deletingLastPathComponent(), withIntermediateDirectories: true)) != nil,
              (try? data.write(to: keysFile, options: .atomic)) != nil else { return nil }
        return key
    }
}

/// The server's answer to one upload, filled in on URLSession's queue and read after `done` is signalled.
private final class UploadAnswer {
    var status: Int?
    let done = DispatchSemaphore(value: 0)
}
