//! Bench command: builds the four Disk_Images and prints the Bench_Table.

#![allow(dead_code)]

use std::io::Write;
use std::path::Path;

use crate::fat;
use crate::img::{Cache, FileEncoder};
use crate::ingest::{benchmark_books, ingest_with, DiskKind, Granularity};
use crate::pack::{self, Assets, Budget, Pack, BUDGET_R00, BUDGET_R10, PIPELINES};

pub const USAGE: &str = "usage: flopdy bench <extracted-dir> <out-dir> [pipeline]";
const TEMPLATE: &str = include_str!("../../../reader/builtin.html");
const OPEN_TEMPLATE: &str = include_str!("../../../reader/open.html");
const OPEN3_TEMPLATE: &str = include_str!("../../../reader/open3.html");
const READER_WASM: &[u8] = include_bytes!("../../../reader/reader-it2.wasm");
const READER3_WASM: &[u8] = include_bytes!("../../../reader/reader.wasm");
const FORMULA_CACHE: &str = include_str!("../../../formulas/gr10-maths.tsv");

pub const COLUMNS: [&str; 11] = [
    "Disk", "Reserve", "Sections", "Words", "Figures", "Formulas", "Reader KB", "Text KB", "Figures KB",
    "Formulas KB", "Used / budget KB",
];

/// Bench_Table_V2: the 11 columns of Iteration 1 plus "Formulas (as text)" after "Formulas".
/// Bench_Table_V3 (Iteration 3): "Drawings" after "Figures", "Header stream KB" after "Figures KB".
/// "Figures KB" holds all Figures: Drawings, AVIF Picture data and the Header stream.
pub const COLUMNS_V3: [&str; 14] = [
    "Disk", "Reserve", "Sections", "Words", "Figures", "Drawings", "Formulas", "Formulas (as text)", "Reader KB",
    "Text KB", "Figures KB", "Header stream KB", "Formulas KB", "Used / budget KB",
];

