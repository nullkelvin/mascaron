//! Compares this player with the shared reference in spec/tests.

use std::sync::Arc;
use std::time::Instant;

use crate::face::unpack;
use crate::json::Json;
use crate::language::Language;
use crate::{Error, Face, Mode, Player, Side};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn json(name: &str) -> Json {
    Json::parse(&std::fs::read(format!("{ROOT}/spec/tests/{name}.json")).unwrap()).unwrap()
}
fn face() -> Arc<Face> {
    Arc::new(Face::load(format!("{ROOT}/faces/windswept.masc")).unwrap())
}
fn near(worst: &mut f64, a: f64, b: f64) {
    *worst = if a.is_nan() { f64::INFINITY } else { worst.max((a - b).abs()) };
}

/// Does one line of the script: a frame, a method and what it takes.
fn tell(p: &mut Player, a: &[Json]) -> Result<(), Error> {
    let (text, x, y) = (|i: usize| a[i].text(), a.get(2).map_or(0.0, Json::number), a.get(3).map_or(0.0, Json::number));
    let none = matches!(a.get(2), Some(Json::None));
    match text(1) {
        "express" => p.express(text(2)),
        "demo" => p.demo(text(2)),
        "mime" => p.mime(text(2), text(3)),
        "viseme" if !none => p.viseme(x as usize, y),
        "shape" => p.shape(a[2].map().iter().map(|(k, v)| (k, v.number()))),
        "sounds" | "mimeTo" => {
            let (length, told) = (a[a.len() - 2].number(), a.last().filter(|t| !matches!(t, Json::None)).map(Json::numbers));
            let mut at = 0;
            let clock = told.map(|told| {
                move || {
                    at += 1;
                    told[(at - 1).min(told.len() - 1)]
                }
            });
            if text(1) == "mimeTo" {
                return match clock {
                    Some(clock) => p.mime_along(text(2), text(3), length, clock),
                    None => p.mime_for(text(2), text(3), length),
                };
            }
            let timed: Vec<_> = a[2].list().iter().map(|t| (t[0].text(), t[1].number())).collect();
            match clock {
                Some(clock) => p.speak(&timed, length, clock),
                None => p.speak_alone(&timed, length),
            }
        }
        "speak" | "voice" => {
            let timed: Vec<(usize, f64)> = a[2].list().iter().map(|t| (t[0].whole(), t[1].number())).collect();
            let Some(told) = a.get(4).map(Json::numbers) else { return p.speak_alone(&timed, y) };
            let mut at = 0;
            p.speak(&timed, y, move || {
                at += 1;
                told[(at - 1).min(told.len() - 1)]
            })
        }
        other => {
            match other {
                "stop" => p.stop(),
                "blink" => p.blink(),
                "wink" => p.wink(if text(2) == "left" { Side::Left } else { Side::Right }),
                "turn" => p.turn(x, y),
                "viseme" => p.release_mouth(),
                "look" | "follow" if none => p.look_around(),
                "look" => p.look(x, y),
                "follow" => p.follow(x, y),
                _ => panic!("The script has something new: {other}"),
            }
            Ok(())
        }
    }
}

