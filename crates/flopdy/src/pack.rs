//! Packer: fills one Disk with Sections in book order, stops at the first
//! Section that does not fit the cluster budget (Requirement 7).

#![allow(dead_code)]

use std::collections::HashMap;

use base64::Engine;
use rayon::prelude::*;

use crate::container::{self, Mode, Parts, Ref, StreamError, StreamSection};
use crate::fat::{self, DiskFiles, FatError, CLUSTER};
use crate::img::{self, FigureArt, ImgError, PictureSource};
use crate::ingest::{PictureKind, PictureRef, Section};
use crate::latex;
use crate::page::{self, PageError};
use flopdy_codec::bitmap::{self, Bitmap};
use flopdy_codec::drawing;

pub const BUDGET_R10: usize = 2562;
pub const BUDGET_R00: usize = 2847;
pub const PLACEHOLDER: &str = "/*FLOPDY:DATA*/null";
pub const PIPELINES: &[&str] = &["baseline", "2a", "2b", "2c", "3b", "3c"];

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
    /// Of `formulas_new`, how many are carried as Formula_Text (Iteration 2).
    pub formulas_text: usize,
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
    /// Total bytes of Figures and of Formula pictures (1-bit PNGs, or the Bitmap_Stream).
    pub figures_bytes: usize,
    pub formulas_bytes: usize,
    /// Distinct Formulas carried as Formula_Text (counted by picture) and distinct LaTeX strings.
    pub formulas_text: usize,
    pub distinct_latex: usize,
    /// Escape_Key and escape overhead of `OPEN.HTM` (`2a`, `2b`).
    pub escape_key: Option<u8>,
    pub escape_overhead: usize,
    /// Length of the Container (the Payload before XOR and escaping).
    pub payload_bytes: usize,
    /// Codec and zopfli sizes of the final Text_Stream (`2b`, `2c`).
    pub codec_bytes: Option<usize>,
    pub zopfli_bytes: Option<usize>,
    /// Iteration 3 (`3b`, `3c`): distinct Figures stored as Drawings, and the Codec size of the Header stream.
    pub drawings: usize,
    pub header_bytes: usize,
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
    #[error(transparent)]
    Stream(#[from] StreamError),
    #[error(transparent)]
    Page(#[from] PageError),
    #[error("not even the empty Pack fits the budget")]
    NothingFits,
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
            formulas_text: 0,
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
        sections: stats.clone(),
        first_unfit,
        reader_bytes: html.len() - state.gz_bytes,
        text_bytes: state.gz_bytes,
        figures_bytes: stats.iter().map(|s| s.figure_bytes).sum(),
        formulas_bytes: stats.iter().map(|s| s.formula_bytes).sum(),
        formulas_text: 0,
        distinct_latex: 0,
        escape_key: None,
        escape_overhead: 0,
        payload_bytes: 0,
        codec_bytes: None,
        zopfli_bytes: None,
        drawings: 0,
        header_bytes: 0,
    })
}

/// What the Packer reads besides the Sections.
pub struct Assets<'a> {
    /// `reader/builtin.html` (`baseline` only).
    pub builtin_template: &'a str,
    /// `reader/open.html` (`2a`, `2b`).
    pub open_template: &'a str,
    /// `reader/open3.html` (`3b`).
    pub open3_template: &'a str,
    /// `reader/reader-it2.wasm`, the frozen Iteration 2 decoder (`2b`: its pages must not change).
    pub reader_wasm: &'a [u8],
    /// `reader/reader.wasm`, the current decoder with the incremental streams (`3b`).
    pub reader3_wasm: &'a [u8],
    /// Formula cache: picture file stem to LaTeX. Looked up only, never iterated for output.
    pub formulas: &'a HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    A,
    B,
    C,
    /// Iteration 3: Drawings and split AVIF, carried reader.
    B3,
    /// Iteration 3: Drawings and split AVIF, `DATA.FLP`.
    C3,
}

impl Kind {
    fn pictures(self) -> bool {
        matches!(self, Kind::B3 | Kind::C3)
    }
    fn carried(self) -> bool {
        matches!(self, Kind::B | Kind::B3)
    }
    fn installed(self) -> bool {
        matches!(self, Kind::C | Kind::C3)
    }
}

/// The LaTeX of a Formula picture when it is carried as text: its file stem is in
/// the cache, the LaTeX is not empty and the Latex_Check accepts it.
fn formula_text<'a>(assets: &Assets<'a>, p: &PictureRef, kind: Kind) -> Option<&'a str> {
    let stem = p.path.file_stem()?.to_str()?;
    let t = assets.formulas.get(stem)?.as_str();
    // the wider notation only where `open3.html` draws it; anything refused travels as a Formula picture
    let ok = if kind.pictures() { latex::check_wide(t.as_bytes()).is_ok() } else { latex::check(t.as_bytes()).is_ok() };
    (!t.is_empty() && ok).then_some(t)
}

