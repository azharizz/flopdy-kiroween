//! Image_Encoder: Figures become AVIF (longest side 320 px, quality 35),
//! Formula pictures become 8-bit greyscale PNG. Results are cached on disk by
//! content hash and settings, so a picture is never encoded twice.

#![allow(dead_code)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use flopdy_codec::bitmap::Bitmap;
use flopdy_codec::drawing::Drawing;
use image::{DynamicImage, ImageEncoder, RgbImage};
use sha2::{Digest, Sha256};

pub const MAX_SIDE: u32 = 320;
pub const AVIF_QUALITY: f32 = 35.0;
pub const AVIF_SPEED: u8 = 4;
pub const FIGURE_SETTINGS: &str = "fig-q35-s4-320";
/// A pixel with grey below this is ink in a Bilevel_Bitmap.
pub const INK_BELOW: u8 = 140;
/// Iteration 3 Figures: avifenc speed 2, quality 32, 4:2:0, 8 bit, tune iq, 320 px.
pub const AVIF3_SETTINGS: &str = "avif3-avifenc-s2-q32-iq-320";
/// The same Figure with the Rust encoder (avifenc missing). A different id: the bytes differ.
pub const AVIF3_FALLBACK_SETTINGS: &str = "avif3-ravif-s4-q32-320";
/// A Figure's art: Drawing or AVIF, whichever is smaller (see `figure_art`).
pub const ART3_SETTINGS: &str = "art3-drawing-or-avif3";
pub const AVIFENC: &str = "/opt/homebrew/bin/avifenc";
pub const FORMULA_SETTINGS: &str = "formula-l8-png-best";

#[derive(Debug, thiserror::Error)]
pub enum ImgError {
    #[error("cannot decode picture {}: {reason}", path.display())]
    Decode { path: PathBuf, reason: String },
    #[error("cannot read picture {}: {reason}", path.display())]
    Read { path: PathBuf, reason: String },
    #[error("cannot encode picture {}: {reason}", path.display())]
    Encode { path: PathBuf, reason: String },
}

/// Size after a longest-side rule: never enlarged, aspect ratio kept, sides >= 1.
pub fn fit_size(w: u32, h: u32, max: u32) -> (u32, u32) {
    let longest = w.max(h);
    if longest <= max {
        return (w, h);
    }
    let scale = |side: u32| -> u32 {
        if side == longest {
            max
        } else {
            (((side as u64 * max as u64) + longest as u64 / 2) / longest as u64).max(1) as u32
        }
    };
    (scale(w), scale(h))
}

/// Size after the 320 px rule.
pub fn target_size(w: u32, h: u32) -> (u32, u32) {
    fit_size(w, h, MAX_SIDE)
}

/// On-disk cache of encoded results. Unreadable or missing entries are
/// ignored: the cache is a pure optimisation.
#[derive(Debug, Clone)]
pub struct Cache {
    dir: Option<PathBuf>,
}

pub fn cache_key(source: &[u8], settings: &str) -> String {
    let mut h = Sha256::new();
    h.update(settings.as_bytes());
    h.update([0u8]);
    h.update(source);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Cache { dir: Some(dir.into()) }
    }

    /// A cache that stores nothing.
    pub fn none() -> Self {
        Cache { dir: None }
    }

    fn file(&self, key: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(format!("{key}.bin")))
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        std::fs::read(self.file(key)?).ok()
    }

    pub fn put(&self, key: &str, data: &[u8]) {
        let Some(f) = self.file(key) else { return };
        let Some(dir) = f.parent() else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = dir.join(format!("{key}.{}.tmp", std::process::id()));
        if std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, &f).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    /// Returns the cached bytes, or runs `make` once and stores its result.
    pub fn fetch(&self, key: &str, make: impl FnOnce() -> Result<Vec<u8>, ImgError>) -> Result<Vec<u8>, ImgError> {
        if let Some(hit) = self.get(key) {
            return Ok(hit);
        }
        let out = make()?;
        self.put(key, &out);
        Ok(out)
    }
}

fn read(path: &Path) -> Result<Vec<u8>, ImgError> {
    std::fs::read(path).map_err(|e| ImgError::Read { path: path.to_path_buf(), reason: e.to_string() })
}

fn decode(path: &Path, bytes: &[u8]) -> Result<DynamicImage, ImgError> {
    image::load_from_memory(bytes).map_err(|e| ImgError::Decode { path: path.to_path_buf(), reason: e.to_string() })
}