#[test]
fn moves_like_the_others() {
    let want = json("moments");
    let script = &want["script"];
    let mut p = Player::with_seed(face(), script["seed"].whole());
    for l in want["learn"].texts() {
        assert_eq!(p.learn(format!("{ROOT}/languages/{l}.lang")).unwrap(), l);
    }
    let (mut worst, mut k) = (0.0, 0);
    let which: Vec<usize> = script["dots"].wholes();
    for n in 0..script["frames"].whole::<usize>() {
        for a in script["do"].list().iter().filter(|a| a[0].whole::<usize>() == n) {
            tell(&mut p, a.list()).unwrap();
        }
        p.step(script["step"].number());
        let m = &want["moments"][k];
        if matches!(m, Json::None) || m["frame"].whole::<usize>() != n {
            continue;
        }
        k += 1;
        assert_eq!(p.speaking(), m["speaking"].yes(), "frame {n}");
        let mouth = [p.mouth_open(), p.weight("smile").unwrap(), p.weight("lipsShut").unwrap()];
        mouth.into_iter().zip(m["mouth"].numbers()).for_each(|(a, b)| near(&mut worst, a, b));
        p.turned_by().iter().zip(m["turn"].numbers()).for_each(|(a, b)| near(&mut worst, *a, b));
        for (&d, w) in which.iter().zip(m["dots"].list()) {
            let got = [p.positions()[d * 3], p.positions()[d * 3 + 1], p.positions()[d * 3 + 2], p.visible()[d], p.light()[d]];
            got.into_iter().zip(w.numbers()).for_each(|(a, b)| near(&mut worst, a, b));
        }
    }
    let wrong = want["read"].list().iter().filter(|r| {
        let got = p.ipa(r[1].text(), r[0].text()).unwrap();
        let bad = got != r[2].text();
        if bad {
            println!("{}\n {got}\n {}", r[1].text(), r[2].text());
        }
        bad
    });
    let wrong = wrong.count();

    let mut big = vec![0; 800 * 800 * 4];
    let t = Instant::now();
    for _ in 0..60 {
        p.step(1.0 / 60.0);
        p.paint(800, 800, &mut big);
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / 60.0;
    println!("rust: moments {k}, largest difference {worst:.1e}, lines read differently {wrong}, one frame at 800x800 {ms:.1} ms");
    assert!(k == want["moments"].list().len() && worst < 2e-4 && wrong == 0);
}

#[test]
fn draws_like_the_others() {
    let (face, want) = (face(), json("pictures"));
    let mut worst = 0.0;
    let mut px = vec![0; 240 * 200 * 4];
    for c in want["cases"].list() {
        let mut p = Player::with_seed(Arc::clone(&face), want["seed"].whole());
        p.mode = match c["mode"].text() {
            "photo" => Mode::Photo,
            "depth" => Mode::Depth,
            _ => Mode::Mono,
        };
        p.background = Some([0.2, 0.4, 0.6]);
        p.mid = c["mid"].numbers().try_into().ok();
        p.express("smile").unwrap();
        (0..30).for_each(|_| p.step(1.0 / 60.0));
        let name = c["move"].text();
        match face.moves.iter().find(|m| m.0 == name).map(|m| m.1.group.as_str()) {
            Some("enter") => p.enter(name, None).unwrap(),
            Some("exit") => p.exit(name, None).unwrap(),
            Some(_) => p.animate(name, None).unwrap(),
            None => {}
        }
        (0..c["frames"].whole()).for_each(|_| p.step(1.0 / 60.0));
        let d = p.dots(240, 200);
        near(&mut worst, d.len() as f64, c["count"].number());
        for (j, mean) in c["mean"].numbers().into_iter().enumerate() {
            let sum: f64 = d.iter().map(|d| [d.x, d.y, d.size, d.color[0], d.color[1], d.color[2], d.opacity][j]).sum();
            near(&mut worst, sum / d.len().max(1) as f64, mean);
        }
        p.paint(240, 200, &mut px);
        for (j, light) in c["light"].numbers().into_iter().enumerate() {
            let sum: f64 = px.iter().skip(j).step_by(4).map(|&v| f64::from(v)).sum();
            near(&mut worst, sum / 48000.0 / 100.0, light / 100.0);
        }
    }
    println!("rust: pictures {}, off by {worst:.1e}", want["cases"].list().len());
    assert!(worst < 0.01);
}

#[test]
fn says_what_is_wrong() {
    let mut p = Player::new(face());
    let wrong = |r: Result<(), Error>| r.unwrap_err().to_string();
    assert_eq!(wrong(p.express("nope")), "Unknown expression \"nope\"");
    assert_eq!(wrong(p.animate("nope", None)), "Unknown animation \"nope\"");
    assert_eq!(wrong(p.shape([("nope", 1.0)])), "Unknown shape \"nope\"");
    assert_eq!(wrong(p.viseme(22, 1.0)), "Unknown viseme 22");
    assert_eq!(wrong(p.speak_alone(&[(2, 0.0), (22, 0.1)], None)), "Unknown viseme 22");
    assert_eq!(p.weight("nope").unwrap_err().to_string(), "Unknown shape \"nope\"");
    assert!(wrong(p.mime("Bună ziua!", "ro")).starts_with("The language \"ro\" isn't loaded"));
    assert!(wrong(p.mime("Привет", "en")).starts_with("English can't be read in this alphabet"));
    assert_eq!(Face::read(b"hello").unwrap_err().to_string(), "This is not a .masc file");
    assert_eq!(p.learn_bytes(b"MASC........").unwrap_err().to_string(), "This is not a .lang file");
    assert_eq!(p.viseme_of("PP"), Ok(21));
}

/// A damaged file gives an error, or a strange face, but never a crash.
#[test]
fn survives_damaged_files() {
    let file = |name: &str| std::fs::read(format!("{ROOT}/{name}")).unwrap();
    let (masc, lang) = (file("faces/windswept.masc"), file("languages/ro.lang"));
    let (inner_masc, inner_lang) = (unpack(&masc, "MASC", "").unwrap(), unpack(&lang, "MASL", "").unwrap());
    let mut seed = 7u64;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % n
    };
    let mut spoil = |good: &[u8], i: usize| {
        let mut bad = good.to_vec();
        if i % 5 == 0 {
            bad.truncate(random(good.len()));
        } else {
            let at = random(bad.len());
            bad[at] = if i % 2 == 0 { b'0' + random(10) as u8 } else { random(256) as u8 };
        }
        bad
    };
    let rounds = std::env::var("ROUNDS").map_or(40, |n| n.parse().unwrap());
    let (mut faces, mut languages) = (0, 0);
    let mut player = Player::with_seed(face(), 1);
    for i in 0..rounds {
        let _ = Face::read(&spoil(&masc, i));
        let _ = player.learn_bytes(&spoil(&lang, i));
        if let Some(d) = Json::parse(&spoil(&inner_lang, i)) {
            languages += 1;
            let l = Language::new(&d);
            let text: Vec<char> = "Bună ziua, 1.234.567 de oameni și 3,14% & 1905!".chars().collect();
            l.word(&l.plain(&text));
        }
        // The movement is at the end of the file, and more interesting than one of the many dots
        let from = if i % 4 == 0 { 0 } else { inner_masc.windows(4).position(|w| w == b"MOVE").unwrap() + 8 };
        if let Some(face) = Face::content(&[&inner_masc[..from], &spoil(&inner_masc[from..], i)].concat()) {
            faces += 1;
            let mut p = Player::with_seed(face, 1);
            let _ = p.demo("talk");
            let names: Vec<String> = p.animations().map(String::from).collect();
            for name in names.iter().skip(i % 5).step_by(5) {
                let _ = p.animate(name, 0.1);
                p.step(0.2);
                p.dots(100, 100);
            }
            let names: Vec<String> = p.expressions().map(String::from).collect();
            for name in names {
                let _ = p.express(&name);
                p.step(0.1);
            }
        }
    }
    println!("rust: {rounds} rounds of damage, {faces} faces and {languages} languages could still be read");
}

#[test]
fn can_move_to_another_thread() {
    fn check<T: Send>(_: T) {}
    check(Player::new(face()));
}