fn zopfli_bytes(data: &[u8], format: zopfli::Format) -> Vec<u8> {
    let mut out = Vec::new();
    zopfli::compress(zopfli::Options::default(), format, data, &mut out).expect("writing to a Vec cannot fail");
    out
}

/// Encoded pictures, made once per picture key for the whole Prefix_Search.
#[derive(Default)]
struct Memo {
    figs: HashMap<String, Vec<u8>>,
    arts: HashMap<String, FigureArt>,
    bits: HashMap<String, Bitmap>,
    pngs: HashMap<String, Vec<u8>>,
}

impl Memo {
    fn prepare(&mut self, sections: &[Section], enc: &dyn PictureSource, assets: &Assets, kind: Kind) -> Result<(), PackError> {
        let mut seen = std::collections::HashSet::new();
        let (mut figs, mut arts, mut pics) = (Vec::new(), Vec::new(), Vec::new());
        for p in sections.iter().flat_map(|s| &s.pictures) {
            if !seen.insert(p.key.as_str()) {
                continue;
            }
            match p.kind {
                PictureKind::Figure if kind.pictures() => {
                    if !self.arts.contains_key(&p.key) {
                        arts.push(p)
                    }
                }
                PictureKind::Figure if !self.figs.contains_key(&p.key) => figs.push(p),
                PictureKind::Formula if formula_text(assets, p, kind).is_none() && !self.bits.contains_key(&p.key) => pics.push(p),
                _ => {}
            }
        }
        let fig_bytes: Vec<Vec<u8>> = figs.par_iter().map(|p| enc.figure(&p.path)).collect::<Result<_, _>>()?;
        for (p, b) in figs.iter().zip(fig_bytes) {
            self.figs.insert(p.key.clone(), b);
        }
        let art_made: Vec<FigureArt> = arts.par_iter().map(|p| enc.art(&p.path)).collect::<Result<_, _>>()?;
        for (p, a) in arts.iter().zip(art_made) {
            self.arts.insert(p.key.clone(), a);
        }
        let made: Vec<(Bitmap, Option<Vec<u8>>)> = pics
            .par_iter()
            .map(|p| {
                let b = enc.bitmap(&p.path)?;
                let png = (kind == Kind::A).then(|| img::png1(&b));
                Ok::<_, ImgError>((b, png))
            })
            .collect::<Result<_, _>>()?;
        for (p, (b, png)) in pics.iter().zip(made) {
            if let Some(png) = png {
                self.pngs.insert(p.key.clone(), png);
            }
            self.bits.insert(p.key.clone(), b);
        }
        Ok(())
    }
}

struct Built {
    file: Vec<u8>,
    text_b: usize,
    figures_b: usize,
    formulas_b: usize,
    key: Option<u8>,
    overhead: usize,
    payload: usize,
    stats: Vec<SectionStat>,
    formulas_text: usize,
    distinct_latex: usize,
    stream: Vec<u8>,
    drawings: usize,
    header_b: usize,
}

fn display_title(s: &Section) -> String {
    if s.stem_title {
        format!("{} \u{b7} {}", s.book, s.title)
    } else {
        s.title.clone()
    }
}

