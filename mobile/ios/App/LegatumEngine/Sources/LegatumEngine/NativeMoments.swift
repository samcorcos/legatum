import AVFoundation
import Combine
import SwiftUI
import UIKit

// The game's big moments (plans/native-client.md, Phase 2b): your new era, a new Age's score check, a world wonder
// finished or lost, a city lost, a team reaching its victory target, your empire's fall, and the end of the game. The session finds them in the turn's
// events and queues them (crates/native/src/moments.rs); the snapshot's `moment` is the one on screen. Each is a
// simple full-screen plate over everything, its film first when it has one, closed only by its own buttons: the
// filled one bottom right, a quiet one beside it.

/// One moment (`Moment` in crates/native/src/moments.rs).
struct MomentInfo: Decodable, Equatable {
    /// Its place in this session's queue: a new id is a new moment.
    let id: Int
    /// "era", "age", "wonder", "wonder_lost", "city_lost", "hold", "fallen", "victory", "defeat" or "draw".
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
    /// "research", "production", "race", "pay" (queue the Age card's payment), "game_report" or "title"; nil puts the
    /// moment away.
    let action: String?
    /// The quiet button beside it.
    let later: String?
    /// "title" when the quiet button leaves for the title screen; nil when it only puts the moment away.
    let laterAction: String?
    /// Shown again from the dock's Final standings button: no arrival haptic and no film.
    let replay: Bool?

    var isLoss: Bool { tone == "bad" }
    /// A loss drains its painting. A rival at its target is only a warning, so that one keeps its color.
    var losesColor: Bool { isLoss && kind != "hold" }
    /// Some quiet button shows beside the filled one.
    var hasQuiet: Bool { later != nil || at != nil }
}

struct MomentVpInfo: Decodable, Equatable {
    let have: Int
    let target: Int
    /// The new Age card's VP, ringed until paid.
    let fresh: Int
    /// "You" or "Your team", as the plate says it.
    let who: String
}

struct MomentCardInfo: Decodable, Equatable {
    let name: String
    let text: String
    let vp: Int
    let paid: Bool
    /// "Replaces your payment for the Tribute." when another Age's payment is queued.
    let replaces: String?
}

struct MomentStandingInfo: Decodable, Equatable {
    let name: String
    /// The place, from the game's ranking (ties share one).
    let rank: Int
    let vp: Int
    /// The score, in a game decided on score at its turn limit.
    let score: Int?
    let mine: Bool
    let alive: Bool
}

extension NativeGame {
    /// The filled button: put the moment away and do what it says. One haptic each: leaving has its own, paying
    /// gets the order's (`Feel.after`), the rest a light tap.
    func momentPrimary(_ moment: MomentInfo) {
        switch moment.action {
        case "title":
            backToTitle()
        case "pay":
            // A quick second Continue does not pay the card behind it.
            guard !isSettling else { return }
            momentToMap()
            send(["m": "dismiss_moment", "act": true])
        default:
            momentToMap()
            Feel.select()
            send(["m": "dismiss_moment", "act": true])
        }
    }

    /// An online turn can resolve under Players or Settings, which the session does not close: they go away, so the
    /// map or the picker the button leads to shows.
    private func momentToMap() {
        closeOnlineSeats()
        sidePage = nil
        sideProblem = nil
    }

    /// The quiet button: leave for the title, or only put the moment away.
    func momentLater(_ moment: MomentInfo) {
        if moment.laterAction == "title" {
            backToTitle()
        } else {
            Feel.select()
            send(["m": "dismiss_moment"])
        }
    }

    /// Put the moment away and glide the map to where it happened.
    func momentShow(_ at: HexPos) {
        momentToMap()
        Feel.select()
        send(["m": "dismiss_moment"])
        focus(at)
    }

    /// Escape (VoiceOver's two-finger scrub): the quiet button unless it leaves the game, else Continue.
    func momentEscape(_ moment: MomentInfo) {
        if moment.later != nil, moment.laterAction != "title" {
            momentLater(moment)
        } else {
            Feel.select()
            send(["m": "dismiss_moment"])
        }
    }

    /// The end again, from the dock's Final standings button once the game is over.
    func momentShowEnd() {
        Feel.select()
        send(["m": "show_end"])
    }

