// swift-tools-version: 5.9
import PackageDescription

// Legatum's engine as native code (crates/native, issue 2280) and the web-view bridge the game reaches it through.
// LegatumEngineC.xcframework is built from the Rust crate by tools/release/ios-engine.sh; it is not in Git.
let package = Package(
    name: "LegatumEngine",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "LegatumEngine", targets: ["LegatumEngine"])
    ],
    targets: [
        .binaryTarget(name: "LegatumEngineC", path: "LegatumEngineC.xcframework"),
        .target(name: "LegatumEngine", dependencies: ["LegatumEngineC"])
    ]
)
