import UIKit
import Capacitor
import LegatumEngine

class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }

        window = UIWindow(windowScene: windowScene)
        window?.rootViewController = AppViewController()
        window?.makeKeyAndVisible()

        SceneDelegateProxy.shared.scene(scene, willConnectTo: session, options: connectionOptions)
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