    /// The moment's haptic as it comes on screen (docs/design/haptics.md: greatWork, cityLost, vpLost, eliminated,
    /// victory, defeat); a good moment that is not the end is a firm tap. Its sound came with the turn (`Feel.turn`).
    static func momentFeel(_ moment: MomentInfo) {
        switch moment.kind {
        case "victory":
            Feel.notify(.success)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.36) { Feel.thump(.rigid) }
        case "wonder":
            Feel.notify(.success)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
        case "defeat":
            Feel.thump(.heavy)
        case "fallen":
            Feel.notify(.error)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
        case "city_lost":
            Feel.notify(.error)
        case "wonder_lost":
            Feel.notify(.warning)
        case "hold":
            // Your own target reached is a triumph (greatWork); anyone else's is the alarm of a war on you (warDeclared).
            Feel.notify(moment.tone == "good" ? .success : .error)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
        default:
            Feel.thump(.medium)
        }
    }
}

/// A file the app carries in its web folder (Capacitor copies app/dist to public/).
private func momentBundled(_ path: String?) -> URL? {
    guard let path, let web = Bundle.main.url(forResource: "public", withExtension: nil) else { return nil }
    let url = web.appendingPathComponent(path)
    return FileManager.default.fileExists(atPath: url.path) ? url : nil
}

/// The era paintings, decoded once each (never in a view's body).
enum MomentPaintingCache {
    private static var kept: [String: UIImage] = [:]

    static func image(_ path: String?) -> UIImage? {
        guard let path else { return nil }
        if let image = kept[path] { return image }
        guard let url = momentBundled(path), let image = UIImage(contentsOfFile: url.path) else { return nil }
        kept[path] = image
        return image
    }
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
    /// The plate ignores taps for a moment after a film, so a tap meant for the film does not press its buttons.
    @State private var settling = false
    /// The moment whose haptic has played: each plays once.
    @State private var felt: Int?

    private var filmURL: URL? {
        reduceMotion || filmDone == moment.id || moment.replay == true ? nil : momentBundled(moment.film)
    }

    var body: some View {
        ZStack {
            if let film = filmURL {
                // During a film, escape only ends the film (MomentFilmView).
                MomentFilmView(url: film, kicker: moment.kicker, title: moment.title, game: game) {
                    filmEnded()
                }
                .transition(.opacity)
            } else {
                MomentPlate(moment: moment, waiting: waiting, game: game)
                    .allowsHitTesting(!settling)
                    .accessibilityAction(.escape) { game.momentEscape(moment) }
                    .transition(.opacity)
            }
        }
        .onAppear { arrived() }
        .onChange(of: moment.id) { _ in arrived() }
    }

    /// A new moment: its haptic once, a beat after the turn's own, and VoiceOver moves to it.
    private func arrived() {
        UIAccessibility.post(notification: .screenChanged, argument: nil)
        guard felt != moment.id else { return }
        felt = moment.id
        if moment.replay == true { return }
        let shown = moment
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { NativeGame.momentFeel(shown) }
    }

    private func filmEnded() {
        settling = true
        withAnimation(.easeOut(duration: 0.22)) { filmDone = moment.id }
        UIAccessibility.post(notification: .screenChanged, argument: nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { settling = false }
    }
}

/// A film, the whole landscape frame letterboxed on a dark backdrop (legatum-ui, Cinematics), its kicker and title
/// above, and Skip in the quiet style below. A tap anywhere also ends it, and so does a film that cannot play. Live
/// feedback stops listening while it plays.
struct MomentFilmView: View {
    let url: URL
    let kicker: String
    let title: String
    @ObservedObject var game: NativeGame
    let done: () -> Void
    @State private var player: AVPlayer?
    @State private var ended = false
    @State private var watch: AnyCancellable?

