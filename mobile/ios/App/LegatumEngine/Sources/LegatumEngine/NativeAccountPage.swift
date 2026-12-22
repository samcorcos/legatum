import SwiftUI
import UIKit

// Settings' Account row and the Account page on the native screens (the web phone's
// app/src/mobile/pages/AccountPage.tsx): signed out, the email, then the 6-digit code; signed in, the synced games,
// Sign out and Delete account. The model is NativeAccount.swift.

/// Settings' Account section, in builds with accounts: who is signed in and how syncing goes, or Sign in.
struct SettingsAccountSection: View {
    @ObservedObject var account = NativeAccount.shared
    let open: () -> Void

    var body: some View {
        if NativeAccount.enabled {
            VStack(alignment: .leading, spacing: 8) {
                SectionHeading(title: "Account")
                Button {
                    Feel.select()
                    open()
                } label: {
                    HStack(spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(account.state?.email ?? "Sign in")
                                .font(Atlas.body(17))
                                .foregroundColor(Atlas.ink)
                                .lineLimit(1)
                                .truncationMode(.middle)
                            Text(account.signedIn ? account.state?.settings ?? "" : "Keep your games across devices")
                                .font(Atlas.body(13))
                                .foregroundColor(Atlas.muted)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "chevron.right")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundColor(Atlas.muted)
                            .accessibilityHidden(true)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(RowStyle())
                .rowGroup()
            }
        }
    }
}

/// The Account page, pushed from Settings. `leaveLabel` and `onLeave`: back past Settings, to the map or the title.
struct AccountPage: View {
    @ObservedObject var account = NativeAccount.shared
    @ObservedObject var game: NativeGame
    let leaveLabel: String
    let onLeave: () -> Void
    let onBack: () -> Void

    var body: some View {
        Group {
            if account.signedIn {
                SyncedGamesPage(account: account, game: game, leaveLabel: leaveLabel, onLeave: onLeave, onBack: back)
            } else {
                SignInPage(account: account, onBack: back)
            }
        }
        .onAppear { account.refresh() }
    }

    private func back() {
        guard account.work == nil else { return }
        account.problem = nil
        onBack()
    }
}

/// Signed out: the email, then the code sent to it.
private struct SignInPage: View {
    @ObservedObject var account: NativeAccount
    let onBack: () -> Void
    private enum Field { case email, code }
    @FocusState private var focus: Field?

    /// README's Privacy section, as the web links it (`PRIVACY_URL`).
    private static let privacy = URL(string: "https://github.com/samcorcos/legatum#privacy")!

    private var waiting: Bool { account.work != nil }

    var body: some View {
        PageFrame(title: "Sign in", onBack: onBack) {
            switch account.step {
            case .email:
                hint("Keep your games across devices. We email you a 6\u{2011}digit code: no password.")
                field("Email address") {
                    // `verbatim`: SwiftUI draws an address in a plain placeholder as a blue link.
                    TextField("Email address", text: $account.email,
                              prompt: Text(verbatim: "you@example.com").foregroundColor(Atlas.muted))
                        .tint(Atlas.ink)
                        .textContentType(.emailAddress)
                        .keyboardType(.emailAddress)
                        .textInputAutocapitalization(.never)
                        .disableAutocorrection(true)
                        .focused($focus, equals: .email)
                        .submitLabel(.send)
                        .onSubmit(submit)
                        .accessibilityLabel("Email address")
                }
            case .code:
                hint("Enter the 6\u{2011}digit code sent to \(account.email.trimmingCharacters(in: .whitespaces)).")
                field("6-digit code") {
                    HStack(spacing: 8) {
                        TextField("6-digit code", text: $account.code,
                                  prompt: Text(verbatim: "000000").foregroundColor(Atlas.muted))
                            .tint(Atlas.ink)
                            .textContentType(.oneTimeCode)
                            .keyboardType(.numberPad)
                            .font(Atlas.number(20))
                            .focused($focus, equals: .code)
                            .accessibilityLabel("6-digit code")
                        // The number pad has no return key (see the map seed, NativeSetup.swift).
                        if focus == .code {
                            Button("Done") { focus = nil }
                                .buttonStyle(AtlasButtonStyle())
                        }
                    }
                }
            }
            VStack(alignment: .leading, spacing: 0) {
                hint("Your email is only used for sign-in and synced saves.")
                Link(destination: Self.privacy) {
                    Text("Privacy")
                        .font(Atlas.body(15))
                        .underline()
                        .foregroundColor(Atlas.ink)
                        .frame(minWidth: 44, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
            }
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let problem = account.problem { DockLine(text: problem, colour: Atlas.bad) }
                HStack(spacing: 8) {
                    if account.step == .code {
                        Button("Change email") {
                            Feel.select()
                            account.changeEmail()
                            focus = .email
                        }
                        .buttonStyle(AtlasButtonStyle())
                    }
                    Button(action: submit) {
                        Text(label).frame(minWidth: 100)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                }
                .disabled(waiting)
            }
        }
        .disabled(waiting)
        // A field cannot take the keyboard while the page is disabled, so this step's field takes it once the answer is in.
        .onChange(of: waiting) { if !$0 { DispatchQueue.main.async(execute: focusField) } }
        // The keyboard comes up once the page has slid in.
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: focusField) }
    }

