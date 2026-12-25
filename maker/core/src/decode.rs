//! Read a JPEG, PNG or WebP photo as upright 8-bit red, green, blue in sRGB.

use crate::img::Bytes;
use crate::math::{pow, solve, to_byte};
use crate::Trouble;
use std::io::Cursor;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// More pixels than any camera makes: this can only be a mistake or a trap.
const MOST: usize = 250_000_000;

struct Photo {
    w: usize,
    h: usize,
    /// 1 grey, 2 grey and see-through, 3 colour, 4 colour and see-through
    c: usize,
    d: Vec<u8>,
    exif: Option<Vec<u8>>,
    icc: Option<Vec<u8>>,
}

pub fn photo(data: &[u8]) -> Result<Bytes, Trouble> {
    let odd = |e: &dyn std::fmt::Display| Trouble::new(&format!("Can't read the photo ({e})."));
    let p = match data {
        [0xff, 0xd8, ..] => jpeg(data).map_err(|e| odd(&e))?,
        [0x89, b'P', b'N', b'G', ..] => png(data).map_err(|e| odd(&e))?,
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => webp(data).map_err(|e| odd(&e))?,
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => {
            return Err(Trouble::new("This is a HEIC or AVIF photo. Save it as JPEG or PNG first, or pass its pixels."));
        }
        _ => return Err(Trouble::new("This is not a JPEG, PNG or WebP photo.")),
    };
    if p.w == 0 || p.h == 0 || p.d.len() != p.w * p.h * p.c {
        return Err(Trouble::new("Can't read the photo (it is empty or cut off)."));
    }
    let turn = p.exif.as_deref().map_or(1, orientation);
    let mut d = Vec::with_capacity(p.w * p.h * 3);
    for v in p.d.chunks_exact(p.c) {
        let (rgb, a) = match *v {
            [g] => ([g; 3], 255),
            [g, a] => ([g; 3], a),
            [r, g, b] => ([r, g, b], 255),
            [r, g, b, a] => ([r, g, b], a),
            _ => unreachable!(),
        };
        // see-through parts lie on grey
        d.extend(rgb.map(|v| ((v as u32 * a as u32 + 128 * (255 - a as u32) + 127) / 255) as u8));
    }
    let mut img = Bytes { w: p.w, h: p.h, c: 3, d };
    if let (3, Some(icc)) = (p.c, &p.icc) {
        to_srgb(&mut img, icc);
    }
    Ok(turned(img, turn))
}

/// Pixels that something else has read: red, green, blue and see-through for each, row by row.
pub fn pixels(w: usize, h: usize, rgba: &[u8]) -> Result<Bytes, Trouble> {
    if w == 0 || h == 0 || w.saturating_mul(h) > MOST || rgba.len() != w * h * 4 {
        return Err(Trouble::new("The pixels don't fit the size: there must be 4 bytes for each."));
    }
    let on_grey = |v: u8, a: u8| ((v as u32 * a as u32 + 128 * (255 - a as u32) + 127) / 255) as u8;
    Ok(Bytes { w, h, c: 3, d: rgba.chunks_exact(4).flat_map(|p| [on_grey(p[0], p[3]), on_grey(p[1], p[3]), on_grey(p[2], p[3])]).collect() })
}

fn jpeg(data: &[u8]) -> Result<Photo, String> {
    let options = DecoderOptions::default().set_max_width(65_535).set_max_height(65_535).jpeg_set_out_colorspace(ColorSpace::RGB).set_use_unsafe(false);
    let mut r = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
    let text = |e: zune_jpeg::errors::DecodeErrors| format!("{e:?}");
    r.decode_headers().map_err(text)?;
    let (w, h) = r.dimensions().ok_or("no size")?;
    if w * h > MOST {
        return Err("it is too big".into());
    }
    let d = r.decode().map_err(text)?;
    Ok(Photo { w, h, c: 3, d, exif: r.exif().cloned(), icc: r.icc_profile() })
}

