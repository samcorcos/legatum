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
    var onlineHost: Bool? = nil
    let onLeave: () -> Void
    let onBack: () -> Void

    var body: some View {
        Group {
            if account.signedIn {
                SyncedGamesPage(account: account, game: game, leaveLabel: leaveLabel, onLeave: onLeave, onBack: back,
                                onlineHost: onlineHost)
            } else {
                SignInPage(account: account, onBack: back)
            }
        }
        .onAppear { account.refresh() }
    }

    /// A wait can always be left: what can be cancelled is, and the rest ends by itself.
    private func back() {
        account.cancel()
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
                    TextField("Email address", text: typed(\.email),
                              prompt: Text(verbatim: "you@example.com").foregroundColor(Atlas.muted))
                        .tint(Atlas.ink)
                        .textContentType(.emailAddress)
                        .keyboardType(.emailAddress)
                        .textInputAutocapitalization(.never)
                        .disableAutocorrection(true)
                        .focused($focus, equals: .email)
                        .submitLabel(.send)
                        .onSubmit {
                            submit()
                            // The Send key takes the keyboard away, on a press during a wait too.
                            DispatchQueue.main.async(execute: focusField)
                        }
                        .accessibilityLabel("Email address")
                }
            case .code:
                hint("Enter the 6\u{2011}digit code sent to \(account.email.trimmingCharacters(in: .whitespaces)).")
                field("6-digit code") {
                    HStack(spacing: 8) {
                        TextField("6-digit code", text: typed(\.code),
                                  prompt: Text(verbatim: "000000").foregroundColor(Atlas.muted))
                            .tint(Atlas.ink)
                            .textContentType(.oneTimeCode)
                            .keyboardType(.numberPad)
                            .font(Atlas.number(20))
                            .focused($focus, equals: .code)
                            .accessibilityLabel("6-digit code")
                        // In the field: under it, a small phone's keyboard and a refusal would hide the way on.
                        Button {
                            Feel.select()
                            account.sendCode()
                        } label: {
                            Text(account.work == .sendingCode ? "Sending…" : "Send a new code")
                                .font(Atlas.body(15))
                                .underline()
                                .foregroundColor(Atlas.ink)
                                .fixedSize()
                                .frame(minHeight: 44)
                                .contentShape(Rectangle())
                        }
                        .disabled(waiting)
                    }
                }
                if account.sentAgain { hint("New code sent.") }
            }
            VStack(alignment: .leading, spacing: 0) {
                hint("Your email is only used for sign-in and synced games.")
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
                // On a row of its own: a late tap on it must not land on Change email.
                CancelButton(account: account)
                HStack(spacing: 8) {
                    if account.step == .code {
                        Button("Change email") {
                            Feel.select()
                            account.changeEmail()
                            focus = .email
                        }
                        .buttonStyle(AtlasButtonStyle())
                        .disabled(waiting)
                    }
                    Button(action: submit) {
                        Text(label).frame(minWidth: 100)
                    }
                    .buttonStyle(AtlasButtonStyle(filled: true))
                    .disabled(waiting)
                }
            }
        }
        // The answer may have changed the step: its field takes the keyboard.
        .onChange(of: waiting) { if !$0 { DispatchQueue.main.async(execute: focusField) } }
        .onChange(of: account.sentAgain) { sent in
            if sent { UIAccessibility.post(notification: .announcement, argument: "New code sent.") }
        }
        // The keyboard comes up once the page has slid in.
        .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: focusField) }
    }

    /// A field's text. It stays enabled during a wait, or its keyboard would drop and come back, but what is typed then
    /// does not count: the field is drawn again as it was.
    private func typed(_ text: ReferenceWritableKeyPath<NativeAccount, String>) -> Binding<String> {
        Binding(get: { account[keyPath: text] }, set: { new in
            if waiting { account.objectWillChange.send() } else { account[keyPath: text] = new }
        })
    }

    private func focusField() {
        focus = account.step == .code ? .code : .email
    }

    private var label: String {
        switch account.step {
        case .email: return waiting ? "Sending…" : "Send code"
        case .code: return account.work == .signingIn ? "Signing in…" : "Sign in"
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

/// Ends the wait for a code, a sign-in or a download.
struct CancelButton: View {
    @ObservedObject var account: NativeAccount

    var body: some View {
        if account.cancellable {
            Button("Cancel") {
                Feel.select()
                account.cancel()
            }
            .buttonStyle(AtlasButtonStyle())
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
    let onlineHost: Bool?
    @State private var armedAt = Date.distantPast

    private var games: [AccountState.SyncedGame] { account.state?.games ?? [] }
    private var local: [AccountState.LocalGame] { account.state?.local ?? [] }
    private var pick: AccountState.SyncedGame? { games.first { $0.campaign == account.chosen } }
    /// Why the chosen game cannot be opened (or hosted) now.
    private var blocked: String? {
        guard let pick, let isHost = onlineHost ?? game.snapshot?.online?.host else { return nil }
        // A host has no Leave: his leaving ends the game.
        return "\(isHost ? "End" : "Leave") your online game before you \(pick.host ? "host" : "open") this one."
    }
    private var waiting: Bool { account.work != nil }

    var body: some View {
        PageFrame(title: "Account", kicker: account.state?.email, onBack: onBack) {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        SectionHeading(title: "Synced games")
                        // "Synced" under "Synced games" says nothing.
                        if let status = account.state?.status, status != "Synced" {
                            Text(status).font(Atlas.body(14)).foregroundColor(Atlas.muted)
                        }
                    }
                    Spacer(minLength: 0)
                    Button(account.refreshing ? "Refreshing…" : "Refresh") {
                        Feel.select()
                        account.refresh()
                    }
                    .buttonStyle(AtlasButtonStyle())
                    .disabled(account.refreshing || waiting)
                }
                if let line = listLine {
                    Text(line)
                        .font(Atlas.body(15))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if !games.isEmpty || !local.isEmpty {
                    VStack(spacing: 0) {
                        ForEach(Array(games.enumerated()), id: \.element.campaign) { index, row in
                            if index > 0 { RowSeparator() }
                            gameRow(row)
                        }
                        ForEach(Array(local.enumerated()), id: \.element.campaign) { index, row in
                            if index > 0 || !games.isEmpty { RowSeparator() }
                            localRow(row)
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
                let arming = account.armed == NativeAccount.deleteKey
                accountRow(account.work == .deleting ? "Deleting…" : arming ? "Tap again to delete your account" : "Delete account",
                           arming ? "Your synced games are deleted too. Games on this phone stay." : "Your synced games are deleted too",
                           danger: arming) {
                    secondTap(NativeAccount.deleteKey, seconds: 5,
                              announcement: "Tap again to delete your account. Your synced games are deleted too. Games on this phone stay.") {
                        account.deleteAccount()
                    }
                }
            }
            .rowGroup()
        } dock: {
            VStack(alignment: .trailing, spacing: 8) {
                if let problem = account.problem { DockLine(text: problem, colour: Atlas.bad) }
                if let pick, blocked == nil, pick.host {
                    // Other players: hosted online, so the friends take their seats again. Nothing here is replaced.
                    HStack(spacing: 8) {
                        CancelButton(account: account)
                        Button {
                            Feel.commit()
                            account.host(pick.campaign, in: game)
                        } label: {
                            Text(account.work == .opening(pick.campaign) ? "Loading…" : "Host turn \(pick.turn)")
                                .frame(minWidth: 132)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .disabled(waiting)
                        .accessibilityLabel("Host \(pick.name), turn \(pick.turn), online")
                    }
                } else if let pick, blocked == nil {
                    ForEach(costs(of: pick), id: \.self) { DockLine(text: $0) }
                    HStack(spacing: 8) {
                        CancelButton(account: account)
                        Button {
                            account.open(pick.campaign, in: game)
                        } label: {
                            Text(account.work == .opening(pick.campaign) ? "Loading…" : "Continue turn \(pick.turn)")
                                .frame(minWidth: 132)
                        }
                        .buttonStyle(AtlasButtonStyle(filled: true))
                        .disabled(waiting)
                        .accessibilityLabel("Continue \(pick.name), turn \(pick.turn)")
                    }
                } else {
                    if let blocked { DockLine(text: blocked) }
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
        .onAppear {
            account.chosen = nil
            account.armed = nil
        }
    }

    /// Why no synced game is listed ("none yet" only when the last try to load the list worked), or that the ones
    /// listed are from before a refresh that failed.
    private var listLine: String? {
        guard games.isEmpty else {
            return account.state?.listed == true ? nil
                : "This list may be out of date. Tap Refresh to try again."
        }
        if account.state?.listed != true {
            return account.refreshing ? "Looking for synced games…"
                : "Could not load your synced games. Tap Refresh to try again."
        }
        return local.isEmpty ? "No synced games yet. Your games sync after each turn." : nil
    }

    /// What opening it costs on this phone, then, over another game, whether that one can be opened again here.
    private func costs(of row: AccountState.SyncedGame) -> [String] {
        var other: String?
        if !row.newest_here {
            other = account.state?.strands
            if other == nil, row.forecast == nil, game.snapshot != nil {
                other = "Your current game stays saved on this phone."
            }
        }
        return [row.forecast, other].compactMap { $0 }
    }

    /// Run `act` on the second tap; the first arms the row for a few seconds. A double tap never completes it: a second
    /// tap within 0.35 s does nothing (the web's `useTwoTap`).
    private func secondTap(_ key: String, seconds: Double, announcement: String, _ act: () -> Void) {
        if account.armed == key {
            guard Date().timeIntervalSince(armedAt) > 0.35 else { return }
            account.armed = nil
            Feel.commit()
            act()
        } else {
            Feel.select()
            let now = Date()
            account.armed = key
            armedAt = now
            UIAccessibility.post(notification: .announcement, argument: announcement)
            DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { if armedAt == now { account.armed = nil } }
        }
    }

    private func gameRow(_ row: AccountState.SyncedGame) -> some View {
        let on = row.campaign == account.chosen
        let arming = account.armed == row.campaign
        return HStack(spacing: 0) {
            Button {
                Feel.select()
                account.chosen = on ? nil : row.campaign
                account.problem = nil
            } label: {
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("\(row.name) · Turn \(row.turn)")
                            .font(Atlas.strong(17))
                            .foregroundColor(Atlas.ink)
                            .fixedSize(horizontal: false, vertical: true)
                        Text(account.work == .removing(row.campaign) ? "Removing…"
                             : arming ? row.removal ?? "Tap × again to remove this synced game" : row.detail)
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
                let spoken = row.removal?.replacingOccurrences(of: "Tap × again", with: "Tap again")
                    ?? "Tap again to remove \(row.name), turn \(row.turn), from your account."
                secondTap(row.campaign, seconds: 4, announcement: spoken) {
                    if on { account.chosen = nil }
                    account.remove(row.campaign)
                }
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundColor(arming ? Atlas.bad : Atlas.muted)
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel(arming ? "Tap again to remove \(row.name), turn \(row.turn), from your account"
                                : "Remove \(row.name), turn \(row.turn)")
        }
        .disabled(waiting)
    }

    private func localRow(_ local: AccountState.LocalGame) -> some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Turn \(local.turn) on this phone")
                    .font(Atlas.strong(17))
                    .foregroundColor(Atlas.ink)
                Text("\(local.name) · not synced")
                    .font(Atlas.body(13))
                    .foregroundColor(Atlas.muted)
            }
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            Button(account.work == .syncing(local.campaign) ? "Syncing…" : "Sync") {
                Feel.select()
                account.syncLocal(local.campaign)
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
