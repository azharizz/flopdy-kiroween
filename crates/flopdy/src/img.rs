//! Image_Encoder: Figures become AVIF (longest side 320 px, quality 35),
//! Formula pictures become 8-bit greyscale PNG. Results are cached on disk by
//! content hash and settings, so a picture is never encoded twice.

#![allow(dead_code)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageEncoder, RgbImage};
use sha2::{Digest, Sha256};

pub const MAX_SIDE: u32 = 320;
pub const AVIF_QUALITY: f32 = 35.0;
pub const AVIF_SPEED: u8 = 4;
pub const FIGURE_SETTINGS: &str = "fig-q35-s4-320";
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

/// Size after the 320 px rule: never enlarged, aspect ratio kept, sides >= 1.
pub fn target_size(w: u32, h: u32) -> (u32, u32) {
    let longest = w.max(h);
    if longest <= MAX_SIDE {
        return (w, h);
    }
    let scale = |side: u32| -> u32 {
        if side == longest {
            MAX_SIDE
        } else {
            (((side as u64 * MAX_SIDE as u64) + longest as u64 / 2) / longest as u64).max(1) as u32
        }
    };
    (scale(w), scale(h))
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

/// Source of encoded pictures. The Packer takes this, so tests can swap it.
pub trait PictureSource: Sync {
    fn figure(&self, path: &Path) -> Result<Vec<u8>, ImgError>;
    fn formula(&self, path: &Path) -> Result<Vec<u8>, ImgError>;
}

/// The real encoder with its cache.
pub struct FileEncoder {
    pub cache: Cache,
}

impl PictureSource for FileEncoder {
    fn figure(&self, path: &Path) -> Result<Vec<u8>, ImgError> {
        encode_figure(path, &self.cache)
    }
    fn formula(&self, path: &Path) -> Result<Vec<u8>, ImgError> {
        encode_formula(path, &self.cache)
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
}
