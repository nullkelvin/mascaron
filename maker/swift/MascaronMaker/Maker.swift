// Turn a portrait photo into an animated 3D face made of dots.
//
//   let face = try await Maker.make(photo, options: .init(eyes: "blue"))   // photo: Data, from a PhotosPicker for example
//   try face.masc.write(to: url)
//
// With the player: Player(try Face(face.masc))
//
// Copyright 2026 The Mascaron authors. Apache License 2.0

import CMascaronMaker
import Foundation
#if canImport(ImageIO)
import CoreGraphics
import ImageIO
#endif

/// What the face should be like. The usual values are right for most photos.
public struct MakerOptions: Sendable, Equatable {
    /// Name of the face.
    public var name: String
    /// Which face, if the photo has several; 1 is the biggest.
    public var face: Int
    /// `blue`, `green`, `brown`, `hazel`, `grey`, `amber`, or a colour such as `#3a7bd5`. As in the photo if nil.
    public var eyes: String?
    /// Size of the nose in small steps from -6 to 6.
    public var nose: Int
    /// Roughly how many visible dots, from 4,000 to 60,000.
    public var dots: Int
    /// Don't paint skin over hair that falls on the face.
    public var keepHair: Bool
    /// Keep the photo's expression as the resting face.
    public var keepExpression: Bool
    /// Go on even if the photo doesn't look suitable.
    public var force: Bool

    public init(name: String = "face", face: Int = 1, eyes: String? = nil, nose: Int = 0, dots: Int = 14_000, keepHair: Bool = false, keepExpression: Bool = false, force: Bool = false) {
        (self.name, self.face, self.eyes, self.nose, self.dots) = (name, face, eyes, nose, dots)
        (self.keepHair, self.keepExpression, self.force) = (keepHair, keepExpression, force)
    }

    var lines: String {
        let oneLine = { (s: String) in s.split(whereSeparator: \.isNewline).joined(separator: " ") }
        let all = ["name=" + oneLine(name), "face=\(face)", "nose=\(nose)", "dots=\(dots)", "keep_hair=\(keepHair)", "keep_expression=\(keepExpression)", "force=\(force)"]
        return (all + (eyes.map { ["eyes=" + oneLine($0)] } ?? [])).joined(separator: "\n")
    }
}

/// A finished face.
public struct MadeFace: Sendable, Equatable {
    /// The bytes of a .masc file: save them, or hand them to `Face` of the player.
    public let masc: Data
    /// How many dots there are.
    public let dots: Int
    /// Height of the face in the photo, in pixels. 300 or more looks best.
    public let height: Int
    /// What was done to the photo, such as "took out the smile".
    public let changes: [String]
    /// What could be better, for whoever chose the photo.
    public let notes: [String]
}

/// Why a photo can't be turned into a face, in words for whoever chose the photo.
public struct MakerError: LocalizedError, Equatable {
    public let message: String
    /// Whether the option `force` would make a face anyway.
    public let canForce: Bool
    public var errorDescription: String? { message }
}

/// Turns photos into faces. The same photo and options always give the same bytes. A face takes a few seconds in a release
/// build, and about five times as long in a debug build.
public enum Maker {
    /// Turn a photo into a face, in the background. `photo`: a JPEG, PNG, WebP or HEIC file.
    public static func make(_ photo: Data, options: MakerOptions = .init()) async throws -> MadeFace {
        try await Task.detached(priority: .userInitiated) { try makeNow(photo, options: options) }.value
    }

    /// The same, right here: it holds up the thread that calls it.
    public static func makeNow(_ photo: Data, options: MakerOptions = .init()) throws -> MadeFace {
        #if canImport(ImageIO)
        // The maker reads JPEG, PNG and WebP by itself. HEIC, from an iPhone, is opened by the system
        if photo.dropFirst(4).prefix(4) == Data("ftyp".utf8), let image = upright(photo) { return try makeNow(image, options: options) }
        #endif
        return try run(photo, 0, 0, options)
    }

    /// The same for pixels: 4 bytes each (red, green, blue, alpha), row by row, upright and in sRGB.
    public static func makeNow(rgba: Data, width: Int, height: Int, options: MakerOptions = .init()) throws -> MadeFace {
        precondition(width > 0 && height > 0 && rgba.count == width * height * 4, "Pixels need width x height x 4 bytes")
        return try run(rgba, UInt32(width), UInt32(height), options)
    }

    #if canImport(ImageIO)
    /// The same for an upright picture.
    public static func makeNow(_ image: CGImage, options: MakerOptions = .init()) throws -> MadeFace {
        var rgba = Data(count: image.width * image.height * 4)
        let drawn = rgba.withUnsafeMutableBytes { bytes -> Bool in
            guard let context = CGContext(data: bytes.baseAddress, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
                                          space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            return true
        }
        guard drawn else { throw MakerError(message: "The picture can't be read.", canForce: false) }
        return try makeNow(rgba: rgba, width: image.width, height: image.height, options: options)
    }

    private static func upright(_ photo: Data) -> CGImage? {
        guard let source = CGImageSourceCreateWithData(photo as CFData, nil),
              let info = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let width = info[kCGImagePropertyPixelWidth] as? Int, let height = info[kCGImagePropertyPixelHeight] as? Int else { return nil }
        let how: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: max(width, height)]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary)
    }
    #endif

    private static func run(_ photo: Data, _ width: UInt32, _ height: UInt32, _ options: MakerOptions) throws -> MadeFace {
        guard let answer = photo.withUnsafeBytes({ mascaron_make($0.baseAddress, $0.count, width, height, options.lines) }) else {
            throw MakerError(message: "The maker ran out of memory.", canForce: false)
        }
        defer { mascaron_done(answer) }
        let lines = String(cString: answer.pointee.text).split(separator: "\n").map { line -> (Substring, String) in
            let parts = line.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false)
            return (parts[0], parts.count > 1 ? String(parts[1]) : "")
        }
        let all = { (key: String) in lines.filter { $0.0 == key }.map(\.1) }
        guard answer.pointee.ok == 1, let masc = answer.pointee.masc else {
            throw MakerError(message: all("trouble").first ?? "Something went wrong.", canForce: all("force").first == "1")
        }
        return MadeFace(masc: Data(bytes: masc, count: answer.pointee.masc_size), dots: Int(all("dots").first ?? "") ?? 0, height: Int(all("height").first ?? "") ?? 0,
                        changes: all("change"), notes: all("note"))
    }
}
