// The shared check, see maker/test/expected.txt:   maker/check.sh swift
// It writes the faces into a folder; the script compares their sums.
import Foundation
import Mascaron
import MascaronMaker

func check(_ ok: Bool, _ text: String) { if !ok { print("Wrong: " + text); exit(1) } }

let home = URL(fileURLWithPath: CommandLine.arguments[1]), out = URL(fileURLWithPath: CommandLine.arguments[2])
let photo = try Data(contentsOf: home.appendingPathComponent("tests/head.jpg"))
async let first = Maker.make(photo)
async let second = Maker.make(photo, options: .init(name: "Ana", eyes: "green", nose: -3, dots: 8000, keepHair: true, keepExpression: true))
let plain = try await first, other = try await second
check(plain.dots > 14000 && plain.height > 400, "dots and height")
try plain.masc.write(to: out.appendingPathComponent("plain.masc"))
try other.masc.write(to: out.appendingPathComponent("options.masc"))
_ = Player(try Face(plain.masc)) // the player takes it

let pixels = try Data(contentsOf: home.appendingPathComponent("maker/test/head.rgba"))
do {
    _ = try Maker.makeNow(rgba: pixels, width: 100, height: 100)
    check(false, "should be too small")
} catch let e as MakerError { check(e.canForce && e.message.contains("pixels tall"), e.message) }
let forced = try Maker.makeNow(rgba: pixels, width: 100, height: 100, options: .init(force: true))
check(forced.notes.count == 1, "one note")
try forced.masc.write(to: out.appendingPathComponent("pixels.masc"))
do {
    _ = try Maker.makeNow(Data([1, 2, 3]))
    check(false, "should be no photo")
} catch let e as MakerError { check(!e.canForce, e.message) }

#if canImport(ImageIO)
// The way of a HEIC photo: the system opens it, the maker gets its pixels
import CoreGraphics
import ImageIO
let source = CGImageSourceCreateWithURL(home.appendingPathComponent("tests/head.jpg") as CFURL, nil)!
let fromImage = try Maker.makeNow(CGImageSourceCreateImageAtIndex(source, 0, nil)!)
check(abs(fromImage.height - plain.height) < 3, "from a CGImage")
#endif
