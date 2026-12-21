import AVFoundation
import Combine
import SwiftUI
import UIKit

// The game's big moments (plans/native-client.md, Phase 2b): your new era, a new Age's score check, a world wonder
// finished or lost, a city lost, your empire's fall, and the end of the game. The session finds them in the turn's
// events and queues them (crates/native/src/moments.rs); the snapshot's `moment` is the one on screen. Each is a
// simple full-screen plate over everything, its film first when it has one, closed only by its own buttons: the
// filled one bottom right, a quiet one beside it.

/// One moment (`Moment` in crates/native/src/moments.rs).
struct MomentInfo: Decodable, Equatable {
    /// Its place in this session's queue: a new id is a new moment.
    let id: Int
    /// "era", "age", "wonder", "wonder_lost", "city_lost", "fallen", "victory", "defeat" or "draw".
    let kind: String
    let kicker: String
    let title: String
    let lines: [String]
    /// "good", "bad" or "neutral".
    let tone: String
    /// The era painting, a path inside the app's web folder.
    let art: String?
    /// The film that plays first, a path inside the app's web folder.
    let film: String?
    let at: HexPos?
    let vp: MomentVpInfo?
    let card: MomentCardInfo?
    let standings: [MomentStandingInfo]
    /// The filled button's words.
    let primary: String
    /// "research", "production" or "title"; nil puts the moment away.
    let action: String?
    /// The quiet button beside it, which only puts the moment away.
    let later: String?

    var isLoss: Bool { tone == "bad" }
}

struct MomentVpInfo: Decodable, Equatable {
    let have: Int
    let target: Int
    /// The new Age card's VP, outlined until paid.
    let fresh: Int
}

struct MomentCardInfo: Decodable, Equatable {
    let name: String
    let text: String
    let vp: Int
    let paid: Bool
}

struct MomentStandingInfo: Decodable, Equatable {
    let name: String
    let vp: Int
    let mine: Bool
    let alive: Bool
}

extension NativeGame {
    /// The filled button: put the moment away and do what it says (choose research or production, or leave).
    func momentPrimary(_ moment: MomentInfo) {
        Feel.select()
        if moment.action == "title" {
            backToTitle()
        } else {
            send(["m": "dismiss_moment", "act": true])
        }
    }

    /// The quiet button: only put the moment away.
    func momentLater() {
        Feel.select()
        send(["m": "dismiss_moment"])
    }

    /// Put the moment away and glide the map to where it happened.
    func momentShow(_ at: HexPos) {
        Feel.select()
        send(["m": "dismiss_moment"])
        focus(at)
    }

    /// The moment's haptic as it comes on screen (docs/design/haptics.md: cityLost, vpLost, eliminated, victory,
    /// defeat); a good moment that is not the end is a firm tap.
    static func momentFeel(_ moment: MomentInfo) {
        let note = UINotificationFeedbackGenerator()
        switch moment.kind {
        case "victory":
            note.notificationOccurred(.success)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.ready() }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.36) { Feel.commitAttack() }
        case "defeat":
            Feel.ready()
        case "fallen":
            note.notificationOccurred(.error)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.ready() }
        case "city_lost":
            note.notificationOccurred(.error)
        case "wonder_lost":
            note.notificationOccurred(.warning)
        default:
            Feel.commit()
        }
    }
}

/// A file the app carries in its web folder (Capacitor copies app/dist to public/).
private func momentBundled(_ path: String?) -> URL? {
    guard let path, let web = Bundle.main.url(forResource: "public", withExtension: nil) else { return nil }
    let url = web.appendingPathComponent(path)
    return FileManager.default.fileExists(atPath: url.path) ? url : nil
}

/// The moment on screen: its film first (none under Reduce Motion, or once it has played or been skipped), then the
/// plate.
struct MomentView: View {
    let moment: MomentInfo
    let waiting: Int
    @ObservedObject var game: NativeGame
    @Environment(\.accessibilityReduceMotion) var reduceMotion
    /// The moment whose film is done: its plate shows.
    @State private var filmDone: Int?