/// Composites transparent pixels on white, returns 8-bit RGB.
fn flatten(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = p[3] as u32;
        let mix = |c: u8| ((c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
        out.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
    }
    out
}

/// Encodes one Figure as AVIF.
pub fn encode_figure(src: &Path, cache: &Cache) -> Result<Vec<u8>, ImgError> {
    let bytes = read(src)?;
    let key = cache_key(&bytes, FIGURE_SETTINGS);
    cache.fetch(&key, || {
        let img = decode(src, &bytes)?;
        let rgb = flatten(&img);
        let (tw, th) = target_size(rgb.width(), rgb.height());
        let rgb = if (tw, th) != (rgb.width(), rgb.height()) {
            image::imageops::resize(&rgb, tw, th, image::imageops::FilterType::Lanczos3)
        } else {
            rgb
        };
        let pixels: Vec<rgb::RGB8> = rgb.pixels().map(|p| rgb::RGB8::new(p[0], p[1], p[2])).collect();
        let enc = ravif::Encoder::new()
            .with_quality(AVIF_QUALITY)
            .with_speed(AVIF_SPEED)
            .with_num_threads(Some(1));
        let res = enc
            .encode_rgb(imgref::Img::new(pixels.as_slice(), tw as usize, th as usize))
            .map_err(|e| ImgError::Encode { path: src.to_path_buf(), reason: e.to_string() })?;
        Ok(res.avif_file)
    })
}

fn resized_320(src: &Path, bytes: &[u8]) -> Result<RgbImage, ImgError> {
    let rgb = flatten(&decode(src, bytes)?);
    let (tw, th) = target_size(rgb.width(), rgb.height());
    Ok(if (tw, th) != (rgb.width(), rgb.height()) {
        image::imageops::resize(&rgb, tw, th, image::imageops::FilterType::Lanczos3)
    } else {
        rgb
    })
}

/// Encodes one Figure as AVIF for Iteration 3: `avifenc` (one job; the Packer runs many in
/// parallel), or the Rust encoder when `avifenc` is missing. Cached.
pub fn encode_avif3(src: &Path, cache: &Cache) -> Result<Vec<u8>, ImgError> {
    let bytes = read(src)?;
    let key = cache_key(&bytes, AVIF3_SETTINGS);
    if let Some(hit) = cache.get(&key) {
        return Ok(hit);
    }
    let fkey = cache_key(&bytes, AVIF3_FALLBACK_SETTINGS);
    if let Some(hit) = cache.get(&fkey) {
        if !Path::new(AVIFENC).exists() {
            return Ok(hit);
        }
    }
    let err = |reason: String| ImgError::Encode { path: src.to_path_buf(), reason };
    let rgb = resized_320(src, &bytes)?;
    if Path::new(AVIFENC).exists() {
        let tmp = std::env::temp_dir();
        let (png, out) = (tmp.join(format!("flopdy-{}-{}.png", std::process::id(), &key[..24])), tmp.join(format!("flopdy-{}-{}.avif", std::process::id(), &key[..24])));
        rgb.save(&png).map_err(|e| err(e.to_string()))?;
        let run = std::process::Command::new(AVIFENC)
            .args(["-s", "2", "-q", "32", "--yuv", "420", "-d", "8", "-a", "tune=iq", "-j", "1"])
            .arg(&png)
            .arg(&out)
            .output();
        let _ = std::fs::remove_file(&png);
        let ok = matches!(&run, Ok(o) if o.status.success());
        let data = if ok { std::fs::read(&out).map_err(|e| err(e.to_string())) } else { Err(err(format!("avifenc failed: {run:?}"))) };
        let _ = std::fs::remove_file(&out);
        let data = data?;
        cache.put(&key, &data);
        return Ok(data);
    }
    let pixels: Vec<rgb::RGB8> = rgb.pixels().map(|p| rgb::RGB8::new(p[0], p[1], p[2])).collect();
    let res = ravif::Encoder::new()
        .with_quality(32.0)
        .with_speed(4)
        .with_num_threads(Some(1))
        .encode_rgb(imgref::Img::new(pixels.as_slice(), rgb.width() as usize, rgb.height() as usize))
        .map_err(|e| err(e.to_string()))?;
    cache.put(&fkey, &res.avif_file);
    Ok(res.avif_file)
}

/// What one Figure is stored as in Iteration 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FigureArt {
    Avif(Vec<u8>),
    Drawing(Drawing),
}

