import UIKit
import LegatumEngine

/// The app opens straight into its SwiftUI game screens (`NativeScreens`, in LegatumEngine); no web view plays the
/// game (docs/design/decisions/2026-12/22-native-screens-default.md).
class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        window = UIWindow(windowScene: windowScene)
        window?.rootViewController = NativeScreens.makeRoot()
        window?.makeKeyAndVisible()
    }
}