    var body: some View {
        Group {
            if !reduceMotion, filmDone != moment.id, let film = momentBundled(moment.film) {
                MomentFilmView(url: film, kicker: moment.kicker, title: moment.title) {
                    filmDone = moment.id
                }
            } else {
                MomentPlate(moment: moment, waiting: waiting, game: game)
            }
        }
        .onAppear { NativeGame.momentFeel(moment) }
        .onChange(of: moment.id) { _ in NativeGame.momentFeel(moment) }
    }
}

/// A film, the whole landscape frame letterboxed on a dark backdrop (legatum-ui, Cinematics), its kicker and title
/// above, and Skip in the quiet style below. A tap anywhere also ends it.
struct MomentFilmView: View {
    let url: URL
    let kicker: String
    let title: String
    let done: () -> Void
    @State private var player: AVPlayer?
    @State private var ended = false

    private func finish() {
        guard !ended else { return }
        ended = true
        player?.pause()
        done()
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            VStack(spacing: 16) {
                Spacer(minLength: 0)
                VStack(spacing: 4) {
                    Text(kicker)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.vellum.opacity(0.8))
                    Text(title)
                        .font(Atlas.title(28))
                        .foregroundColor(Atlas.vellum)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .padding(.horizontal, 20)
                if let player {
                    MomentPlayerLayer(player: player)
                        .aspectRatio(16 / 9, contentMode: .fit)
                        .accessibilityHidden(true)
                }
                Spacer(minLength: 0)
                HStack {
                    Spacer()
                    Button("Skip") { finish() }
                        .font(Atlas.body(16))
                        .foregroundColor(Atlas.vellum)
                        .frame(minWidth: 88, minHeight: 44)
                        .overlay(Capsule().stroke(Atlas.vellum.opacity(0.6), lineWidth: 1))
                    Spacer()
                }
                .padding(.bottom, 16)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { finish() }
        .onAppear {
            let made = AVPlayer(url: url)
            player = made
            made.play()
        }
        .onDisappear { player?.pause() }
        .onReceive(NotificationCenter.default.publisher(for: .AVPlayerItemDidPlayToEndTime)) { note in
            if let item = note.object as? AVPlayerItem, item == player?.currentItem { finish() }
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }
}

/// The player's layer, letterboxed.
private struct MomentPlayerLayer: UIViewRepresentable {
    let player: AVPlayer

    final class Surface: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
        var playerLayer: AVPlayerLayer { layer as! AVPlayerLayer }
    }

    func makeUIView(context: Context) -> Surface {
        let view = Surface()
        view.playerLayer.videoGravity = .resizeAspect
        view.playerLayer.player = player
        view.backgroundColor = .black
        return view
    }

    func updateUIView(_ view: Surface, context: Context) {
        view.playerLayer.player = player
    }
}

/// The plate: the era painting faded into the paper (greyed for a loss), the kicker, the title, at most three lines,
/// the score check's boxes and card or the end's first three, then the quiet button and the filled one bottom right.
struct MomentPlate: View {
    let moment: MomentInfo
    let waiting: Int
    @ObservedObject var game: NativeGame

