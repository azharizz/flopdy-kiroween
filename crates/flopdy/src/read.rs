//! `flopdy read <DATA.FLP> [<out.html>]`: turns the data file of a `2c` Disk into
//! the page of a `2a` Disk, using the native Codec (self-opening-disk requirement 9).
//!
//! The page is an ordinary `2a` page (one viewer to maintain): text as gzip, Formula
//! pictures as 1-bit PNG (stored, not compressed: zopfli needs minutes for 5,000 tiny
//! pictures), Figures as they are. Nobody pays disk bytes for it, so the text gets one
//! zopfli iteration. The command writes the page and prints its path; it does
//! not open a browser.

#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::container::{self, Mode, Parts};
use crate::{img, page};

pub const USAGE: &str = "usage: flopdy read <DATA.FLP> [<out.html>]";
const OPEN_TEMPLATE: &str = include_str!("../../../reader/open.html");

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("not a DATA.FLP of this version")]
    NotDataFlp,
    #[error(transparent)]
    Container(#[from] container::ContainerError),
    #[error("damaged text stream: {0}")]
    Text(flopdy_codec::CodecError),
    #[error("damaged bitmap stream: {0}")]
    Bitmaps(flopdy_codec::CodecError),
    #[error(transparent)]
    Page(#[from] page::PageError),
}

/// The page for the contents of a `DATA.FLP`.
pub fn convert(data: &[u8], open_template: &str) -> Result<Vec<u8>, ReadError> {
    let p = container::parse(data)?;
    if p.mode != Mode::Codec || !p.wasm.is_empty() {
        return Err(ReadError::NotDataFlp);
    }
    let stream = flopdy_codec::decode(&p.text).map_err(ReadError::Text)?;
    let bitmaps = flopdy_codec::bitmap::decode(&p.bits).map_err(ReadError::Bitmaps)?;
    let mut gz = Vec::new();
    let quick = zopfli::Options { iteration_count: std::num::NonZeroU64::new(1).expect("one"), ..Default::default() };
    zopfli::compress(quick, zopfli::Format::Gzip, &stream[..], &mut gz).expect("writing to a Vec cannot fail");
    let parts = Parts {
        mode: Mode::Browser,
        wasm: Vec::new(),
        text: gz,
        bits: Vec::new(),
        figures: p.figures,
        pngs: bitmaps.iter().map(img::png1_stored).collect(),
    };
    Ok(page::build_page(open_template, &container::build(&parts), false)?)
}

/// `args` are the arguments after `read`. Returns the exit code.
pub fn cli(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.is_empty() || args.len() > 2 {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let src = Path::new(&args[0]);
    let dest: PathBuf = args.get(1).map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("flopdy-read.html"));
    let data = match std::fs::read(src) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", src.display());
            return 1;
        }
    };
    let page = match convert(&data, OPEN_TEMPLATE) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", src.display());
            return 1;
        }
    };
    if let Err(e) = std::fs::write(&dest, page) {
        let _ = writeln!(err, "{}: {e}", dest.display());
        return 1;
    }
    let _ = writeln!(out, "{}", dest.display());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::{build, build_text_stream, Ref, StreamSection};
    use flopdy_codec::bitmap::Bitmap;

    fn bitmaps() -> Vec<Bitmap> {
        (0..3)
            .map(|n| Bitmap { w: 9 + n, h: 6, px: (0..(9 + n) * 6).map(|i| ((i + n) % 4 == 0) as u8).collect() })
            .collect()
    }

    /// A `DATA.FLP` made by hand: the same layout the Packer writes for `2c`.
    fn data_flp() -> (Vec<u8>, Vec<u8>) {
        let m = '\u{FFFC}';
        let text = format!("Some words {m} then {m} and {m}.");
        let stream = build_text_stream(&[
            StreamSection {
                title: "Book \u{b7} one",
                text: &text,
                refs: vec![Ref::Figure(0), Ref::FormulaPic { id: 1, block: true }, Ref::FormulaText { latex: r"\pi".into(), block: false }],
            },
            StreamSection { title: "Two", text: "Only text, caf\u{e9}.", refs: vec![] },
        ])
        .unwrap();
        let parts = Parts {
            mode: Mode::Codec,
            wasm: vec![],
            text: flopdy_codec::encode(&stream),
            bits: flopdy_codec::bitmap::encode(&bitmaps()),
            figures: vec![vec![9, 8, 7]],
            pngs: vec![],
        };
        (build(&parts), stream)
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    fn run(a: &[&str]) -> (i32, String, String) {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let c = cli(&args(a), &mut o, &mut e);
        (c, String::from_utf8(o).unwrap(), String::from_utf8(e).unwrap())
    }

    fn tmpdir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn read_page_carries_the_same_text_and_pictures() {
        // Feature: self-opening-disk, Property 12: Carried words are the ingested words (2c through read)
        use std::io::Read;
        let (data, stream) = data_flp();
        let page = convert(&data, OPEN_TEMPLATE).unwrap();
        assert!(!String::from_utf8_lossy(&page).contains("WebAssembly"), "no decoder code in the page");
        let parts = container::parse(&page::read_payload(&page)).unwrap();
        assert_eq!(parts.mode, Mode::Browser);
        let mut text = Vec::new();
        flate2::read::GzDecoder::new(&parts.text[..]).read_to_end(&mut text).unwrap();
        assert_eq!(text, stream);
        assert_eq!(parts.figures, vec![vec![9, 8, 7]]);
        assert_eq!(parts.pngs, bitmaps().iter().map(img::png1_stored).collect::<Vec<_>>());
    }

    #[test]
    fn read_without_arguments_prints_usage_exit_2() {
        for a in [&[][..], &["a", "b", "c"]] {
            let (c, _, e) = run(a);
            assert_eq!(c, 2);
            assert!(e.contains("usage: flopdy read <DATA.FLP> [<out.html>]"));
        }
    }

    #[test]
    fn read_bad_files_exit_1_and_name_the_file() {
        let d = tmpdir();
        let out = d.path().join("o.html");
        let o = out.to_str().unwrap();
        let (c, _, e) = run(&[d.path().join("missing.flp").to_str().unwrap(), o]);
        assert_eq!(c, 1);
        assert!(e.contains("missing.flp"), "{e}");

        let (data, _) = data_flp();
        let write = |name: &str, bytes: &[u8]| {
            let p = d.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let mut wrong_magic = data.clone();
        wrong_magic[0] = 0xF1;
        let mut damaged = container::parse(&data).unwrap();
        let k = damaged.text.len() / 2;
        damaged.text[k] ^= 0x55;
        let mut browser = container::parse(&data).unwrap();
        browser.mode = Mode::Browser;
        browser.bits.clear();
        for (name, bytes, why) in [
            ("garbage.flp", b"hello".to_vec(), "container"),
            ("magic.flp", wrong_magic, "not a Flopdy container"),
            ("damaged.flp", build(&damaged), "damaged text stream"),
            ("mode0.flp", build(&browser), "not a DATA.FLP"),
            ("empty.flp", vec![], "container"),
        ] {
            let p = write(name, &bytes);
            let (c, _, e) = run(&[p.to_str().unwrap(), o]);
            assert_eq!(c, 1, "{name}");
            assert!(e.contains(name) && e.contains(why), "{name}: {e}");
        }
        assert!(!out.exists(), "nothing is written for a bad input");
    }

    #[test]
    fn read_default_output_is_in_the_temp_dir_not_next_to_the_data() {
        let d = tmpdir();
        let (data, _) = data_flp();
        let src = d.path().join("DATA.FLP");
        std::fs::write(&src, data).unwrap();
        let (c, o, _) = run(&[src.to_str().unwrap()]);
        assert_eq!(c, 0);
        let written = PathBuf::from(o.trim());
        assert_eq!(written, std::env::temp_dir().join("flopdy-read.html"));
        assert!(written.is_file());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1, "the folder of DATA.FLP is untouched");
    }

    #[test]
    fn read_writes_to_the_path_given() {
        let d = tmpdir();
        let (data, _) = data_flp();
        let src = d.path().join("DATA.FLP");
        std::fs::write(&src, data).unwrap();
        let dest = d.path().join("page.html");
        let (c, o, _) = run(&[src.to_str().unwrap(), dest.to_str().unwrap()]);
        assert_eq!((c, o.trim()), (0, dest.to_str().unwrap()));
        assert!(dest.is_file());
    }

    /// Real data: where does `flopdy read` spend its time? Needs `target/tmp/x/DATA.FLP`
    /// (extracted from a `2c` image). `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn read_real_timing() {
        use std::time::Instant;
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp/x/DATA.FLP")).unwrap();
        let t = Instant::now();
        let p = container::parse(&data).unwrap();
        eprintln!("parse {:?}", t.elapsed());
        let t = Instant::now();
        let stream = flopdy_codec::decode(&p.text).unwrap();
        eprintln!("text decode {:?} ({} bytes)", t.elapsed(), stream.len());
        let t = Instant::now();
        let bm = flopdy_codec::bitmap::decode(&p.bits).unwrap();
        eprintln!("bitmap decode {:?} ({} pictures)", t.elapsed(), bm.len());
        let t = Instant::now();
        let pngs: Vec<_> = bm.iter().map(img::png1_stored).collect();
        eprintln!("png1_stored {:?} ({} bytes)", t.elapsed(), pngs.iter().map(Vec::len).sum::<usize>());
        let t = Instant::now();
        let mut gz = Vec::new();
        let quick = zopfli::Options { iteration_count: std::num::NonZeroU64::new(1).unwrap(), ..Default::default() };
        zopfli::compress(quick, zopfli::Format::Gzip, &stream[..], &mut gz).unwrap();
        eprintln!("gzip {:?} ({} bytes)", t.elapsed(), gz.len());
        let t = Instant::now();
        convert(&data, OPEN_TEMPLATE).unwrap();
        eprintln!("whole convert {:?}", t.elapsed());
    }
}
