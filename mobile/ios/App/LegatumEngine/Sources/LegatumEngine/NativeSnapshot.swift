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
    /// Names the page, the foot and the selected unit: a new one means other buttons stand under the finger.
    let place: String?
    /// Your people's id ("Switzerland"), for the advisor's seal.
    let faction: String?
    /// The turn the map names: a finished game's is the one it ended on.
    let shownTurn: Int
    /// The feedback for what the request just did to the plan (`order_feel` in crates/native/src/sound.rs).
    let feel: String?
    /// What the music is for: War or Peace, your people and your era (NativeSound.swift).
    let music: MusicChoice?
    /// The supply coins and the open supply's page (NativeSupply.swift).
    let supply: SupplySnapshot?
    let finished: Bool
    let gold: Int
    let goldPerTurn: Int
    let sciencePerTurn: Int
    let research: ResearchSummary
    let selected: Selected?
    let preview: Preview?
    let unitsNeedingOrders: [UInt32]
    /// What still needs a decision this turn, in the web's order: the turn button leads to the first.
    let decisions: [Decision]
    let canEndTurn: Bool
    /// The production picker, when it is open.
    let picker: PickerSnapshot?
    /// The Research page, when it is open (NativeResearch.swift).
    let researchPage: ResearchPageInfo?
    let cities: [CitySummary]
    let orders: [OrderTag]
    let notice: String?
    let lastTurn: LastTurn?
    /// The top bar's figures and what the turn button is about (TopBar.swift).
    let top: TopSnapshot?
    /// This turn's list, and the last order while it can be undone (NativeTurnList.swift).
    let turnList: TurnListSnapshot?
    /// The Rivals page and a rival's page when open (NativeRivals.swift).
    let rivals: RivalsPage?
    let empire: EmpirePage?
    /// The deal table and the Score ledger when open (NativeDeals.swift).
    let deal: DealPage?
    let ledger: ScoreLedger?
    /// The open city page (NativeCity.swift) or turn report (NativeReport.swift).
    let cityPage: CityPage?
    let report: TurnReport?
    /// The advisor's next step (NativeAdvisor.swift), and whether its plan is still being worked out.
    let advisor: AdvisorCard?
    let advisorPending: Bool?
    /// What the advisor remembers, kept on the phone (`AdvisorStore`).
    let advisorMemory: JSONValue?
    /// The finished game's report, when open (NativeGameReport.swift).
    let gameReport: GameReportInfo?
    /// The open list of your cities, or of your units (NativeLists.swift).
    let citiesPage: CitiesPage?
    let armyPage: ArmyPage?
    /// Aircraft and campaigns (NativeAir.swift, NativeCampaign.swift); optional so an older session still decodes.
    let airPage: AirWingPage?
    let airAim: AirAimState?
    let aircraft: [AirLine]?
    let campaign: CampaignCard?
    let campaignOffer: CampaignOffer?
    let campaigns: [CampaignRow]?
    /// The map's lens and what the Lens sheet says (NativeMapTools.swift).
    let lens: LensSnapshot?
    /// The world map's alarms and your capital (NativeMapTools.swift).
    let world: WorldSnapshot?
    /// An online game's seats and Ready (OnlineGame.swift); nil in a game on this phone alone.
    let online: OnlineTurnStatus?
    /// The game moment on screen, over everything (NativeMoments.swift), and how many wait behind it.
    let moment: MomentInfo?
    let momentsWaiting: Int?
    /// Declare War on an empire at Peace, asked when a unit attacks it (UnitOrders.swift).
    let warPrompt: UnitOrderWarPrompt?
    /// The selected unit's page, when open (NativeUnitPage.swift).
    let unitPage: UnitPageSnapshot?
    /// The open city page's raze toggle, for a city you captured (UnitOrders.swift).
    let raze: UnitOrderRaze?
    /// Buying, automation, the faction goal, research extras and Buy a city (NativeEconomy.swift).
    let economy: EconomySnapshot?
    /// A teammate's page and an Age card's Pay page (NativeTeam.swift).
    let team: TeamSnapshot?
}

/// One thing left to decide (`Decision` in crates/client/src/plan.rs, tagged by `kind`).
struct Decision: Decodable {
    let kind: String
    let id: UInt32?
    let label: String
    /// An offer or a call to arms ("diplomacy"): the empire it is from, its name, and what it asks ("Peace offered").
    let team: Int?
    let empire: String?
    let what: String?
}

struct CitySummary: Decodable {
    let id: UInt32
    let name: String
    let pos: HexPos
}

/// A row of a picker (`PickerRow`): `item` goes back to the session unchanged when chosen.
struct PickerRow: Decodable {
    let item: JSONValue
    let name: String
    let turns: Int?
    let cost: Int
    let blocked: String?
    /// The tiles it can stand on, the one `item` names first; empty for a build that takes no tile.
    let sites: [BuildSite]

    /// A project (Grow, Gold, Science...) runs until changed: it has no turns to finish.
    var isProject: Bool {
        if case .object(let o) = item, case .string("Project")? = o["kind"] { return true }
        return false
    }
}