    private var painting: UIImage? {
        momentBundled(moment.art).flatMap { UIImage(contentsOfFile: $0.path) }
    }

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let painting {
                        Image(uiImage: painting)
                            .resizable()
                            .aspectRatio(contentMode: .fill)
                            .frame(height: 220)
                            .frame(maxWidth: .infinity)
                            .clipped()
                            .grayscale(moment.isLoss ? 1 : 0)
                            .overlay(
                                LinearGradient(colors: [Atlas.paper.opacity(0), Atlas.paper], startPoint: .center, endPoint: .bottom)
                            )
                            .accessibilityHidden(true)
                    } else {
                        Color.clear.frame(height: 24)
                    }
                    VStack(alignment: .leading, spacing: 14) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(moment.kicker)
                                .font(Atlas.body(14))
                                .foregroundColor(moment.isLoss ? Atlas.bad : Atlas.muted)
                            Text(moment.title)
                                .font(Atlas.title(30))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                                .accessibilityAddTraits(.isHeader)
                        }
                        if let vp = moment.vp {
                            MomentBoxes(vp: vp)
                        }
                        ForEach(Array(moment.lines.enumerated()), id: \.offset) { _, line in
                            Text(line)
                                .font(Atlas.body(16))
                                .foregroundColor(Atlas.ink)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                        if let card = moment.card {
                            MomentCardRow(card: card)
                        }
                        if !moment.standings.isEmpty {
                            MomentPodium(standings: moment.standings)
                        }
                    }
                    .padding(.horizontal, 20)
                }
                .padding(.bottom, 16)
            }
            dock
        }
        .background(Atlas.paper.ignoresSafeArea())
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
    }

    /// The quiet buttons left, the filled one bottom right (legatum-ui: one call to action, bottom right).
    private var dock: some View {
        HStack(spacing: 8) {
            if let at = moment.at, moment.later == nil {
                Button("Show on the map") { game.momentShow(at) }
                    .buttonStyle(AtlasButtonStyle())
            }
            if let later = moment.later {
                Button(later) { game.momentLater() }
                    .buttonStyle(AtlasButtonStyle())
            }
            Spacer(minLength: 0)
            Button {
                game.momentPrimary(moment)
            } label: {
                VStack(spacing: 0) {
                    Text(moment.primary)
                    if waiting > 0, moment.action == nil {
                        Text("\(waiting) more")
                            .font(Atlas.body(12))
                    }
                }
                .frame(minWidth: 132)
            }
            .buttonStyle(AtlasButtonStyle(filled: true))
            .accessibilityHint(waiting > 0 ? "\(waiting) more after this" : "")
        }
        .padding(16)
        .background(Atlas.paper)
        .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
    }
}

/// Your VP as the target's boxes: filled for what you hold, the new Age card outlined, the rest open.
struct MomentBoxes: View {
    let vp: MomentVpInfo

    var body: some View {
        let target = max(1, vp.target)
        let have = min(vp.have, target)
        let fresh = min(vp.fresh, target - have)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 4) {
                ForEach(0..<target, id: \.self) { i in
                    RoundedRectangle(cornerRadius: 3)
                        .fill(i < have ? Atlas.ink : Atlas.vellum)
                        .overlay(
                            RoundedRectangle(cornerRadius: 3)
                                .stroke(i >= have && i < have + fresh ? Atlas.accent : Atlas.rule,
                                        lineWidth: i >= have && i < have + fresh ? 2 : 1)
                        )
                        .frame(height: 22)
                }
            }
            Text("\(vp.have) of \(vp.target) VP")
                .font(Atlas.number(14))
                .foregroundColor(Atlas.muted)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("You hold \(vp.have) of \(vp.target) VP")
    }
}

/// The new Age's card as one row: its name, its rule and whether you can pay it, its VP.
struct MomentCardRow: View {
    let card: MomentCardInfo

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Age card: \(card.name)")
                    .font(Atlas.title(17))
                    .foregroundColor(Atlas.ink)
                Text(card.text)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 4)
            Text("+\(card.vp) VP")
                .font(Atlas.number(15))
                .foregroundColor(card.paid ? Atlas.good : Atlas.ink)
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .rowGroup()
        .accessibilityElement(children: .combine)
    }
}

/// The end's first three: the winner first, then by VP.
struct MomentPodium: View {
    let standings: [MomentStandingInfo]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Final standings")
            VStack(spacing: 0) {
                ForEach(Array(standings.enumerated()), id: \.offset) { index, row in
                    if index > 0 { RowSeparator() }
                    HStack {
                        Text("\(index + 1). \(row.name)")
                            .font(Atlas.body(16).weight(row.mine ? .semibold : .regular))
                            .foregroundColor(row.alive ? Atlas.ink : Atlas.muted)
                        Spacer(minLength: 8)
                        Text("\(row.vp) VP")
                            .font(Atlas.number(15))
                            .foregroundColor(Atlas.ink)
                    }
                    .padding(.vertical, 10)
                    .padding(.horizontal, 12)
                    .accessibilityElement(children: .combine)
                }
            }
            .rowGroup()
        }
    }
}
