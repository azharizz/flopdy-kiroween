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
const READER_WASM: &[u8] = include_bytes!("../../../reader/reader.wasm");
const FORMULA_CACHE: &str = include_str!("../../../formulas/gr10-maths.tsv");

pub const COLUMNS: [&str; 11] = [
    "Disk", "Reserve", "Sections", "Words", "Figures", "Formulas", "Reader KB", "Text KB", "Figures KB",
    "Formulas KB", "Used / budget KB",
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
            figures_b: p.sections.iter().map(|s| s.figure_bytes).sum(),
            formulas_b: p.sections.iter().map(|s| s.formula_bytes).sum(),
            used_clusters: p.used_clusters,
            budget_clusters: budget,
            first_unfit: p.first_unfit.clone(),
        }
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
        let p = pack::run(pipeline, &sections, enc, assets, Budget { clusters: budget })
            .map_err(|e| e.to_string())?;
        let (img, _) = fat::write_image(&p.files).map_err(|e| e.to_string())?;
        let file = out.join(format!("{name}-{tag}.img"));
        std::fs::write(&file, img).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        rows.push(BenchRow::from_pack(name, reserve, sections.len(), budget, &p));
    }
    Ok(rows)
}

/// Runs the CLI. `args` excludes the program name. Returns the exit code.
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
    let formulas: std::collections::HashMap<String, String> = if pipeline == "baseline" {
        Default::default()
    } else {
        match crate::formula_cache::parse(FORMULA_CACHE) {
            Ok(c) => c.entries.into_iter().collect(),
            Err(e) => {
                let _ = writeln!(err, "error: formulas/gr10-maths.tsv: {e}");
                return 1;
            }
        }
    };
    let assets = Assets { builtin_template: TEMPLATE, open_template: OPEN_TEMPLATE, reader_wasm: READER_WASM, formulas: &formulas };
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
    let _ = write!(out, "{}", format_table(&rows));
    for r in &rows {
        let _ = writeln!(out, "{}", r.note());
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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
}