pub const COLUMNS_V2: [&str; 12] = [
    "Disk", "Reserve", "Sections", "Words", "Figures", "Formulas", "Formulas (as text)", "Reader KB", "Text KB",
    "Figures KB", "Formulas KB", "Used / budget KB",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchRow {
    pub disk: &'static str,
    pub reserve: &'static str,
    pub packed: usize,
    pub total: usize,
    pub words: usize,
    pub figures: usize,
    /// Distinct Formulas stored on the Disk (the Formulas column).
    pub formulas: usize,
    /// Formula uses shown, a repeated Formula counted each time (note line only).
    pub formula_uses: usize,
    pub reader_b: usize,
    pub text_b: usize,
    pub figures_b: usize,
    pub formulas_b: usize,
    pub used_clusters: usize,
    pub budget_clusters: usize,
    pub first_unfit: Option<String>,
    /// Iteration 2 (the new Pipelines): Formulas carried as text, distinct LaTeX strings, escape key and
    /// overhead, Codec and zopfli sizes of the Text_Stream.
    pub formulas_text: usize,
    pub distinct_latex: usize,
    pub escape_key: Option<u8>,
    pub escape_overhead: usize,
    pub payload_b: usize,
    pub codec_b: Option<usize>,
    pub zopfli_b: Option<usize>,
    /// Iteration 3 (`3b`, `3c`): distinct Drawings and the Codec size of the Header stream.
    pub drawings: usize,
    pub header_b: usize,
}

fn kb(bytes: usize) -> String {
    format!("{:.1}", bytes as f64 / 1024.0)
}

impl BenchRow {
    pub fn from_pack(disk: &'static str, reserve: &'static str, total: usize, budget: usize, p: &Pack) -> Self {
        BenchRow {
            disk,
            reserve,
            packed: p.sections.len(),
            total,
            words: p.sections.iter().map(|s| s.words).sum(),
            figures: p.sections.iter().map(|s| s.figures).sum(),
            formulas: p.sections.iter().map(|s| s.formulas_new).sum(),
            formula_uses: p.sections.iter().map(|s| s.formulas).sum(),
            reader_b: p.reader_bytes,
            text_b: p.text_bytes,
            figures_b: p.figures_bytes,
            formulas_b: p.formulas_bytes,
            used_clusters: p.used_clusters,
            budget_clusters: budget,
            first_unfit: p.first_unfit.clone(),
            formulas_text: p.formulas_text,
            distinct_latex: p.distinct_latex,
            escape_key: p.escape_key,
            escape_overhead: p.escape_overhead,
            payload_b: p.payload_bytes,
            codec_b: p.codec_bytes,
            zopfli_b: p.zopfli_bytes,
            drawings: p.drawings,
            header_b: p.header_bytes,
        }
    }

    /// The 12 cells of the Bench_Table_V2.
    pub fn cells_v2(&self) -> [String; 12] {
        let c = self.cells();
        let [a, b, d, e, f, g, h, i, j, k, l] = c;
        [a, b, d, e, f, g, self.formulas_text.to_string(), h, i, j, k, l]
    }

    /// The 14 cells of the Bench_Table_V3.
    pub fn cells_v3(&self) -> [String; 14] {
        let [a, b, c, d, e, f, g, h, i, j, k, l] = self.cells_v2();
        [a, b, c, d, e, self.drawings.to_string(), f, g, h, i, j, kb(self.header_b), k, l]
    }

    /// Note line of a V3 row.
    pub fn note_v3(&self) -> String {
        format!("{}; Drawings: {}, Header stream {} B", self.note_v2(), self.drawings, self.header_b)
    }

    /// Note line of a V2 row.
    pub fn note_v2(&self) -> String {
        let mut s = format!(
            "{}; Formulas as text: {} ({} distinct LaTeX strings)",
            self.note(),
            self.formulas_text,
            self.distinct_latex
        );
        if let Some(k) = self.escape_key {
            let pct = 100.0 * self.escape_overhead as f64 / self.payload_b.max(1) as f64;
            s.push_str(&format!("; Escape_Key {k}, escape overhead {} B ({pct:.2}%)", self.escape_overhead));
        }
        if let (Some(c), Some(z)) = (self.codec_b, self.zopfli_b) {
            s.push_str(&format!("; Codec {c} B, zopfli {z} B, ratio {:.3}", c as f64 / z.max(1) as f64));
        }
        s
    }

    pub fn cells(&self) -> [String; 11] {
        [
            self.disk.to_string(),
            self.reserve.to_string(),
            format!("{}/{}", self.packed, self.total),
            self.words.to_string(),
            self.figures.to_string(),
            self.formulas.to_string(),
            kb(self.reader_b),
            kb(self.text_b),
            kb(self.figures_b),
            kb(self.formulas_b),
            format!("{} / {}", kb(self.used_clusters * fat::CLUSTER), kb(self.budget_clusters * fat::CLUSTER)),
        ]
    }

    pub fn note(&self) -> String {
        let fit = match &self.first_unfit {
            Some(t) => format!("first Section not fitted: {t}"),
            None => "all Sections fitted".to_string(),
        };
        format!("{} / {}: {fit}; Formula uses shown: {}", self.disk, self.reserve, self.formula_uses)
    }
}

/// Markdown table: header, separator, one line per row.
pub fn format_table(rows: &[BenchRow]) -> String {
    let mut s = format!("| {} |\n|{}|\n", COLUMNS.join(" | "), vec!["---"; COLUMNS.len()].join("|"));
    for r in rows {
        s.push_str(&format!("| {} |\n", r.cells().join(" | ")));
    }
    s
}

/// Markdown table of the Bench_Table_V2.
pub fn format_table_v2(rows: &[BenchRow]) -> String {
    let mut s = format!("| {} |\n|{}|\n", COLUMNS_V2.join(" | "), vec!["---"; COLUMNS_V2.len()].join("|"));
    for r in rows {
        s.push_str(&format!("| {} |\n", r.cells_v2().join(" | ")));
    }
    s
}

/// Markdown table of the Bench_Table_V3.
pub fn format_table_v3(rows: &[BenchRow]) -> String {
    let mut s = format!("| {} |\n|{}|\n", COLUMNS_V3.join(" | "), vec!["---"; COLUMNS_V3.len()].join("|"));
    for r in rows {
        s.push_str(&format!("| {} |\n", r.cells_v3().join(" | ")));
    }
    s
}

fn run_disk(
    extracted: &Path,
    out: &Path,
    pipeline: &str,
    kind: DiskKind,
    name: &'static str,
    enc: &FileEncoder,
    assets: &Assets,
) -> Result<Vec<BenchRow>, String> {
    // the baseline keeps one Section per chapter; the new Pipelines use the Fine_Split
    let g = if pipeline == "baseline" { Granularity::Chapter } else { Granularity::Fine };
    let sections = ingest_with(extracted, &benchmark_books(kind), g).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for (tag, reserve, budget) in
        [("r10", "10% Reserve held back", BUDGET_R10), ("r00", "0% (whole disk)", BUDGET_R00)]
    {
        // FLOPDY_ONLY=maths-r10 runs only the matching Disk and Reserve (a quicker re-measure)
        if std::env::var("FLOPDY_ONLY").is_ok_and(|o| !format!("{name}-{tag}").contains(&o)) {
            continue;
        }
        let p = pack::run(pipeline, &sections, enc, assets, Budget { clusters: budget })
            .map_err(|e| e.to_string())?;
        let (img, _) = fat::write_image(&p.files).map_err(|e| e.to_string())?;
        let file = out.join(format!("{name}-{tag}.img"));
        std::fs::write(&file, img).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        rows.push(BenchRow::from_pack(name, reserve, sections.len(), budget, &p));
    }
    Ok(rows)
}

/// The Formula cache for a Pipeline: empty for the baseline, which never reads it.
pub(crate) fn load_formulas(pipeline: &str) -> Result<std::collections::HashMap<String, String>, String> {
    if pipeline == "baseline" {
        return Ok(Default::default());
    }
    crate::formula_cache::parse(FORMULA_CACHE).map(|c| c.entries.into_iter().collect()).map_err(|e| e.to_string())
}

/// Runs the CLI. `args` excludes the program name. Returns the exit code.
/// The assets of every Pipeline, embedded in the binary.
pub(crate) fn assets(formulas: &std::collections::HashMap<String, String>) -> Assets<'_> {
    Assets {
        builtin_template: TEMPLATE,
        open_template: OPEN_TEMPLATE,
        open3_template: OPEN3_TEMPLATE,
        reader_wasm: READER_WASM,
        reader3_wasm: READER3_WASM,
        formulas,
    }
}

