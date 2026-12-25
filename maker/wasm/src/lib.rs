//! The maker as one WebAssembly file, for every language that isn't Rust. It needs nothing from outside: no files, no
//! clock, no chance. A caller does three things:
//!
//! 1. `mascaron_room(size)` twice, for the photo and for the options, and copies them there.
//! 2. `mascaron_make(photo, size, width, height, options, size)`. Width and height are 0 for a JPEG, PNG or WebP file;
//!    otherwise the photo is their number of pixels, 4 bytes each. The rooms are given back by this.
//! 3. Reads the answer: three numbers of 4 bytes (1 if there is a face or 0; the size of the .masc file; the size of the
//!    text), then the file, then the text. `mascaron_done(answer)` gives its room back.
//!
//! Options and the answer's text are lines of `name=value` in UTF-8. The options are those of the Rust library: name,
//! face, eyes, nose, dots, keep_hair, keep_expression, force (1 or 0 for the last three). The answer has dots, height,
//! and any number of change and note; or trouble, and force=1 if that option would help.

use mascaron_maker::{make, make_from_pixels, Options};

/// Space for `size` bytes.
#[no_mangle]
pub extern "C" fn mascaron_room(size: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; size].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `at` must come from `mascaron_room(size)`, and not be used again.
unsafe fn take(at: *mut u8, size: usize) -> Vec<u8> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, size)) }.into_vec()
}

/// # Safety
/// `photo` and `options` must come from `mascaron_room` with these sizes, and not be used again.
#[no_mangle]
pub unsafe extern "C" fn mascaron_make(photo: *mut u8, photo_size: usize, width: u32, height: u32, options: *mut u8, options_size: usize) -> *mut u8 {
    let (photo, options) = unsafe { (take(photo, photo_size), take(options, options_size)) };
    let done = read(&String::from_utf8_lossy(&options)).and_then(|o| {
        let made = if width == 0 && height == 0 { make(&photo, &o) } else { make_from_pixels(&photo, width, height, &o) };
        made.map_err(|e| format!("trouble={e}\nforce={}\n", e.can_force() as u8))
    });
    let (ok, masc, text) = match done {
        Ok(face) => {
            let mut text = format!("dots={}\nheight={}\n", face.dots, face.height);
            face.changes.iter().for_each(|c| text += &format!("change={c}\n"));
            face.notes.iter().for_each(|n| text += &format!("note={n}\n"));
            (1u32, face.masc, text)
        }
        Err(text) => (0, Vec::new(), text),
    };
    let mut out = Vec::with_capacity(12 + masc.len() + text.len());
    [ok, masc.len() as u32, text.len() as u32].iter().for_each(|v| out.extend(v.to_le_bytes()));
    out.extend(masc);
    out.extend(text.as_bytes());
    Box::into_raw(out.into_boxed_slice()) as *mut u8
}

/// # Safety
/// `answer` must come from `mascaron_make`, and not be used again.
#[no_mangle]
pub unsafe extern "C" fn mascaron_done(answer: *mut u8) {
    let long = |i: usize| u32::from_le_bytes(std::array::from_fn(|k| unsafe { *answer.add(i * 4 + k) })) as usize;
    drop(unsafe { take(answer, 12 + long(1) + long(2)) });
}

fn read(text: &str) -> Result<Options, String> {
    let mut o = Options::default();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let (name, v) = line.split_once('=').unwrap_or((line, ""));
        let wrong = || format!("trouble=The option \"{name}\" can't be \"{v}\".\nforce=0\n");
        let yes = || match v {
            "1" | "true" => Ok(true),
            "0" | "false" => Ok(false),
            _ => Err(wrong()),
        };
        match name {
            "name" => o.name = v.to_owned(),
            "face" => o.face = v.parse().map_err(|_| wrong())?,
            "eyes" => o.eyes = Some(v.to_owned()),
            "nose" => o.nose = v.parse().map_err(|_| wrong())?,
            "dots" => o.dots = v.parse().map_err(|_| wrong())?,
            "keep_hair" => o.keep_hair = yes()?,
            "keep_expression" => o.keep_expression = yes()?,
            "force" => o.force = yes()?,
            _ => return Err(format!("trouble=There is no option \"{name}\".\nforce=0\n")),
        }
    }
    Ok(o)
}
