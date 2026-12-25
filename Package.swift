// swift-tools-version:5.9
// The Swift player. Swift packages have to start at the top of a repository, the code is in players/swift.
import PackageDescription

let package = Package(
    name: "Mascaron",
    platforms: [.iOS(.v15), .macOS(.v12), .tvOS(.v15), .visionOS(.v1)],
    products: [.library(name: "Mascaron", targets: ["Mascaron"])],
    targets: [
        .target(name: "Mascaron", path: "players/swift/Mascaron"),
        .executableTarget(name: "Check", dependencies: ["Mascaron"], path: "players/swift/Check"),
    ]
)
