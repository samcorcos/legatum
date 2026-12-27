import Foundation
import Security
import UIKit

// The Account pages of the screenshot tour (run.sh), signing in for real against the accounts server that
// account-server.sh starts on this Mac. In this order: a page that `keeps` goes on from what the one before
// it left.
let accountTourPages: [TourPage] = [
    TourPage("account-email", save: nil, open: { $0.openAccount() },
             shown: { $0.account.step == .email && !$0.keychainHasSignIn && Keyboard.up }),
    TourPage("account-code", save: nil, open: { await $0.sendCode() },
             shown: { $0.account.step == .code && Keyboard.up }),
    TourPage("account-new-code", save: nil, open: { await $0.sendNewCode() },
             shown: { $0.account.step == .code && $0.account.sentAgain && $0.account.work == nil && Keyboard.up }),
    TourPage("account-waiting", save: nil, open: { await $0.holdSignInWait() },
             shown: { $0.account.step == .code && $0.account.work == .signingIn && $0.account.cancellable && Keyboard.up }),
    TourPage("account-wrong-code", save: nil,
             open: { await $0.sendCode(); $0.account.code = "000000"; $0.account.signIn() },
             shown: { $0.account.work == nil && $0.account.step == .code && $0.account.problem != nil && Keyboard.up }),
    TourPage("account-cancelled", save: nil, open: { await $0.cancelLate() },
             shown: { $0.account.state != nil && !$0.account.signedIn && $0.account.work == nil && $0.account.step == .code
                 && !$0.keychainHasSignIn && lateCancelTested && Keyboard.up }),
    TourPage("account-sync",
             open: { game in await game.signIn(); await game.wait { game.account.state?.local.isEmpty == false && game.account.state?.listed == true } },
             shown: { $0.keychainHasSignIn && $0.account.state?.local.isEmpty == false && $0.account.state?.status == "1 game not synced" }),
    TourPage("account", open: { await $0.signIn(); await $0.syncThisGame(); await $0.playTurns(1) },
             shown: { $0.keychainHasSignIn && $0.account.state?.games.first?.turn == 21 && $0.account.state?.status == "Synced" }),
    TourPage("account-settings", save: nil, keeps: true, open: { await $0.openSignedInSettings() },
             shown: { $0.sidePage == .settings && $0.account.signedIn && $0.account.state?.settings == "Your games are kept across devices" }),
    TourPage("account-relaunched", save: nil, keeps: true, open: { await $0.reopenAccount() },
             shown: { $0.account.signedIn && $0.account.state?.games.first?.turn == 21 }),
    TourPage("account-offer", save: nil, keeps: true, open: { await $0.playOnAnotherPhone(); $0.account.refresh() },
             shown: { $0.screen == .title && $0.account.state?.offer?.turn == 21 }),
    TourPage("account-offer-waiting", save: nil, keeps: true, open: { await $0.holdOfferWait() },
             shown: { $0.screen == .title && $0.account.state?.offer != nil && $0.account.cancellable }),
    TourPage("account-title-orders", save: nil, keeps: true, open: { await $0.giveOrdersWithNewerSyncedTurn() },
             shown: { $0.screen == .title && $0.account.state?.offer == nil
                 && $0.account.state?.held_offer == "Turn 22 is synced. Open it in Settings, under Account." }),
    TourPage("account-chosen", save: nil, keeps: true,
             open: { await $0.reopenAccount(); $0.account.chosen = $0.account.state?.games.first?.campaign },
             shown: { $0.account.chosen != nil && $0.account.state?.games.first?.forecast != nil }),
    TourPage("account-blocked", save: nil, keeps: true, open: { await $0.openBlockedAccount() },
             shown: { $0.account.chosen != nil && $0.account.state?.listed == true }),
    TourPage("account-refused", save: nil, keeps: true,
             open: { game in game.continueGame(); await game.wait { game.screen == .game }; await game.playTurns(1); game.openAccount() },
             shown: { $0.account.state?.games.first?.detail.hasPrefix("Turn 22 here is not synced.") == true && !$0.account.refreshing }),
    TourPage("account-remove", save: nil, keeps: true,
             open: { await $0.reopenAccount(); $0.account.armed = $0.account.state?.games.first?.campaign },
             shown: { $0.account.armed != nil && $0.account.state?.games.first?.removal != nil && !$0.account.refreshing }),
    TourPage("account-delete", save: nil, keeps: true,
             open: { await $0.reopenAccount(); $0.account.armed = NativeAccount.deleteKey },
             shown: { $0.account.armed == NativeAccount.deleteKey }),
    TourPage("account-offline", save: nil, keeps: true, open: { await $0.showAccountStatus("Offline", keepGames: true) },
             shown: { $0.account.state?.status == "Offline" && $0.account.state?.listed == false }),
    TourPage("account-unrefreshed", save: nil, keeps: true, open: { await $0.showAccountStatus("Could not refresh", keepGames: false) },
             shown: { $0.account.state?.status == "Could not refresh" && $0.account.state?.listed == false }),
    TourPage("account-signed-out", save: nil, keeps: true,
             open: { game in await game.wait { game.account.signedIn }; game.openAccount(); game.account.signOut() },
             shown: { !$0.account.signedIn && $0.account.state != nil && !$0.keychainHasSignIn && Keyboard.up }),
]