/// A Drawing when the detection says so and its stand-alone coded size is smaller than the AVIF,
/// else the AVIF. The decision depends on the picture only, so it is cached (byte 0: 0 = AVIF file,
/// 1 = Drawing stream of one Drawing).
pub fn figure_art(src: &Path, cache: &Cache) -> Result<FigureArt, ImgError> {
    let bytes = read(src)?;
    let key = cache_key(&bytes, ART3_SETTINGS);
    let stored = cache.fetch(&key, || {
        let avif = encode_avif3(src, cache)?;
        if let Some(d) = detect_drawing(&decode(src, &bytes)?) {
            let coded = flopdy_codec::drawing::encode(std::slice::from_ref(&d));
            if coded.len() < avif.len() {
                return Ok([&[1u8][..], &coded].concat());
            }
        }
        Ok([&[0u8][..], &avif].concat())
    })?;
    let bad = |reason: &str| ImgError::Decode { path: src.to_path_buf(), reason: reason.to_string() };
    match stored.split_first() {
        Some((0, avif)) => Ok(FigureArt::Avif(avif.to_vec())),
        Some((1, d)) => {
            let mut v = flopdy_codec::drawing::decode(d).map_err(|e| bad(&e.to_string()))?;
            (v.len() == 1).then(|| FigureArt::Drawing(v.remove(0))).ok_or_else(|| bad("cached Drawing is damaged"))
        }
        _ => Err(bad("cached picture is damaged")),
    }
}

/// Length of the header of an AVIF file: everything up to and including the header of its
/// final top-level `mdat` box. A file with no `mdat` (or damaged boxes) is all header.
pub fn avif_header_len(f: &[u8]) -> usize {
    let (mut at, mut found) = (0usize, None);
    while at + 8 <= f.len() {
        let size = u32::from_be_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]]) as usize;
        let (head, total) = match size {
            0 => (8, f.len() - at),
            1 if at + 16 <= f.len() => (16, u64::from_be_bytes(f[at + 8..at + 16].try_into().expect("8 bytes")) as usize),
            1 => break,
            n => (8, n),
        };
        if total < head {
            break;
        }
        if &f[at + 4..at + 8] == b"mdat" {
            found = Some(at + head);
        }
        match at.checked_add(total) {
            Some(next) if next <= f.len() => at = next,
            _ => break,
        }
    }
    found.unwrap_or(f.len())
}

/// The Header stream before the Codec: for each AVIF in Figure order, `varint length`, header bytes.
pub fn header_stream(headers: &[&[u8]]) -> Vec<u8> {
    let mut o = Vec::new();
    for h in headers {
        let mut n = h.len();
        while n >= 0x80 {
            o.push((n & 0x7f) as u8 | 0x80);
            n >>= 7;
        }
        o.push(n as u8);
        o.extend_from_slice(h);
    }
    o
}

/// Reads a Header stream back. `None` if a length runs past the end.
pub fn split_header_stream(b: &[u8]) -> Option<Vec<&[u8]>> {
    let (mut at, mut out) = (0usize, Vec::new());
    while at < b.len() {
        let (mut n, mut shift) = (0usize, 0u32);
        loop {
            let c = *b.get(at)?;
            at += 1;
            n |= ((c & 0x7f) as usize).checked_shl(shift)?;
            shift += 7;
            if c & 0x80 == 0 {
                break;
            }
            if shift > 28 {
                return None;
            }
        }
        out.push(b.get(at..at.checked_add(n)?)?);
        at += n;
    }
    Some(out)
}

/// Encodes one Formula picture as 8-bit greyscale PNG.
pub fn encode_formula(src: &Path, cache: &Cache) -> Result<Vec<u8>, ImgError> {
    let bytes = read(src)?;
    let key = cache_key(&bytes, FORMULA_SETTINGS);
    cache.fetch(&key, || {
        let img = decode(src, &bytes)?;
        let grey = DynamicImage::ImageRgb8(flatten(&img)).to_luma8();
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(
            Cursor::new(&mut out),
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        )
        .write_image(grey.as_raw(), grey.width(), grey.height(), image::ExtendedColorType::L8)
        .map_err(|e| ImgError::Encode { path: src.to_path_buf(), reason: e.to_string() })?;
        Ok(out)
    })
}

