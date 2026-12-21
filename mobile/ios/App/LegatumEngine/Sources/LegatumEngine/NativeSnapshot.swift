import Foundation

// The parts of the native session's JSON snapshot (crates/native/src/session.rs, `Snapshot`) that the native screens
// draw. Decoded with snake_case keys converted; fields the screens do not use are ignored, so the session can add
// fields without breaking an older app.

struct HexPos: Decodable, Equatable {
    let q: Int32
    let r: Int32
}

struct Snapshot: Decodable {
    let turn: Int
    let finished: Bool
    let gold: Int
    let goldPerTurn: Int
    let sciencePerTurn: Int
    let research: ResearchSummary
    let selected: Selected?
    let preview: Preview?
    let unitsNeedingOrders: [UInt32]
    let orders: [OrderTag]
    let notice: String?
    let lastTurn: LastTurn?
}

struct Named: Decodable {
    let name: String
}

struct ResearchSummary: Decodable {
    let queue: [Named]
    let turnsLeft: Int?
}

/// Only an order's kind (every `Order` is tagged by `type`): the native screens say what a unit was told, not the
/// details.
struct OrderTag: Decodable, Equatable {
    let type: String
}

struct FoundState: Decodable {
    let ok: Bool
    let blocker: String?
}

/// The selected unit or city (`Selected`, tagged by `kind`).
struct Selected: Decodable {
    let kind: String
    let id: UInt32
    let name: String
    let pos: HexPos
    // A unit.
    let hp: Int?
    let movesLeft: Int?
    let maxMoves: Int?
    let order: OrderTag?
    let found: FoundState?
    // A city.
    let population: Int?
    let queue: [Named]?
    let turnsToComplete: Int?

    var isUnit: Bool { kind == "unit" }
}

/// The fight as the web's card counts it, a walled city's shot included (`ForecastSummary`).
struct Forecast: Decodable {
    let winChance: Int
    let lossChance: Int
    let expectedDamageToAttacker: Int
    let expectedDamageToDefender: Int
    let attackerHp: Int
    let attackerHpAfter: Int
    let defenderHp: Int
    let defenderHpAfter: Int
    let cityFire: Int
    let risk: String?
    let strike: String?
}

/// The move or attack waiting for a second tap (`Preview`, with the route flattened in).
struct Preview: Decodable {
    let unit: UInt32
    let to: HexPos
    /// The turn it arrives: 1 is this turn.
    let turns: Int
    let attack: Bool
    let forecast: Forecast?
    let riskText: String?
    let riskCalm: Bool?
}

struct LastTurn: Decodable {
    /// The turn that was resolved.
    let turn: Int?
    let finished: Bool?
    /// A few lines about what happened to the player.
    let lines: [String]?
}

struct FactionChoice: Decodable, Identifiable, Equatable {
    let id: String
    let name: String
}

/// The engine's and the session's answers: `{"ok": true, "v": value}` or `{"ok": false, "e": message}`.
struct Answer<Value: Decodable>: Decodable {
    let ok: Bool
    let v: Value?
    let e: String?
}

/// Why an engine call failed, in words for the screen.
struct EngineError: Error {
    let message: String

    init(_ message: String) {
        self.message = message
    }
}

enum SnapshotDecoder {
    static func decode<Value: Decodable>(_ type: Value.Type, from text: String) -> Result<Value, EngineError> {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        do {
            let answer = try decoder.decode(Answer<Value>.self, from: Data(text.utf8))
            if answer.ok, let value = answer.v {
                return .success(value)
            }
            return .failure(EngineError(answer.e ?? "The game stopped working."))
        } catch {
            return .failure(EngineError("The game stopped working."))
        }
    }
}