fn png(data: &[u8]) -> Result<Photo, String> {
    let text = |e: png::DecodingError| e.to_string();
    let mut r = png::Decoder::new_with_limits(Cursor::new(data), png::Limits { bytes: 4 * MOST });
    r.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = r.read_info().map_err(text)?;
    let (w, h) = (r.info().width as usize, r.info().height as usize);
    if w.saturating_mul(h) > MOST {
        return Err("it is too big".into());
    }
    let (exif, icc) = (r.info().exif_metadata.as_ref().map(|v| v.to_vec()), r.info().icc_profile.as_ref().map(|v| v.to_vec()));
    let mut d = vec![0; r.output_buffer_size().ok_or("it is too big")?];
    let info = r.next_frame(&mut d).map_err(text)?;
    d.truncate(info.buffer_size());
    Ok(Photo { w, h, c: info.color_type.samples(), d, exif, icc })
}

fn webp(data: &[u8]) -> Result<Photo, String> {
    let text = |e: image_webp::DecodingError| e.to_string();
    let mut r = image_webp::WebPDecoder::new(Cursor::new(data)).map_err(text)?;
    let (w, h) = r.dimensions();
    let (w, h, c) = (w as usize, h as usize, if r.has_alpha() { 4 } else { 3 });
    if w.saturating_mul(h) > MOST {
        return Err("it is too big".into());
    }
    let mut d = vec![0; w * h * c];
    r.read_image(&mut d).map_err(text)?;
    let (exif, icc) = (r.exif_metadata().ok().flatten(), r.icc_profile().ok().flatten());
    Ok(Photo { w, h, c, d, exif, icc })
}

/// How the camera was held: the number from 1 to 8 that EXIF has for it.
fn orientation(exif: &[u8]) -> u32 {
    let d = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let little = d.starts_with(b"II");
    let get = |at: usize, n: usize| -> Option<u32> {
        let b = d.get(at..at + n)?;
        Some(b.iter().enumerate().fold(0, |v, (i, &b)| v | (b as u32) << (8 * if little { i } else { n - 1 - i })))
    };
    let read = || -> Option<u32> {
        let first = get(4, 4)? as usize;
        (0..get(first, 2)? as usize).map(|i| first + 2 + 12 * i).find(|&at| get(at, 2) == Some(0x112)).and_then(|at| get(at + 8, 2))
    };
    read().filter(|v| (1..=8).contains(v)).unwrap_or(1)
}

