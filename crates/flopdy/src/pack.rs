//! Packer: fills one Disk with Sections in book order, stops at the first
//! Section that does not fit the cluster budget (Requirement 7).

#![allow(dead_code)]

use std::collections::HashMap;

use base64::Engine;
use rayon::prelude::*;

use crate::fat::{self, DiskFiles, FatError, CLUSTER};
use crate::img::{ImgError, PictureSource};
use crate::ingest::{PictureKind, PictureRef, Section};

pub const BUDGET_R10: usize = 2562;
pub const BUDGET_R00: usize = 2847;
pub const PLACEHOLDER: &str = "/*FLOPDY:DATA*/null";
pub const PIPELINES: &[&str] = &["baseline"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub clusters: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionStat {
    pub id: usize,
    pub words: usize,
    pub figures: usize,
    /// Formula uses shown in this Section (a repeated Formula counts each time).
    pub formulas: usize,
    /// Distinct Formulas first stored by this Section (summed over a Pack, the
    /// number of distinct Formulas on the Disk).
    pub formulas_new: usize,
    pub text_bytes: usize,
    pub figure_bytes: usize,
    pub formula_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct Pack {
    pub files: DiskFiles,
    pub sections: Vec<SectionStat>,
    pub used_clusters: usize,
    pub first_unfit: Option<String>,
    /// Size of OPEN.HTM minus the Embedded_Text.
    pub reader_bytes: usize,
    pub text_bytes: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("unknown pipeline {given:?}; available: {}", available.join(", "))]
    UnknownPipeline { given: String, available: Vec<String> },
    #[error(transparent)]
    Img(#[from] ImgError),
    #[error(transparent)]
    Fat(#[from] FatError),
    #[error("cluster model says {model}, fatfs says {fat}")]
    ClusterModelMismatch { model: usize, fat: usize },
    #[error("template has no data placeholder")]
    NoPlaceholder,
}

/// One packed Section as the reader sees it.
struct Packed {
    id: usize,
    title: String,
    words: usize,
    gz: String,
    p: Vec<u32>,
    b: Vec<bool>,
}

#[derive(Clone, Default)]
struct State {
    packed_json: Vec<String>,
    gz_bytes: usize,
    /// (kind, bytes) by Picture_Number.
    pics: Vec<(PictureKind, Vec<u8>)>,
    pic_clusters: usize,
    index: HashMap<String, u32>,
}

fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    let mut prev = '\0';
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '/' if prev == '<' => o.push_str("\\/"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
        prev = c;
    }
    o.push('"');
    o
}

fn section_json(p: &Packed) -> String {
    let nums: Vec<String> = p.p.iter().map(|n| n.to_string()).collect();
    let bs: Vec<&str> = p.b.iter().map(|&b| if b { "1" } else { "0" }).collect();
    format!(
        "{{\"id\":{},\"title\":{},\"words\":{},\"gz\":\"{}\",\"p\":[{}],\"b\":[{}]}}",
        p.id,
        json_str(&p.title),
        p.words,
        p.gz,
        nums.join(","),
        bs.join(",")
    )
}

fn data_json(st: &State) -> String {
    let pics: Vec<String> = st
        .pics
        .iter()
        .enumerate()
        .map(|(n, (k, _))| match k {
            PictureKind::Figure => format!("{{\"n\":{n},\"k\":\"f\",\"t\":\"avif\"}}"),
            PictureKind::Formula => format!("{{\"n\":{n},\"k\":\"m\",\"t\":\"png\"}}"),
        })
        .collect();
    format!("{{\"v\":1,\"pics\":[{}],\"sections\":[{}]}}", pics.join(","), st.packed_json.join(","))
}

/// Builds OPEN.HTM: the template with its data placeholder replaced.
fn render(template: &str, st: &State) -> Result<String, PackError> {
    if !template.contains(PLACEHOLDER) {
        return Err(PackError::NoPlaceholder);
    }
    Ok(template.replacen(PLACEHOLDER, &data_json(st), 1))
}

fn gzip_b64(text: &str) -> String {
    let mut out = Vec::new();
    // Default options: 15 iterations.
    zopfli::compress(zopfli::Options::default(), zopfli::Format::Gzip, text.as_bytes(), &mut out)
        .expect("writing to a Vec cannot fail");
    base64::engine::general_purpose::STANDARD.encode(out)
}

fn clusters_of(len: usize) -> usize {
    len.div_ceil(CLUSTER)
}

fn encode_one(enc: &dyn PictureSource, p: &PictureRef) -> Result<Vec<u8>, ImgError> {
    match p.kind {
        PictureKind::Figure => enc.figure(&p.path),
        PictureKind::Formula => enc.formula(&p.path),
    }
}

/// The baseline algorithm. The budget may exceed the disk (tests do this);
/// the fatfs re-check lives in `run`.
pub fn baseline(
    sections: &[Section],
    enc: &dyn PictureSource,
    template: &str,
    budget: Budget,
) -> Result<Pack, PackError> {
    let mut state = State::default();
    let mut stats: Vec<SectionStat> = Vec::new();
    let mut first_unfit = None;
    let mut html = render(template, &state)?;

    for sec in sections {
        let gz = gzip_b64(&sec.text);
        // New pictures in first-use order, each once.
        let mut seen: HashMap<&str, ()> = HashMap::new();
        let new: Vec<&PictureRef> = sec
            .pictures
            .iter()
            .filter(|p| !state.index.contains_key(&p.key) && seen.insert(p.key.as_str(), ()).is_none())
            .collect();
        let encoded: Vec<Vec<u8>> =
            new.par_iter().map(|p| encode_one(enc, p)).collect::<Result<Vec<_>, _>>()?;

        let mut cand = state.clone();
        for (p, bytes) in new.iter().zip(encoded) {
            cand.index.insert(p.key.clone(), cand.pics.len() as u32);
            cand.pic_clusters += clusters_of(bytes.len());
            cand.pics.push((p.kind, bytes));
        }
        let packed = Packed {
            id: sec.id,
            title: sec.title.clone(),
            words: sec.words,
            gz,
            p: sec.pictures.iter().map(|p| cand.index[&p.key]).collect(),
            b: sec.pictures.iter().map(|p| p.block).collect(),
        };
        cand.gz_bytes += packed.gz.len();
        cand.packed_json.push(section_json(&packed));
        let cand_html = render(template, &cand)?;
        let used = clusters_of(cand_html.len()) + cand.pic_clusters + fat::dir_clusters(cand.pics.len());
        if used > budget.clusters {
            first_unfit = Some(sec.title.clone());
            break;
        }

        let uses = |k: PictureKind| sec.pictures.iter().filter(|p| p.kind == k).count();
        let first_bytes = |k: PictureKind| {
            new.iter()
                .zip(&cand.pics[state.pics.len()..])
                .filter(|(p, _)| p.kind == k)
                .map(|(_, (_, b))| b.len())
                .sum()
        };
        stats.push(SectionStat {
            id: sec.id,
            words: sec.words,
            figures: uses(PictureKind::Figure),
            formulas: uses(PictureKind::Formula),
            formulas_new: new.iter().filter(|p| p.kind == PictureKind::Formula).count(),
            text_bytes: packed.gz.len(),
            figure_bytes: first_bytes(PictureKind::Figure),
            formula_bytes: first_bytes(PictureKind::Formula),
        });
        state = cand;
        html = cand_html;
    }

    let files = DiskFiles {
        root: vec![("OPEN.HTM".to_string(), html.clone().into_bytes())],
        pics: state.pics.iter().enumerate().map(|(n, (_, b))| (n as u32, b.clone())).collect(),
    };
    Ok(Pack {
        used_clusters: fat::clusters_needed(&files),
        files,
        sections: stats,
        first_unfit,
        reader_bytes: html.len() - state.gz_bytes,
        text_bytes: state.gz_bytes,
    })
}

/// Runs the named pipeline and re-checks the cluster model against `fatfs`.
pub fn run(
    pipeline: &str,
    sections: &[Section],
    enc: &dyn PictureSource,
    template: &str,
    budget: Budget,
) -> Result<Pack, PackError> {
    if !PIPELINES.contains(&pipeline) {
        return Err(PackError::UnknownPipeline {
            given: pipeline.to_string(),
            available: PIPELINES.iter().map(|s| s.to_string()).collect(),
        });
    }
    let pack = baseline(sections, enc, template, budget)?;
    let (_, stats) = fat::write_image(&pack.files)?;
    if stats.used_clusters != pack.used_clusters {
        return Err(PackError::ClusterModelMismatch { model: pack.used_clusters, fat: stats.used_clusters });
    }
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const TEMPLATE: &str =
        "<html><script type=\"application/json\" id=\"flopdy-data\">/*FLOPDY:DATA*/null</script></html>";

    /// Deterministic pictures: size follows the file name, format follows the call.
    struct Fake {
        calls: AtomicUsize,
    }
    impl Fake {
        fn new() -> Self {
            Fake { calls: AtomicUsize::new(0) }
        }
        fn make(path: &Path, head: &[u8]) -> Vec<u8> {
            let s: usize = path.to_string_lossy().bytes().map(|b| b as usize).sum();
            let mut v = head.to_vec();
            v.resize(head.len() + 20 + s * 13 % 1400, b'x');
            v
        }
    }
    impl PictureSource for Fake {
        fn figure(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(Fake::make(p, b"\0\0\0\x1cftypavif"))
        }
        fn formula(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(Fake::make(p, b"\x89PNG\r\n\x1a\n"))
        }
        fn bitmap(&self, p: &Path) -> Result<flopdy_codec::bitmap::Bitmap, ImgError> {
            let s: usize = p.to_string_lossy().bytes().map(|b| b as usize).sum();
            let (w, h) = (3 + s % 5, 4);
            Ok(flopdy_codec::bitmap::Bitmap { w, h, px: (0..w * h).map(|i| ((i + s) % 3 == 0) as u8).collect() })
        }
    }

    fn pic(i: u8, kind: PictureKind, block: bool) -> PictureRef {
        PictureRef { key: format!("p{i}"), path: PathBuf::from(format!("p{i}")), kind, block }
    }

    fn section(id: usize, text: &str, pics: Vec<PictureRef>) -> Section {
        Section {
            id,
            book: "b".into(),
            title: format!("T{id}"),
            text: text.into(),
            words: text.split_whitespace().count(),
            pictures: pics,
        }
    }

    fn arb_sections() -> impl Strategy<Value = Vec<Section>> {
        let pic_s = (0u8..12, any::<bool>(), any::<bool>()).prop_map(|(i, f, b)| {
            // kind follows the key so one key never has two kinds
            let _ = f;
            pic(i, if i % 2 == 0 { PictureKind::Figure } else { PictureKind::Formula }, b)
        });
        prop::collection::vec(("[a-z \\n]{0,3000}", prop::collection::vec(pic_s, 0..5)), 0..14).prop_map(|v| {
            v.into_iter().enumerate().map(|(i, (t, p))| section(i, &t, p)).collect()
        })
    }

    fn big() -> Budget {
        Budget { clusters: usize::MAX }
    }

    fn gz_fields(html: &str) -> Vec<String> {
        html.split("\"gz\":\"").skip(1).map(|r| r[..r.find('"').unwrap()].to_string()).collect()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        // Property 12
        #[test]
        fn respects_budget_and_stops_at_first_miss(secs in arb_sections(), b in prop::sample::select(vec![40usize, 120, BUDGET_R10, BUDGET_R00])) {
            let enc = Fake::new();
            let pack = baseline(&secs, &enc, TEMPLATE, Budget { clusters: b }).unwrap();
            prop_assert!(pack.used_clusters <= b);
            let k = pack.sections.len();
            for (i, s) in pack.sections.iter().enumerate() { prop_assert_eq!(s.id, secs[i].id); }
            if k < secs.len() {
                let more = baseline(&secs[..=k], &enc, TEMPLATE, big()).unwrap();
                prop_assert!(more.used_clusters > b);
                prop_assert_eq!(pack.first_unfit.as_deref(), Some(secs[k].title.as_str()));
            } else {
                prop_assert!(pack.first_unfit.is_none());
            }
            if b == BUDGET_R10 { prop_assert!(fat::DATA_CLUSTERS - pack.used_clusters >= 285); }
        }

        // Property 13
        #[test]
        fn text_round_trips(text in "\\PC{0,400}") {
            let sec = section(0, &text, vec![]);
            let pack = baseline(&[sec], &Fake::new(), TEMPLATE, big()).unwrap();
            let html = String::from_utf8(pack.files.root[0].1.clone()).unwrap();
            let gz = &gz_fields(&html)[0];
            let raw = base64::engine::general_purpose::STANDARD.decode(gz).unwrap();
            let mut out = String::new();
            flate2::read::GzDecoder::new(&raw[..]).read_to_string(&mut out).unwrap();
            prop_assert_eq!(out, text);
        }

        // Property 14 and 15
        #[test]
        fn numbering_dedup_layout_stats(secs in arb_sections()) {
            let pack = baseline(&secs, &Fake::new(), TEMPLATE, big()).unwrap();
            prop_assert_eq!(pack.sections.len(), secs.len());
            prop_assert_eq!(pack.files.root.len(), 1);
            prop_assert_eq!(pack.files.root[0].0.as_str(), "OPEN.HTM");
            let mut order: Vec<&str> = vec![];
            for s in &secs { for p in &s.pictures { if !order.contains(&p.key.as_str()) { order.push(&p.key); } } }
            prop_assert_eq!(pack.files.pics.len(), order.len());
            let html = String::from_utf8(pack.files.root[0].1.clone()).unwrap();
            for (n, (num, bytes)) in pack.files.pics.iter().enumerate() {
                prop_assert_eq!(*num as usize, n);
                let fig = order[n].trim_start_matches('p').parse::<u8>().unwrap() % 2 == 0;
                prop_assert_eq!(bytes[4..12] == *b"ftypavif" || bytes.starts_with(b"\x89PNG"), true);
                let want = if fig { format!("{{\"n\":{n},\"k\":\"f\",\"t\":\"avif\"}}") } else { format!("{{\"n\":{n},\"k\":\"m\",\"t\":\"png\"}}") };
                prop_assert!(html.contains(&want));
                prop_assert_eq!(bytes.starts_with(b"\x89PNG"), !fig);
            }
            // stats against independent sums
            let mut first = std::collections::HashSet::new();
            for (s, st) in secs.iter().zip(&pack.sections) {
                prop_assert_eq!(st.words, s.words);
                prop_assert_eq!(st.figures, s.pictures.iter().filter(|p| p.kind == PictureKind::Figure).count());
                prop_assert_eq!(st.formulas, s.pictures.iter().filter(|p| p.kind == PictureKind::Formula).count());
                let (mut fb, mut mb, mut mnew) = (0, 0, 0);
                for p in &s.pictures {
                    if first.insert(p.key.clone()) {
                        let n = order.iter().position(|k| *k == p.key).unwrap();
                        let len = pack.files.pics[n].1.len();
                        if p.kind == PictureKind::Figure { fb += len } else { mb += len; mnew += 1 }
                    }
                }
                prop_assert_eq!((st.figure_bytes, st.formula_bytes), (fb, mb));
                prop_assert_eq!(st.formulas_new, mnew);
            }
            let gz_total: usize = gz_fields(&html).iter().map(|g| g.len()).sum();
            prop_assert_eq!(pack.text_bytes, gz_total);
            prop_assert_eq!(pack.reader_bytes + pack.text_bytes, html.len());
            prop_assert_eq!(pack.sections.iter().map(|s| s.text_bytes).sum::<usize>(), gz_total);
            // distinct Formulas on the Disk = stored Formula pictures
            let stored_m = pack.files.pics.iter().filter(|(_, b)| b.starts_with(b"\x89PNG")).count();
            prop_assert_eq!(pack.sections.iter().map(|s| s.formulas_new).sum::<usize>(), stored_m);
        }

        // Property 16
        #[test]
        fn deterministic(secs in arb_sections()) {
            let a = baseline(&secs, &Fake::new(), TEMPLATE, Budget { clusters: BUDGET_R10 }).unwrap();
            let b = baseline(&secs, &Fake::new(), TEMPLATE, Budget { clusters: BUDGET_R10 }).unwrap();
            prop_assert_eq!(&a.files, &b.files);
            prop_assert_eq!(fat::write_image(&a.files).unwrap().0, fat::write_image(&b.files).unwrap().0);
        }
    }

    #[test]
    fn picture_encoded_once_when_reused() {
        let enc = Fake::new();
        let secs = vec![
            section(0, "a", vec![pic(0, PictureKind::Figure, false), pic(0, PictureKind::Figure, false)]),
            section(1, "b", vec![pic(0, PictureKind::Figure, false)]),
        ];
        let pack = baseline(&secs, &enc, TEMPLATE, big()).unwrap();
        assert_eq!(pack.files.pics.len(), 1);
        assert_eq!(enc.calls.load(Ordering::SeqCst), 1);
        assert_eq!(pack.sections[0].figures, 2);
        assert_eq!(pack.sections[1].figure_bytes, 0);
    }

    #[test]
    fn title_script_close_is_escaped() {
        let mut s = section(0, "a", vec![]);
        s.title = "x</script>\"q\"".into();
        let pack = baseline(&[s], &Fake::new(), TEMPLATE, big()).unwrap();
        let html = String::from_utf8(pack.files.root[0].1.clone()).unwrap();
        assert_eq!(html.matches("</script>").count(), 1);
        assert!(html.contains("x<\\/script>\\\"q\\\""));
    }

    #[test]
    fn run_rechecks_with_fatfs() {
        let secs = vec![section(0, "hello world", vec![pic(1, PictureKind::Formula, true)])];
        let pack = run("baseline", &secs, &Fake::new(), TEMPLATE, Budget { clusters: BUDGET_R00 }).unwrap();
        assert_eq!(pack.sections.len(), 1);
    }

    #[test]
    fn unknown_pipeline_lists_available() {
        let e = run("nope", &[], &Fake::new(), TEMPLATE, Budget { clusters: 10 }).unwrap_err();
        assert!(matches!(e, PackError::UnknownPipeline { .. }));
        let m = e.to_string();
        assert!(m.contains("nope") && m.contains("baseline"));
    }

    #[test]
    fn formula_cache_file_is_not_used() {
        let src = include_str!("pack.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("formula_cache") && !code.contains(".tsv"));
    }
}
