// Compares this player with the shared reference in spec/tests. Usage: swift run -c release Check <mascaron folder>
import Foundation
@testable import Mascaron

let root = CommandLine.arguments[1]
func json(_ name: String) -> [String: Any] { dict(try! JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: "\(root)/spec/tests/\(name).json")))) }
var worst = 0.0
func near(_ a: Double, _ b: Double) { let d = abs(a - b); if !(d <= worst) { worst = d } }
let face = try Face(contentsOf: URL(fileURLWithPath: root + "/faces/windswept.masc"))
let want = json("moments"), script = dict(want["script"]), p = Player(face, seed: Int(num(script["seed"]))), moments = want["moments"] as! [Any], which = ints(script["dots"])
func tell(_ a: [Any]) {
    let none = a.count > 2 && a[2] is NSNull
    switch a[1] as! String {
    case "express": p.express(a[2] as! String)
    case "demo": p.demo(Player.Demo(rawValue: a[2] as! String)!)
    case "stop": p.stop()
    case "blink": p.blink()
    case "wink": p.wink(Side(rawValue: a[2] as! String)!)
    case "mime": try! p.mime(a[2] as! String, a[3] as! String)
    case "turn": p.turn(num(a[2]), num(a[3]))
    case "look": if none { p.lookAround() } else { p.look(num(a[2]), num(a[3])) }
    case "follow": if none { p.lookAround() } else { p.follow(num(a[2]), num(a[3])) }
    case "viseme": if none { p.releaseMouth() } else { p.viseme(Int(num(a[2])), num(a[3])) }
    case "sounds", "mimeTo":
        var clock: (() -> Double)?
        if !(a.last! is NSNull) { let at = nums(a.last!); var i = -1; clock = { i += 1; return at[min(i, at.count - 1)] } }
        let length = num(a[a.count - 2])
        if a[1] as! String == "mimeTo" { try! p.mime(a[2] as! String, a[3] as! String, length: length, clock: clock) }
        else { p.speak((a[2] as! [[Any]]).map { (sound: $0[0] as! String, at: num($0[1])) }, length: length, clock: clock) }
    case "speak", "voice":
        var clock: (() -> Double)?
        if a.count > 4 { let at = nums(a[4]); var i = -1; clock = { i += 1; return at[min(i, at.count - 1)] } }
        p.speak((a[2] as! [Any]).map { let x = nums($0); return (Int(x[0]), x[1]) }, length: num(a[3]), clock: clock)
    case "shape": p.shape(dict(a[2]).mapValues { num($0) })
    default: fatalError("\(a)")
    }
}
for l in want["learn"] as! [String] { try p.learn(contentsOf: URL(fileURLWithPath: "\(root)/languages/\(l).lang")) }
var k = 0
for n in 0..<Int(num(script["frames"])) {
    for a in script["do"] as! [[Any]] where Int(num(a[0])) == n { tell(a) }
    p.step(num(script["step"]))
    if k == moments.count || Int(num(dict(moments[k])["frame"])) != n { continue }
    let m = dict(moments[k]), turn = nums(m["turn"]), dots = m["dots"] as! [Any]
    k += 1
    if p.speaking != (m["speaking"] as! Bool) { worst = 1 }
    for (a, b) in zip([p.mouthOpen, p.weight("smile"), p.weight("lipsShut")], nums(m["mouth"])) { near(a, b) }
    for i in 0..<9 { near(p.turnedBy[i], turn[i]) }
    for (i, d) in which.enumerated() { let w = nums(dots[i]); for j in 0..<3 { near(p.pos[d * 3 + j], w[j]) }; near(p.visible[d], w[3]); near(p.light[d], w[4]) }
}
let moved = worst
worst = 0
var wrong = 0
for r in want["read"] as! [[String]] { let got = try p.reader.ipa(r[1], r[0]); if !got.unicodeScalars.elementsEqual(r[2].unicodeScalars) { wrong += 1; print(r[1], "\n", got, "\n", r[2]) } }
let pictures = json("pictures"), cases = pictures["cases"] as! [Any]
for x in cases {
    let c = dict(x), q = Player(face, seed: Int(num(pictures["seed"])), mode: DotMode(rawValue: c["mode"] as! String)!), move = c["move"] as! String, mean = nums(c["mean"]), light = nums(c["light"])
    q.background = [0.2, 0.4, 0.6]
    q.mid = c["mid"].map { nums($0) }
    q.express("smile")
    for _ in 0..<30 { q.step(1 / 60) }
    switch face.moves[move]?.group { case "enter": q.enter(move); case "exit": q.exit(move); case "fun": q.animate(move); default: break }
    for _ in 0..<Int(num(c["frames"])) { q.step(1 / 60) }
    let n = q.dots(240, 200)
    near(Double(n), num(c["count"]))
    for j in 0..<7 { near((0..<n).reduce(0) { $0 + q.dot($1, j) } / Double(max(1, n)), mean[j]) }
    let px = q.paint(240, 200)
    for j in 0..<3 { near((Double(stride(from: j, to: px.count, by: 4).reduce(0) { $0 + Int(px[$1]) }) / 48000 - light[j]) / 100, 0) }
}
for _ in 0..<20 { p.step(1 / 60); _ = p.paint(800, 800) }
let t = Date()
for _ in 0..<60 { p.step(1 / 60); _ = p.paint(800, 800) }
print(String(format: "swift: moments %d, largest difference %.1e, lines read differently %d, pictures %d, off by %.1e, one frame at 800x800 %.1f ms", k, moved, wrong, cases.count, worst, Date().timeIntervalSince(t) / 60 * 1000))
exit(moved > 2e-4 || wrong > 0 || worst > 0.01 ? 1 : 0)
