import AVFoundation
import Combine
import SwiftUI
import UIKit

// The game's big moments (plans/native-client.md, Phase 2b): a war declared on you, a treaty broken, your new era, a new
// Age's score check, a victory point scored, an empire met, your first unit of a kind, a natural wonder found, the
// turn's technologies, a world wonder finished or lost, a city lost, a team reaching its victory target, your empire's
// fall, and the end of the game. The first barbarian raid is a film with no plate. The session finds them in the turn's
// events and queues them (crates/native/src/moments.rs); the snapshot's `moment` is the one on screen. Each is a
// simple full-screen plate over everything, its film first when it has one, closed only by its own buttons: the
// filled one bottom right, a quiet one beside it, and a × at the top while more wait.

/// One moment (`Moment` in crates/native/src/moments.rs).
struct MomentInfo: Decodable, Equatable {
    /// Its place in this session's queue: a new id is a new moment.
    let id: Int
    /// "vp", "unit", "natural" (a natural wonder), "raid" (its film only), "war", "ally_war", "breach", "alliance_ended", "era", "age", "meeting", "tech", "wonder", "wonder_lost",
    /// "city_lost", "hold", "fallen", "victory", "defeat" or "draw".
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
    /// A point scored: the next one within reach.
    let next: MomentNextInfo?
    let standings: [MomentStandingInfo]
    /// The people it is about ("Rome"): at first contact their portrait on the era's painting, for an alarm their own
    /// painting across the top.
    let people: String?
    /// What stands on the era's painting instead: a wonder, a technology's first unit or building.
    let figure: MomentFigureInfo?
    /// First contact: how its people greet you.
    let greeting: MomentGreetingInfo?
    /// Icon rows: an alarm's facts, a people's strength and price.
    let facts: [MomentFactInfo]
    /// A technology's first unlocks.
    let unlocks: [MomentUnlockInfo]
    /// A war's armies, yours first.
    let army: [MomentArmyInfo]
    /// The filled button's words.
    let primary: String
    /// "research", "production", "race", "pay" (queue the Age card's payment), "show" (the map, where it happened),
    /// "game_report" or "title"; nil puts the moment away.
    let action: String?
    /// The quiet button beside it.
    let later: String?
    /// "title" when the quiet button leaves for the title screen, "diplomacy" when it opens the empire's page, "guide"
    /// when it opens How to Play over the plate; nil when it only puts the moment away.
    let laterAction: String?
    /// Shown again from the dock's Final standings button: no arrival haptic and no film.
    let replay: Bool?

    var isLoss: Bool { tone == "bad" }
    /// A loss drains its painting; a warning (a war, a rival at its target) keeps its color.
    var losesColor: Bool { ["city_lost", "wonder_lost", "fallen", "defeat"].contains(kind) }
    /// A quiet button to the place it happened, when the filled one does not go there itself.
    var quietPlace: HexPos? { later == nil && action != "show" ? at : nil }
    /// Some quiet button shows beside the filled one.
    var hasQuiet: Bool { later != nil || quietPlace != nil }
    /// An alarm about a people shows their painting across the top, as the web's alarm plate does.
    var rival: String? {
        ["war", "ally_war", "breach", "alliance_ended", "hold"].contains(kind) ? people : nil
    }
}

struct MomentGreetingInfo: Decodable, Equatable {
    /// "Salvete."
    let native: String
    /// "Greetings."
    let meaning: String
}

struct MomentFactInfo: Decodable, Equatable {
    /// The icon's web name.
    let icon: String
    /// "good", "bad" or "neutral".
    let tone: String
    let text: String
    /// "Strength" or "Weakness", for a met people's: spoken first, and the line takes the color.
    let label: String?

    var color: Color { tone == "good" ? Atlas.good : tone == "bad" ? Atlas.bad : Atlas.ink }
}

struct MomentFigureInfo: Decodable, Equatable {
    let art: String
    let unit: Bool
}

