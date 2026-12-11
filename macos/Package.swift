// swift-tools-version:5.9
//
// DualDesk menu bar app for macOS 13+ (SwiftPM only, no Xcode project).
//
//   CDualDesk      module map over rust/crates/dualdesk-ffi (dualdesk.h)
//   DualDeskKit    pure Swift: JSON models, view model, mappings (tested)
//   DualDeskApp    SwiftUI MenuBarExtra + system adapters (FFI, TCC probes)
//
// Only DualDeskApp links the Rust static library. Build it first with
// scripts/macos/build-app.sh (or the cargo + lipo steps in that script):
// it lands in rust/target/universal-apple-darwin/release/libdualdesk_ffi.a.
import PackageDescription

let rustLibDir = Context.packageDirectory + "/../rust/target/universal-apple-darwin/release"

let package = Package(
    name: "DualDesk",
    platforms: [.macOS(.v13)],
    products: [
        .executable(name: "DualDeskApp", targets: ["DualDeskApp"]),
        .library(name: "DualDeskKit", targets: ["DualDeskKit"]),
    ],
    targets: [
        .systemLibrary(
            name: "CDualDesk",
            path: "Sources/CDualDesk"
        ),
        .target(
            name: "DualDeskKit",
            path: "Sources/DualDeskKit"
        ),
        .executableTarget(
            name: "DualDeskApp",
            dependencies: ["DualDeskKit", "CDualDesk"],
            path: "Sources/DualDeskApp",
            linkerSettings: [
                .unsafeFlags(["-L", rustLibDir]),
                // Rust std on Apple targets (see `rustc --print native-static-libs`).
                .linkedLibrary("iconv"),
                .linkedFramework("IOKit"),
                .linkedFramework("ApplicationServices"),
                .linkedFramework("CoreBluetooth"),
            ]
        ),
        .testTarget(
            name: "DualDeskKitTests",
            dependencies: ["DualDeskKit"],
            path: "Tests/DualDeskKitTests"
        ),
    ]
)
