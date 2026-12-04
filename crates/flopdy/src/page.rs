//! `OPEN.HTM` assembly: Escape_Key, escaping of the Payload for a JavaScript
//! template literal inside a windows-1252 page (self-opening-disk requirement 5).
//!
//! Escapes (all ASCII text), applied to the XORed bytes, looking at one neighbour:
//!
//! | byte | written as | why |
//! |---|---|---|
//! | `\` | `\\` | template escape |
//! | `` ` `` | `` \` `` | ends the literal |
//! | CR | `\r` | the HTML parser turns CR into LF |
//! | NUL | `\0`, or `\x00` before an ASCII digit | the tokenizer turns NUL into U+FFFD |
//! | `$` before `{` | `\$` | `${` starts a substitution |
//! | `/` or `!` after `<` | `\/` or `\!` | keeps `</script` and `<!--` away from the HTML tokenizer; `\/` is `/` in a template |

#![allow(dead_code)]

use thiserror::Error;

/// The 27 bytes of windows-1252 (0x80 to 0x9F) that have a letter other than U+0080..U+009F.
pub const CP1252: [(u8, u32); 27] = [
    (0x80, 0x20AC), (0x82, 0x201A), (0x83, 0x0192), (0x84, 0x201E), (0x85, 0x2026), (0x86, 0x2020),
    (0x87, 0x2021), (0x88, 0x02C6), (0x89, 0x2030), (0x8A, 0x0160), (0x8B, 0x2039), (0x8C, 0x0152),
    (0x8E, 0x017D), (0x91, 0x2018), (0x92, 0x2019), (0x93, 0x201C), (0x94, 0x201D), (0x95, 0x2022),
    (0x96, 0x2013), (0x97, 0x2014), (0x98, 0x02DC), (0x99, 0x2122), (0x9A, 0x0161), (0x9B, 0x203A),
    (0x9C, 0x0153), (0x9E, 0x017E), (0x9F, 0x0178),
];

/// Code point that the browser makes of byte `b` in a windows-1252 page.
pub fn byte_to_char(b: u8) -> u32 {
    CP1252.iter().find(|&&(x, _)| x == b).map_or(b as u32, |&(_, c)| c)
}

/// Inverse of [`byte_to_char`]; `None` for a code point windows-1252 cannot make.
pub fn char_to_byte(c: u32) -> Option<u8> {
    if let Some(&(b, _)) = CP1252.iter().find(|&&(_, x)| x == c) {
        return Some(b);
    }
    u8::try_from(c).ok().filter(|b| !CP1252.iter().any(|&(x, _)| x == *b))
}

const COSTLY: [u8; 4] = [0x00, 0x0D, 0x5C, 0x60];

/// The key k that minimises the count of bytes `b` with `b ^ k` in `{0, CR, \, `}`; ties to the smallest k.
pub fn escape_key(payload: &[u8]) -> u8 {
    let mut h = [0usize; 256];
    for &b in payload {
        h[b as usize] += 1;
    }
    let mut best = (usize::MAX, 0u8);
    for k in 0..=255u8 {
        let cost: usize = COSTLY.iter().map(|&c| h[(c ^ k) as usize]).sum();
        if cost < best.0 {
            best = (cost, k);
        }
    }
    best.1
}

