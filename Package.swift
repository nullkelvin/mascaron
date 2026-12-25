// swift-tools-version:5.9
// The Swift player and the Swift maker. Swift packages have to start at the top of a repository; the code is in players/swift and maker.
import PackageDescription

let package = Package(
    name: "Mascaron",
    platforms: [.iOS(.v15), .macOS(.v12), .tvOS(.v15), .visionOS(.v1)],
    products: [
        .library(name: "Mascaron", targets: ["Mascaron"]),
        .library(name: "MascaronMaker", targets: ["MascaronMaker"]),
    ],
    targets: [
        .target(name: "Mascaron", path: "players/swift/Mascaron"),
        .executableTarget(name: "Check", dependencies: ["Mascaron"], path: "players/swift/Check"),
        .target(name: "CMascaronMaker", path: "maker/c", exclude: ["CMakeLists.txt", "readme.md", "test.cpp"], sources: ["mascaron_maker.c"], publicHeadersPath: "include"),
        .target(name: "MascaronMaker", dependencies: ["CMascaronMaker"], path: "maker/swift/MascaronMaker"),
        .executableTarget(name: "MakerCheck", dependencies: ["Mascaron", "MascaronMaker"], path: "maker/swift/Check"),
    ]
)