/// Bilevel_Bitmap of a decoded picture: flatten on white, grey, ink when grey < 140,
/// full height, empty columns at the left and the right dropped (a picture with no
/// ink is one paper column wide).
pub fn bilevel_image(img: &DynamicImage) -> Bitmap {
    let grey = DynamicImage::ImageRgb8(flatten(img)).to_luma8();
    let (w, h) = (grey.width() as usize, grey.height() as usize);
    let ink = |x: usize, y: usize| u8::from(grey.get_pixel(x as u32, y as u32)[0] < INK_BELOW);
    let has_ink = |x: usize| (0..h).any(|y| ink(x, y) == 1);
    let first = (0..w).find(|&x| has_ink(x));
    let (lo, hi) = match first {
        Some(f) => (f, (0..w).rev().find(|&x| has_ink(x)).unwrap_or(f)),
        None => (0, 0),
    };
    let bw = hi - lo + 1;
    let mut px = Vec::with_capacity(bw * h);
    for y in 0..h {
        for x in lo..=hi {
            px.push(if first.is_some() { ink(x, y) } else { 0 });
        }
    }
    Bitmap { w: bw, h, px }
}

/// Reads a Formula picture and makes its Bilevel_Bitmap.
pub fn bilevel(src: &Path) -> Result<Bitmap, ImgError> {
    let bytes = read(src)?;
    Ok(bilevel_image(&decode(src, &bytes)?))
}

/// Longest side of a Drawing.
pub const DRAWING_SIDE: u32 = 640;
const FLAT_DIST: i32 = 24;
const SHADE_DIST: i32 = 60;
/// A new palette colour needs at least 1/400 (0.25%) of the pixels.
const NEW_COLOUR_DIV: u64 = 400;
const MAX_PALETTE: usize = 16;

