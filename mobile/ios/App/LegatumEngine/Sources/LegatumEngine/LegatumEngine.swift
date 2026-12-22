import Foundation
import LegatumEngineC

/// The game's engine, compiled from the Rust crate `crates/native`: one JSON request in, one JSON answer out.
enum LegatumEngine {
    /// Answer one engine request for the screens' own questions (the factions, the lobby's rules, the music's choice
    /// of track); the game itself is reached through the session's `legatum_client_*` calls on `EngineThread`.
    static func call(_ request: String) -> String {
        guard let answer = request.withCString({ legatum_engine_call(0, $0) }) else {
            return #"{"ok":false,"e":"The game engine did not answer"}"#
        }
        defer { legatum_engine_free(answer) }
        return String(cString: answer)
    }

    /// The request format the engine speaks (`legatum_native::PROTOCOL`), or nil if it does not answer.
    static func protocolVersion() -> Int? {
        let answer = call(#"{"m":"protocol"}"#)
        guard let data = answer.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              object["ok"] as? Bool == true else { return nil }
        return object["v"] as? Int
    }
}
