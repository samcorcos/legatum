import Foundation
import Security
import UIKit

// The Account pages of the screenshot tour (run.sh), signing in for real against the accounts server that
// account-server.sh starts on this Mac. In this order: a page that `keeps` goes on from what the one before
// it left.
let accountTourPages: [TourPage] = [
    TourPage("account-email", save: nil, open: { $0.openAccount() },
             shown: { $0.account.step == .email && !$0.keychainHasSignIn && Keyboard.up }),
    TourPage("account-code", save: nil, open: { await $0.sendCode() }, shown: { $0.account.step == .code && Keyboard.up }),
    TourPage("account", open: { await $0.signIn(); $0.account.syncLocal(); await $0.playTurn() },
             shown: { $0.keychainHasSignIn && $0.account.state?.games.first?.turn == 21 && $0.account.state?.status == "Synced" }),
    TourPage("account-relaunched", save: nil, keeps: true, open: { await $0.reopenAccount() },
             shown: { $0.account.signedIn && $0.account.state?.games.first?.turn == 21 }),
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

@MainActor
private extension NativeGame {
    var account: NativeAccount { NativeAccount.shared }

    /// After a relaunch: when the page shows the account, and when the list behind it has loaded.
    func reopenAccount() async {
        openAccount()
        await wait { self.account.signedIn }
        ScreenTourScene.log("Account shown: \(account.signedIn)")
        await wait { self.account.state?.listed == true }
        ScreenTourScene.log("List loaded: \(account.state?.listed == true)")
    }

    func openAccount() {
        Keyboard.watch()
        ScreenTourScene.show(AccountPage(game: self, leaveLabel: "Back to the map", onLeave: {}, onBack: {}))
    }

    func sendCode() async {
        openAccount()
        account.email = "screens@example.com"
        account.sendCode()
        await wait { self.account.work == nil }
        ScreenTourScene.log("Code asked for: \(account.problem ?? "sent")")
    }

    /// The app never shows the test server's code, so ask for a newer one here and type that.
    func signIn() async {
        await sendCode()
        guard let server = NativeAccount.server else { return }
        var request = URLRequest(url: server.appendingPathComponent("v1/auth/request-code"))
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = Data(#"{"email":"screens@example.com"}"#.utf8)
        guard let (data, _) = try? await URLSession.shared.data(for: request),
              let reply = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let code = reply["dev_code"] as? String else { return ScreenTourScene.log("The test server gave no code") }
        account.code = code
        account.signIn()
        await wait { self.account.work == nil && !self.account.refreshing }
        ScreenTourScene.log("Signed in: \(account.signedIn), \(account.problem ?? "no problem"), Keychain \(keychainStatus)")
    }

    /// The Keychain's own answer when asked for the sign-in: 0 is there, -25300 is not.
    var keychainStatus: OSStatus {
        let item: [CFString: Any] = [kSecClass: kSecClassGenericPassword, kSecAttrService: "legatum.account"]
        return SecItemCopyMatching(item as CFDictionary, nil)
    }

    var keychainHasSignIn: Bool { keychainStatus == errSecSuccess }
}