#[inline(never)]
fn turned(img: Bytes, how: u32) -> Bytes {
    if how == 1 {
        return img;
    }
    let (w, h) = (img.w, img.h);
    let (nw, nh) = if how >= 5 { (h, w) } else { (w, h) };
    let mut out = Bytes::new(nw, nh, 3);
    for y in 0..nh {
        for x in 0..nw {
            let (fx, fy) = match how {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            out.d[(y * nw + x) * 3..][..3].copy_from_slice(img.px(fx, fy));
        }
    }
    out
}

/// Colours of cameras and screens with a wider range, as far as three primaries and a curve describe them (nearly all
/// photos: Display P3, Adobe RGB). Other profiles are left out, and the colours used as they are.
#[inline(never)]
fn to_srgb(img: &mut Bytes, icc: &[u8]) -> Option<()> {
    let long = |at: usize| icc.get(at..at + 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
    if icc.get(16..20)? != b"RGB " {
        return None;
    }
    let part = |name: &[u8; 4]| -> Option<&[u8]> {
        let at = (0..(long(128)? as usize).min(200)).map(|i| 132 + 12 * i).find(|&at| icc.get(at..at + 4) == Some(name))?;
        let from = long(at + 4)? as usize;
        icc.get(from..from.checked_add(long(at + 8)? as usize)?)
    };
    let fixed = |b: &[u8], at: usize| Some(i32::from_be_bytes(b.get(at..at + 4)?.try_into().unwrap()) as f64 / 65536.0);
    let short = |b: &[u8], at: usize| Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().unwrap()) as f64);
    let mut there = [0.0; 9];
    for (k, name) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().enumerate() {
        let b = part(name)?;
        for row in 0..3 {
            there[row * 3 + k] = fixed(b, 8 + 4 * row)?;
        }
    }
    let mut curves = Vec::new();
    for name in [b"rTRC", b"gTRC", b"bTRC"] {
        let b = part(name)?;
        let curve: Option<Vec<f64>> = (0..256)
            .map(|v| v as f64 / 255.0)
            .map(|x| match b.get(..4)? {
                b"curv" => {
                    let n = u32::from_be_bytes(b.get(8..12)?.try_into().unwrap()) as usize;
                    match n {
                        0 => Some(x),
                        1 => Some(pow(x, short(b, 12)? / 256.0)),
                        _ => {
                            let at = x * (n - 1) as f64;
                            let (low, t) = (at.floor() as usize, at.fract());
                            Some((short(b, 12 + 2 * low)? * (1.0 - t) + short(b, 12 + 2 * (low + 1).min(n - 1))? * t) / 65535.0)
                        }
                    }
                }
                b"para" => {
                    let p = |i: usize| fixed(b, 12 + 4 * i);
                    let (g, kind) = (p(0)?, short(b, 8)? as u32);
                    let up = |v: f64| pow(v.max(0.0), g);
                    Some(match kind {
                        0 => up(x),
                        1 => if x >= -p(2)? / p(1)? { up(p(1)? * x + p(2)?) } else { 0.0 },
                        2 => if x >= -p(2)? / p(1)? { up(p(1)? * x + p(2)?) + p(3)? } else { p(3)? },
                        3 => if x >= p(4)? { up(p(1)? * x + p(2)?) } else { p(3)? * x },
                        4 => if x >= p(4)? { up(p(1)? * x + p(2)?) + p(5)? } else { p(3)? * x + p(6)? },
                        _ => return None,
                    })
                }
                _ => None,
            })
            .collect();
        curves.push(curve?);
    }
    // sRGB as profiles describe it, seen in the light of their common white
    let mut srgb = [0.436066, 0.385147, 0.143066, 0.222488, 0.716873, 0.060608, 0.013916, 0.097076, 0.714096];
    solve(&mut srgb, &mut there, 3);
    let m = there;
    let same = (0..9).all(|i| (m[i] - if i % 4 == 0 { 1.0 } else { 0.0 }).abs() < 0.002);
    let gamma = |v: f64| if v <= 0.0031308 { v * 12.92 } else { 1.055 * pow(v, 1.0 / 2.4) - 0.055 };
    let steps: Vec<f32> = (0..=4096).map(|i| (gamma(i as f64 / 4096.0) * 255.0) as f32).collect();
    if same && curves.iter().all(|c| c.iter().enumerate().all(|(i, &v)| (gamma(v.clamp(0.0, 1.0)) * 255.0 - i as f64).abs() < 1.0)) {
        return None; // it is sRGB
    }
    let curve = |v: f64| {
        let at = (v.clamp(0.0, 1.0) * 4096.0) as f32;
        let low = (at as usize).min(4095);
        to_byte(if low < 16 { gamma(v.clamp(0.0, 1.0)) as f32 * 255.0 } else { steps[low] + (steps[low + 1] - steps[low]) * (at - low as f32) })
    };
    for p in img.d.chunks_exact_mut(3) {
        let v = [curves[0][p[0] as usize], curves[1][p[1] as usize], curves[2][p[2] as usize]];
        for k in 0..3 {
            p[k] = curve(m[k * 3] * v[0] + m[k * 3 + 1] * v[1] + m[k * 3 + 2] * v[2]);
        }
    }
    Some(())
}
