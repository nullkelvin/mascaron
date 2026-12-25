#if canImport(SwiftUI) && canImport(CoreGraphics)
import CoreGraphics
import SwiftUI

/// SwiftUI: shows a face and keeps it moving. Keep the player in your own state and tell it what to do.
///
///     @State private var player = Player(try! Face(contentsOf: Bundle.main.url(forResource: "ana", withExtension: "masc")!))
///     MascaronView(player).onTapGesture { try? player.mime("Hello!", "en") }
@available(iOS 15, macOS 12, tvOS 15, visionOS 1, *)
public struct MascaronView: View {
    private let player: Player
    @Environment(\.displayScale) private var scale
    @State private var film = Film()

    public init(_ player: Player) { self.player = player }

    public var body: some View {
        GeometryReader { box in
            TimelineView(.animation) { moment in
                if let image = film.picture(of: player, at: moment.date, width: Int(box.size.width * scale), height: Int(box.size.height * scale)) {
                    Image(decorative: image, scale: scale)
                }
            }
        }
        .accessibilityLabel(Text("A face made of dots"))
    }
}

/// Turns the face into one picture after another. Use it for UIKit, AppKit or Metal as well.
public final class Film {
    private var last: Date?
    public init() {}

    public func picture(of player: Player, at now: Date, width: Int, height: Int) -> CGImage? {
        guard width > 0, height > 0 else { return nil }
        player.step(min(0.05, max(0, last.map { now.timeIntervalSince($0) } ?? 0.016)))
        last = now
        guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue), let pixels = context.data else { return nil }
        player.paint(width, height, into: pixels.assumingMemoryBound(to: UInt8.self))
        return context.makeImage()
    }
}
#endif