    private func finish() {
        guard !ended else { return }
        ended = true
        player?.pause()
        watch = nil
        NativeSound.shared.filmPlaying(false)
        game.feedback.setPaused(false)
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
        .overlay(MomentClock(game: game), alignment: .topTrailing)
        .contentShape(Rectangle())
        .onTapGesture { finish() }
        .onAppear {
            game.feedback.setPaused(true)
            NativeSound.shared.filmPlaying(true)
            let made = AVPlayer(url: url)
            player = made
            watch = made.currentItem?.publisher(for: \.status)
                .receive(on: DispatchQueue.main)
                .sink { status in if status == .failed { finish() } }
            made.play()
        }
        .onDisappear {
            player?.pause()
            NativeSound.shared.filmPlaying(false)
            game.feedback.setPaused(false)
        }
        .onReceive(NotificationCenter.default.publisher(for: .AVPlayerItemDidPlayToEndTime)) { note in
            if let item = note.object as? AVPlayerItem, item == player?.currentItem { finish() }
        }
        .onReceive(NotificationCenter.default.publisher(for: .AVPlayerItemFailedToPlayToEndTime)) { note in
            if let item = note.object as? AVPlayerItem, item == player?.currentItem { finish() }
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { finish() }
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

/// The time left this turn over a plate or a film, which cover the map's own clock (`OnlineSeatBar`): only in a
/// connected online game with a turn timer, and never in the way of a tap.
struct MomentClock: View {
    @ObservedObject var game: NativeGame

    var body: some View {
        if let snapshot = game.snapshot, !snapshot.finished, let online = snapshot.online,
           online.connection == "open", let seconds = online.secondsLeft {
            HStack(spacing: 6) {
                Image(systemName: "clock")
                Text(OnlineWords.clock(seconds))
                    .font(Atlas.number(14))
            }
            .font(Atlas.body(14))
            .foregroundColor(Atlas.ink)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Capsule().fill(Atlas.paper))
            .overlay(Capsule().stroke(Atlas.rule, lineWidth: 1))
            .padding(.top, 8)
            .padding(.trailing, 16)
            .allowsHitTesting(false)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(OnlineWords.timeLeft(seconds))
        }
    }
}

/// The height of the plate's words, so the painting takes the rest.
struct MomentTextHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// The plate: the era painting filling the free height up to the top edge, faded into the paper (greyed for a
/// loss); at the bottom the kicker, the title, at most three lines, the score check's boxes and card or the end's
/// first three; then the quiet button and the filled one bottom right.
struct MomentPlate: View {
    let moment: MomentInfo
    let waiting: Int
    @ObservedObject var game: NativeGame
    @State private var painting: UIImage?
    @State private var textHeight: CGFloat = 0

    var body: some View {
        VStack(spacing: 0) {
            GeometryReader { outer in
                let top = outer.safeAreaInsets.top
                ScrollView {
                    VStack(spacing: 0) {
                        art(width: outer.size.width, height: top + max(220, outer.size.height - textHeight))
                        words
                            .background(GeometryReader { inner in
                                Color.clear.preference(key: MomentTextHeight.self, value: inner.size.height)
                            })
                    }
                }
                .ignoresSafeArea(edges: .top)
            }
            .onPreferenceChange(MomentTextHeight.self) { textHeight = $0 }
            dock
        }
        .background(Atlas.paper.ignoresSafeArea())
        .overlay(MomentClock(game: game), alignment: .topTrailing)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .onAppear { painting = MomentPaintingCache.image(moment.art) }
        .onChange(of: moment.art) { painting = MomentPaintingCache.image($0) }
    }

    /// The painting takes the plate's width exactly: a filled image is as wide as its height asks, and a flexible frame
    /// (`maxWidth: .infinity`) would keep that width and push the words off the screen.
    @ViewBuilder private func art(width: CGFloat, height: CGFloat) -> some View {
        if let painting {
            Image(uiImage: painting)
                .resizable()
                .aspectRatio(contentMode: .fill)
                .frame(width: width, height: height)
                .clipped()
                .grayscale(moment.losesColor ? 1 : 0)
                .overlay(
                    LinearGradient(colors: [Atlas.paper.opacity(0), Atlas.paper], startPoint: .center, endPoint: .bottom)
                )
                .accessibilityHidden(true)
        } else {
            Color.clear.frame(width: width, height: height)
        }
    }

    private var words: some View {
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
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 20)
        .padding(.bottom, 16)
    }

    /// The quiet buttons left, the filled one bottom right (legatum-ui: one call to action, bottom right). The filled
    /// one keeps a minimum width only when it stands alone. Side by side they must fit with both labels whole; when
    /// they do not (at 320 pt, "Leave game" and "Watch the rest of the game"), they stack, the filled button at the
    /// bottom right. iOS 15 has no `ViewThatFits`, so a dock with a quiet button stacks there.
    private var dock: some View {
        Group {
            if !moment.hasQuiet {
                row
            } else if #available(iOS 16, *) {
                ViewThatFits(in: .horizontal) {
                    row
                    stacked
                }
            } else {
                stacked
            }
        }
        .padding(16)
        .background(Atlas.paper)
        .overlay(Rectangle().fill(Atlas.rule).frame(height: 1), alignment: .top)
    }