    private func focusField() {
        focus = account.step == .code ? .code : .email
    }

    private var label: String {
        switch account.step {
        case .email: return waiting ? "Sending…" : "Send code"
        case .code: return waiting ? "Signing in…" : "Sign in"
        }
    }

    private func submit() {
        guard !waiting else { return }
        Feel.select()
        switch account.step {
        case .email: account.sendCode()
        case .code: account.signIn()
        }
    }

    private func hint(_ text: String) -> some View {
        Text(text)
            .font(Atlas.body(15))
            .foregroundColor(Atlas.muted)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func field<Input: View>(_ label: String, @ViewBuilder input: () -> Input) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label)
                .font(Atlas.body(15))
                .foregroundColor(Atlas.ink)
                .accessibilityHidden(true)
            input()
                .font(Atlas.body(17))
                .foregroundColor(Atlas.ink)
                .padding(.horizontal, 12)
                .frame(minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 10).fill(Atlas.vellum))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(Atlas.rule, lineWidth: 1))
        }
    }
}

/// A line in the dock above its button: a refusal, or what the button does.
private struct DockLine: View {
    let text: String
    var colour = Atlas.ink

    var body: some View {
        Text(text)
            .font(Atlas.body(14))
            .foregroundColor(colour)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Signed in: the synced games. A tap chooses one, with what opening it costs over the button that continues it, as
/// on Load an earlier turn; its × removes it on a second tap.
private struct SyncedGamesPage: View {
    @ObservedObject var account: NativeAccount
    @ObservedObject var game: NativeGame
    let leaveLabel: String
    let onLeave: () -> Void
    let onBack: () -> Void
    @State private var chosen: String?
    /// What was tapped once and acts on a second tap: a game's campaign, or `deleteKey`.
    @State private var armed: String?
    @State private var armedAt = Date.distantPast
    private static let deleteKey = "delete account"

    private var games: [AccountState.SyncedGame] { account.state?.games ?? [] }
    private var local: AccountState.LocalGame? { account.state?.local }
    private var pick: AccountState.SyncedGame? { games.first { $0.campaign == chosen } }
    private var waiting: Bool { account.work != nil }

    var body: some View {
        PageFrame(title: "Account", kicker: account.state?.email, onBack: onBack) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        SectionHeading(title: "Synced games")
                        Text(account.state?.status ?? "").font(Atlas.body(14)).foregroundColor(Atlas.muted)
                    }
                    Spacer(minLength: 0)
                    Button(account.refreshing ? "Refreshing…" : "Refresh") {
                        Feel.select()
                        account.refresh()
                    }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(account.refreshing || waiting)
                }
                if let line = emptyLine {
                    Text(line)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if !games.isEmpty || local != nil {
                    VStack(spacing: 0) {
                        ForEach(Array(games.enumerated()), id: \.element.campaign) { index, row in
                            if index > 0 { RowSeparator() }
                            gameRow(row)
                        }
                        if let local {
                            if !games.isEmpty { RowSeparator() }
                            localRow(local)
                        }
                    }
                    .rowGroup()
                }
            }
            VStack(spacing: 0) {
                accountRow("Sign out", "Games on this phone stay") {
                    Feel.select()
                    account.signOut()
                }
                RowSeparator()
                let arming = armed == Self.deleteKey
                accountRow(account.work == .deleting ? "Deleting…" : arming ? "Tap again to delete your account" : "Delete account",
                           arming ? "Your synced saves go too. Games on this phone stay." : "Your synced saves go too",
                           danger: arming) {
                    secondTap(Self.deleteKey, seconds: 5) { account.deleteAccount() }
                }
            }
            .rowGroup()
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let problem = account.problem { DockLine(text: problem, colour: Atlas.bad) }
                if let pick, pick.blocked == nil {
                    if let line = cost(of: pick) { DockLine(text: line) }
                    Button {
                        Feel.select()
                        account.open(pick.campaign, in: game)
                    } label: {
                        Text(account.work == .opening(pick.campaign) ? "Loading…" : "Continue turn \(pick.turn)")
                            .frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(waiting)
                    .accessibilityLabel("Continue \(pick.name), turn \(pick.turn)")
                } else {
                    if let blocked = pick?.blocked { DockLine(text: blocked) }
                    Button {
                        Feel.select()
                        account.problem = nil
                        onLeave()
                    } label: {
                        Text(leaveLabel).frame(minWidth: 132)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(waiting)
                }
            }
        }
    }