/// Escapes the coded (already XORed) bytes for the template literal.
pub fn escape(coded: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(coded.len() + coded.len() / 32 + 4);
    for (i, &c) in coded.iter().enumerate() {
        let next = coded.get(i + 1).copied();
        let prev_lt = i > 0 && coded[i - 1] == b'<';
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'`' => o.extend_from_slice(b"\\`"),
            0x0D => o.extend_from_slice(b"\\r"),
            0x00 if next.is_some_and(|n| n.is_ascii_digit()) => o.extend_from_slice(b"\\x00"),
            0x00 => o.extend_from_slice(b"\\0"),
            b'$' if next == Some(b'{') => o.extend_from_slice(b"\\$"),
            b'/' | b'!' if prev_lt => {
                o.push(b'\\');
                o.push(c);
            }
            _ => o.push(c),
        }
    }
    o
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EscapeError {
    #[error("byte {0}: raw CR, NUL or backquote in a template literal")]
    Raw(usize),
    #[error("byte {0}: ${{ starts a substitution")]
    Substitution(usize),
    #[error("byte {0}: escape not produced by the Packer")]
    BadEscape(usize),
    #[error("byte {0}: `<` followed by `/` or `!` is visible to the HTML tokenizer")]
    Tokenizer(usize),
}

/// Reference reader of the template-literal rules (the oracle for the tests):
/// returns the code points the script sees. Rejects anything the HTML tokenizer
/// or the JavaScript parser would treat specially.
pub fn unescape(esc: &[u8]) -> Result<Vec<u32>, EscapeError> {
    let mut out = Vec::with_capacity(esc.len());
    let mut i = 0;
    while i < esc.len() {
        let b = esc[i];
        if b == b'<' && matches!(esc.get(i + 1), Some(b'/') | Some(b'!')) {
            return Err(EscapeError::Tokenizer(i));
        }
        match b {
            0x00 | 0x0D | b'`' => return Err(EscapeError::Raw(i)),
            b'$' if esc.get(i + 1) == Some(&b'{') => return Err(EscapeError::Substitution(i)),
            b'\\' => {
                let e = *esc.get(i + 1).ok_or(EscapeError::BadEscape(i))?;
                match e {
                    b'\\' | b'`' | b'$' | b'/' | b'!' => out.push(e as u32),
                    b'r' => out.push(0x0D),
                    b'0' if !esc.get(i + 2).is_some_and(|d| d.is_ascii_digit()) => out.push(0),
                    b'x' if esc.get(i + 2..i + 4) == Some(b"00") => {
                        out.push(0);
                        i += 2;
                    }
                    _ => return Err(EscapeError::BadEscape(i)),
                }
                i += 2;
                continue;
            }
            _ => out.push(byte_to_char(b)),
        }
        i += 1;
    }
    Ok(out)
}