pub fn cli(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.first().map(String::as_str) != Some("bench") || args.len() < 3 || args.len() > 4 {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let pipeline = args.get(3).map(String::as_str).unwrap_or("baseline");
    if !PIPELINES.contains(&pipeline) {
        let _ = writeln!(err, "unknown pipeline {pipeline:?}; available: {}", PIPELINES.join(", "));
        return 2;
    }
    let extracted = Path::new(&args[1]);
    let outdir = Path::new(&args[2]);
    if !extracted.is_dir() {
        let _ = writeln!(err, "missing directory: {}", extracted.display());
        return 1;
    }
    if let Err(e) = std::fs::create_dir_all(outdir) {
        let _ = writeln!(err, "cannot create {}: {e}", outdir.display());
        return 1;
    }
    let cache = extracted.parent().map(|p| p.join("cache")).unwrap_or_else(|| "cache".into());
    let enc = FileEncoder { cache: Cache::new(cache) };
    // The Formula cache is read only by the new Pipelines (the baseline never looks at it).
    let formulas = match load_formulas(pipeline) {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(err, "error: formulas/gr10-maths.tsv: {e}");
            return 1;
        }
    };
    let assets = Assets { builtin_template: TEMPLATE, open_template: OPEN_TEMPLATE, open3_template: OPEN3_TEMPLATE, reader_wasm: READER_WASM, reader3_wasm: READER3_WASM, formulas: &formulas };
    let mut rows = Vec::new();
    for (kind, name) in [(DiskKind::Science, "science"), (DiskKind::Maths, "maths")] {
        match run_disk(extracted, outdir, pipeline, kind, name, &enc, &assets) {
            Ok(r) => rows.extend(r),
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                return 1;
            }
        }
    }
    if pipeline == "baseline" {
        let _ = write!(out, "{}", format_table(&rows));
        for r in &rows {
            let _ = writeln!(out, "{}", r.note());
        }
    } else if pipeline.starts_with('3') {
        let _ = write!(out, "{}", format_table_v3(&rows));
        for r in &rows {
            let _ = writeln!(out, "{}", r.note_v3());
        }
    } else {
        let _ = write!(out, "{}", format_table_v2(&rows));
        for r in &rows {
            let _ = writeln!(out, "{}", r.note_v2());
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::path::PathBuf;

    fn run(args: &[&str]) -> (i32, String, String) {
        let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let c = cli(&a, &mut o, &mut e);
        (c, String::from_utf8(o).unwrap(), String::from_utf8(e).unwrap())
    }

    fn arb_row() -> impl Strategy<Value = BenchRow> {
        (
            (0usize..500, 0usize..500, 0usize..10_000_000, 0usize..20_000, 0usize..20_000),
            (0usize..60_000, 0usize..2_000_000, 0usize..2_000_000, 0usize..2_000_000),
            (0usize..=2847, prop::sample::select(vec![BUDGET_R10, BUDGET_R00])),
        )
            .prop_map(|((a, b, w, f, m), (r, t, fb, mb), (u, bud))| BenchRow {
                disk: "maths",
                reserve: "0% (whole disk)",
                packed: a.min(b),
                total: a.max(b),
                words: w,
                figures: f,
                formulas: m,
                formula_uses: m,
                reader_b: r,
                text_b: t,
                figures_b: fb,
                formulas_b: mb,
                used_clusters: u,
                budget_clusters: bud,
                first_unfit: None,
                formulas_text: 0,
                distinct_latex: 0,
                escape_key: None,
                escape_overhead: 0,
                payload_b: 0,
                codec_b: None,
                zopfli_b: None,
                drawings: 0,
                header_b: 0,
            })
    }

    proptest! {
        // Property 17
        #[test]
        fn cells_follow_spec(r in arb_row()) {
            let c = r.cells();
            prop_assert_eq!(c.len(), 11);
            prop_assert_eq!(&c[2], &format!("{}/{}", r.packed, r.total));
            prop_assert_eq!(&c[6], &format!("{:.1}", r.reader_b as f64 / 1024.0));
            prop_assert_eq!(&c[10], &format!("{:.1} / {:.1}", (r.used_clusters * 512) as f64 / 1024.0, (r.budget_clusters * 512) as f64 / 1024.0));
            let sum: f64 = c[6].parse::<f64>().unwrap() + c[7].parse::<f64>().unwrap();
            prop_assert!((sum - (r.reader_b + r.text_b) as f64 / 1024.0).abs() <= 0.1 + 1e-9);
            let t = format_table(&[r]);
            prop_assert_eq!(t.lines().count(), 3);
            prop_assert!(t.lines().next().unwrap().starts_with("| Disk | Reserve | Sections |"));
        }
    }

    #[test]
    fn example_used_budget() {
        let r = BenchRow {
            disk: "science", reserve: "10% Reserve held back", packed: 3, total: 9, words: 1, figures: 0,
            formulas: 0, formula_uses: 0, reader_b: 2048, text_b: 1024, figures_b: 0, formulas_b: 0, used_clusters: 2561,
            budget_clusters: 2562, first_unfit: Some("X".into()),
            formulas_text: 0, distinct_latex: 0, escape_key: None, escape_overhead: 0, payload_b: 0, codec_b: None, zopfli_b: None, drawings: 0, header_b: 0,
        };
        assert_eq!(r.cells()[10], "1280.5 / 1281.0");
        assert!(r.note().contains("first Section not fitted: X"));
    }

    #[test]
    fn missing_args_print_usage_exit_2() {
        for a in [&[][..], &["bench"], &["bench", "x"], &["bench", "a", "b", "c", "d"], &["other", "a", "b"]] {
            let (c, _, e) = run(a);
            assert_eq!(c, 2);
            assert!(e.contains("usage: flopdy bench"));
        }
    }

    #[test]
    fn unknown_pipeline_names_it_and_lists() {
        let (c, _, e) = run(&["bench", "x", "y", "zzz"]);
        assert_eq!(c, 2);
        assert!(e.contains("zzz") && e.contains("baseline"));
    }

    #[test]
    fn missing_extracted_dir_names_path() {
        let d = tempfile::tempdir().unwrap();
        let missing = d.path().join("nope");
        let (c, _, e) = run(&["bench", missing.to_str().unwrap(), d.path().join("out").to_str().unwrap()]);
        assert_ne!(c, 0);
        assert!(e.contains(missing.to_str().unwrap()));
    }

    #[test]
    fn missing_book_names_path() {
        let d = tempfile::tempdir().unwrap();
        let ex = d.path().join("extracted");
        std::fs::create_dir(&ex).unwrap();
        let (c, _, e) = run(&["bench", ex.to_str().unwrap(), d.path().join("out").to_str().unwrap()]);
        assert_eq!(c, 1);
        assert!(e.contains("Gr6_NaturalSciences_Learner_Eng"));
    }

    /// Real output: needs `../data/out-it1` from a bench run. Run with `-- --ignored`.
    #[test]
    #[ignore]
    fn real_images_read_back() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/out-it1"));
        for (name, budget) in [("science-r10", BUDGET_R10), ("science-r00", BUDGET_R00), ("maths-r10", BUDGET_R10), ("maths-r00", BUDGET_R00)] {
            let img = std::fs::read(dir.join(format!("{name}.img"))).unwrap();
            assert_eq!(img.len(), 1_474_560);
            assert_eq!(&img[510..512], &[0x55, 0xAA], "boot signature");
            let files = fat::read_back(&img).unwrap();
            assert_eq!(files.root.len(), 1);
            assert_eq!(files.root[0].0, "OPEN.HTM");
            for (i, (n, b)) in files.pics.iter().enumerate() {
                assert_eq!(*n as usize, i);
                assert!(b.starts_with(b"\x89PNG") || b[4..12] == *b"ftypavif", "{name} I/{n}");
            }
            let st = fat::image_stats(&img).unwrap();
            assert_eq!(st.used_clusters, fat::clusters_needed(&files));
            assert!(st.used_clusters <= budget);
            let html = String::from_utf8(files.root[0].1.clone()).unwrap();
            let gz: usize = html.split("\"gz\":\"").skip(1).map(|r| r.find('"').unwrap()).sum();
            eprintln!("{name}: open.htm {} B, reader {} B, text {gz} B", html.len(), html.len() - gz);
            eprintln!("{name}: ok, {} pictures, {} clusters used", files.pics.len(), st.used_clusters);
        }
    }

    // ---------- Iteration 2 ----------

    fn v2_row() -> BenchRow {
        BenchRow {
            disk: "maths", reserve: "10% Reserve held back", packed: 40, total: 96, words: 50_000, figures: 485,
            formulas: 5561, formula_uses: 6000, reader_b: 14_336, text_b: 150_000, figures_b: 900_000, formulas_b: 200_000,
            used_clusters: 2560, budget_clusters: 2562, first_unfit: Some("Chapter 9".into()),
            formulas_text: 245, distinct_latex: 240, escape_key: Some(77), escape_overhead: 17_000, payload_b: 1_250_000,
            codec_b: Some(150_000), zopfli_b: Some(210_000), drawings: 0, header_b: 0,
        }
    }

    proptest! {
        // Feature: self-opening-disk, Property 15: Bench cells and baseline stability
        #[test]
        fn bench_v2_cells_follow_the_definitions(r in arb_row(), t in 0usize..9999) {
            let r = BenchRow { formulas_text: t, ..r };
            let (c, v) = (r.cells(), r.cells_v2());
            prop_assert_eq!(v.len(), 12);
            prop_assert_eq!(&v[..6], &c[..6]);
            prop_assert_eq!(&v[6], &t.to_string());
            prop_assert_eq!(&v[7..], &c[6..]);
            prop_assert!(format_table_v2(&[r]).lines().next().unwrap().contains("| Formulas | Formulas (as text) | Reader KB |"));
        }
    }

    #[test]
    fn bench_baseline_never_reads_the_formula_cache() {
        assert!(load_formulas("baseline").unwrap().is_empty());
        assert!(!load_formulas("2a").unwrap().is_empty());
    }

    #[test]
    fn bench_baseline_table_text_is_unchanged() {
        let r = BenchRow {
            disk: "science", reserve: "10% Reserve held back", packed: 3, total: 9, words: 1, figures: 0,
            formulas: 0, formula_uses: 0, reader_b: 2048, text_b: 1024, figures_b: 0, formulas_b: 0, used_clusters: 2561,
            budget_clusters: 2562, first_unfit: Some("X".into()),
            formulas_text: 0, distinct_latex: 0, escape_key: None, escape_overhead: 0, payload_b: 0, codec_b: None, zopfli_b: None, drawings: 0, header_b: 0,
        };
        assert_eq!(
            format_table(&[r.clone()]),
            "| Disk | Reserve | Sections | Words | Figures | Formulas | Reader KB | Text KB | Figures KB | Formulas KB | Used / budget KB |\n\
|---|---|---|---|---|---|---|---|---|---|---|\n\
| science | 10% Reserve held back | 3/9 | 1 | 0 | 0 | 2.0 | 1.0 | 0.0 | 0.0 | 1280.5 / 1281.0 |\n"
        );
        assert_eq!(r.note(), "science / 10% Reserve held back: first Section not fitted: X; Formula uses shown: 0");
    }

    #[test]
    fn bench_note_v2_line_format() {
        let n = v2_row().note_v2();
        assert!(n.starts_with("maths / 10% Reserve held back: first Section not fitted: Chapter 9; Formula uses shown: 6000"), "{n}");
        assert!(n.contains("; Formulas as text: 245 (240 distinct LaTeX strings)"), "{n}");
        assert!(n.contains("; Escape_Key 77, escape overhead 17000 B (1.36%)"), "{n}");
        assert!(n.ends_with("; Codec 150000 B, zopfli 210000 B, ratio 0.714"), "{n}");
        let mut c = v2_row();
        c.escape_key = None;
        c.codec_b = None;
        c.zopfli_b = None;
        assert!(!c.note_v2().contains("Escape_Key") && !c.note_v2().contains("Codec"));
    }

    #[test]
    fn bench_name_1_is_not_a_pipeline() {
        let (c, _, e) = run(&["bench", "x", "y", "1"]);
        assert_eq!(c, 2);
        assert!(e.contains("\"1\"") && e.contains("baseline, 2a, 2b, 2c"), "{e}");
    }

    /// SHA-1 (RFC 3174), only to compare with the values in docs/BENCHMARKS.md.
    fn sha1(data: &[u8]) -> String {
        let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
        for chunk in msg.chunks(64) {
            let mut w = [0u32; 80];
            for i in 0..16 {
                w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
            }
            for i in 16..80 {
                w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            }
            let [mut a, mut b, mut c, mut d, mut e] = h;
            for (i, wi) in w.iter().enumerate() {
                let (f, k) = match i {
                    0..=19 => ((b & c) | (!b & d), 0x5A827999),
                    20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                    40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                    _ => (b ^ c ^ d, 0xCA62C1D6u32),
                };
                let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
                e = d;
                d = c;
                c = b.rotate_left(30);
                b = a;
                a = t;
            }
            for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
                *x = x.wrapping_add(y);
            }
        }
        h.iter().map(|x| format!("{x:08x}")).collect()
    }

    #[test]
    fn bench_sha1_known_values() {
        assert_eq!(sha1(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sha1(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    }

    fn data_dir(name: &str) -> PathBuf {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data")).join(name)
    }

    /// Real data: the four baseline images equal the Iteration 1 SHA-1 values. Runs the bench
    /// into a temp dir (needs `../data/extracted`). `-- --ignored`.
    #[test]
    #[ignore]
    fn bench_real_baseline_hashes_equal_iteration_1() {
        let out = tempfile::tempdir().unwrap();
        let a = [data_dir("extracted").to_str().unwrap().to_string(), out.path().to_str().unwrap().to_string(), "baseline".into()];
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(cli(&[&["bench".to_string()][..], &a].concat(), &mut o, &mut e), 0, "{}", String::from_utf8_lossy(&e));
        for (name, want) in [
            ("maths-r00", "72e80ca3af32377f7ee40a1e9c9c13595ebaaec3"),
            ("maths-r10", "ac082655ab74b6bcdb6db04de92dccf36d9e94a9"),
            ("science-r00", "7f150de62af055c177ef8178cda9ac973a5621b1"),
            ("science-r10", "c34c0919161c71c7794a330101a0a2ba3e9d10ae"),
        ] {
            assert_eq!(sha1(&std::fs::read(out.path().join(format!("{name}.img"))).unwrap()), want, "{name}");
        }
    }

    /// Real data: read back the four images of one Pipeline in `../data/<dir>` (made by `flopdy bench`).
    fn check_real_images(dir: &str, file_name: &str, page: bool) {
        for (name, budget) in [("science-r10", BUDGET_R10), ("science-r00", BUDGET_R00), ("maths-r10", BUDGET_R10), ("maths-r00", BUDGET_R00)] {
            let img = std::fs::read(data_dir(dir).join(format!("{name}.img"))).unwrap();
            assert_eq!(img.len(), 1_474_560);
            assert_eq!(&img[510..512], &[0x55, 0xAA], "boot signature");
            let files = fat::read_back(&img).unwrap();
            assert_eq!(files.root.len(), 1, "{name}: one root file");
            assert_eq!(files.root[0].0, file_name);
            assert!(files.pics.is_empty(), "{name}: no directory");
            let st = fat::image_stats(&img).unwrap();
            assert_eq!(st.used_clusters, fat::clusters_needed(&files));
            assert_eq!(st.used_clusters, files.root[0].1.len().div_ceil(512));
            assert!(st.used_clusters <= budget, "{name}: {} over {budget}", st.used_clusters);
            if budget == BUDGET_R10 {
                assert!(fat::DATA_CLUSTERS - st.used_clusters >= 285);
            }
            let file = &files.root[0].1;
            let payload = if page { crate::page::read_payload(file) } else { file.clone() };
            let parts = crate::container::parse(&payload).unwrap();
            if page {
                // the page code runs in Node on this very page (V8 and the windows-1252 decoder)
                let stream = if parts.mode == crate::container::Mode::Browser {
                    use std::io::Read;
                    let mut t = Vec::new();
                    flate2::read::GzDecoder::new(&parts.text[..]).read_to_end(&mut t).unwrap();
                    t
                } else {
                    flopdy_codec::decode(&parts.text).unwrap()
                };
                let tmp = std::env::temp_dir();
                let f = |n: &str, d: &[u8]| {
                    let p = tmp.join(format!("flopdy-{name}-{n}"));
                    std::fs::write(&p, d).unwrap();
                    p.to_str().unwrap().to_string()
                };
                let mut args = vec![
                    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/open_check.js").to_string(),
                    "page".to_string(),
                    f("page.html", file),
                    f("container.bin", &payload),
                    f("text.bin", &stream),
                ];
                if parts.mode == crate::container::Mode::Codec {
                    args.push(f("bmps.bin", &flopdy_codec::bitmap::decode_to_bmp_table(&parts.bits).unwrap()));
                }
                crate::page::run_node(&args.iter().map(String::as_str).collect::<Vec<_>>());
            }
            eprintln!("{dir}/{name}: {} bytes in {} clusters, ok", file.len(), st.used_clusters);
        }
    }

    #[test]
    #[ignore]
    fn bench_real_images_2a() {
        check_real_images("out-it2a", "OPEN.HTM", true);
    }

    #[test]
    #[ignore]
    fn bench_real_images_2b() {
        check_real_images("out-it2b", "OPEN.HTM", true);
    }

    #[test]
    #[ignore]
    fn bench_real_images_2c() {
        check_real_images("out-it2c", "DATA.FLP", false);
    }

    #[test]
    fn bench_v3_cells_add_drawings_and_header_stream() {
        let r = BenchRow { drawings: 738, header_b: 2048, ..v2_row() };
        let c = r.cells_v3();
        assert_eq!(c.len(), COLUMNS_V3.len());
        assert_eq!((c[4].as_str(), c[5].as_str(), c[11].as_str()), (r.cells()[4].as_str(), "738", "2.0"));
        assert!(format_table_v3(&[r.clone()]).lines().next().unwrap().contains("| Figures | Drawings | Formulas |"));
        assert!(r.note_v3().contains("Drawings: 738, Header stream 2048 B"));
    }
}