/// Whether the keyboard has finished coming up: a picture before that shows it half drawn.
private enum Keyboard {
    static var up = false

    static func watch() {
        let center = NotificationCenter.default
        center.addObserver(forName: UIResponder.keyboardDidShowNotification, object: nil, queue: .main) { _ in up = true }
        center.addObserver(forName: UIResponder.keyboardDidHideNotification, object: nil, queue: .main) { _ in up = false }
    }
}

/// The cancelled sign-in had been accepted by the server (`cancelLate`).
@MainActor private var lateCancelTested = false

@MainActor
private extension NativeGame {
    var account: NativeAccount { NativeAccount.shared }

    /// After a relaunch: when the page shows the account, and when the list behind it has loaded.
    func reopenAccount(onlineHost: Bool? = nil) async {
        openAccount(onlineHost: onlineHost)
        await wait { self.account.signedIn }
        ScreenTourScene.log("Account shown: \(account.signedIn)")
        // The page forgets what was tapped on it and starts a refresh as it appears.
        try? await Task.sleep(nanoseconds: 1_000_000_000)
        await wait { self.account.state?.listed == true && !self.account.refreshing }
        ScreenTourScene.log("List loaded: \(account.state?.listed == true)")
    }

    func openAccount(onlineHost: Bool? = nil) {
        Keyboard.watch()
        ScreenTourScene.show(AccountPage(game: self, leaveLabel: "Back to the map", onlineHost: onlineHost,
                                         onLeave: {}, onBack: {}))
    }

    func openSignedInSettings() async {
        openSettings()
        await wait { self.account.signedIn && self.account.state?.listed == true && !self.account.refreshing }
    }

    func openBlockedAccount() async {
        await reopenAccount(onlineHost: false)
        account.chosen = account.state?.games.first?.campaign
    }

    func showAccountStatus(_ status: String, keepGames: Bool) async {
        await reopenAccount()
        guard let current = account.state else { return }
        account.state = AccountState(
            email: current.email,
            status: status,
            settings: status,
            listed: false,
            games: keepGames ? current.games : [],
            local: keepGames ? current.local : [],
            offer: nil,
            held_offer: nil,
            strands: nil
        )
    }

    func sendCode() async {
        openAccount()
        account.email = "screens@example.com"
        account.sendCode()
        await wait { self.account.work == nil }
        ScreenTourScene.log("Code asked for: \(account.problem ?? "sent")")
    }

    func sendNewCode() async {
        await sendCode()
        account.sendCode()
        await wait { self.account.work == nil && self.account.sentAgain }
    }

    func holdSignInWait() async {
        await sendCode()
        await wait { Keyboard.up }
        account.code = "123456"
        account.work = .signingIn
        account.cancellable = true
    }

    func holdOfferWait() async {
        await wait { self.account.state?.offer != nil && !self.account.refreshing }
        if let campaign = account.state?.offer?.campaign {
            account.work = .opening(campaign)
            account.cancellable = true
        }
    }