/// The file of the first `k` Sections (the Pipeline's one root file).
fn build(kind: Kind, sections: &[Section], memo: &Memo, assets: &Assets, wasm: &[u8]) -> Result<Built, PackError> {
    let mut fig_ids: HashMap<&str, u32> = HashMap::new();
    let mut fig_order: Vec<&str> = Vec::new();
    let mut pic_ids: HashMap<&str, u32> = HashMap::new();
    let mut pic_order: Vec<&str> = Vec::new();
    let mut seen_formula = std::collections::HashSet::new();
    let mut latex_set = std::collections::HashSet::new();
    let (mut stats, mut all_refs, mut formulas_text) = (Vec::new(), Vec::new(), 0usize);
    for s in sections {
        let mut refs = Vec::new();
        let mut st = SectionStat {
            id: s.id,
            words: s.words,
            figures: 0,
            formulas: 0,
            formulas_new: 0,
            text_bytes: 0,
            figure_bytes: 0,
            formula_bytes: 0,
            formulas_text: 0,
        };
        for p in &s.pictures {
            match p.kind {
                PictureKind::Figure => {
                    st.figures += 1;
                    let n = *fig_ids.entry(p.key.as_str()).or_insert_with(|| {
                        fig_order.push(p.key.as_str());
                        st.figure_bytes += match memo.arts.get(&p.key) {
                            // Picture data only; a Drawing has no stand-alone size in the shared stream
                            Some(FigureArt::Avif(f)) => f.len() - img::avif_header_len(f).min(f.len() - 1),
                            Some(FigureArt::Drawing(_)) => 0,
                            None => memo.figs[&p.key].len(),
                        };
                        fig_order.len() as u32 - 1
                    });
                    refs.push(Ref::Figure(n));
                }
                PictureKind::Formula => {
                    st.formulas += 1;
                    let new = seen_formula.insert(p.key.as_str());
                    st.formulas_new += usize::from(new);
                    if let Some(t) = formula_text(assets, p, kind) {
                        if new {
                            st.formulas_text += 1;
                            formulas_text += 1;
                        }
                        latex_set.insert(t);
                        refs.push(Ref::FormulaText { latex: t.to_string(), block: p.block });
                    } else {
                        let n = *pic_ids.entry(p.key.as_str()).or_insert_with(|| {
                            pic_order.push(p.key.as_str());
                            if kind == Kind::A {
                                st.formula_bytes += memo.pngs[&p.key].len();
                            }
                            pic_order.len() as u32 - 1
                        });
                        refs.push(Ref::FormulaPic { id: n, block: p.block });
                    }
                }
            }
        }
        stats.push(st);
        all_refs.push(refs);
    }
    let titles: Vec<String> = sections.iter().map(display_title).collect();
    let ss: Vec<StreamSection> = sections
        .iter()
        .zip(&titles)
        .zip(all_refs)
        .map(|((s, t), refs)| StreamSection { title: t, text: &s.text, refs })
        .collect();
    let stream = container::build_text_stream(&ss)?;
    let text = if kind == Kind::A { zopfli_bytes(&stream, zopfli::Format::Gzip) } else { flopdy_codec::encode(&stream) };
    let (bits, pngs): (Vec<u8>, Vec<Vec<u8>>) = if kind == Kind::A {
        (Vec::new(), pic_order.iter().map(|k| memo.pngs[*k].clone()).collect())
    } else {
        let list: Vec<Bitmap> = pic_order.iter().map(|k| memo.bits[*k].clone()).collect();
        (if kind.pictures() { bitmap::encode_v2(&list) } else { bitmap::encode(&list) }, Vec::new())
    };
    let (mut figures, mut drawn, mut heads): (Vec<Vec<u8>>, Vec<drawing::Drawing>, Vec<&[u8]>) = (Vec::new(), Vec::new(), Vec::new());
    for k in &fig_order {
        match memo.arts.get(*k) {
            // an AVIF always keeps at least one byte of Picture data: length 0 means "a Drawing"
            Some(FigureArt::Avif(f)) => {
                let h = img::avif_header_len(f).min(f.len().saturating_sub(1));
                heads.push(&f[..h]);
                figures.push(f[h..].to_vec());
            }
            Some(FigureArt::Drawing(d)) => {
                drawn.push(d.clone());
                figures.push(Vec::new());
            }
            None => figures.push(memo.figs[*k].clone()),
        }
    }
    let drawings_stream = if drawn.is_empty() { Vec::new() } else { drawing::encode(&drawn) };
    let headers_stream = if heads.is_empty() { Vec::new() } else { flopdy_codec::encode(&img::header_stream(&heads)) };
    let figures_b: usize = figures.iter().map(Vec::len).sum::<usize>() + drawings_stream.len() + headers_stream.len();
    let formulas_b = if kind == Kind::A { pngs.iter().map(Vec::len).sum() } else { bits.len() };
    let parts = Parts {
        drawings: drawings_stream.clone(),
        headers: headers_stream.clone(),
        mode: if kind == Kind::A {
            Mode::Browser
        } else if kind.pictures() {
            Mode::Pictures
        } else {
            Mode::Codec
        },
        wasm: if kind.carried() { wasm.to_vec() } else { Vec::new() },
        text: text.clone(),
        bits,
        figures,
        pngs,
    };
    let container = container::build(&parts);
    let payload = container.len();
    let (file, key, overhead) = if kind.installed() {
        (container, None, 0)
    } else {
        let template = if kind.pictures() { assets.open3_template } else { assets.open_template };
        let (page, key, overhead) = page::build_page_stats(template, &container, kind.carried())?;
        (page, Some(key), overhead)
    };
    Ok(Built {
        text_b: text.len(),
        figures_b,
        formulas_b,
        key,
        overhead,
        payload,
        stats,
        formulas_text,
        distinct_latex: latex_set.len(),
        stream,
        drawings: drawn.len(),
        header_b: headers_stream.len(),
        file,
    })
}

/// Prefix_Search: the largest `k` in `0..=n` with `fits(k)`, such that `k == n` or
/// `fits(k + 1)` is false, even when `fits` is not monotone (a compressor can make a
/// longer prefix a few bytes smaller). `fits(0)` must be true. Binary search, then a
/// repair that walks up while the next prefix still fits.
fn prefix_search<E>(n: usize, mut fits: impl FnMut(usize) -> Result<bool, E>) -> Result<usize, E> {
    let (mut lo, mut hi) = (0usize, n + 1);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    while lo < n && fits(lo + 1)? {
        lo += 1;
    }
    Ok(lo)
}

