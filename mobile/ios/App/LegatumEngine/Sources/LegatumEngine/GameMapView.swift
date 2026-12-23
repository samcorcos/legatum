import QuartzCore
import SwiftUI
import UIKit

/// The game's map on the native screens: a Metal layer the Rust renderer draws into on the engine thread, with
/// drag to pan, pinch to zoom, tap to select, aim and confirm, and hold for a tile's card. There is no double-tap
/// zoom here: waiting to tell a single tap from a double one would delay every tap (the hidden test screen keeps it).
final class GameMapView: MetalLayerView, UIGestureRecognizerDelegate {
    weak var game: NativeGame?
    private var laidOut: CGSize = .zero

    init() {
        super.init(frame: .zero)
        backgroundColor = UIColor(red: 0.90, green: 0.86, blue: 0.77, alpha: 1)
        metalLayer.isOpaque = true
        isMultipleTouchEnabled = true
        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned(_:)))
        pan.maximumNumberOfTouches = 2
        pan.delegate = self
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        pinch.delegate = self
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held(_:)))
        // The web's LONG_PRESS_MS. The hold fails as the finger lifts, so a tap waits for nothing.
        hold.minimumPressDuration = 0.55
        hold.delegate = self
        tap.require(toFail: hold)
        [pan, pinch, tap, hold].forEach(addGestureRecognizer)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard bounds.size != laidOut, bounds.width > 0, bounds.height > 0 else { return }
        laidOut = bounds.size
        let scale = window?.screen.scale ?? UIScreen.main.scale
        contentScaleFactor = scale
        metalLayer.contentsScale = scale
        let width = UInt32(max(1, bounds.width * scale))
        let height = UInt32(max(1, bounds.height * scale))
        metalLayer.drawableSize = CGSize(width: CGFloat(width), height: CGFloat(height))
        game?.mapResized(width: width, height: height, scale: scale)
    }

    private var pixelScale: CGFloat { contentScaleFactor }

    @objc private func panned(_ g: UIPanGestureRecognizer) {
        if g.state == .began { Feel.skipCelebrations() }
        let t = g.translation(in: self)
        game?.pan(dx: Float(t.x * pixelScale), dy: Float(t.y * pixelScale))
        g.setTranslation(.zero, in: self)
    }

    @objc private func pinched(_ g: UIPinchGestureRecognizer) {
        if g.state == .began { Feel.skipCelebrations() }
        guard g.numberOfTouches > 0 else { return }
        let p = g.location(in: self)
        game?.zoom(factor: Float(g.scale), x: Float(p.x * pixelScale), y: Float(p.y * pixelScale))
        g.scale = 1
    }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        guard g.state == .ended else { return }
        let p = g.location(in: self)
        game?.tap(x: Float(p.x * pixelScale), y: Float(p.y * pixelScale))
    }

    /// The tile card opens while the finger is still down.
    @objc private func held(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began else { return }
        let p = g.location(in: self)
        game?.hold(x: Float(p.x * pixelScale), y: Float(p.y * pixelScale))
    }

    func gestureRecognizer(
        _ g: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool { true }
}

/// What the panels cover of the map, in window points: down to `top`, and from `foot`.
struct MapCover: Equatable {
    var top: CGFloat = 0
    var foot: CGFloat?
}

struct MapCoverKey: PreferenceKey {
    static let defaultValue = MapCover()

    static func reduce(value: inout MapCover, nextValue: () -> MapCover) {
        let next = nextValue()
        value.top = max(value.top, next.top)
        value.foot = [value.foot, next.foot].compactMap { $0 }.min()
    }
}

extension View {
    /// This panel covers the map from the top of the screen down (or, for the foot, from here to the bottom).
    func coversMap(foot: Bool = false) -> some View {
        background(GeometryReader { geo in
            let frame = geo.frame(in: .global)
            Color.clear.preference(
                key: MapCoverKey.self,
                value: foot ? MapCover(foot: frame.minY) : MapCover(top: frame.maxY)
            )
        })
    }
}

/// The map view in SwiftUI. The view itself belongs to the game model, so it (and its Metal layer) outlives the map
/// the engine draws into it.
struct MapView: UIViewRepresentable {
    let game: NativeGame

    func makeUIView(context: Context) -> GameMapView { game.mapView }

    func updateUIView(_ view: GameMapView, context: Context) {}
}