    /// Why no synced game is listed: "none yet" only once the list has loaded.
    private var emptyLine: String? {
        if account.state?.listed != true {
            return account.refreshing ? "Looking for synced games…"
                : "Could not load your synced games. Tap Refresh to try again."
        }
        return games.isEmpty && local == nil ? "No synced games yet. Your games sync after each turn." : nil
    }

    /// What opening it costs on this phone; over another game, that the game stays.
    private func cost(of row: AccountState.SyncedGame) -> String? {
        row.forecast ?? (game.snapshot == nil || row.newest_here ? nil : "Your current game stays saved on this phone.")
    }

    /// Run `act` on the second tap; the first arms the row for a few seconds. A double tap never completes it: a second
    /// tap within 0.35 s does nothing (the web's `useTwoTap`).
    private func secondTap(_ key: String, seconds: Double, _ act: () -> Void) {
        if armed == key {
            guard Date().timeIntervalSince(armedAt) > 0.35 else { return }
            armed = nil
            act()
        } else {
            Feel.select()
            let now = Date()
            armed = key
            armedAt = now
            DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { if armedAt == now { armed = nil } }
        }
    }

    private func gameRow(_ row: AccountState.SyncedGame) -> some View {
        let on = row.campaign == chosen
        let arming = armed == row.campaign
        return HStack(spacing: 0) {
            Button {
                Feel.select()
                chosen = on ? nil : row.campaign
                account.problem = nil
            } label: {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(row.name) · Turn \(row.turn)")
                            .font(Atlas.body(17).weight(.semibold))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        Text(account.work == .removing(row.campaign) ? "Removing…"
                             : arming ? "Tap × again to remove this synced game" : row.detail)
                            .font(Atlas.body(13))
                            .foregroundColor(arming ? Atlas.bad : Atlas.muted)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer(minLength: 0)
                    if on {
                        Image(systemName: "checkmark")
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundColor(Atlas.accent)
                            .accessibilityHidden(true)
                    }
                }
                .padding(.vertical, 10)
                .padding(.leading, 12)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(RowStyle())
            .accessibilityAddTraits(on ? [.isSelected] : [])
            Button {
                secondTap(row.campaign, seconds: 4) {
                    if on { chosen = nil }
                    account.remove(row.campaign)
                }
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(arming ? Atlas.bad : Atlas.muted)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(arming ? "Tap again to remove \(row.name)" : "Remove \(row.name), turn \(row.turn)")
        }
        .disabled(waiting)
    }

    private func localRow(_ local: AccountState.LocalGame) -> some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Turn \(local.turn) on this phone")
                    .font(Atlas.body(17).weight(.semibold))
                    .foregroundColor(Atlas.ink)
                Text("\(local.name) · not synced yet")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            Button(account.work == .syncing ? "Syncing…" : "Sync") {
                Feel.select()
                account.syncLocal()
            }
            .buttonStyle(AtlasButtonStyle())
            .disabled(waiting)
            .accessibilityLabel("Sync \(local.name), turn \(local.turn)")
        }
        .padding(.vertical, 10)
        .padding(.horizontal, 12)
    }

    private func accountRow(_ title: String, _ sub: String, danger: Bool = false,
                            _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(Atlas.body(17)).foregroundColor(danger ? Atlas.bad : Atlas.ink)
                Text(sub).font(Atlas.body(13)).foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.vertical, 10)
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(RowStyle())
        .disabled(waiting)
    }
}
