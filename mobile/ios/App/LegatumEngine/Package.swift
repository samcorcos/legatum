// swift-tools-version: 5.9
import PackageDescription

// Legatum's engine as native code (crates/native, issue 2280), the web-view bridge the game reaches it through, and
// the natively drawn map (crates/render, issue 2298).
// LegatumEngineC.xcframework is built from the Rust crate by tools/release/ios-engine.sh; it is not in Git.
let package = Package(
    name: "LegatumEngine",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "LegatumEngine", targets: ["LegatumEngine"])
    ],
    targets: [
        .binaryTarget(name: "LegatumEngineC", path: "LegatumEngineC.xcframework"),
        .target(
            name: "LegatumEngine",
            dependencies: ["LegatumEngineC"],
            // The Rust map renderer (crates/render, through wgpu) draws with Metal.
            linkerSettings: [
                .linkedFramework("Metal"),
                .linkedFramework("QuartzCore"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("Foundation"),
                // Live game feedback (LiveFeedback.swift): speech to text from the microphone.
                .linkedFramework("Speech"),
                .linkedFramework("AVFoundation"),
            ]
        )
    ]
)