    func giveOrdersWithNewerSyncedTurn() async {
        await playOnAnotherPhone(advanceTurn: true)
        continueGame()
        await wait { self.screen == .game && self.snapshot != nil }
        try? await Task.sleep(nanoseconds: 500_000_000)
        await wait { !self.isSettling }
        if let unit = snapshot?.unitsNeedingOrders.first {
            if snapshot?.selected?.isUnit != true || snapshot?.selected?.id != unit {
                selectUnit(unit)
                await wait { self.snapshot?.selected?.isUnit == true && self.snapshot?.selected?.id == unit }
            }
            send(["m": "skip", "unit": Int(unit), "on": true])
            await wait { !self.busy && !(self.snapshot?.orders.isEmpty ?? true) }
        }
        let orders = snapshot?.orders.count ?? 0
        backToTitle()
        await wait { self.screen == .title && !self.refreshing && !self.account.refreshing }
        account.refresh()
        await wait { !self.account.refreshing }
        ScreenTourScene.log("Title orders: \(orders), status: \(account.state?.status ?? "nil"), held: \(account.state?.held_offer ?? "nil")")
    }

    /// Ask the test server something the app does not.
    func ask(_ method: String, _ path: String, token: String? = nil, headers: [String: String] = [:],
             _ body: [String: Any]? = nil) async -> [String: Any] {
        guard let server = NativeAccount.server else { return [:] }
        var request = URLRequest(url: server.appendingPathComponent(path))
        request.httpMethod = method
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        for (name, value) in headers { request.setValue(value, forHTTPHeaderField: name) }
        if let body {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        guard let (data, answer) = try? await URLSession.shared.data(for: request),
              (answer as? HTTPURLResponse)?.statusCode == 200,
              let reply = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            ScreenTourScene.log("The test server refused \(method) \(path)")
            return [:]
        }
        return reply
    }

    /// A code the test server gives away; the app never shows it.
    func newCode() async -> String {
        await ask("POST", "v1/auth/request-code", ["email": "screens@example.com"])["dev_code"] as? String ?? ""
    }

    func syncThisGame() async {
        await wait { self.account.state?.local.isEmpty == false }
        if let campaign = account.state?.local.first?.campaign { account.syncLocal(campaign) }
    }

    /// Another phone, signed in to the same account, keeps this phone's newest synced game a moment later.
    func playOnAnotherPhone(advanceTurn: Bool = false) async {
        await wait { self.account.state?.listed == true && !self.account.refreshing }
        guard let game = account.state?.games.first else { return }
        let session = await ask("POST", "v1/auth/verify-code", ["email": "screens@example.com", "code": await newCode()])
        let token = session["token"] as? String
        let rows = await ask("GET", "v1/saves", token: token)["saves"] as? [[String: Any]] ?? []
        guard let row = rows.first(where: { $0["campaignId"] as? String == game.campaign }),
              let base = row["revision"] as? Int else { return ScreenTourScene.log("The other phone does not see the game") }
        let headers = ["X-Save-Base-Revision": String(base), "X-Save-Faction": row["faction"] as? String ?? ""]
        var save = await ask("GET", "v1/saves/\(game.campaign)", token: token)
        if advanceTurn { save["turn"] = game.turn + 1 }
        let time = ISO8601DateFormatter()
        time.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        save["savedAt"] = time.string(from: Date())
        _ = await ask("PUT", "v1/saves/\(game.campaign)", token: token, headers: headers, save)
    }

    func signIn() async {
        await sendCode()
        // A newer code than the one the app asked for.
        account.code = await newCode()
        account.signIn()
        await wait { self.account.work == nil && !self.account.refreshing }
        ScreenTourScene.log("Signed in: \(account.signedIn), \(account.problem ?? "no problem"), Keychain \(keychainStatus)")
    }

    /// Cancel once the server has said yes, but before the app can keep the session: the main thread is held meanwhile.
    func cancelLate() async {
        await sendCode()
        let code = await newCode()
        account.code = code
        cancelHeldSignIn()
        // What would sync, were anyone signed in.
        account.resume()
        account.refresh()
        await wait { !self.account.refreshing }
        // A code works once: refused now, the app's own sign-in had used it, so the cancel did come late.
        lateCancelTested = await ask("POST", "v1/auth/verify-code", ["email": "screens@example.com", "code": code])["token"] == nil
        ScreenTourScene.log("Cancelled late: \(lateCancelTested), signed in: \(account.signedIn), Keychain \(keychainStatus)")
    }

    private func cancelHeldSignIn() {
        account.signIn()
        Thread.sleep(forTimeInterval: 5)
        account.cancel()
    }

    /// The Keychain's own answer when asked for the sign-in: 0 is there, -25300 is not.
    var keychainStatus: OSStatus {
        let item: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: "legatum.account"]
        return SecItemCopyMatching(item as CFDictionary, nil)
    }

    var keychainHasSignIn: Bool { keychainStatus == errSecSuccess }
}
