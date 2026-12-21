import UIKit
import Capacitor
import LegatumEngine

class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }

        window = UIWindow(windowScene: windowScene)
        window?.rootViewController = firstScreens()
        window?.makeKeyAndVisible()

        SceneDelegateProxy.shared.scene(scene, willConnectTo: session, options: connectionOptions)
    }

    /// The classic screens (the web build), or the native game screens when the Settings switch "Native game screens
    /// (test)" is on (plans/native-client.md, Phase 2a). With it on, the web view is never created; if the native
    /// side cannot start, the classic screens open with a short notice.
    private func firstScreens() -> UIViewController {
        guard NativeScreens.isOn else { return AppViewController() }
        if let problem = NativeScreens.startProblem() {
            DispatchQueue.main.async { [weak self] in self?.showClassic(because: problem) }
            return AppViewController()
        }
        return NativeScreens.makeRoot { [weak self] reason in
            self?.showClassic(because: reason)
        }
    }

    /// Swap in the classic screens, saying why when the native screens failed.
    private func showClassic(because reason: String?) {
        guard let window else { return }
        if !(window.rootViewController is AppViewController) {
            window.rootViewController = AppViewController()
        }
        guard let reason else { return }
        let note = UILabel()
        note.text = "  The new game screens could not start, so the classic screens are open. \(reason)  "
        note.numberOfLines = 0
        note.font = .systemFont(ofSize: 14, weight: .medium)
        note.textColor = UIColor(red: 0xF2 / 255, green: 0xEA / 255, blue: 0xD8 / 255, alpha: 1)
        note.backgroundColor = UIColor(red: 0x2B / 255, green: 0x24 / 255, blue: 0x19 / 255, alpha: 0.92)
        note.layer.cornerRadius = 10
        note.layer.masksToBounds = true
        note.translatesAutoresizingMaskIntoConstraints = false
        window.addSubview(note)
        NSLayoutConstraint.activate([
            note.leadingAnchor.constraint(equalTo: window.safeAreaLayoutGuide.leadingAnchor, constant: 12),
            note.trailingAnchor.constraint(equalTo: window.safeAreaLayoutGuide.trailingAnchor, constant: -12),
            note.topAnchor.constraint(equalTo: window.safeAreaLayoutGuide.topAnchor, constant: 8),
        ])
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) {
            UIView.animate(withDuration: 0.25, animations: { note.alpha = 0 }, completion: { _ in note.removeFromSuperview() })
        }
    }

    func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) {
        SceneDelegateProxy.shared.scene(scene, openURLContexts: URLContexts)
    }

    func scene(_ scene: UIScene, continue userActivity: NSUserActivity) {
        SceneDelegateProxy.shared.scene(scene, continue: userActivity)
    }
}

/// Capacitor's view controller with the native engine bridged into its web view (issue 2280): the game calls the
/// engine as native code, so it runs with Lockdown Mode on, where iOS turns WebAssembly off in the web view.
class AppViewController: CAPBridgeViewController {
    override func capacitorDidLoad() {
        super.capacitorDidLoad()
        // Capacitor calls this once its web view exists and before it loads the game's page.
        guard let webView else { return }
        EngineBridge.install(on: webView)
        // Test entry for the natively drawn map (issue 2298): hold three fingers on the screen.
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(showNativeMap(_:)))
        hold.numberOfTouchesRequired = 3
        hold.minimumPressDuration = 0.5
        hold.cancelsTouchesInView = false
        webView.addGestureRecognizer(hold)
    }

    @objc private func showNativeMap(_ hold: UILongPressGestureRecognizer) {
        guard hold.state == .began, presentedViewController == nil,
              let webView, let owner = EngineBridge.owner(of: webView) else { return }
        present(NativeMapViewController(owner: owner), animated: true)
    }
}