struct MomentUnlockInfo: Decodable, Equatable {
    let picture: PictureInfo
    let name: String
    /// Its price and where it is built soonest, or why it can't be; nil for a rule, whose name says it.
    let text: String?
}

struct MomentArmyInfo: Decodable, Equatable {
    let name: String
    let points: Int
    let mine: Bool
}

struct MomentVpInfo: Decodable, Equatable {
    let have: Int
    let target: Int
    /// The new Age card's VP, ringed until paid.
    let fresh: Int
    /// The VP this plate is about, counted in `have` already; 0 on the score check.
    let gained: Int
    /// A score game: the points those add.
    let score: Int?
    /// "You" or "Your team", as the plate says it.
    let who: String
}

struct MomentCardInfo: Decodable, Equatable {
    let name: String
    let text: String
    let vp: Int
    let paid: Bool
    /// What paying it now leaves you with.
    let risk: String?
    /// "Replaces your payment for the Tribute." when another Age's payment is queued.
    let replaces: String?
}

struct MomentNextInfo: Decodable, Equatable {
    /// "Tribute".
    let title: String
    /// "Medieval Age card · You have 120 of 450 Gold".
    let text: String
    /// "1 VP".
    let worth: String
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
    /// Its leader's people, for their portrait; nil while you have not met.
    let people: String?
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
            send(["m": "dismiss_moment", "id": moment.id, "act": true])
        case "show":
            momentShow(moment)
        default:
            momentToMap()
            Feel.select()
            send(["m": "dismiss_moment", "id": moment.id, "act": true])
        }
    }

    /// An online turn can resolve under Players or Settings, which the session does not close: they go away, so the
    /// map or the picker the button leads to shows.
    private func momentToMap() {
        closeOnlineSeats()
        sidePage = nil
        sideProblem = nil
    }

    /// The quiet button: leave for the title, open the empire's page, or only put the moment away.
    func momentLater(_ moment: MomentInfo) {
        if moment.laterAction == "title" {
            backToTitle()
        } else if moment.laterAction == "guide" {
            // Over the plate, which is still there when it closes.
            openGuide()
        } else {
            if moment.laterAction != nil { momentToMap() }
            Feel.select()
            send(["m": "dismiss_moment", "id": moment.id, "later": true])
        }
    }

    /// Put the moment away and glide the map to where it happened (under the next plate, when more wait).
    func momentShow(_ moment: MomentInfo) {
        momentToMap()
        Feel.select()
        send(["m": "dismiss_moment", "id": moment.id])
        if let at = moment.at { focus(at) }
    }

    /// The ×: put this one and the rest away, for the turn report to tell; an alarm not read yet, and the end, stay.
    /// An alarm still leaves the map on the danger.
    func momentCloseAll(_ moment: MomentInfo) {
        Feel.select()
        send(["m": "dismiss_moment", "id": moment.id, "rest": true])
        if moment.kind != "meeting", moment.action == "show", let at = moment.at { focus(at) }
    }

    /// Escape (VoiceOver's two-finger scrub): only put the moment away, as Later and Continue do.
    func momentEscape(_ moment: MomentInfo) {
        Feel.select()
        send(["m": "dismiss_moment", "id": moment.id])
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
        case "wonder", "vp":
            Feel.notify(.success)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
        case "defeat":
            Feel.thump(.heavy)
        case "fallen":
            Feel.notify(.error)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
        case "city_lost", "raid":
            Feel.notify(.error)
        case "wonder_lost", "breach":
            Feel.notify(.warning)
        case "alliance_ended":
            if moment.isLoss { Feel.notify(.warning) } else { Feel.thump(.medium) }
        case "war", "ally_war":
            Feel.notify(.error)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) { Feel.thump(.heavy) }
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
    /// The moment that takes taps: 0.4 s after it or its plate appears, so a second tap meant for End turn, the last
    /// plate or the film does not press its buttons.
    @State private var readyFor: Int?
    @State private var wave = 0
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
                .allowsHitTesting(readyFor == moment.id)
                .transition(.opacity)
            } else if moment.kind == "raid" {
                // A film and no plate: the city's own news follows.
                Color.clear.onAppear { game.send(["m": "dismiss_moment", "id": moment.id]) }
            } else {
                MomentPlate(moment: moment, waiting: waiting, game: game)
                    .allowsHitTesting(readyFor == moment.id)
                    .accessibilityAction(.escape) { game.momentEscape(moment) }
                    .transition(.opacity)
            }
        }
        .onAppear { arrived() }
        .onChange(of: moment.id) { _ in arrived() }
    }

    /// A new moment: its haptic once, a beat after the turn's own, and VoiceOver moves to it.
    private func arrived() {
        // No film to show (Reduce Motion): the raid goes by in its city's news alone.
        if moment.kind == "raid", filmURL == nil { return }
        settle()
        UIAccessibility.post(notification: .screenChanged, argument: nil)
        guard felt != moment.id else { return }
        felt = moment.id
        if moment.replay == true { return }
        let shown = moment
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { NativeGame.momentFeel(shown) }
    }

    private func filmEnded() {
        settle()
        withAnimation(.easeOut(duration: 0.22)) { filmDone = moment.id }
        UIAccessibility.post(notification: .screenChanged, argument: nil)
    }

    private func settle() {
        wave += 1
        readyFor = nil
        let (mine, id) = (wave, moment.id)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
            if wave == mine { readyFor = id }
        }
    }
}