/// Pipelines `2a`, `2b`, `2c`: the whole Pack as one file, the longest prefix of the
/// Sections that fits (Prefix_Search: binary search, then repair for sizes that are
/// not monotone).
fn single_file(
    kind: Kind,
    sections: &[Section],
    enc: &dyn PictureSource,
    assets: &Assets,
    budget: Budget,
) -> Result<Pack, PackError> {
    let wasm = if kind.carried() { zopfli_bytes(if kind.pictures() { assets.reader3_wasm } else { assets.reader_wasm }, zopfli::Format::Deflate) } else { Vec::new() };
    let mut memo = Memo::default();
    let mut built: HashMap<usize, Built> = HashMap::new();
    let mut fits = |k: usize, memo: &mut Memo| -> Result<bool, PackError> {
        if !built.contains_key(&k) {
            memo.prepare(&sections[..k], enc, assets, kind)?;
            built.insert(k, build(kind, &sections[..k], memo, assets, &wasm)?);
        }
        Ok(clusters_of(built[&k].file.len()) <= budget.clusters)
    };
    if !fits(0, &mut memo)? {
        return Err(PackError::NothingFits);
    }
    let lo = prefix_search(sections.len(), |k| fits(k, &mut memo))?;
    let b = built.remove(&lo).expect("built by fits");
    let name = if kind.installed() { "DATA.FLP" } else { "OPEN.HTM" };
    let files = DiskFiles { root: vec![(name.to_string(), b.file.clone())], pics: vec![] };
    let (codec_bytes, zopfli_len) = if kind == Kind::A {
        (None, None)
    } else {
        (Some(b.text_b), Some(zopfli_bytes(&b.stream, zopfli::Format::Gzip).len()))
    };
    Ok(Pack {
        used_clusters: fat::clusters_needed(&files),
        files,
        sections: b.stats,
        first_unfit: sections.get(lo).map(|s| s.title.clone()),
        reader_bytes: b.file.len() - b.text_b - b.figures_b - b.formulas_b,
        text_bytes: b.text_b,
        figures_bytes: b.figures_b,
        formulas_bytes: b.formulas_b,
        formulas_text: b.formulas_text,
        distinct_latex: b.distinct_latex,
        escape_key: b.key,
        escape_overhead: b.overhead,
        payload_bytes: b.payload,
        codec_bytes,
        zopfli_bytes: zopfli_len,
        drawings: b.drawings,
        header_bytes: b.header_b,
    })
}