/// The Reader's mapping from characters back to bytes (requirement 5.6); the
/// error is the position of the first character windows-1252 cannot make.
pub fn chars_to_bytes(cps: &[u32]) -> Result<Vec<u8>, usize> {
    cps.iter().enumerate().map(|(i, &c)| char_to_byte(c).ok_or(i)).collect()
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PageError {
    #[error("the page outside the payload is not ASCII")]
    NonAscii,
    #[error("template: {0}")]
    Template(&'static str),
}

const CARRIED: (&str, &str) = ("/*@CARRIED*/", "/*@END*/");

fn once(t: &str, needle: &str) -> bool {
    t.matches(needle).count() == 1
}

/// Removes the marker comments, and with `keep == false` the whole block between a start marker and `/*@END*/`.
fn strip_block(t: &str, start: &str, keep: bool) -> Result<String, PageError> {
    let Some(a) = t.find(start) else { return Ok(t.to_string()) };
    let b = t[a..].find(CARRIED.1).map(|x| x + a).ok_or(PageError::Template("unpaired marker"))?;
    let inner = if keep { &t[a + start.len()..b] } else { "" };
    Ok(format!("{}{}{}", &t[..a], inner, &t[b + CARRIED.1.len()..]))
}

/// Builds `OPEN.HTM` bytes. The Payload is XORed with the Escape_Key chosen by
/// [`escape_key`]. With `carried == false` the Carried_Block is removed.
pub fn build_page(template: &str, payload: &[u8], carried: bool) -> Result<Vec<u8>, PageError> {
    build_page_with_key(template, payload, carried, escape_key(payload))
}

pub fn build_page_with_key(template: &str, payload: &[u8], carried: bool, key: u8) -> Result<Vec<u8>, PageError> {
    assemble(template, payload, carried, key).map(|(page, _)| page)
}

/// Like [`build_page`], also returns the Escape_Key and the escape overhead in bytes.
pub fn build_page_stats(template: &str, payload: &[u8], carried: bool) -> Result<(Vec<u8>, u8, usize), PageError> {
    let key = escape_key(payload);
    assemble(template, payload, carried, key).map(|(page, overhead)| (page, key, overhead))
}

fn assemble(template: &str, payload: &[u8], carried: bool, key: u8) -> Result<(Vec<u8>, usize), PageError> {
    if !template.is_ascii() {
        return Err(PageError::NonAscii);
    }
    if !once(template, "@KEY@") || !once(template, "@PAYLOAD@") {
        return Err(PageError::Template("@KEY@ and @PAYLOAD@ must occur exactly once"));
    }
    if template.find("<meta charset=windows-1252>").is_none_or(|p| p > 1000) {
        return Err(PageError::Template("<meta charset=windows-1252> must come within the first 1,024 bytes"));
    }
    if template.matches(CARRIED.0).count() > 1 || template.matches("/*@MATH*/").count() > 1 {
        return Err(PageError::Template("a marker occurs twice"));
    }
    let t = strip_block(template, CARRIED.0, carried)?;
    let t = strip_block(&t, "/*@MATH*/", true)?;
    let t = t.replace("@KEY@", &key.to_string());
    let (head, tail) = t.split_once("@PAYLOAD@").expect("checked above");
    let coded: Vec<u8> = payload.iter().map(|b| b ^ key).collect();
    let escaped = escape(&coded);
    let overhead = escaped.len() - coded.len();
    let mut out = head.as_bytes().to_vec();
    out.extend(escaped);
    out.extend_from_slice(tail.as_bytes());
    Ok((out, overhead))
}

#[cfg(test)]
/// The reference reader of a page (tests only): the payload string of the template, unescaped, mapped back, XORed.
pub(crate) fn read_payload(page: &[u8]) -> Vec<u8> {
    let find = |from: usize, pat: &[u8]| from + page[from..].windows(pat.len()).position(|w| w == pat).unwrap();
    let k0 = find(0, b"const K=") + 8;
    let k1 = k0 + page[k0..].iter().position(|b| !b.is_ascii_digit()).unwrap();
    let key: u8 = std::str::from_utf8(&page[k0..k1]).unwrap().parse().unwrap();
    let start = find(k1, b"P=`") + 3;
    let mut i = start;
    loop {
        match page[i] {
            b'\\' => i += 2,
            b'`' => break,
            _ => i += 1,
        }
    }
    let cps = unescape(&page[start..i]).unwrap();
    chars_to_bytes(&cps).unwrap().iter().map(|b| b ^ key).collect()
}

#[cfg(test)]
/// Runs a Node script. A missing `node` fails the test unless `FLOPDY_SKIP_NODE=1`.
pub(crate) fn run_node(args: &[&str]) {
    match std::process::Command::new("node").args(args).output() {
        Ok(o) => assert!(
            o.status.success(),
            "node {args:?} failed:\n{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if std::env::var("FLOPDY_SKIP_NODE").as_deref() == Ok("1") {
                eprintln!("note: node is not installed; this check was skipped (FLOPDY_SKIP_NODE=1)");
            } else {
                panic!("node is not installed: install it, or set FLOPDY_SKIP_NODE=1 to skip the JavaScript checks");
            }
        }
        Err(e) => panic!("cannot run node: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::run_node;
    use super::*;
    use proptest::prelude::*;

    fn count_cost(coded: &[u8]) -> usize {
        let mut extra = 0;
        for (i, &c) in coded.iter().enumerate() {
            let n = coded.get(i + 1).copied();
            extra += match c {
                0x5C | 0x60 | 0x0D => 1,
                0x00 => 1 + 2 * usize::from(n.is_some_and(|n| n.is_ascii_digit())),
                b'$' => usize::from(n == Some(b'{')),
                b'/' | b'!' => usize::from(i > 0 && coded[i - 1] == b'<'),
                _ => 0,
            };
        }
        extra
    }

    proptest! {
        // Feature: self-opening-disk, Property 1: Escape round trip
        #[test]
        fn page_escape_round_trip(b in prop::collection::vec(any::<u8>(), 0..400), k in any::<u8>()) {
            let coded: Vec<u8> = b.iter().map(|x| x ^ k).collect();
            let cps = unescape(&escape(&coded)).unwrap();
            let back: Vec<u8> = chars_to_bytes(&cps).unwrap().iter().map(|x| x ^ k).collect();
            prop_assert_eq!(back, b);
        }

        // Feature: self-opening-disk, Property 1: Escape round trip (hard sequences)
        #[test]
        fn page_escape_round_trip_hard_bytes(b in prop::collection::vec(prop::sample::select(b"<!/$\\{`\r\x000a\n\x81\x9d\xff".to_vec()), 0..200)) {
            let cps = unescape(&escape(&b)).unwrap();
            prop_assert_eq!(chars_to_bytes(&cps).unwrap(), b);
        }

        // Feature: self-opening-disk, Property 2: Escaped payload is safe for the HTML and JavaScript parsers
        #[test]
        fn page_escaped_payload_is_parser_safe(b in prop::collection::vec(prop::sample::select(b"<!/$\\{`\r\x000a\n\x80\xff".to_vec()), 0..200)) {
            let e = escape(&b);
            for w in e.windows(2) {
                let bad: [&[u8]; 2] = [b"</", b"<!"];
                prop_assert!(!bad.contains(&w));
            }
            prop_assert!(!e.contains(&0) && !e.contains(&0x0D));
            let mut i = 0;
            while i < e.len() {
                match e[i] {
                    b'\\' => i += 2,
                    b'`' => prop_assert!(false, "unescaped backquote at {}", i),
                    b'$' => {
                        prop_assert!(e.get(i + 1) != Some(&b'{'), "unescaped substitution at {}", i);
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
        }

        // Feature: self-opening-disk, Property 3: Escape_Key minimises the four-value cost
        #[test]
        fn page_escape_key_is_minimal(b in prop::collection::vec(any::<u8>(), 0..300)) {
            let cost = |k: u8| b.iter().filter(|&&x| COSTLY.contains(&(x ^ k))).count();
            let k = escape_key(&b);
            for o in 0..=255u8 {
                prop_assert!(cost(k) < cost(o) || (cost(k) == cost(o) && k <= o));
            }
            let coded: Vec<u8> = b.iter().map(|x| x ^ k).collect();
            prop_assert_eq!(escape(&coded).len(), coded.len() + count_cost(&coded));
        }
    }

    #[test]
    fn page_escape_table_examples() {
        assert_eq!(escape(b"\\"), b"\\\\");
        assert_eq!(escape(b"`"), b"\\`");
        assert_eq!(escape(b"\r"), b"\\r");
        assert_eq!(escape(b"\0"), b"\\0");
        assert_eq!(escape(b"\0a"), b"\\0a");
        assert_eq!(escape(b"\x007"), b"\\x007");
        assert_eq!(escape(b"${"), b"\\${");
        assert_eq!(escape(b"$a"), b"$a");
        assert_eq!(escape(b"</script"), b"<\\/script");
        assert_eq!(escape(b"<!--"), b"<\\!--");
        assert_eq!(escape(b"a<b/"), b"a<b/");
        assert_eq!(escape(b"\n\x80\xff\x81"), b"\n\x80\xff\x81");
    }

    #[test]
    fn page_all_256_bytes_round_trip() {
        let all: Vec<u8> = (0..=255).collect();
        for k in [0u8, 1, 0x5C, 0xFF] {
            let coded: Vec<u8> = all.iter().map(|b| b ^ k).collect();
            let cps = unescape(&escape(&coded)).unwrap();
            let back: Vec<u8> = chars_to_bytes(&cps).unwrap().iter().map(|b| b ^ k).collect();
            assert_eq!(back, all);
        }
    }

    #[test]
    fn page_key_for_zeros_is_not_zero() {
        assert_ne!(escape_key(&[0u8; 100]), 0);
        assert_eq!(escape_key(&[]), 0);
    }

    #[test]
    fn page_cp1252_is_a_bijection_with_the_standard_letters() {
        assert_eq!(byte_to_char(0x80), 0x20AC);
        assert_eq!(byte_to_char(0x81), 0x81);
        assert_eq!(byte_to_char(0x41), 0x41);
        assert_eq!(char_to_byte(0x20AC), Some(0x80));
        assert_eq!(char_to_byte(0x81), Some(0x81));
        assert_eq!(char_to_byte(0x80), None);
        assert_eq!(char_to_byte(0x100), None);
        for b in 0..=255u8 {
            assert_eq!(char_to_byte(byte_to_char(b)), Some(b));
        }
    }

    const T: &str = "<!doctype html><meta charset=windows-1252><script>/*@CARRIED*/const W=WebAssembly;/*@END*/const K=@KEY@,P=`@PAYLOAD@`;</script>";

    #[test]
    fn page_template_checks() {
        let p = build_page(T, b"hello", true).unwrap();
        assert!(String::from_utf8_lossy(&p).contains("WebAssembly"));
        let p = build_page(T, b"hello", false).unwrap();
        let s = String::from_utf8(p).unwrap();
        assert!(!s.contains("WebAssembly") && !s.contains("/*@"));
        assert_eq!(build_page("é @KEY@ @PAYLOAD@", b"", true), Err(PageError::NonAscii));
        assert!(build_page(&T.replace("@KEY@", ""), b"", true).is_err());
        assert!(build_page(&format!("{T}@PAYLOAD@"), b"", true).is_err());
        assert!(build_page("<meta charset=utf-8>@KEY@@PAYLOAD@", b"", true).is_err());
        assert!(build_page(&T.replace("/*@END*/", ""), b"", false).is_err());
    }

    /// The pure part of the browser smoke test: parse the page with html5ever and
    /// compare the script text with the source we expect.
    #[test]
    fn page_html5ever_sees_the_script_we_wrote() {
        let mut payload: Vec<u8> = (0..=255).collect();
        payload.extend_from_slice(b"</script><!-- <script> --> ${x} `\\ \r\n \x000 end");
        let key = 0x35;
        let page = build_page_with_key(T, &payload, false, key).unwrap();
        let html: String = page.iter().map(|&b| char::from_u32(byte_to_char(b)).unwrap()).collect();
        let doc = scraper::Html::parse_document(&html);
        let sel = scraper::Selector::parse("script").unwrap();
        let scripts: Vec<String> = doc.select(&sel).map(|s| s.text().collect::<String>()).collect();
        assert_eq!(scripts.len(), 1, "the payload must not end or split the script");
        let mut expect = String::from("const K=53,P=`");
        let coded: Vec<u8> = payload.iter().map(|b| b ^ key).collect();
        expect.extend(escape(&coded).iter().map(|&b| char::from_u32(byte_to_char(b)).unwrap()));
        expect.push_str("`;");
        // html5ever turns NUL into U+FFFD only if one is present; the escaped payload has none
        assert_eq!(scripts[0], expect);
    }

    /// Writes the page of the browser smoke test (`scripts/browser-smoke.sh`).
    #[test]
    fn page_writes_smoke_page() {
        let tail: Vec<u8> = b"</script><!-- <script> --> ${x} `\\ \r\n \x000 end".to_vec();
        let mut payload: Vec<u8> = (0..=255).collect();
        payload.extend_from_slice(&tail);
        let tail_js: Vec<String> = tail.iter().map(|b| b.to_string()).collect();
        let t = concat!(
            "<!doctype html><meta charset=windows-1252><body><script>const K=@KEY@,P=`@PAYLOAD@`,E=[@TAIL@];\n",
            "const T=new TextDecoder(\"windows-1252\"),R={};for(let b=128;b<160;b++)R[T.decode(new Uint8Array([b]))]=b;\n",
            "const bad=[];if(P.length!==256+E.length)bad.push('length '+P.length);\n",
            "for(let i=0;i<P.length;i++){const c=P.charCodeAt(i),b=c<256?c:R[P[i]];const w=i<256?i:E[i-256];if(b===undefined||(b^K)!==w)bad.push(i)}\n",
            "document.body.textContent=bad.length?'FAIL '+bad.join(','):'OK';\n",
            "new Image().src='http://127.0.0.1:'+location.search.slice(1)+'/'+(bad.length?'fail':'ok');</script>"
        )
        .replace("@TAIL@", &tail_js.join(","));
        let page = build_page_with_key(&t, &payload, false, 0x35).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("smoke.html"), page).unwrap();
    }

    // ---------- the real template and its Node checks ----------

    const OPEN: &str = include_str!("../../../reader/open.html");

    #[test]
    fn page_real_template_builds() {
        let with = String::from_utf8(build_page(OPEN, b"abc", true).unwrap()).unwrap();
        let without = String::from_utf8(build_page(OPEN, b"abc", false).unwrap()).unwrap();
        assert!(with.contains("WebAssembly"));
        assert!(!without.contains("WebAssembly"), "the Carried_Block must be gone for 2a");
        for p in [&with, &without] {
            assert!(!p.contains("/*@") && !p.contains("@KEY@") && !p.contains("@PAYLOAD@"));
        }
        assert!(without.len() + 400 < with.len());
    }

    fn tmp() -> std::path::PathBuf {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const OPEN_CHECK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/open_check.js");

    #[test]
    fn open_check_template_in_node() {
        let table: Vec<String> = (0..=255u8).map(|b| byte_to_char(b).to_string()).collect();
        let json = tmp().join("cp1252.json");
        std::fs::write(&json, format!("[{}]", table.join(","))).unwrap();
        // open.html draws the Iteration 2 subset: only the cache lines `latex::check` accepts
        let cache = crate::formula_cache::parse(include_str!("../../../formulas/gr10-maths.tsv")).unwrap();
        let lines: Vec<&str> = cache.entries.iter().map(|(_, t)| t.as_str()).filter(|t| crate::latex::check(t.as_bytes()).is_ok()).collect();
        let list = tmp().join("narrow-cache.txt");
        std::fs::write(&list, lines.join("\n")).unwrap();
        run_node(&[OPEN_CHECK, "template", json.to_str().unwrap(), list.to_str().unwrap()]);
    }

    #[test]
    fn open_check_built_gzip_page_in_node() {
        use crate::container::{build, build_text_stream, Mode, Parts, Ref, StreamSection};
        let m = '\u{FFFC}';
        let text1 = format!("Words {m} and {m} and {m}\n\nsecond paragraph </script> `x` ${{y}}");
        let text2 = "Plain second section, caf\u{e9} \u{2014} done.";
        let stream = build_text_stream(&[
            StreamSection { title: "Book \u{b7} one", text: &text1, refs: vec![Ref::Figure(0), Ref::FormulaPic { id: 0, block: false }, Ref::FormulaText { latex: r"\frac{1}{2}".into(), block: true }] },
            StreamSection { title: "Two", text: text2, refs: vec![] },
        ])
        .unwrap();
        let mut gz = Vec::new();
        zopfli::compress(zopfli::Options::default(), zopfli::Format::Gzip, &stream[..], &mut gz).unwrap();
        let parts = Parts { drawings: vec![], headers: vec![], mode: Mode::Browser, wasm: vec![], text: gz, bits: vec![], figures: vec![vec![1, 2, 3]], pngs: vec![vec![4, 5]] };
        let container = build(&parts);
        let page = build_page(OPEN, &container, false).unwrap();
        let dir = tmp();
        std::fs::write(dir.join("open-2a.html"), page).unwrap();
        std::fs::write(dir.join("open-2a.container"), &container).unwrap();
        std::fs::write(dir.join("open-2a.text"), &stream).unwrap();
        let f = |n: &str| dir.join(n).to_str().unwrap().to_string();
        run_node(&[OPEN_CHECK, "page", &f("open-2a.html"), &f("open-2a.container"), &f("open-2a.text")]);
    }

    fn bitmaps_for_tests() -> Vec<flopdy_codec::bitmap::Bitmap> {
        use flopdy_codec::bitmap::Bitmap;
        let mk = |w: usize, h: usize, k: usize| Bitmap { w, h, px: (0..w * h).map(|i| (i % k == 0 || i % 7 == 1) as u8).collect() };
        vec![mk(20, 12, 5), mk(31, 9, 3), mk(7, 12, 4)]
    }

    #[test]
    fn reader_wasm_in_node() {
        let dir = tmp();
        let text: Vec<u8> = "The wasm decoder must give back every word. ".repeat(40).into_bytes();
        let bits = flopdy_codec::bitmap::encode(&bitmaps_for_tests());
        let table = flopdy_codec::bitmap::decode_to_bmp_table(&bits).unwrap();
        let f = |n: &str, d: &[u8]| {
            std::fs::write(dir.join(n), d).unwrap();
            dir.join(n).to_str().unwrap().to_string()
        };
        let wasm = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reader/reader.wasm");
        run_node(&[
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/wasm_check.js"),
            wasm,
            &f("wasm.fcm", &flopdy_codec::encode(&text)),
            &f("wasm.text", &text),
            &f("wasm.bits", &bits),
            &f("wasm.bmps", &table),
        ]);
    }

    /// A `2b`-style page: the real page code runs the real Decoder_Wasm in Node.
    #[test]
    fn open_check_built_codec_page_in_node() {
        use crate::container::{build, build_text_stream, Mode, Parts, Ref, StreamSection};
        let m = '\u{FFFC}';
        let text = format!("Codec words {m} and {m}.");
        let stream = build_text_stream(&[StreamSection {
            title: "Book \u{b7} codec",
            text: &text,
            refs: vec![Ref::FormulaPic { id: 0, block: false }, Ref::FormulaPic { id: 2, block: true }],
        }])
        .unwrap();
        let bits = flopdy_codec::bitmap::encode(&bitmaps_for_tests());
        let wasm = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../reader/reader.wasm")).unwrap();
        let mut deflated = Vec::new();
        zopfli::compress(zopfli::Options::default(), zopfli::Format::Deflate, &wasm[..], &mut deflated).unwrap();
        let parts = Parts { drawings: vec![], headers: vec![], mode: Mode::Codec, wasm: deflated, text: flopdy_codec::encode(&stream), bits: bits.clone(), figures: vec![], pngs: vec![] };
        let container = build(&parts);
        let page = build_page(OPEN, &container, true).unwrap();
        let dir = tmp();
        let f = |n: &str, d: &[u8]| {
            std::fs::write(dir.join(n), d).unwrap();
            dir.join(n).to_str().unwrap().to_string()
        };
        let table = flopdy_codec::bitmap::decode_to_bmp_table(&bits).unwrap();
        run_node(&[OPEN_CHECK, "page", &f("open-2b.html", &page), &f("open-2b.container", &container), &f("open-2b.text", &stream), &f("open-2b.bmps", &table)]);
    }
}