/// The clear layer under the plates. It stays 0.4 s after the last one goes, so the second tap of a double tap never
/// reaches End turn. It stops taps only: VoiceOver moves on to the map at once.
struct MomentTapGuard: View {
    let open: Bool
    @State private var held = false
    @State private var wave = 0

    var body: some View {
        Color.clear
            .contentShape(Rectangle())
            .onTapGesture {}
            .allowsHitTesting(open || held)
            .accessibilityHidden(true)
            .onAppear { held = open }
            .onChange(of: open) { now in
                wave += 1
                let mine = wave
                if now {
                    held = true
                } else {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                        if wave == mine { held = false }
                    }
                }
            }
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
                    if !kicker.isEmpty {
                        Text(kicker)
                            .font(Atlas.body(14))
                            .foregroundColor(Atlas.vellum.opacity(0.8))
                    }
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

/// The width the dock has, and the width its buttons ask for side by side (iOS 15, which has no `ViewThatFits`).
private struct MomentDockWidth: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

private struct MomentRowWidth: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// The plate: the era painting filling the free height up to the top edge, faded into the paper (greyed for a loss), with
/// a met people's portrait, a wonder or a technology's first unlock on it, or an alarm's people across the top; under it
/// the kicker, the title, the lines and icon rows, the score check's boxes and card or the end's first three; then the
/// quiet button and the filled one bottom right. On a small phone the painting shrinks before the words scroll.
struct MomentPlate: View {
    let moment: MomentInfo
    let waiting: Int
    @ObservedObject var game: NativeGame
    @State private var painting: UIImage?
    @State private var textHeight: CGFloat = 0
    @State private var dockWidth: CGFloat = 0
    @State private var rowWidth: CGFloat = 0

    /// The least height of the painting: the web's 24% of the plate, an alarm's 168 pt, room for what stands on it.
    private func leastArt(_ height: CGFloat) -> CGFloat {
        let alarm = ["war", "ally_war", "breach", "alliance_ended", "hold"].contains(moment.kind)
        let standing = moment.people != nil || moment.figure != nil
        return moment.kind == "natural" ? 264 : alarm ? 168 : standing ? max(140, height * 0.24) : height * 0.24
    }