fn colour_dist(a: [u8; 3], b: [u8; 3]) -> i32 {
    (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum()
}

/// Is this picture a Drawing (a few flat colours)? See `.kiro/specs/pictures/design.md`, "Detection".
/// Returns the palette picture (shrunk to 640 px) or `None`.
pub fn detect_drawing(img: &DynamicImage) -> Option<Drawing> {
    let mut rgb = flatten(img);
    let (tw, th) = fit_size(rgb.width(), rgb.height(), DRAWING_SIDE);
    if (tw, th) != (rgb.width(), rgb.height()) {
        rgb = image::imageops::resize(&rgb, tw, th, image::imageops::FilterType::Lanczos3);
    }
    let total = rgb.width() as u64 * rgb.height() as u64;
    // histogram at 4 bits per channel; the colour of a bin is the mean of its pixels
    let mut bins = vec![(0u64, [0u64; 3]); 4096];
    for p in rgb.pixels() {
        let b = &mut bins[((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4)];
        b.0 += 1;
        for i in 0..3 {
            b.1[i] += p[i] as u64;
        }
    }
    let mut cols: Vec<(u64, [u8; 3])> = bins
        .iter()
        .filter(|b| b.0 > 0)
        .map(|b| (b.0, [(b.1[0] / b.0) as u8, (b.1[1] / b.0) as u8, (b.1[2] / b.0) as u8]))
        .collect();
    cols.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut flat = 0u64;
    for (count, c) in cols {
        let near = palette.iter().map(|&p| colour_dist(p, c)).min();
        match near {
            Some(d) if d <= FLAT_DIST => flat += count,
            Some(d) if d <= SHADE_DIST => {}
            _ => {
                if count * NEW_COLOUR_DIV >= total && palette.len() < MAX_PALETTE {
                    palette.push(c);
                    flat += count;
                }
            }
        }
    }
    if palette.len() < 2 || flat * 100 < 88 * total {
        return None;
    }
    // nearest palette colour; distance to the paper counts 3, to an ink colour 2
    let mut seen: std::collections::HashMap<[u8; 3], u8> = std::collections::HashMap::new();
    let px: Vec<u8> = rgb
        .pixels()
        .map(|p| {
            let c = [p[0], p[1], p[2]];
            *seen.entry(c).or_insert_with(|| {
                let mut best = (i32::MAX, 0u8);
                for (i, &q) in palette.iter().enumerate() {
                    let d = colour_dist(q, c) * if i == 0 { 3 } else { 2 };
                    if d < best.0 {
                        best = (d, i as u8);
                    }
                }
                best.1
            })
        })
        .collect();
    Some(Drawing { w: rgb.width() as usize, h: rgb.height() as usize, palette, px })
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// 1-bit greyscale PNG of a Bilevel_Bitmap: signature, IHDR, one IDAT (zopfli), IEND.
/// Ink is black (0), paper is white (1).
pub fn png1(b: &Bitmap) -> Vec<u8> {
    png1_with(b, Some(zopfli::Options::default()))
}

/// [`png1`] with an uncompressed zlib stream, for pages nobody pays disk bytes for
/// (`flopdy read`): zopfli costs about 25 ms even for a tiny picture, which is minutes
/// for the 5,000 Formulas of the Maths Disk.
pub fn png1_stored(b: &Bitmap) -> Vec<u8> {
    png1_with(b, None)
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut s) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        s = (s + a) % 65521;
    }
    s << 16 | a
}

fn png1_with(b: &Bitmap, options: Option<zopfli::Options>) -> Vec<u8> {
    let row = b.w.div_ceil(8);
    let mut raw = Vec::with_capacity((row + 1) * b.h);
    for y in 0..b.h {
        raw.push(0); // filter: none
        let start = raw.len();
        raw.resize(start + row, 0xFF);
        for x in 0..b.w {
            if b.px[y * b.w + x] != 0 {
                raw[start + x / 8] &= !(0x80 >> (x % 8));
            }
        }
    }
    let mut z = Vec::new();
    match options {
        Some(o) => zopfli::compress(o, zopfli::Format::Zlib, &raw[..], &mut z).expect("writing to a Vec cannot fail"),
        None => {
            z.extend_from_slice(&[0x78, 0x01]);
            let mut blocks = raw.chunks(65535).peekable();
            if blocks.peek().is_none() {
                z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
            }
            while let Some(c) = blocks.next() {
                z.push(u8::from(blocks.peek().is_none()));
                z.extend_from_slice(&(c.len() as u16).to_le_bytes());
                z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
                z.extend_from_slice(c);
            }
            z.extend_from_slice(&adler32(&raw).to_be_bytes());
        }
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(b.w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(b.h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[1, 0, 0, 0, 0]); // depth 1, grey, deflate, adaptive filter, no interlace
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Source of encoded pictures. The Packer takes this, so tests can swap it.
pub trait PictureSource: Sync {
    fn figure(&self, path: &Path) -> Result<Vec<u8>, ImgError>;
    /// Iteration 3: a Figure as a Drawing or an AVIF (the test doubles use the AVIF of `figure`).
    fn art(&self, path: &Path) -> Result<FigureArt, ImgError> {
        self.figure(path).map(FigureArt::Avif)
    }
    fn formula(&self, path: &Path) -> Result<Vec<u8>, ImgError>;
    /// Bilevel_Bitmap of a Formula picture (not cached: it is cheap).
    fn bitmap(&self, path: &Path) -> Result<Bitmap, ImgError>;
}

/// The real encoder with its cache.
pub struct FileEncoder {
    pub cache: Cache,
}

impl PictureSource for FileEncoder {
    fn figure(&self, path: &Path) -> Result<Vec<u8>, ImgError> {
        encode_figure(path, &self.cache)
    }
    fn art(&self, path: &Path) -> Result<FigureArt, ImgError> {
        figure_art(path, &self.cache)
    }
    fn formula(&self, path: &Path) -> Result<Vec<u8>, ImgError> {
        encode_formula(path, &self.cache)
    }
    fn bitmap(&self, path: &Path) -> Result<Bitmap, ImgError> {
        bilevel(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn write_png(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, 128]));
        let p = dir.join(name);
        img.save(&p).unwrap();
        p
    }

    fn ispe(avif: &[u8]) -> (u32, u32) {
        let i = avif.windows(4).position(|w| w == b"ispe").expect("ispe box");
        let be = |o: usize| u32::from_be_bytes(avif[i + o..i + o + 4].try_into().unwrap());
        (be(8), be(12))
    }

    proptest! {
        // Property 8: resize rule.
        #[test]
        fn resize_rule(w in 1u32..5000, h in 1u32..5000) {
            let (tw, th) = target_size(w, h);
            prop_assert!(tw >= 1 && th >= 1);
            if w.max(h) <= MAX_SIDE {
                prop_assert_eq!((tw, th), (w, h));
            } else {
                prop_assert_eq!(tw.max(th), MAX_SIDE);
                // Each side is within one pixel of the exact scaled value.
                let k = MAX_SIDE as f64 / w.max(h) as f64;
                prop_assert!((tw as f64 - w as f64 * k).abs() <= 1.0);
                prop_assert!((th as f64 - h as f64 * k).abs() <= 1.0);
                prop_assert!(tw <= w && th <= h);
            }
        }
    }

    #[test]
    fn formula_is_grey_png_same_size() {
        let d = tempfile::tempdir().unwrap();
        let p = write_png(d.path(), "f.png", 37, 11);
        let out = encode_formula(&p, &Cache::none()).unwrap();
        let img = image::load_from_memory(&out).unwrap();
        assert!(matches!(img, DynamicImage::ImageLuma8(_)));
        assert_eq!((img.width(), img.height()), (37, 11));
    }

    #[test]
    fn figure_avif_resized_long_side() {
        let d = tempfile::tempdir().unwrap();
        let p = write_png(d.path(), "big.png", 640, 400);
        let out = encode_figure(&p, &Cache::none()).unwrap();
        assert_eq!(&out[4..12], b"ftypavif");
        assert_eq!(ispe(&out), (320, 200));
    }

    #[test]
    fn figure_never_enlarged() {
        let d = tempfile::tempdir().unwrap();
        let p = write_png(d.path(), "small.png", 64, 48);
        let out = encode_figure(&p, &Cache::none()).unwrap();
        assert_eq!(&out[4..12], b"ftypavif");
        assert_eq!(ispe(&out), (64, 48));
    }

    #[test]
    fn cache_hit_skips_encoding() {
        let d = tempfile::tempdir().unwrap();
        let cache = Cache::new(d.path().join("cache"));
        let p = write_png(d.path(), "f.png", 8, 8);
        let key = cache_key(&std::fs::read(&p).unwrap(), FORMULA_SETTINGS);
        cache.put(&key, b"STORED");
        assert_eq!(encode_formula(&p, &cache).unwrap(), b"STORED");
    }

    #[test]
    fn undecodable_file_error_names_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("broken.png");
        std::fs::write(&p, b"not an image").unwrap();
        for r in [encode_formula(&p, &Cache::none()), encode_figure(&p, &Cache::none())] {
            let e = r.unwrap_err();
            assert!(matches!(e, ImgError::Decode { .. }));
            assert!(e.to_string().contains("broken.png"));
        }
    }

    fn decode_png1(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut dec = png::Decoder::new(Cursor::new(png));
        dec.set_transformations(png::Transformations::IDENTITY);
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let f = r.next_frame(&mut buf).unwrap();
        let info = r.info();
        assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Grayscale, png::BitDepth::One));
        let (w, h) = (f.width, f.height);
        let row = (w as usize).div_ceil(8);
        let mut px = Vec::new();
        for y in 0..h as usize {
            for x in 0..w as usize {
                px.push(1 - ((buf[y * row + x / 8] >> (7 - x % 8)) & 1));
            }
        }
        (w, h, px)
    }

    proptest! {
        // Feature: self-opening-disk, Property 8: Bilevel conversion
        #[test]
        fn img_bilevel_follows_the_rule(
            (w, h, cells) in (1usize..=40, 1usize..=40).prop_flat_map(|(w, h)| {
                (Just(w), Just(h), prop::collection::vec((any::<u8>(), prop_oneof![Just(255u8), any::<u8>()]), w * h))
            })
        ) {
            let img = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                let (g, a) = cells[y as usize * w + x as usize];
                image::Rgba([g, g, g, a])
            });
            let bm = bilevel_image(&DynamicImage::ImageRgba8(img));
            // reference: flatten on white, ink when grey < 140
            let ink = |x: usize, y: usize| {
                let (g, a) = cells[y * w + x];
                let (g, a) = (g as u32, a as u32);
                u8::from(((g * a + 255 * (255 - a) + 127) / 255) < INK_BELOW as u32)
            };
            let cols: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| ink(x, y) == 1)).collect();
            prop_assert_eq!(bm.h, h);
            prop_assert_eq!(bm.px.len(), bm.w * bm.h);
            match (cols.first(), cols.last()) {
                (Some(&lo), Some(&hi)) => {
                    prop_assert_eq!(bm.w, hi - lo + 1);
                    for y in 0..h {
                        for x in 0..bm.w {
                            prop_assert_eq!(bm.px[y * bm.w + x], ink(lo + x, y));
                        }
                    }
                }
                _ => {
                    prop_assert_eq!(bm.w, 1);
                    prop_assert!(bm.px.iter().all(|&p| p == 0));
                }
            }
            prop_assert_eq!(decode_png1(&png1_stored(&bm)).2, bm.px.clone());
            let (pw, ph, ppx) = decode_png1(&png1(&bm));
            prop_assert_eq!((pw as usize, ph as usize), (bm.w, bm.h));
            prop_assert_eq!(ppx, bm.px);
        }
    }

    #[test]
    fn img_png1_chunk_layout() {
        let bm = Bitmap { w: 10, h: 3, px: (0..30).map(|i| (i % 3 == 0) as u8).collect() };
        let p = png1(&bm);
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
        let mut kinds = Vec::new();
        let mut i = 8;
        while i < p.len() {
            let len = u32::from_be_bytes(p[i..i + 4].try_into().unwrap()) as usize;
            kinds.push(String::from_utf8(p[i + 4..i + 8].to_vec()).unwrap());
            let crc = u32::from_be_bytes(p[i + 8 + len..i + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32(&p[i + 4..i + 8 + len]));
            if kinds.last().unwrap() == "IHDR" {
                assert_eq!(&p[i + 8..i + 8 + len], &[0, 0, 0, 10, 0, 0, 0, 3, 1, 0, 0, 0, 0]);
            }
            i += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(decode_png1(&p).2, bm.px);
    }

    #[test]
    fn img_bilevel_of_a_drawn_picture_and_a_blank_one() {
        let mut img = image::GrayImage::from_pixel(9, 4, image::Luma([255]));
        img.put_pixel(2, 1, image::Luma([0]));
        img.put_pixel(5, 3, image::Luma([139]));
        img.put_pixel(6, 0, image::Luma([140])); // not ink
        let bm = bilevel_image(&DynamicImage::ImageLuma8(img));
        assert_eq!((bm.w, bm.h), (4, 4));
        assert_eq!(bm.px.iter().map(|&p| p as usize).sum::<usize>(), 2);
        assert_eq!((bm.px[1 * 4 + 0], bm.px[3 * 4 + 3]), (1, 1));
        let blank = bilevel_image(&DynamicImage::ImageLuma8(image::GrayImage::from_pixel(7, 5, image::Luma([255]))));
        assert_eq!((blank.w, blank.h), (1, 5));
    }

    fn flat_picture(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            if (20..60).contains(&x) && (10..30).contains(&y) {
                image::Rgb([200, 30, 30])
            } else if (x + y) % 11 == 0 {
                image::Rgb([0, 0, 0])
            } else {
                image::Rgb([255, 255, 255])
            }
        }))
    }

    #[test]
    fn img_drawing_flat_picture_is_a_drawing() {
        let d = detect_drawing(&flat_picture(100, 80)).expect("a drawing");
        assert_eq!((d.w, d.h), (100, 80));
        assert_eq!(d.palette[0], [255, 255, 255]);
        assert_eq!(d.palette.len(), 3);
        assert_eq!(d.px[0], 2, "pixel (0,0) is on the (x+y)%11 line: black is the third most common colour");
        assert_eq!(d.px[25 + 12 * 100], 1, "inside the red box");
        assert_eq!(d.px[1], 0);
    }

    #[test]
    fn img_drawing_is_shrunk_to_640() {
        let d = detect_drawing(&flat_picture(1280, 640)).expect("a drawing");
        assert_eq!((d.w, d.h), (640, 320));
    }

    #[test]
    fn img_drawing_noise_and_one_colour_are_not_drawings() {
        let noise = RgbImage::from_fn(64, 64, |x, y| {
            let v = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)).wrapping_mul(2246822519);
            image::Rgb([(v >> 8) as u8, (v >> 16) as u8, (v >> 24) as u8])
        });
        assert!(detect_drawing(&DynamicImage::ImageRgb8(noise)).is_none());
        let blank = RgbImage::from_pixel(64, 64, image::Rgb([255, 255, 255]));
        assert!(detect_drawing(&DynamicImage::ImageRgb8(blank)).is_none());
    }

    #[test]
    fn img_drawing_a_smooth_gradient_is_not_a_drawing() {
        let g = RgbImage::from_fn(256, 64, |x, _| image::Rgb([x as u8, x as u8, 255 - x as u8]));
        assert!(detect_drawing(&DynamicImage::ImageRgb8(g)).is_none());
    }

    #[test]
    fn img_drawing_coder_round_trips_a_detected_picture() {
        let d = detect_drawing(&flat_picture(100, 80)).unwrap();
        assert_eq!(flopdy_codec::drawing::decode(&flopdy_codec::drawing::encode(std::slice::from_ref(&d))).unwrap(), vec![d]);
    }

    /// Real data: how many Figures of each Disk are Drawings? `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn img_drawing_real_count() {
        use crate::ingest::{benchmark_books, ingest_with, DiskKind, Granularity, PictureKind};
        use rayon::prelude::*;
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        for (kind, name) in [(DiskKind::Science, "science"), (DiskKind::Maths, "maths")] {
            let secs = ingest_with(root, &benchmark_books(kind), Granularity::Fine).unwrap();
            let mut seen = std::collections::HashSet::new();
            let figs: Vec<_> = secs
                .iter()
                .flat_map(|s| &s.pictures)
                .filter(|p| p.kind == PictureKind::Figure && seen.insert(p.key.clone()))
                .collect();
            let found: Vec<Option<Drawing>> = figs
                .par_iter()
                .map(|p| detect_drawing(&decode(&p.path, &read(&p.path).unwrap()).unwrap()))
                .collect();
            let ds: Vec<Drawing> = found.into_iter().flatten().collect();
            let alone: usize = ds.iter().map(|d| flopdy_codec::drawing::encode(std::slice::from_ref(d)).len()).sum();
            let t = std::time::Instant::now();
            let joint = flopdy_codec::drawing::encode(&ds).len();
            eprintln!(
                "{name}: {} Figures, {} Drawings, {alone} B alone, {joint} B in one stream ({:?})",
                figs.len(),
                ds.len(),
                t.elapsed()
            );
        }
    }

    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn img_avif_split_at_the_final_mdat() {
        let f = [boxed(b"ftyp", b"avif"), boxed(b"meta", &[7; 30]), boxed(b"mdat", &[9; 50])].concat();
        let h = avif_header_len(&f);
        assert_eq!(h, 8 + 4 + 8 + 30 + 8);
        assert_eq!(&f[h..], &[9u8; 50][..]);
        // two mdat boxes: the final one counts
        let g = [f.clone(), boxed(b"mdat", &[1; 5])].concat();
        assert_eq!(avif_header_len(&g), g.len() - 5);
        // no mdat, a damaged size, 64-bit size: no panic, all header or the right cut
        assert_eq!(avif_header_len(&boxed(b"ftyp", b"avif")), 12);
        assert_eq!(avif_header_len(&[0, 0, 0, 3, b'm', b'd', b'a', b't', 1]), 9);
        let mut big = vec![0, 0, 0, 1, b'm', b'd', b'a', b't'];
        big.extend_from_slice(&(16u64 + 4).to_be_bytes());
        big.extend_from_slice(&[5; 4]);
        assert_eq!(avif_header_len(&big), 16);
        assert_eq!(avif_header_len(&[]), 0);
    }

    #[test]
    fn img_avif_header_stream_round_trip() {
        let long = vec![3u8; 300];
        let list: Vec<&[u8]> = vec![b"abc", b"", &long, b"z"];
        let s = header_stream(&list);
        assert_eq!(split_header_stream(&s).unwrap(), list);
        assert!(split_header_stream(&s[..s.len() - 1]).is_none());
        assert_eq!(split_header_stream(&[]).unwrap().len(), 0);
        assert!(split_header_stream(&[0xff; 12]).is_none());
    }

    #[test]
    fn img_avif_real_file_splits_and_joins() {
        let d = tempfile::tempdir().unwrap();
        let p = write_png(d.path(), "f.png", 90, 60);
        let a = encode_avif3(&p, &Cache::none()).unwrap();
        assert_eq!(&a[4..12], b"ftypavif");
        let h = avif_header_len(&a);
        assert!(h > 12 && h < a.len(), "header {h} of {}", a.len());
        assert_eq!(&a[h - 4..h], b"mdat");
        assert_eq!([&a[..h], &a[h..]].concat(), a);
    }

    #[test]
    fn img_avif_art_is_cached_and_prefers_the_smaller() {
        let d = tempfile::tempdir().unwrap();
        let cache = Cache::new(d.path().join("cache"));
        let flat = flat_picture(100, 80);
        let p = d.path().join("flat.png");
        flat.save(&p).unwrap();
        let first = figure_art(&p, &cache).unwrap();
        assert_eq!(figure_art(&p, &cache).unwrap(), first, "second call reads the cache");
        let busy = write_png(d.path(), "busy.png", 64, 64);
        assert!(matches!(figure_art(&busy, &cache).unwrap(), FigureArt::Avif(_)));
        match first {
            FigureArt::Drawing(x) => assert_eq!((x.w, x.h), (100, 80)),
            FigureArt::Avif(a) => assert!(a.len() <= flopdy_codec::drawing::encode(&[detect_drawing(&flat).unwrap()]).len()),
        }
    }
}
