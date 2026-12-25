//! Write .masc files: a face and everything it needs to move, in one small file. See spec/masc-format.md.

use crate::marks::{EYE_L, EYE_R, MOUTH};
use crate::math::round;
use crate::rig::{Made, HANGING_TRIANGLES};
use miniz_oxide::deflate::compress_to_vec;

/// How faces of this version move: expressions, animations and habits. Comes from tools/behaviour.
const BEHAVIOUR: &[u8] = include_bytes!("../data/behaviour.z");
const CREDITS: &str = include_str!("../data/credits.txt");

fn pack(d: &[u8]) -> Vec<u8> {
    compress_to_vec(d, 9)
}

/// Whole numbers from -32768 to 32767, one column after another, low bytes first and then high bytes. A column starts
/// with 0 for plain numbers or 1 for steps from one number to the next. `steps` says which, for each column: what packs
/// smaller hardly depends on the face.
fn numbers<const N: usize>(v: &[i64], steps: [bool; N]) -> Vec<u8> {
    let mut out = ((v.len() / N) as u32).to_le_bytes().to_vec();
    out.push(N as u8);
    for (c, steps) in steps.into_iter().enumerate() {
        out.push(steps as u8);
        let mut column: Vec<i64> = v.iter().skip(c).step_by(N).map(|&v| v.clamp(-32768, 32767)).collect();
        if steps {
            (1..column.len()).rev().for_each(|i| column[i] -= column[i - 1]);
        }
        out.extend(column.iter().map(|&v| v as u8));
        out.extend(column.iter().map(|&v| (v >> 8) as u8));
    }
    out
}

/// Where a place comes on a line that visits the whole face without big jumps (Hilbert's curve).
fn along(x: i64, y: i64) -> i64 {
    let (mut x, mut y, mut d, mut side) = (x + 1100, y + 1100, 0, 2048);
    while side > 0 {
        let (rx, ry) = (x & side > 0, y & side > 0);
        d += side * side * ((3 * rx as i64) ^ ry as i64);
        if !ry {
            if rx {
                (x, y) = (4095 - x, 4095 - y);
            }
            (x, y) = (y, x);
        }
        side >>= 1;
    }
    d
}

fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 32 || c as u32 == 127 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", v.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","))
}

pub fn write(name: &str, face: &Made) -> Vec<u8> {
    let whole = |v: f64| round(v) as i64;
    let (mut places, mut colours, mut normals, mut sizes, mut bind) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut groups, mut eyes, mut count) = (Vec::new(), Vec::new(), 0);
    for b in &face.blocks {
        let n = b.places.len();
        groups.push(format!("{}:[{count},{n}]", text(b.name)));
        count += n;
        // neighbouring dots next to each other in the list make the file a third smaller; in eyes, lid shadows come first
        // and the clean eyeball under them last
        let mut kind = vec![0; n];
        if let Some((side, eye)) = ["eyeR", "eyeL"].iter().position(|e| *e == b.name).map(|i| (["R", "L"][i], &face.eyes[i])) {
            kind.fill(1);
            eye.shadow.iter().for_each(|&i| kind[i] = 0);
            kind[n - eye.under..].fill(2);
            eyes.push(format!("\"{side}\":{{\"ball\":{},\"shadow\":{},\"under\":{}}}", list(eye.ball.map(whole)), eye.shadow.len(), eye.under));
        }
        let mut order: Vec<(i32, i64, usize)> = (0..n).map(|i| (kind[i], along(whole(b.places[i][0]), whole(b.places[i][1])), i)).collect();
        order.sort_unstable();
        for (_, _, i) in order {
            places.extend(b.places[i].map(whole));
            colours.extend(b.colours[i].map(|v| whole(v.clamp(0.0, 255.0))));
            normals.extend(b.normals[i].map(|v| whole(v * 100.0)));
            sizes.push(whole(b.sizes[i] * 100.0));
            bind.extend([b.triangles[i] as i64, whole(b.weights[i][1] * 100.0), whole(b.weights[i][2] * 100.0)]);
        }
    }
    let (mut lengths, mut moves) = (Vec::new(), Vec::new());
    for (_, shape) in &face.shapes {
        let used: Vec<(usize, [i64; 3])> = shape.iter().map(|m| m.map(whole)).enumerate().filter(|(_, m)| m.iter().any(|v| v.abs() > 1)).collect();
        lengths.push(used.len() as i64);
        used.iter().for_each(|(i, m)| moves.extend([*i as i64, m[0], m[1], m[2]]));
    }
    let meta = format!(
        "{{\"name\":{},\"count\":{count},\"groups\":{{{}}},\"contours\":{{\"eyeR\":{},\"eyeL\":{},\"mouth\":{}}},\"tongue\":[{},{HANGING_TRIANGLES}],\"eyes\":{{{}}},\"shapes\":{},\"credits\":{}}}",
        text(name),
        groups.join(","),
        list(EYE_R),
        list(EYE_L),
        list(MOUTH),
        face.triangles.len() - HANGING_TRIANGLES,
        eyes.join(","),
        list(face.shapes.iter().map(|s| text(&s.0))),
        text(CREDITS.trim())
    );
    let points: Vec<i64> = face.points.iter().flatten().map(|&v| whole(v)).collect();
    let corners: Vec<i64> = face.triangles.iter().flatten().map(|&v| v as i64).collect();
    let mut content = Vec::new();
    for (name, d) in [
        (b"META", meta.into_bytes()),
        (b"DOTP", numbers(&places, [true; 3])),
        (b"DOTC", numbers(&colours, [false; 3])),
        (b"DOTN", numbers(&normals, [true, true, false])),
        (b"DOTS", numbers(&sizes, [false])),
        (b"BIND", numbers(&bind, [false; 3])),
        (b"MESH", numbers(&points, [false; 3])),
        (b"TRIS", numbers(&corners, [true, true, false])),
        (b"SHPN", numbers(&lengths, [true])),
        (b"SHPS", numbers(&moves, [true, false, false, false])),
        (b"MOVE", crate::unpack(BEHAVIOUR)),
    ] {
        content.extend(name);
        content.extend((d.len() as u32).to_le_bytes());
        content.extend(d);
    }
    let mut out = b"MASC\x01\x00\x00\x00".to_vec();
    out.extend((content.len() as u32).to_le_bytes());
    out.extend(pack(&content));
    out
}