    var body: some View {
        VStack(spacing: 0) {
            GeometryReader { outer in
                let top = outer.safeAreaInsets.top
                ScrollView {
                    VStack(spacing: 0) {
                        if let rival = moment.rival, PeopleArt.has(rival) {
                            PeopleBanner(faction: rival, fades: true)
                                .padding(.top, top)
                        } else {
                            art(width: outer.size.width,
                                height: top + max(leastArt(outer.size.height), outer.size.height - textHeight),
                                top: top)
                        }
                        words
                            .background(GeometryReader { inner in
                                Color.clear.preference(key: MomentTextHeight.self, value: inner.size.height)
                            })
                    }
                    .scrolledContent()
                }
                .showsMoreBelow()
                .ignoresSafeArea(edges: .top)
            }
            .onPreferenceChange(MomentTextHeight.self) { textHeight = $0 }
            dock
        }
        .background(Atlas.paper.ignoresSafeArea())
        .overlay(MomentClock(game: game), alignment: .topTrailing)
        .overlay(closeAll, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .onAppear { painting = MomentPaintingCache.image(moment.art) }
        .onChange(of: moment.art) { painting = MomentPaintingCache.image($0) }
    }

    /// Puts the rest away at once, while more wait.
    @ViewBuilder private var closeAll: some View {
        if waiting > 0 {
            Button { game.momentCloseAll(moment) } label: {
                Image(systemName: "xmark")
                    .font(Atlas.body(16))
                    .foregroundColor(Atlas.ink)
                    .frame(width: 44, height: 44)
                    .background(Circle().fill(Atlas.paper))
                    .overlay(Circle().stroke(Atlas.ink, lineWidth: 1))
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .padding(.top, 8)
            .padding(.leading, 12)
            .accessibilityLabel("Close all")
            .accessibilityHint("Unread warnings, your empire’s fall and the end of the game still open.")
        }
    }

    /// The painting, and on it the people's portrait near the top or the piece standing at its faded foot (the web's
    /// `.m-plate-fig`).
    private func art(width: CGFloat, height: CGFloat, top: CGFloat) -> some View {
        backdrop(width: width, height: height)
            .overlay(portrait.padding(.top, top + 16), alignment: .top)
            .overlay(piece, alignment: .bottom)
    }

    @ViewBuilder private var portrait: some View {
        if let people = moment.people {
            PeoplePortrait(faction: people, size: 104)
                .padding(3)
                .background(Circle().fill(Atlas.paper))
                .accessibilityHidden(true)
        }
    }

    @ViewBuilder private var piece: some View {
        if let figure = moment.figure {
            if moment.kind == "natural" {
                // A natural wonder's painting is a scene of its own, drawn whole.
                GamePicture(art: figure.art, size: 240, frame: .plain)
                    .padding(.bottom, 12)
            } else {
                MomentPiece(art: figure.art, size: 128)
                    .grayscale(moment.losesColor ? 1 : 0)
                    .padding(.bottom, 12)
            }
        }
    }

    /// The painting takes the plate's width exactly: a filled image is as wide as its height asks, and a flexible frame
    /// (`maxWidth: .infinity`) would keep that width and push the words off the screen.
    @ViewBuilder private func backdrop(width: CGFloat, height: CGFloat) -> some View {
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
                if !moment.kicker.isEmpty {
                    Text(moment.kicker)
                        .font(Atlas.body(14))
                        .foregroundColor(moment.isLoss ? Atlas.bad : Atlas.muted)
                }
                Text(moment.title)
                    .font(Atlas.title(30))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
            }
            if let vp = moment.vp {
                MomentBoxes(vp: vp)
            }
            if let greeting = moment.greeting {
                VStack(alignment: .leading, spacing: 2) {
                    Text(greeting.native)
                        .font(Atlas.title(20))
                        .foregroundColor(Atlas.ink)
                    Text(greeting.meaning)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                }
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityElement(children: .combine)
            }
            if !moment.unlocks.isEmpty {
                MomentUnlocks(unlocks: moment.unlocks)
            }
            ForEach(Array(moment.lines.enumerated()), id: \.offset) { _, line in
                Text(line)
                    .font(Atlas.body(14))
                    .foregroundColor(Atlas.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !moment.facts.isEmpty {
                MomentFacts(facts: moment.facts)
            }
            if !moment.army.isEmpty {
                MomentArmies(army: moment.army)
            }
            if let card = moment.card {
                MomentCardRow(card: card)
            }
            if let next = moment.next {
                MomentPanelRow(title: "Next: \(next.title)", text: next.text, worth: next.worth)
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
    /// bottom right. iOS 15 has no `ViewThatFits`, so there the row is measured unseen.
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
                Group {
                    if rowWidth > dockWidth { stacked } else { row }
                }
                .frame(maxWidth: .infinity)
                .background(GeometryReader { Color.clear.preference(key: MomentDockWidth.self, value: $0.size.width) })
                .background(
                    row.fixedSize()
                        .background(GeometryReader {
                            Color.clear.preference(key: MomentRowWidth.self, value: $0.size.width)
                        })
                        .opacity(0)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                )
                .onPreferenceChange(MomentDockWidth.self) { dockWidth = $0 }
                .onPreferenceChange(MomentRowWidth.self) { rowWidth = $0 }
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
        if moment.quietPlace != nil {
            Button("Show on map") { game.momentShow(moment) }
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
                // A long unlock ("Show Highland Park Ford Plant") takes a second line on a small phone.
                Text(moment.primary)
                    .lineLimit(2)
                    .multilineTextAlignment(.center)
                if waiting > 0 {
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
        let old = max(0, have - vp.gained)
        let fresh = min(vp.fresh, target - have)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 4) {
                ForEach(0..<target, id: \.self) { i in
                    let box = RoundedRectangle(cornerRadius: 3)
                    if i < have {
                        // The ones just scored stand out by a dark edge.
                        box.fill(Atlas.vp)
                            .overlay(box.stroke(i >= old ? Atlas.ink : .clear, lineWidth: 2))
                            .frame(height: 22)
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
            if vp.gained > 0 {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Text("+\(vp.gained) VP")
                        .font(Atlas.number(20))
                        .foregroundColor(Atlas.vp)
                    Text(vp.score.map { "+\($0) score" } ?? "\(vp.have) of \(vp.target) to win")
                        .font(Atlas.number(14))
                        .foregroundColor(Atlas.muted)
                }
            } else {
                Text("\(vp.have) of \(vp.target) VP")
                    .font(Atlas.number(14))
                    .foregroundColor(Atlas.vp)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(vp.gained > 0 ? "\(vp.gained) VP scored. " : "")\(vp.who) \(vp.who == "You" ? "hold" : "holds") \(vp.have) of \(vp.target) VP")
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

/// The new Age's card as one panel: its name, its rule and whether you can pay it, what paying it leaves you with.
struct MomentCardRow: View {
    let card: MomentCardInfo

    var body: some View {
        MomentPanelRow(title: "Age card: \(card.name)", text: card.text, more: [card.risk, card.replaces],
                       worth: "+\(card.vp) VP")
    }
}

/// One card worth VP as a framed panel: its name, a line or more under it, and its VP on the right.
struct MomentPanelRow: View {
    let title: String
    let text: String
    var more: [String?] = []
    let worth: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(Atlas.title(17))
                    .foregroundColor(Atlas.ink)
                ForEach([text] + more.compactMap { $0 }, id: \.self) { line in
                    Text(line)
                        .font(Atlas.body(14))
                        .foregroundColor(Atlas.muted)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            Text(worth)
                .font(Atlas.number(15))
                .foregroundColor(Atlas.vp)
                .fixedSize()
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
                    HStack(spacing: 10) {
                        if let people = row.people {
                            PeoplePortrait(faction: people, size: 32)
                                .accessibilityHidden(true)
                        }
                        Text("\(row.rank). \(row.name)")
                            .font(row.mine ? Atlas.strong(16) : Atlas.body(16))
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

/// A wonder, building or unit standing on the plate, its soft shadow under its lowest painted row: a painting carries
/// clear margins of its own, so the shadow is measured, never set at the file's edge.
struct MomentPiece: View {
    let art: String
    let size: CGFloat
    @State private var image: UIImage?
    /// The clear part of the painting's height under the piece, 0 to 1.
    @State private var margin: CGFloat = 0

    var body: some View {
        Color.clear
            .frame(width: size, height: size)
            .overlay {
                if let image {
                    Image(uiImage: image).resizable().scaledToFit()
                        .background(shadow, alignment: .bottom)
                }
            }
            .accessibilityHidden(true)
            .task(id: art) {
                let loaded = await GameArt.load(art, pixels: Int(size * UIScreen.main.scale))
                margin = loaded.map(Self.clearFoot) ?? 0
                image = loaded
            }
    }

    private var shadow: some View {
        EllipticalGradient(colors: [Atlas.ink.opacity(0.42), Atlas.ink.opacity(0)], center: .center,
                           startRadiusFraction: 0, endRadiusFraction: 0.5)
            .frame(width: size * 0.76, height: 14)
            .offset(y: 5 - size * margin)
    }

    /// How much of the painting's height is clear below its lowest opaque row.
    private static func clearFoot(_ image: UIImage) -> CGFloat {
        guard let cg = image.cgImage else { return 0 }
        let side = 128
        var alpha = [UInt8](repeating: 0, count: side * side)
        let drawn: Bool = alpha.withUnsafeMutableBytes { bytes in
            guard let context = CGContext(data: bytes.baseAddress, width: side, height: side, bitsPerComponent: 8,
                                          bytesPerRow: side, space: CGColorSpaceCreateDeviceGray(),
                                          bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue) else { return false }
            context.draw(cg, in: CGRect(x: 0, y: 0, width: side, height: side))
            return true
        }
        // The first row in memory is the painting's top.
        guard drawn, let lowest = alpha.lastIndex(where: { $0 > 127 }) else { return 0 }
        return CGFloat(side - 1 - lowest / side) / CGFloat(side)
    }
}

/// An alarm's facts, or a met people's strength and price: an icon and a line each.
struct MomentFacts: View {
    let facts: [MomentFactInfo]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(facts.enumerated()), id: \.offset) { _, fact in
                HStack(alignment: .top, spacing: 10) {
                    GameIcon(name: fact.icon, size: 20)
                        .foregroundColor(fact.color)
                    Text(fact.text)
                        .font(Atlas.body(14))
                        .foregroundColor(fact.label == nil ? Atlas.ink : fact.color)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(fact.label.map { "\($0): \(fact.text)" } ?? fact.text)
            }
        }
    }
}

/// What a technology unlocks: each one's painting, its name, and its price where it is built soonest.
struct MomentUnlocks: View {
    let unlocks: [MomentUnlockInfo]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(Array(unlocks.enumerated()), id: \.offset) { _, unlock in
                HStack(spacing: 12) {
                    GamePicture(unlock.picture, size: 40, frame: .plain)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(unlock.name)
                            .font(Atlas.title(17))
                            .foregroundColor(Atlas.ink)
                        if let text = unlock.text {
                            Text(text)
                                .font(Atlas.body(14))
                                .foregroundColor(Atlas.muted)
                        }
                    }
                    .fixedSize(horizontal: false, vertical: true)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}

/// Each side's army points in a war, yours first.
struct MomentArmies: View {
    let army: [MomentArmyInfo]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Army points")
                .font(Atlas.body(14))
                .foregroundColor(Atlas.muted)
            ForEach(Array(army.enumerated()), id: \.offset) { _, side in
                HStack(alignment: .firstTextBaseline) {
                    Text(side.name)
                        .font(Atlas.body(16))
                    Spacer(minLength: 8)
                    Text(side.points.formatted())
                        .font(Atlas.number(16))
                        .fixedSize()
                }
                .foregroundColor(Atlas.ink)
                .accessibilityElement(children: .combine)
            }
        }
    }
}