/// One tile a wonder or an improvement can stand on (`Site`); its `item` builds it there.
struct BuildSite: Decodable {
    let item: JSONValue
    /// "Hills (Iron), 2 tiles NE".
    let place: String
    /// "Gives up 2 Food", "Adds 1 Production".
    let note: String
    let turns: Int?
}

/// The open picker (`PickerSnapshot`, tagged by `kind`): a city's production, or research.
struct PickerSnapshot: Decodable {
    let kind: String
    let city: UInt32?
    let rows: [PickerRow]
    /// The row chosen now (the city's build or the research), if listed.
    let current: Int?
    /// Each row's painting and cost, in the rows' order (PickerList.swift).
    let art: [PickerRowArt]?

    var isResearch: Bool { kind == "research" }
}

/// Any JSON value, kept to send back as it came (a production item or a technology). Its keys are single words,
/// so the snake_case conversion leaves them as they are.
enum JSONValue: Decodable {
    case string(String)
    case number(Double)
    case bool(Bool)
    case null
    case array([JSONValue])
    case object([String: JSONValue])

    private struct Key: CodingKey {
        var stringValue: String
        var intValue: Int? { nil }
        init?(stringValue: String) { self.stringValue = stringValue }
        init?(intValue: Int) { nil }
    }

    init(from decoder: Decoder) throws {
        if let object = try? decoder.container(keyedBy: Key.self) {
            var out: [String: JSONValue] = [:]
            for key in object.allKeys {
                out[key.stringValue] = try object.decode(JSONValue.self, forKey: key)
            }
            self = .object(out)
            return
        }
        if var array = try? decoder.unkeyedContainer() {
            var out: [JSONValue] = []
            while !array.isAtEnd { out.append(try array.decode(JSONValue.self)) }
            self = .array(out)
            return
        }
        let single = try decoder.singleValueContainer()
        if single.decodeNil() {
            self = .null
        } else if let b = try? single.decode(Bool.self) {
            self = .bool(b)
        } else if let n = try? single.decode(Double.self) {
            self = .number(n)
        } else {
            self = .string(try single.decode(String.self))
        }
    }

    /// The value for `JSONSerialization` (whole numbers stay integers: hex coordinates are read as integers).
    var any: Any {
        switch self {
        case .string(let s): return s
        case .number(let n): return n.rounded() == n ? Int(n) as Any : n as Any
        case .bool(let b): return b
        case .null: return NSNull()
        case .array(let a): return a.map(\.any)
        case .object(let o): return o.mapValues(\.any)
        }
    }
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
    /// Its painting, for `GamePicture`.
    let art: String?
    let hp: Int?
    let movesLeft: Int?
    let maxMoves: Int?
    let order: OrderTag?
    let found: FoundState?
    /// Its order buttons, its promotion and what it was told (UnitOrders.swift).
    let actions: [UnitOrderAction]?
    /// The orders under More, now on the unit page: only for the advisor's ring on More.
    let more: [UnitOrderAction]?
    let promotion: UnitOrderPromotion?
    let status: String?
    let addingStops: Bool?
    // A city.
    let population: Int?
    let queue: [Named]?
    let turnsToComplete: Int?

    var isUnit: Bool { kind == "unit" }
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
    /// A ranged shot: the unit stays and fires.
    let ranged: Bool?
    /// Online, the host is still working out the fight: the attack waits for its forecast.
    let working: Bool?
}

struct LastTurn: Decodable {
    /// The turn that was resolved.
    let turn: Int?
    let finished: Bool?
    /// A few lines about what happened to the player.
    let lines: [SummaryLine]?
    /// Its small news with a picture, and how much more of it the turn report has (NativeStrips.swift).
    let strips: [StripInfo]?
    let stripsMore: Int?
    /// What the turn sounds and feels like, in order.
    let feel: [TurnSound]?
    /// Where the engine's End turn time went (milliseconds).
    let ms: TurnMs?
}

/// One beat of a turn's feedback (`TurnSound` in crates/native/src/sound.rs).
struct TurnSound: Decodable {
    /// Its haptic pattern (docs/design/haptics.md).
    let feel: String
    /// Its sound's event name in the audio manifest.
    let sound: String
    /// False when a moment of this turn gives the buzz itself.
    let buzz: Bool

    /// A celebration, which moving the map skips.
    var celebrates: Bool { feel == "discovery" || sound.hasPrefix("sting.") || sound.hasPrefix("fanfare.") }
}

/// What the map asks to hear (`MapSounds` in crates/native/src/sound.rs); a part left out has not changed.
struct MapSounds: Decodable {
    /// Every battle sound from now on, in place of any still playing or to come.
    let battle: [BattleSound]?
    /// The land or sea loop's file from now on; "" for none.
    let land: String?
}

struct BattleSound: Decodable {
    /// Under public/audio.
    let file: String
    let gain: Double
    let rate: Double
    /// Seconds from now.
    let delay: Double
}

struct TurnMs: Decodable {
    /// The whole End turn in the engine.
    let total: Double?
    /// Waiting for the AI's plan, made while the player planned.
    let wait: Double?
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
