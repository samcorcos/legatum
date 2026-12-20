import LegatumEngineC
import QuartzCore
import UIKit

/// A view whose layer is a `CAMetalLayer`, for the Rust renderer to draw into.
final class MetalLayerView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }
    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }
}

/// The map of the game being played, drawn natively by the Rust renderer (crates/render) with Metal: no web view, no
/// JavaScript, so it runs the same with Lockdown Mode on (plans/native-client.md, phase 1b). Drag to pan, pinch to
/// zoom. The readout shows frames submitted per second, the longest gap between them, and the renderer's CPU time
/// per frame.
public final class NativeMapViewController: UIViewController, UIGestureRecognizerDelegate {
    private let owner: UInt32
    private let mapView = MetalLayerView()
    private let readout = UILabel()
    private var map: OpaquePointer?
    private var link: CADisplayLink?
    private static let noGame = " No game to show. Start or continue a game first. "

    /// Shows the game web view `owner` holds (`EngineBridge.owner(of:)`).
    public init(owner: UInt32) {
        self.owner = owner
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .fullScreen
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    deinit {
        link?.invalidate()
        if let map { legatum_map_free(map) }
    }

    public override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        mapView.frame = view.bounds
        mapView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        mapView.metalLayer.isOpaque = true
        view.addSubview(mapView)

        readout.font = .monospacedDigitSystemFont(ofSize: 13, weight: .semibold)
        readout.textColor = .white
        readout.backgroundColor = UIColor.black.withAlphaComponent(0.6)
        readout.numberOfLines = 0
        readout.layer.cornerRadius = 6
        readout.layer.masksToBounds = true
        readout.text = " Native map "
        readout.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(readout)

        let close = UIButton(type: .system)
        close.setTitle("Close", for: .normal)
        close.titleLabel?.font = .systemFont(ofSize: 17, weight: .semibold)
        close.backgroundColor = UIColor.black.withAlphaComponent(0.6)
        close.tintColor = .white
        close.layer.cornerRadius = 8
        close.contentEdgeInsets = UIEdgeInsets(top: 8, left: 14, bottom: 8, right: 14)
        close.addTarget(self, action: #selector(closeTapped), for: .touchUpInside)
        close.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(close)

        let guide = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            readout.leadingAnchor.constraint(equalTo: guide.leadingAnchor, constant: 12),
            readout.topAnchor.constraint(equalTo: guide.topAnchor, constant: 12),
            close.trailingAnchor.constraint(equalTo: guide.trailingAnchor, constant: -12),
            close.topAnchor.constraint(equalTo: guide.topAnchor, constant: 8),
        ])

        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned(_:)))
        pan.maximumNumberOfTouches = 2
        pan.delegate = self
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched(_:)))
        pinch.delegate = self
        let doubleTap = UITapGestureRecognizer(target: self, action: #selector(doubleTapped(_:)))
        doubleTap.numberOfTapsRequired = 2
        [pan, pinch, doubleTap].forEach(mapView.addGestureRecognizer)
    }

    public override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let scale = view.window?.screen.scale ?? UIScreen.main.scale
        mapView.contentScaleFactor = scale
        mapView.metalLayer.contentsScale = scale
        let width = UInt32(max(1, mapView.bounds.width * scale))
        let height = UInt32(max(1, mapView.bounds.height * scale))
        mapView.metalLayer.drawableSize = CGSize(width: CGFloat(width), height: CGFloat(height))
        if let map {
            legatum_map_resize(map, width, height)
        } else {
            let layer = Unmanaged.passUnretained(mapView.metalLayer).toOpaque()
            map = legatum_map_new(layer, width, height)
            // The web build's own paintings, bundled with the app (Capacitor copies app/dist to public/).
            if let map, let web = Bundle.main.url(forResource: "public", withExtension: nil) {
                _ = legatum_map_set_art(map, web.appendingPathComponent("terrain").path, Double(scale))
            }
            if let map, legatum_map_show(map, owner) == 0 {
                showUnavailable()
            } else if map == nil {
                mapView.isHidden = true
                readout.text = " The GPU could not start. "
            }
        }
    }

    public override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
        if #available(iOS 15.0, *) {
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        }
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    public override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        link?.invalidate()
        link = nil
    }

    /// Counting lives in Rust (`legatum_map_frame`), so only frames actually submitted count and a second of
    /// failures reads 0 fps.
    @objc private func tick(_ link: CADisplayLink) {
        guard let map, !mapView.isHidden else { return }
        guard legatum_map_showing(map) != 0 else {
            showUnavailable()
            return
        }
        if let report = legatum_map_frame(map, link.timestamp) {
            readout.text = String(cString: report)
        }
    }

    /// The game is gone (or never was): hide the last image so a stale map is never shown, and keep saying why.
    private func showUnavailable() {
        mapView.isHidden = true
        readout.text = Self.noGame
    }

    private var pixelScale: CGFloat { mapView.contentScaleFactor }

    @objc private func panned(_ g: UIPanGestureRecognizer) {
        guard let map else { return }
        let t = g.translation(in: mapView)
        legatum_map_pan(map, Float(t.x * pixelScale), Float(t.y * pixelScale))
        g.setTranslation(.zero, in: mapView)
    }

    @objc private func pinched(_ g: UIPinchGestureRecognizer) {
        guard let map, g.numberOfTouches > 0 else { return }
        let p = g.location(in: mapView)
        legatum_map_zoom(map, Float(g.scale), Float(p.x * pixelScale), Float(p.y * pixelScale))
        g.scale = 1
    }

    @objc private func doubleTapped(_ g: UITapGestureRecognizer) {
        guard let map else { return }
        let p = g.location(in: mapView)
        legatum_map_zoom(map, 2, Float(p.x * pixelScale), Float(p.y * pixelScale))
    }

    @objc private func closeTapped() {
        dismiss(animated: true)
    }

    public func gestureRecognizer(
        _ g: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool { true }
}
