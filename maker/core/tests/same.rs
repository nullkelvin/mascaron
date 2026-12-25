//! Every maker, in every language, must give these files to the last byte. See maker/test/expected.txt.

use mascaron_maker::{make, make_from_pixels, Options};
use sha2::{Digest, Sha256};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn same_faces_as_everywhere() {
    let expected = String::from_utf8(read("maker/test/expected.txt")).unwrap();
    let is = |name: &str, masc: &[u8]| {
        let sum: String = Sha256::digest(masc).iter().map(|b| format!("{b:02x}")).collect();
        println!("{name} {sum}");
        assert!(expected.lines().any(|l| l == format!("{name} {sum}")), "{name}: {sum} is not what is expected");
    };
    let photo = read("tests/head.jpg");
    is("plain", &make(&photo, &Options::default()).unwrap().masc);
    let options = Options { name: "Ana".into(), eyes: Some("green".into()), nose: -3, dots: 8000, keep_hair: true, keep_expression: true, ..Default::default() };
    is("options", &make(&photo, &options).unwrap().masc);

    let pixels = read("maker/test/head.rgba");
    let no = make_from_pixels(&pixels, 100, 100, &Options::default()).unwrap_err();
    println!("{no}");
    assert!(no.can_force() && no.to_string().contains("pixels tall"));
    let face = make_from_pixels(&pixels, 100, 100, &Options { force: true, ..Default::default() }).unwrap();
    assert_eq!(face.notes[0], no.to_string());
    is("pixels", &face.masc);

    let no = make_from_pixels(&[90; 200 * 200 * 4], 200, 200, &Options::default()).unwrap_err();
    assert!(!no.can_force() && no.to_string().starts_with("No face found"));
    assert!(make(b"not a photo", &Options::default()).is_err());
}