    private var row: some View {
        HStack(spacing: 8) {
            quiet
            Spacer(minLength: 0)
            primary
        }
    }

    private var stacked: some View {
        VStack(alignment: .trailing, spacing: 8) {
            HStack(spacing: 8) {
                quiet
                Spacer(minLength: 0)
            }
            primary
        }
    }

    @ViewBuilder private var quiet: some View {
        if let at = moment.at, moment.later == nil {
            Button("Show on map") { game.momentShow(at) }
                .buttonStyle(AtlasButtonStyle())
        }
        if let later = moment.later {
            Button(later) { game.momentLater(moment) }
                .buttonStyle(AtlasButtonStyle())
        }
    }

    private var primary: some View {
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
            .frame(minWidth: moment.hasQuiet ? nil : 132)
        }
        .buttonStyle(AtlasButtonStyle(filled: true))
        .accessibilityHint(waiting > 0 ? "\(waiting) more after this" : "")
    }
}

/// Your VP as the target's boxes: gold for what you hold, the new Age card ringed in gold, the rest open (dashed).
struct MomentBoxes: View {
    let vp: MomentVpInfo

    var body: some View {
        let target = max(1, vp.target)
        let have = min(vp.have, target)
        let fresh = min(vp.fresh, target - have)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 4) {
                ForEach(0..<target, id: \.self) { i in
                    let box = RoundedRectangle(cornerRadius: 3)
                    if i < have {
                        box.fill(Atlas.vp).frame(height: 22)
                    } else if i < have + fresh {
                        box.fill(Atlas.paper)
                            .overlay(box.stroke(Atlas.vp, lineWidth: 2))
                            .frame(height: 22)
                    } else {
                        box.fill(Atlas.paper)
                            .overlay(box.stroke(Atlas.rule, style: StrokeStyle(lineWidth: 1, dash: [3, 2])))
                            .frame(height: 22)
                    }
                }
            }
            Text("\(vp.have) of \(vp.target) VP")
                .font(Atlas.number(14))
                .foregroundColor(Atlas.vp)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(vp.who) \(vp.who == "You" ? "hold" : "holds") \(vp.have) of \(vp.target) VP")
    }
}

/// The plate's framed panel: paper inside an ink hairline (not the tappable rows' group).
private struct MomentFramed: ViewModifier {
    func body(content: Content) -> some View {
        content
            .background(Atlas.paper)
            .overlay(Rectangle().stroke(Atlas.ink, lineWidth: 1))
    }
}

/// The new Age's card as one panel: its name, its rule and whether you can pay it, its VP.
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
                if let replaces = card.replaces {
                    Text(replaces)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 4)
            Text("+\(card.vp) VP")
                .font(Atlas.number(15))
                .foregroundColor(Atlas.vp)
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .modifier(MomentFramed())
        .accessibilityElement(children: .combine)
    }
}

/// The end's first three: the winner first, then by VP (by score in a game decided on score), each with its place.
struct MomentPodium: View {
    let standings: [MomentStandingInfo]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeading(title: "Final standings")
            VStack(spacing: 0) {
                ForEach(Array(standings.enumerated()), id: \.offset) { index, row in
                    if index > 0 { Rectangle().fill(Atlas.rule).frame(height: 1) }
                    HStack {
                        Text("\(row.rank). \(row.name)")
                            .font(Atlas.body(16).weight(row.mine ? .semibold : .regular))
                            .foregroundColor(row.alive ? Atlas.ink : Atlas.muted)
                        Spacer(minLength: 8)
                        if let score = row.score {
                            Text("Score \(score)")
                                .font(Atlas.number(15))
                                .foregroundColor(Atlas.ink)
                        } else {
                            Text("\(row.vp) VP")
                                .font(Atlas.number(15))
                                .foregroundColor(Atlas.vp)
                        }
                    }
                    .padding(.vertical, 10)
                    .padding(.horizontal, 12)
                    .accessibilityElement(children: .combine)
                }
            }
            .modifier(MomentFramed())
        }
    }
}