/// Runs the named pipeline and re-checks the cluster model against `fatfs`.
pub fn run(
    pipeline: &str,
    sections: &[Section],
    enc: &dyn PictureSource,
    assets: &Assets,
    budget: Budget,
) -> Result<Pack, PackError> {
    let pack = match pipeline {
        "baseline" => baseline(sections, enc, assets.builtin_template, budget)?,
        "2a" => single_file(Kind::A, sections, enc, assets, budget)?,
        "2b" => single_file(Kind::B, sections, enc, assets, budget)?,
        "2c" => single_file(Kind::C, sections, enc, assets, budget)?,
        "3b" => single_file(Kind::B3, sections, enc, assets, budget)?,
        "3c" => single_file(Kind::C3, sections, enc, assets, budget)?,
        other => {
            return Err(PackError::UnknownPipeline {
                given: other.to_string(),
                available: PIPELINES.iter().map(|s| s.to_string()).collect(),
            })
        }
    };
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
            stem_title: false,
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
        let pack = run("baseline", &secs, &Fake::new(), &assets(&Default::default()), Budget { clusters: BUDGET_R00 }).unwrap();
        assert_eq!(pack.sections.len(), 1);
    }

    #[test]
    fn unknown_pipeline_lists_available() {
        let e = run("nope", &[], &Fake::new(), &assets(&Default::default()), Budget { clusters: 10 }).unwrap_err();
        assert!(matches!(e, PackError::UnknownPipeline { .. }));
        let m = e.to_string();
        assert!(m.contains("nope") && m.contains("baseline, 2a, 2b, 2c"));
    }

    #[test]
    fn formula_cache_file_is_not_used() {
        let src = include_str!("pack.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("formula_cache") && !code.contains(".tsv"));
    }

    // ---------- Iteration 2: pipelines 2a, 2b, 2c ----------

    const OPEN: &str = include_str!("../../../reader/open.html");
    const OPEN3: &str = include_str!("../../../reader/open3.html");
    const KINDS: [(&str, Kind); 3] = [("2a", Kind::A), ("2b", Kind::B), ("2c", Kind::C)];

    fn fake_wasm() -> Vec<u8> {
        (0..600u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect()
    }

    fn cache() -> HashMap<String, String> {
        [("p1", r"\frac{1}{2}"), ("p3", r"\alpha"), ("p5", ""), ("p7", "x^2 + y_1"), ("p9", r"\sqrt[3]{8}")]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn assets(formulas: &HashMap<String, String>) -> Assets<'_> {
        // the wasm is leaked once: the tests need a `&'static`-like slice for a few bytes
        static WASM: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        Assets { builtin_template: TEMPLATE, open_template: OPEN, open3_template: OPEN3, reader_wasm: WASM.get_or_init(fake_wasm), reader3_wasm: WASM.get_or_init(fake_wasm), formulas }
    }

    /// Sections whose text has one U+FFFC marker per picture.
    fn marked(id: usize, words: &str, pics: Vec<PictureRef>) -> Section {
        let mut text = words.to_string();
        for _ in &pics {
            text.push_str(" and \u{FFFC} then");
        }
        section(id, &text, pics)
    }

    fn arb_marked() -> impl Strategy<Value = Vec<Section>> {
        let pic_s = (0u8..12, any::<bool>()).prop_map(|(i, b)| pic(i, if i % 2 == 0 { PictureKind::Figure } else { PictureKind::Formula }, b));
        prop::collection::vec(("[a-z \\n]{0,1200}", prop::collection::vec(pic_s, 0..5)), 0..12)
            .prop_map(|v| v.into_iter().enumerate().map(|(i, (t, p))| marked(i, &t, p)).collect())
    }

    fn container_of(kind: Kind, file: &[u8]) -> Parts {
        container::parse(&if kind.installed() { file.to_vec() } else { page::read_payload(file) }).unwrap()
    }

    /// Properties 12 and requirements 3.7, 3.8, 4.7: the carried words and pictures are the ingested ones.
    fn check_carried(kind: Kind, secs: &[Section], pack: &Pack, enc: &Fake, formulas: &HashMap<String, String>) {
        let parts = container_of(kind, &pack.files.root[0].1);
        let stream = if kind == Kind::A {
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(&parts.text[..]).read_to_end(&mut out).unwrap();
            out
        } else {
            flopdy_codec::decode(&parts.text).unwrap()
        };
        let bits = if kind == Kind::A { vec![] } else { bitmap::decode(&parts.bits).unwrap() };
        let got = container::split_text_stream(&stream).unwrap();
        assert_eq!(got.len(), pack.sections.len());
        let (mut figs, mut pics) = (0usize, 0usize);
        for ((title, body), s) in got.iter().zip(secs) {
            assert_eq!(*title, display_title(s));
            let (text, refs) = container::parse_refs(body).unwrap();
            assert_eq!(text, s.text, "wording must be exact");
            assert_eq!(refs.len(), s.pictures.len());
            for (r, p) in refs.iter().zip(&s.pictures) {
                match r {
                    Ref::Figure(id) => {
                        assert_eq!(parts.figures[*id as usize], enc.figure(&p.path).unwrap());
                        figs = figs.max(*id as usize + 1);
                    }
                    Ref::FormulaPic { id, block } => {
                        assert_eq!(*block, p.block);
                        let b = enc.bitmap(&p.path).unwrap();
                        if kind == Kind::A {
                            assert_eq!(parts.pngs[*id as usize], img::png1(&b));
                        } else {
                            assert_eq!(bits[*id as usize], b);
                        }
                        pics = pics.max(*id as usize + 1);
                    }
                    Ref::FormulaText { latex, .. } => {
                        assert_eq!(formulas[p.path.file_stem().unwrap().to_str().unwrap()], *latex);
                    }
                }
            }
        }
        assert_eq!((parts.figures.len(), if kind == Kind::A { parts.pngs.len() } else { bits.len() }), (figs, pics), "ids are dense");
    }

    fn big_budget(b: usize) -> Budget {
        Budget { clusters: b }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        // Feature: self-opening-disk, Property 10: Prefix_Search result
        #[test]
        fn pack_prefix_search_result(secs in arb_marked(), b in prop::sample::select(vec![26usize, 40, 90, 300, BUDGET_R10])) {
            let (enc, f) = (Fake::new(), cache());
            for (name, _) in KINDS {
                let pack = match run(name, &secs, &enc, &assets(&f), big_budget(b)) {
                    Ok(p) => p,
                    Err(PackError::NothingFits) => { prop_assert!(b < 40); continue }
                    Err(e) => return Err(TestCaseError::fail(e.to_string())),
                };
                let k = pack.sections.len();
                prop_assert!(pack.used_clusters <= b);
                prop_assert_eq!(pack.files.root.len(), 1);
                prop_assert!(pack.files.pics.is_empty());
                prop_assert_eq!(pack.files.root[0].0.as_str(), if name == "2c" { "DATA.FLP" } else { "OPEN.HTM" });
                prop_assert_eq!(pack.used_clusters, pack.files.root[0].1.len().div_ceil(512));
                // Property 15: Reader + Text + Figures + Formulas = file length
                prop_assert_eq!(pack.reader_bytes + pack.text_bytes + pack.figures_bytes + pack.formulas_bytes, pack.files.root[0].1.len());
                prop_assert_eq!(pack.sections.iter().map(|s| s.figure_bytes).sum::<usize>(), pack.figures_bytes);
                if k < secs.len() {
                    let more = run(name, &secs[..=k], &enc, &assets(&f), big_budget(usize::MAX)).unwrap();
                    prop_assert!(more.used_clusters > b, "{} fits with Section {}", name, k);
                    prop_assert_eq!(pack.first_unfit.as_deref(), Some(secs[k].title.as_str()));
                } else {
                    prop_assert!(pack.first_unfit.is_none());
                }
                if b == BUDGET_R10 { prop_assert!(fat::DATA_CLUSTERS - pack.used_clusters >= 285); }
            }
        }

        // Feature: self-opening-disk, Property 11: Pipelines are deterministic
        #[test]
        fn pack_pipelines_are_deterministic(secs in arb_marked()) {
            let f = cache();
            for (name, _) in KINDS {
                let a = run(name, &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
                let b = run(name, &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
                prop_assert_eq!(&a.files, &b.files);
                prop_assert_eq!(&a.sections, &b.sections);
                prop_assert_eq!((a.escape_key, a.escape_overhead, a.codec_bytes), (b.escape_key, b.escape_overhead, b.codec_bytes));
            }
        }

        // Feature: self-opening-disk, Property 12: Carried words are the ingested words
        #[test]
        fn pack_carried_words_are_the_ingested_words(secs in arb_marked()) {
            let (enc, f) = (Fake::new(), cache());
            for (name, kind) in KINDS {
                let pack = run(name, &secs, &enc, &assets(&f), big_budget(BUDGET_R10)).unwrap();
                prop_assert_eq!(pack.sections.len(), secs.len());
                check_carried(kind, &secs, &pack, &enc, &f);
            }
        }

        // Feature: self-opening-disk, Property 14: Formula accounting
        #[test]
        fn pack_formula_accounting(secs in arb_marked()) {
            let f = cache();
            let pack = run("2c", &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
            let mut keys: Vec<&str> = vec![];
            let mut text_keys: Vec<&str> = vec![];
            for p in secs.iter().flat_map(|s| &s.pictures).filter(|p| p.kind == PictureKind::Formula) {
                if !keys.contains(&p.key.as_str()) { keys.push(&p.key); }
                let t = f.get(p.path.to_str().unwrap()).filter(|t| !t.is_empty() && latex::check(t.as_bytes()).is_ok());
                if t.is_some() && !text_keys.contains(&p.key.as_str()) { text_keys.push(&p.key); }
            }
            prop_assert_eq!(pack.sections.iter().map(|s| s.formulas_new).sum::<usize>(), keys.len());
            prop_assert_eq!(pack.sections.iter().map(|s| s.formulas_text).sum::<usize>(), text_keys.len());
            prop_assert_eq!(pack.formulas_text, text_keys.len());
            // never both: a text key has no bitmap
            let parts = container_of(Kind::C, &pack.files.root[0].1);
            prop_assert_eq!(bitmap::decode(&parts.bits).unwrap().len(), keys.len() - text_keys.len());
        }

        // search with a size function that is not monotone by a few bytes
        #[test]
        fn pack_prefix_search_survives_noisy_sizes(n in 0usize..40, budget in 0usize..4200, noise in prop::collection::vec(0usize..60, 41)) {
            let size = |k: usize| 100 * k + noise[k];
            let fits = |k: usize| Ok::<_, ()>(k == 0 || size(k) <= budget);
            let r = prefix_search(n, fits).unwrap();
            prop_assert!(r == 0 || size(r) <= budget);
            prop_assert!(r == n || size(r + 1) > budget);
        }
    }

    #[test]
    fn pack_decisions_unknown_empty_and_rejected_stay_pictures() {
        let f = cache();
        let secs = vec![marked(0, "w", vec![
            pic(1, PictureKind::Formula, false), // cache: accepted LaTeX -> text
            pic(3, PictureKind::Formula, false), // rejected by the Latex_Check -> picture
            pic(5, PictureKind::Formula, false), // empty LaTeX -> picture
            pic(11, PictureKind::Formula, false), // stem not in the cache -> picture
        ])];
        let pack = run("2c", &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
        assert_eq!((pack.sections[0].formulas_new, pack.sections[0].formulas_text, pack.formulas_text), (4, 1, 1));
        let parts = container_of(Kind::C, &pack.files.root[0].1);
        assert_eq!(bitmap::decode(&parts.bits).unwrap().len(), 3);
        // the empty cache turns every Formula into a picture
        let none = HashMap::new();
        let pack = run("2c", &secs, &Fake::new(), &assets(&none), big_budget(BUDGET_R10)).unwrap();
        assert_eq!(pack.formulas_text, 0);
    }

    #[test]
    fn pack_reserved_byte_names_the_section_and_changes_nothing() {
        let f = cache();
        let mut s = section(0, "fine", vec![]);
        s.title = "Bad one".into();
        s.text = "a\u{1}b".into();
        let e = run("2b", &[s], &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap_err();
        assert!(matches!(e, PackError::Stream(StreamError::ReservedByte { .. })));
        assert!(e.to_string().contains("Bad one"), "{e}");
    }

    #[test]
    fn pack_page_has_the_wasm_code_only_for_2b() {
        let f = cache();
        let secs = vec![marked(0, "hello", vec![pic(0, PictureKind::Figure, true)])];
        let has = |name: &str| {
            let p = run(name, &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
            String::from_utf8_lossy(&p.files.root[0].1).contains("WebAssembly")
        };
        assert!(!has("2a") && has("2b"));
        let c = run("2c", &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
        assert_eq!(c.files.root[0].0, "DATA.FLP");
        assert_eq!(c.files.root[0].1[..2], [0xF2, 1]);
        assert_eq!((c.escape_key, c.reader_bytes < 40), (None, true), "2c has no page and no escape");
    }

    #[test]
    fn pack_stem_title_gets_the_book_name() {
        let f = cache();
        let mut s = section(0, "words", vec![]);
        s.stem_title = true;
        s.title = "ll".into();
        s.book = "NS Grade 5".into();
        let p = run("2c", &[s], &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
        let parts = container_of(Kind::C, &p.files.root[0].1);
        let st = flopdy_codec::decode(&parts.text).unwrap();
        assert_eq!(container::split_text_stream(&st).unwrap()[0].0, "NS Grade 5 \u{b7} ll");
    }

    #[test]
    fn pack_nothing_fits_and_unknown_pipeline() {
        let f = cache();
        for name in ["2a", "2b", "2c"] {
            let e = run(name, &[], &Fake::new(), &assets(&f), big_budget(0)).unwrap_err();
            assert!(matches!(e, PackError::NothingFits), "{name}");
        }
        let e = run("1", &[], &Fake::new(), &assets(&f), big_budget(5)).unwrap_err();
        assert!(e.to_string().contains("baseline, 2a, 2b, 2c"));
    }

    #[test]
    fn pack_escape_overhead_is_small_on_a_codec_like_payload() {
        // pseudo-random bytes look like Codec output; the key search keeps the cost under 2%
        let mut x = 12345u32;
        let payload: Vec<u8> = (0..200_000).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; (x >> 8) as u8 }).collect();
        let (_, _, overhead) = page::build_page_stats(OPEN, &payload, true).unwrap();
        assert!(overhead * 50 < payload.len(), "overhead {overhead} of {}", payload.len());
    }

    #[test]
    fn pack_baseline_output_is_unchanged() {
        use sha2::{Digest, Sha256};
        let secs: Vec<Section> = (0..4)
            .map(|i| section(i, &"alpha beta gamma delta ".repeat(40 + i * 7), vec![pic(i as u8, if i % 2 == 0 { PictureKind::Figure } else { PictureKind::Formula }, true)]))
            .collect();
        let f = HashMap::new();
        let pack = run("baseline", &secs, &Fake::new(), &assets(&f), big_budget(BUDGET_R10)).unwrap();
        let mut h = Sha256::new();
        for (n, b) in &pack.files.root { h.update(n.as_bytes()); h.update(b); }
        for (n, b) in &pack.files.pics { h.update(n.to_le_bytes()); h.update(b); }
        let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "c0a18247803ce17cd8f952577f6cd48188f737807e9d096fd3e638d86f166980");
        assert_eq!(pack.used_clusters, fat::clusters_needed(&pack.files));
    }

    // ---------- Iteration 3: pipelines 3b, 3c ----------

    /// Figures p0, p4, p8 are Drawings; the others are AVIF files with a real box layout.
    struct Fake3(Fake);
    impl Fake3 {
        fn avif(p: &Path) -> Vec<u8> {
            let s: usize = p.to_string_lossy().bytes().map(|b| b as usize).sum();
            let boxed = |k: &[u8; 4], n: usize, fill: u8| {
                let mut v = ((n + 8) as u32).to_be_bytes().to_vec();
                v.extend_from_slice(k);
                v.resize(n + 8, fill);
                v
            };
            [boxed(b"ftyp", 4, b'a'), boxed(b"meta", 40, 7), boxed(b"mdat", 30 + s % 200, (s % 250) as u8 + 1)].concat()
        }
        fn drawing(p: &Path) -> drawing::Drawing {
            let s: usize = p.to_string_lossy().bytes().map(|b| b as usize).sum();
            let (w, h) = (20 + s % 7, 12);
            drawing::Drawing { w, h, palette: vec![[255, 255, 255], [0, 0, 0]], px: (0..w * h).map(|i| ((i + s) % 5 == 0) as u8).collect() }
        }
    }
    impl PictureSource for Fake3 {
        fn figure(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            Ok(Fake3::avif(p))
        }
        fn art(&self, p: &Path) -> Result<FigureArt, ImgError> {
            let n: u8 = p.to_string_lossy().trim_start_matches('p').parse().unwrap();
            Ok(if n % 4 == 0 { FigureArt::Drawing(Fake3::drawing(p)) } else { FigureArt::Avif(Fake3::avif(p)) })
        }
        fn formula(&self, p: &Path) -> Result<Vec<u8>, ImgError> {
            self.0.formula(p)
        }
        fn bitmap(&self, p: &Path) -> Result<Bitmap, ImgError> {
            self.0.bitmap(p)
        }
    }

    #[test]
    fn pack_3_carries_drawings_and_split_avif() {
        let secs: Vec<Section> = vec![
            marked(0, "one two", vec![pic(0, PictureKind::Figure, true), pic(2, PictureKind::Figure, true), pic(1, PictureKind::Formula, true)]),
            marked(1, "three", vec![pic(4, PictureKind::Figure, true), pic(2, PictureKind::Figure, true), pic(6, PictureKind::Figure, true)]),
        ];
        let formulas = HashMap::new();
        for (name, kind) in [("3b", Kind::B3), ("3c", Kind::C3)] {
            let pack = run(name, &secs, &Fake3(Fake::new()), &assets(&formulas), big()).unwrap();
            let parts = container_of(kind, &pack.files.root[0].1);
            assert_eq!(parts.mode, Mode::Pictures);
            assert_eq!(parts.wasm.is_empty(), kind == Kind::C3);
            assert_eq!(pack.files.root[0].0, if kind == Kind::C3 { "DATA.FLP" } else { "OPEN.HTM" });
            // figures in first-use order: p0 (Drawing), p2, p4 (Drawing), p6
            assert_eq!(parts.figures.iter().map(|f| f.is_empty()).collect::<Vec<_>>(), [true, false, true, false]);
            let drawn = drawing::decode(&parts.drawings).unwrap();
            assert_eq!(drawn, vec![Fake3::drawing(Path::new("p0")), Fake3::drawing(Path::new("p4"))]);
            let heads = flopdy_codec::decode(&parts.headers).unwrap();
            let heads = img::split_header_stream(&heads).unwrap();
            assert_eq!(heads.len(), 2);
            for (h, data, name) in [(heads[0], &parts.figures[1], "p2"), (heads[1], &parts.figures[3], "p6")] {
                assert_eq!([h, &data[..]].concat(), Fake3::avif(Path::new(name)), "header and Picture data join to the file");
            }
            assert_eq!((pack.drawings, pack.header_bytes), (2, parts.headers.len()));
            let text = flopdy_codec::decode(&parts.text).unwrap();
            let got = container::split_text_stream(&text).unwrap();
            for ((_, body), s) in got.iter().zip(&secs) {
                assert_eq!(container::parse_refs(body).unwrap().0, s.text, "wording must be exact");
            }
        }
    }

    #[test]
    fn pack_3_respects_the_budget_and_stops_at_the_first_miss() {
        let secs: Vec<Section> = (0..12)
            .map(|i| marked(i, &(0..300 + i * 7).map(|k| format!("w{} ", (k * 7919 + i * 31) % 9973)).collect::<String>(), vec![pic(i as u8 * 2, PictureKind::Figure, true)]))
            .collect();
        let f = HashMap::new();
        let all = run("3c", &secs, &Fake3(Fake::new()), &assets(&f), big()).unwrap();
        let tight = Budget { clusters: all.used_clusters - 3 };
        let p = run("3c", &secs, &Fake3(Fake::new()), &assets(&f), tight).unwrap();
        assert!(p.used_clusters <= tight.clusters && p.sections.len() < secs.len());
        let more = run("3c", &secs[..=p.sections.len()], &Fake3(Fake::new()), &assets(&f), big()).unwrap();
        assert!(more.used_clusters > tight.clusters);
    }

    #[test]
    fn pack_3_open3_page_in_node_with_the_real_wasm() {
        let wasm = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../reader/reader.wasm")).unwrap();
        let formulas = HashMap::new();
        let secs: Vec<Section> = vec![
            marked(0, "one two", vec![pic(0, PictureKind::Figure, true), pic(2, PictureKind::Figure, true), pic(1, PictureKind::Formula, true)]),
            marked(1, "three", vec![pic(4, PictureKind::Figure, true), pic(6, PictureKind::Figure, true), pic(3, PictureKind::Formula, false)]),
        ];
        let a = Assets { reader3_wasm: &wasm, ..assets(&formulas) };
        let pack = run("3b", &secs, &Fake3(Fake::new()), &a, big()).unwrap();
        let page = &pack.files.root[0].1;
        let parts = container_of(Kind::B3, page);
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/open3-check");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("text.bin"), flopdy_codec::decode(&parts.text).unwrap()).unwrap();
        let mut drawn = drawing::decode(&parts.drawings).unwrap().into_iter();
        let heads = img::split_header_stream(&flopdy_codec::decode(&parts.headers).unwrap()).unwrap().into_iter().map(<[u8]>::to_vec).collect::<Vec<_>>();
        let mut heads = heads.into_iter();
        for (i, f) in parts.figures.iter().enumerate() {
            let file = if f.is_empty() { drawing::to_bmp(&drawn.next().unwrap()) } else { [heads.next().unwrap(), f.clone()].concat() };
            std::fs::write(dir.join(format!("F{i}")), file).unwrap();
        }
        for (i, b) in bitmap::decode_v2(&parts.bits).unwrap().iter().enumerate() {
            std::fs::write(dir.join(format!("P{i}")), bitmap::to_bmp(b)).unwrap();
        }
        let html = dir.join("page.html");
        std::fs::write(&html, page).unwrap();
        page::run_node(&[concat!(env!("CARGO_MANIFEST_DIR"), "/tests/open3_check.js"), html.to_str().unwrap(), dir.to_str().unwrap()]);
    }
}
