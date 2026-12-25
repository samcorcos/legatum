import SwiftUI

// The peoples' portraits on the deal table, the Score ledger and the online seats, with the longest names, for the
// screenshot tour (Pages.swift says what each line holds). The seats are made up here: the tour has no online game.
let seatPages: [TourPage] = [
    TourPage("deal", save: nil, open: { await $0.showDeal(6) }, shown: { $0.snapshot?.deal?.theyGive?.factions == ["Switzerland"] }),
    TourPage("deal-use-price", save: nil, open: { await $0.showDealAbovePrice(7) }, shown: { $0.snapshot?.deal?.usePrice == true }),
    TourPage("ledger-you", open: { $0.openLedger() }, shown: { $0.snapshot?.ledger != nil }),
    TourPage("ledger-rival", save: "p892-blue-rects-t117.current.legatum", open: { await $0.showLedgerRival() },
             shown: { $0.snapshot?.ledger != nil }),
    TourPage("online-players", open: { $0.showOnlinePlayers() }, shown: { $0.snapshot != nil }),
    TourPage("online-room-host", save: nil, open: { $0.showOnlineRoom(host: true) }, shown: { !$0.factions.isEmpty }),
    TourPage("online-room-guest", save: nil, open: { $0.showOnlineRoom(host: false) }, shown: { !$0.factions.isEmpty }),
    TourPage("online-room-playing", save: nil, open: { $0.showOnlineRoom(host: false, playing: true) }, shown: { !$0.factions.isEmpty }),
]

private func decoded<Value: Decodable>(_ json: String) -> Value {
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    // A page whose data no longer fits fails the tour with the reason in its log.
    do { return try decoder.decode(Value.self, from: Data(json.utf8)) } catch { fatalError("\(error)") }
}

@MainActor
private extension NativeGame {
    /// The deal table with `team`, in the turn 20 save with Gold trades turned on (every save here is older than them).
    func showDeal(_ team: Int) async {
        guard let url = Bundle.main.url(forResource: "saves", withExtension: nil)?
                  .appendingPathComponent("p892-alliance-loop-t20.current.legatum"),
              var save = json(try? Data(contentsOf: url)), let text = save["game"] as? String,
              var played = json(Data(text.utf8)), var setup = played["setup"] as? [String: Any] else { return }
        setup["deals"] = true
        played["setup"] = setup
        guard let changed = try? JSONSerialization.data(withJSONObject: played) else { return }
        save["game"] = String(decoding: changed, as: UTF8.self)
        guard let data = try? JSONSerialization.data(withJSONObject: save) else { return }
        launch { $0.openFile(data) }
        await wait { self.screen == .game }
        openDeal(team)
    }

    /// More Gold than `team` asks for: Use their price beside Offer deal.
    func showDealAbovePrice(_ team: Int) async {
        await showDeal(team)
        await wait { self.snapshot?.deal?.ask == true }
        dealTakeIt()
        await wait { self.snapshot?.deal?.ask == false }
        guard let gold = snapshot?.deal?.youGive?.terms.first(where: { $0.key == "gold" }) else { return }
        dealTerm(key: "gold", mine: true, amount: gold.value + 5)
    }

    private func json(_ data: Data?) -> [String: Any]? {
        data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]
    }

    /// The ledger opened on the empire with the longest name, which a player reaches by paging.
    func showLedgerRival() async {
        openLedger()
        await wait { self.snapshot?.ledger != nil }
        guard let ledger = snapshot?.ledger,
              let longest = ledger.pages.filter({ !$0.you }).max(by: { $0.name.count < $1.name.count }) else { return }
        let rest = ledger.pages.filter { $0.player != longest.player }
        ScreenTourScene.show(LedgerPageView(ledger: ScoreLedger(title: ledger.title, pages: [longest] + rest, unmet: ledger.unmet),
                                            game: self))
    }

    func showOnlinePlayers() {
        func seat(_ n: Int, _ name: String, _ faction: String, _ adjective: String, _ status: String, connected: Bool = true) -> String {
            """
            {"seat":\(n),"name":"\(name)","people":"\(faction)","people_adjective":"\(adjective)","faction":"\(faction)","me":\(n == 0),
             "ready":\(status == "Ready"),"connected":\(connected),"status":"\(status)","can_open":\(!connected),"can_remove":\(n > 0 && connected)}
            """
        }
        let seats = [seat(0, "Ada", "Sparta", "Spartan", "Planning"), seat(1, "Bo", "Switzerland", "Swiss", "Ready"),
                     seat(2, "Maximiliana the Great", "Byzantium", "Byzantine", "Away · AI plays", connected: false)]
        ScreenTourScene.show(OnlineSeatsPage(status: decoded("""
            {"seats":[\(seats.joined(separator: ","))],"ready":false,"waiting_for":[],"away":null,"away_names":[],"connection":"open","host":true,"seconds_left":null}
            """), game: self))
    }

    /// The room: a seat with a people, one with random people, an open one and an AI. `playing`: a game under way, with
    /// the seats that can be taken.
    func showOnlineRoom(host: Bool, playing: Bool = false) {
        func seat(_ n: Int, _ title: String, _ who: String, kind: String, faction: String?, mine: Bool = false, open: Bool = false,
                  guest: Bool = false) -> String {
            """
            {"index":\(n),"title":"\(title)","who":"\(who)","team":"Team \(n + 1)","team_id":\(n),"kind":"\(kind)","faction":\(faction.map { "\"\($0)\"" } ?? "null"),
             "ready":\(guest || (n == 0 && !mine)),"mine":\(mine),"open":\(open),"can_take":\(open && !host),"can_remove":\(guest && host),"can_open":false,"occupant":\(guest ? "\"\(who)\"" : "null")}
            """
        }
        let seats = [seat(0, "Switzerland", host ? "You · host" : "Ada · host", kind: host ? "you" : "human", faction: "Switzerland", mine: host),
                     seat(1, "Open seat", "Waiting for a player", kind: "human", faction: nil, open: true),
                     seat(2, "Byzantium", "AI", kind: "ai", faction: "Byzantium"),
                     seat(3, "Random people", "AI", kind: "ai", faction: nil),
                     // The fullest row for the host: a long name, Ready and the seat's menu.
                     seat(4, "Switzerland", "Maximiliana the Great", kind: "human", faction: "Switzerland", guest: true)]
        let free = """
            [{"seat":1,"name":"Bo","people":"Switzerland","people_adjective":"Swiss","faction":"Switzerland"},
             {"seat":2,"name":"Maximiliana the Great","people":"Byzantium","people_adjective":"Byzantine","faction":"Byzantium"}]
            """
        let view: OnlineView = decoded("""
            {"screen":"room","name":"Ada","code":"","games":{"state":"ready","rows":[]},"host_line":"","host_busy":false,"host_blocked":false,
             "host_leads":false,"http":[],"game_version":0,
             "room":{"title":"Amber Bridge 67","host":\(host),"seats":[\(playing ? "" : seats.joined(separator: ","))],
              "settings_line":"Standard map · Hard AI · no turn timer","map_size":"Standard","level":"Hard","can_add":\(host),"start_line":"",
              "my_seat":\(host ? "0" : "null"),"my_ready":false,"my_people":"Switzerland","ready_sub":"","need_code":false,"code_wrong":false,"code_hint":"",
              "game_seats":\(playing ? free : "null")}}
            """)
        guard let room = view.room else { return }
        ScreenTourScene.show(OnlineRoomPage(game: self, online: online, view: view, room: room))
    }
}
