//! Container and Text_Stream (self-opening-disk requirements 3 and 4).
//!
//! Container layout (numbers are unsigned LEB128, at most 10 bytes):
//! ```text
//! u8 magic 0xF2 | u8 mode | varint wasm_len | varint text_len | varint bits_len
//! varint n_figures | varint n_pngs | varint len[i] for n_figures + n_pngs
//! bytes: wasm | text | bits | figure_0.. | png_0..
//! ```
//! Mode 2 (Iteration 3) adds `varint drawings_len, varint headers_len` after `bits_len` and
//! the two parts after `bits`; a figure of length 0 is "the next Drawing" of the Drawing stream;
//! every other figure is the Picture data of an AVIF whose header is the next entry of the
//! Header stream. Modes 0 and 1 are written as before.
//! Text_Stream: for each Section `title U+0001 body`, Sections separated by
//! U+0000. In the body every U+FFFC marker is followed by one Ref_Token:
//! `F<id>;` `m<id>;` `M<id>;` or `x<latex>U+0003` `X<latex>U+0003`.

#![allow(dead_code)]

use thiserror::Error;

pub const MAGIC: u8 = 0xF2;
pub const MARKER: char = '\u{FFFC}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Text as gzip, Formula pictures as 1-bit PNG.
    Browser = 0,
    /// Text as Codec stream, Formula pictures as one Bitmap_Stream.
    Codec = 1,
    /// Codec text and bitmaps, Drawings, and AVIF Figures split into header and Picture data.
    Pictures = 2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    pub mode: Mode,
    pub wasm: Vec<u8>,
    pub text: Vec<u8>,
    pub bits: Vec<u8>,
    /// Drawing stream and Header stream (mode 2 only, else empty).
    pub drawings: Vec<u8>,
    pub headers: Vec<u8>,
    pub figures: Vec<Vec<u8>>,
    pub pngs: Vec<Vec<u8>>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ContainerError {
    #[error("not a Flopdy container of this version (bad magic byte)")]
    BadMagic,
    #[error("unknown container mode {0}")]
    BadMode(u8),
    #[error("container is truncated or a length runs past its end")]
    Truncated,
    #[error("a number in the container header is longer than 10 bytes")]
    Varint,
    #[error("bytes after the end of the container")]
    Trailing,
    #[error("a part is present that this container mode does not carry")]
    WrongMode,
    #[error("text stream is malformed: {0}")]
    Stream(&'static str),
}

fn put_varint(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push((v & 0x7f) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(data: &[u8], at: &mut usize) -> Result<usize, ContainerError> {
    let mut v = 0u64;
    for i in 0..10 {
        let b = *data.get(*at).ok_or(ContainerError::Truncated)?;
        *at += 1;
        let low = (b & 0x7f) as u64;
        if i == 9 && low > 1 {
            return Err(ContainerError::Varint);
        }
        v |= low << (7 * i);
        if b & 0x80 == 0 {
            return usize::try_from(v).map_err(|_| ContainerError::Truncated);
        }
    }
    Err(ContainerError::Varint)
}

pub fn build(p: &Parts) -> Vec<u8> {
    let mut o = vec![MAGIC, p.mode as u8];
    for n in [p.wasm.len(), p.text.len(), p.bits.len()] {
        put_varint(&mut o, n);
    }
    if p.mode == Mode::Pictures {
        put_varint(&mut o, p.drawings.len());
        put_varint(&mut o, p.headers.len());
    }
    for n in [p.figures.len(), p.pngs.len()] {
        put_varint(&mut o, n);
    }
    for f in p.figures.iter().chain(&p.pngs) {
        put_varint(&mut o, f.len());
    }
    for part in [&p.wasm, &p.text, &p.bits] {
        o.extend_from_slice(part);
    }
    if p.mode == Mode::Pictures {
        o.extend_from_slice(&p.drawings);
        o.extend_from_slice(&p.headers);
    }
    for f in p.figures.iter().chain(&p.pngs) {
        o.extend_from_slice(f);
    }
    o
}

pub fn parse(data: &[u8]) -> Result<Parts, ContainerError> {
    if data.first() != Some(&MAGIC) {
        return Err(ContainerError::BadMagic);
    }
    let mode = match data.get(1) {
        Some(0) => Mode::Browser,
        Some(1) => Mode::Codec,
        Some(2) => Mode::Pictures,
        Some(&m) => return Err(ContainerError::BadMode(m)),
        None => return Err(ContainerError::Truncated),
    };
    let mut at = 2;
    let mut h = [0usize; 7];
    for (i, v) in h.iter_mut().enumerate() {
        // the two Iteration 3 lengths sit only in mode 2, after the bits length
        if mode != Mode::Pictures && (3..5).contains(&i) {
            continue;
        }
        *v = get_varint(data, &mut at)?;
    }
    let [wasm_len, text_len, bits_len, drawings_len, headers_len, n_fig, n_png] = h;
    if mode == Mode::Browser && bits_len > 0 || mode != Mode::Browser && n_png > 0 {
        return Err(ContainerError::WrongMode);
    }
    // every length varint takes at least one byte: bound the count before any allocation
    let n = n_fig.checked_add(n_png).ok_or(ContainerError::Truncated)?;
    if n > data.len() - at {
        return Err(ContainerError::Truncated);
    }
    let mut lens = Vec::with_capacity(n);
    for _ in 0..n {
        lens.push(get_varint(data, &mut at)?);
    }
    let mut take = |len: usize| -> Result<Vec<u8>, ContainerError> {
        let end = at.checked_add(len).filter(|&e| e <= data.len()).ok_or(ContainerError::Truncated)?;
        let v = data[at..end].to_vec();
        at = end;
        Ok(v)
    };
    let wasm = take(wasm_len)?;
    let text = take(text_len)?;
    let bits = take(bits_len)?;
    let drawings = take(drawings_len)?;
    let headers = take(headers_len)?;
    let mut figures = Vec::with_capacity(n_fig);
    let mut pngs = Vec::with_capacity(n_png);
    for (i, &l) in lens.iter().enumerate() {
        let v = take(l)?;
        if i < n_fig {
            figures.push(v);
        } else {
            pngs.push(v);
        }
    }
    if at != data.len() {
        return Err(ContainerError::Trailing);
    }
    Ok(Parts { mode, wasm, text, bits, drawings, headers, figures, pngs })
}

// ---------- Text_Stream ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    Figure(u32),
    FormulaPic { id: u32, block: bool },
    FormulaText { latex: String, block: bool },
}

pub struct StreamSection<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub refs: Vec<Ref>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StreamError {
    #[error("section {section:?} holds the reserved byte U+0000, U+0001 or U+0003")]
    ReservedByte { section: String },
    #[error("section {section:?}: the number of references differs from the number of picture markers")]
    MarkerCount { section: String },
}

fn reserved(s: &str) -> bool {
    s.bytes().any(|b| b <= 1 || b == 3)
}

/// Builds the Text_Stream. The words are copied byte for byte; only Ref_Tokens are added.
pub fn build_text_stream(sections: &[StreamSection]) -> Result<Vec<u8>, StreamError> {
    let mut out = Vec::new();
    for (i, s) in sections.iter().enumerate() {
        let err = || s.title.to_string();
        if reserved(s.title) || reserved(s.text) {
            return Err(StreamError::ReservedByte { section: err() });
        }
        if i > 0 {
            out.push(0);
        }
        out.extend_from_slice(s.title.as_bytes());
        out.push(1);
        let mut refs = s.refs.iter();
        for ch in s.text.chars() {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            if ch == MARKER {
                match refs.next().ok_or_else(|| StreamError::MarkerCount { section: err() })? {
                    Ref::Figure(id) => out.extend_from_slice(format!("F{id};").as_bytes()),
                    Ref::FormulaPic { id, block } => {
                        out.extend_from_slice(format!("{}{id};", if *block { 'M' } else { 'm' }).as_bytes())
                    }
                    Ref::FormulaText { latex, block } => {
                        if reserved(latex) {
                            return Err(StreamError::ReservedByte { section: err() });
                        }
                        out.push(if *block { b'X' } else { b'x' });
                        out.extend_from_slice(latex.as_bytes());
                        out.push(3);
                    }
                }
            }
        }
        if refs.next().is_some() {
            return Err(StreamError::MarkerCount { section: err() });
        }
    }
    Ok(out)
}

/// Splits a Text_Stream into `(title, body)`; the body still has its Ref_Tokens.
pub fn split_text_stream(b: &[u8]) -> Result<Vec<(String, String)>, ContainerError> {
    if b.is_empty() {
        return Ok(vec![]);
    }
    b.split(|&c| c == 0)
        .map(|s| {
            let k = s.iter().position(|&c| c == 1).ok_or(ContainerError::Stream("section without title end"))?;
            let t = std::str::from_utf8(&s[..k]).map_err(|_| ContainerError::Stream("title is not UTF-8"))?;
            let body = std::str::from_utf8(&s[k + 1..]).map_err(|_| ContainerError::Stream("body is not UTF-8"))?;
            Ok((t.to_string(), body.to_string()))
        })
        .collect()
}

/// Removes the Ref_Tokens from a body and returns the Section text and the refs in order.
pub fn parse_refs(body: &str) -> Result<(String, Vec<Ref>), ContainerError> {
    let mut text = String::with_capacity(body.len());
    let mut refs = Vec::new();
    let mut it = body.char_indices();
    while let Some((_, ch)) = it.next() {
        text.push(ch);
        if ch != MARKER {
            continue;
        }
        let bad = ContainerError::Stream("bad reference token");
        let (_, kind) = it.next().ok_or(bad)?;
        let bad = ContainerError::Stream("bad reference token");
        match kind {
            'F' | 'm' | 'M' => {
                let mut digits = String::new();
                loop {
                    match it.next() {
                        Some((_, ';')) => break,
                        Some((_, d)) if d.is_ascii_digit() => digits.push(d),
                        _ => return Err(bad),
                    }
                }
                if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) {
                    return Err(bad);
                }
                let id: u32 = digits.parse().map_err(|_| ContainerError::Stream("bad reference id"))?;
                refs.push(match kind {
                    'F' => Ref::Figure(id),
                    'm' => Ref::FormulaPic { id, block: false },
                    _ => Ref::FormulaPic { id, block: true },
                });
            }
            'x' | 'X' => {
                let mut latex = String::new();
                loop {
                    match it.next() {
                        Some((_, '\u{3}')) => break,
                        Some((_, c)) => latex.push(c),
                        None => return Err(bad),
                    }
                }
                refs.push(Ref::FormulaText { latex, block: kind == 'X' });
            }
            _ => return Err(bad),
        }
    }
    Ok((text, refs))
}

/// The original Section text: the body without its Ref_Tokens.
pub fn strip_refs(body: &str) -> Result<String, ContainerError> {
    parse_refs(body).map(|(t, _)| t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn blobs() -> impl Strategy<Value = Vec<Vec<u8>>> {
        prop::collection::vec(prop::collection::vec(any::<u8>(), 0..40), 0..5)
    }

    fn parts() -> impl Strategy<Value = Parts> {
        (any::<bool>(), prop::collection::vec(any::<u8>(), 0..50), prop::collection::vec(any::<u8>(), 0..200),
         prop::collection::vec(any::<u8>(), 0..80), blobs(), blobs())
            .prop_map(|(codec, wasm, text, bits, figures, pngs)| {
                if codec {
                    Parts { mode: Mode::Codec, wasm, text, bits, drawings: vec![], headers: vec![], figures, pngs: vec![] }
                } else {
                    Parts { mode: Mode::Browser, wasm, text, bits: vec![], drawings: vec![], headers: vec![], figures, pngs }
                }
            })
    }

    proptest! {
        // Feature: self-opening-disk, Property 4: Container round trip and rejection
        #[test]
        fn container_round_trip(p in parts()) {
            prop_assert_eq!(parse(&build(&p)).unwrap(), p);
        }

        // Feature: self-opening-disk, Property 4: Container round trip and rejection
        #[test]
        fn container_prefixes_and_garbage_never_panic(p in parts(), junk in prop::collection::vec(any::<u8>(), 0..100)) {
            let b = build(&p);
            for n in 0..b.len() {
                prop_assert!(parse(&b[..n]).is_err());
            }
            let _ = parse(&junk);
        }

        // Feature: self-opening-disk, Property 5: Text_Stream keeps the words
        #[test]
        fn container_text_stream_keeps_the_words(
            secs in prop::collection::vec(("[a-zA-Z0-9 ·é]{0,12}", prop::collection::vec(prop_oneof![
                "[a-zA-Z0-9 .,\n]{0,10}".prop_map(|s| (s, None)),
                (0u32..50, 0u8..5).prop_map(|(id, k)| (MARKER.to_string(), Some(match k {
                    0 => Ref::Figure(id),
                    1 => Ref::FormulaPic { id, block: false },
                    2 => Ref::FormulaPic { id, block: true },
                    3 => Ref::FormulaText { latex: format!(r"\frac{{{id}}}{{2}}"), block: false },
                    _ => Ref::FormulaText { latex: "x^2".into(), block: true },
                }))),
            ], 0..6)), 0..5)
        ) {
            let built: Vec<(String, String, Vec<Ref>)> = secs.iter().map(|(t, parts)| {
                let text: String = parts.iter().map(|(s, _)| s.as_str()).collect();
                (t.clone(), text, parts.iter().filter_map(|(_, r)| r.clone()).collect())
            }).collect();
            let ss: Vec<StreamSection> = built.iter().map(|(t, x, r)| StreamSection { title: t, text: x, refs: r.clone() }).collect();
            let stream = build_text_stream(&ss).unwrap();
            let back = split_text_stream(&stream).unwrap();
            prop_assert_eq!(back.len(), built.len());
            for ((t, body), (bt, bx, br)) in back.iter().zip(&built) {
                prop_assert_eq!(t, bt);
                let (text, refs) = parse_refs(body).unwrap();
                prop_assert_eq!(&text, bx);
                prop_assert_eq!(&refs, br);
                prop_assert_eq!(strip_refs(body).unwrap(), bx.clone());
            }
        }
    }

    #[test]
    fn container_known_layout() {
        let p = Parts { mode: Mode::Codec, drawings: vec![], headers: vec![], wasm: vec![], text: vec![9, 8], bits: vec![7], figures: vec![vec![1, 2, 3]], pngs: vec![] };
        assert_eq!(build(&p), vec![0xF2, 1, 0, 2, 1, 1, 0, 3, 9, 8, 7, 1, 2, 3]);
    }

    #[test]
    fn container_rejections() {
        assert_eq!(parse(&[0xF1, 0]), Err(ContainerError::BadMagic));
        assert_eq!(parse(&[0xF2, 3, 0, 0, 0, 0, 0]), Err(ContainerError::BadMode(3)));
        assert_eq!(parse(&[0xF2, 0, 5, 0, 0, 0, 0]), Err(ContainerError::Truncated));
        assert_eq!(parse(&[0xF2, 0, 0, 0, 0, 0, 0, 1]), Err(ContainerError::Trailing));
        assert_eq!(parse(&[0xF2, 0, 0, 0, 1, 0, 0]), Err(ContainerError::WrongMode));
        let mut long = vec![0xF2, 0];
        long.extend([0xFF; 11]);
        assert_eq!(parse(&long), Err(ContainerError::Varint));
        // a count far beyond the bytes left is rejected before any allocation
        assert!(parse(&[0xF2, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0x7F, 0]).is_err());
    }

    #[test]
    fn container_text_stream_example() {
        let ss = [
            StreamSection { title: "One", text: "a \u{FFFC} b \u{FFFC}\n\n\u{FFFC}", refs: vec![Ref::Figure(0), Ref::FormulaPic { id: 0, block: false }, Ref::FormulaText { latex: r"\pi".into(), block: true }] },
            StreamSection { title: "Two", text: "plain", refs: vec![] },
        ];
        let b = build_text_stream(&ss).unwrap();
        assert_eq!(b, "One\u{1}a \u{FFFC}F0; b \u{FFFC}m0;\n\n\u{FFFC}X\\pi\u{3}\u{0}Two\u{1}plain".as_bytes());
    }

    #[test]
    fn container_reserved_bytes_and_marker_count_are_errors() {
        for bad in ["a\u{0}b", "a\u{1}b", "a\u{3}b"] {
            let s = [StreamSection { title: "T", text: bad, refs: vec![] }];
            assert_eq!(build_text_stream(&s), Err(StreamError::ReservedByte { section: "T".into() }));
            let s = [StreamSection { title: bad, text: "x", refs: vec![] }];
            assert!(build_text_stream(&s).is_err());
        }
        let s = [StreamSection { title: "T", text: "\u{FFFC}", refs: vec![] }];
        assert_eq!(build_text_stream(&s), Err(StreamError::MarkerCount { section: "T".into() }));
        let s = [StreamSection { title: "T", text: "x", refs: vec![Ref::Figure(0)] }];
        assert_eq!(build_text_stream(&s), Err(StreamError::MarkerCount { section: "T".into() }));
    }

    #[test]
    fn container_empty_stream_is_no_sections() {
        assert_eq!(split_text_stream(&[]).unwrap(), vec![]);
        assert!(split_text_stream(b"no title end").is_err());
    }

    /// Property 13 (task 5), real data: the Codec against max gzip on the Text_Stream.
    /// Fine_Sections of the Disk, Refs as the Packer will make them (text where the
    /// cache and the Latex_Check accept, else picture), cut at a Section boundary
    /// near 400,000 bytes (about the text of a 10% Pack). `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    // Feature: self-opening-disk, Property 13: Codec against gzip on real text
    fn codec_vs_gzip_on_real_text() {
        use crate::ingest::{benchmark_books, ingest_with, DiskKind, Granularity, PictureKind};
        use std::collections::HashMap;
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        let cache = crate::formula_cache::parse(include_str!("../../../formulas/gr10-maths.tsv")).unwrap();
        let latex: HashMap<&str, &str> = cache.entries.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let mut failed = Vec::new();
        for (disk, name) in [(DiskKind::Science, "science"), (DiskKind::Maths, "maths")] {
            let secs = ingest_with(dir, &benchmark_books(disk), Granularity::Fine).unwrap();
            let (mut fig_ids, mut pic_ids): (HashMap<String, u32>, HashMap<String, u32>) = Default::default();
            let mut owned: Vec<(String, String, Vec<Ref>)> = Vec::new();
            let mut size = 0usize;
            for s in &secs {
                let refs: Vec<Ref> = s.pictures.iter().map(|p| match p.kind {
                    PictureKind::Figure => {
                        let n = fig_ids.len() as u32;
                        Ref::Figure(*fig_ids.entry(p.key.clone()).or_insert(n))
                    }
                    PictureKind::Formula => {
                        let stem = p.path.file_stem().and_then(|x| x.to_str()).unwrap_or("");
                        match latex.get(stem) {
                            Some(t) if !t.is_empty() && crate::latex::check(t.as_bytes()).is_ok() => {
                                Ref::FormulaText { latex: t.to_string(), block: p.block }
                            }
                            _ => {
                                let n = pic_ids.len() as u32;
                                Ref::FormulaPic { id: *pic_ids.entry(p.key.clone()).or_insert(n), block: p.block }
                            }
                        }
                    }
                }).collect();
                size += s.title.len() + s.text.len() + 1;
                owned.push((s.title.clone(), s.text.clone(), refs));
                if size >= 400_000 {
                    break;
                }
            }
            let ss: Vec<StreamSection> = owned.iter().map(|(t, x, r)| StreamSection { title: t, text: x, refs: r.clone() }).collect();
            let stream = build_text_stream(&ss).unwrap();
            let _ = std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/tmp/stream-{name}.bin")), &stream);
            let codec = flopdy_codec::encode(&stream).len();
            let mut gz = Vec::new();
            zopfli::compress(zopfli::Options::default(), zopfli::Format::Gzip, &stream[..], &mut gz).unwrap();
            let ratio = codec as f64 / gz.len() as f64;
            eprintln!("{name}: {} Sections, stream {} bytes, codec {codec}, zopfli gzip {}, ratio {ratio:.3}", owned.len(), stream.len(), gz.len());
            if ratio > 0.75 {
                failed.push(format!("{name}: codec/gzip = {ratio:.3}"));
            }
        }
        assert!(failed.is_empty(), "{failed:?}");
    }

    #[test]
    fn container_mode_2_round_trip_and_rejection() {
        let p = Parts {
            mode: Mode::Pictures,
            wasm: vec![1, 2],
            text: vec![9, 8],
            bits: vec![7],
            drawings: vec![5, 5, 5],
            headers: vec![4, 4],
            figures: vec![vec![], vec![1, 2, 3], vec![]],
            pngs: vec![],
        };
        let b = build(&p);
        assert_eq!(parse(&b).unwrap(), p);
        for n in 0..b.len() {
            assert!(parse(&b[..n]).is_err(), "prefix {n}");
        }
        // modes 0 and 1 keep their layout: no Iteration 3 lengths
        let old = Parts { mode: Mode::Codec, drawings: vec![], headers: vec![], figures: vec![vec![3]], ..p.clone() };
        assert_eq!(&build(&old)[..6], &[MAGIC, 1, 2, 2, 1, 1]);
        // a mode 2 container with PNGs is refused
        let bad = Parts { pngs: vec![vec![1]], ..p };
        assert_eq!(parse(&build(&bad)), Err(ContainerError::WrongMode));
        assert_eq!(parse(&[MAGIC, 3]), Err(ContainerError::BadMode(3)));
    }
}
