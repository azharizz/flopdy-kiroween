//! Ingester: reads extracted Siyavula books into Sections, Figures and Formulas.
//!
//! Layout under the Extracted_Dir: `<book dir>/OPS/<single>.opf`, with the
//! spine pointing at XHTML/HTML files under `OPS/`.
//!
//! Rules (single, documented):
//! 1. Spine items are read in order. Skipped: id `nav` or starting with `fm`,
//!    id `imageAttrib`, href containing `frontmatter`, `front-matter`, `attrib`
//!    or `nav`, and any media type that is not XHTML.
//! 2. A Section is a whole chapter. In each spine document, every
//!    `<div class="section">` with an `h1` as a direct child starts a Section,
//!    which runs to the next such div. Content before the first one joins the
//!    first Section. A document with no such div is a single Section. The
//!    title is the first non-empty `h1` or `h2` of the Section, else the file
//!    stem. A Section with no text and no pictures is dropped.
//!    Under `Granularity::Fine` (Iteration 2) a chapter (or, for a document with
//!    no chapter div, its `body`) with two or more direct child
//!    `div.section` is cut further: each such child is a Section, and the
//!    content before the first, between two, and after the last is a Section
//!    of its own when it has text or pictures. The title is then the first
//!    non-empty `h1`, `h2` or `h3`. Joined with a blank line, the Fine
//!    Sections equal the chapter.
//! 3. Text: skip `head`, `script`, `style`, `nav`; blank line (`\n\n`) between
//!    blocks; whitespace runs collapse to one space.
//! 4. Every resolvable `<img>` leaves the marker U+FFFC in the text, in order.
//! 5. Formula iff the class has `math-inline` or `math-block`, or the `src` has
//!    a path component `equation`. Everything else is a Figure.
//! 6. Picture key = `<book dir>/<path relative to the book dir>`.
//! 7. Words = whitespace-separated runs, markers not counted.

#![allow(dead_code)]

use std::path::{Component, Path, PathBuf};

use scraper::{ElementRef, Html};

pub const MARKER: char = '\u{FFFC}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskKind {
    Science,
    Maths,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Book {
    pub name: &'static str,
    pub dir: &'static str,
}

/// Books of one Benchmark disk, in packing order.
pub fn benchmark_books(disk: DiskKind) -> Vec<Book> {
    match disk {
        DiskKind::Science => vec![
            Book { name: "NS Grade 6", dir: "Gr6_NaturalSciences_Learner_Eng" },
            Book { name: "NS Grade 5", dir: "Gr5_NaturalSciences_Learner_Eng" },
            Book { name: "NS Grade 4", dir: "Gr4_NaturalSciences_Learner_Eng" },
        ],
        DiskKind::Maths => vec![Book { name: "Maths Grade 10", dir: "Gr10_Mathematics_Learner_Eng" }],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureKind {
    Figure,
    Formula,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureRef {
    /// `<book dir>/<normalised path>`; identifies the picture.
    pub key: String,
    /// Absolute (or Extracted_Dir-relative) path of the source file.
    pub path: PathBuf,
    pub kind: PictureKind,
    /// Shown on its own line (Figures and `math-block` Formulas).
    pub block: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: usize,
    pub book: String,
    pub title: String,
    /// True when the title is the file stem because the Section has no heading.
    pub stem_title: bool,
    pub text: String,
    pub words: usize,
    /// One entry per U+FFFC marker in `text`, in order.
    pub pictures: Vec<PictureRef>,
}

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error("missing book directory: {0}")]
    MissingBook(PathBuf),
    #[error("section {section:?}: missing picture {path}")]
    MissingPicture { section: String, path: PathBuf },
    #[error("cannot parse {file}: {reason}")]
    Parse { file: PathBuf, reason: String },
    #[error("cannot read {path}: {reason}")]
    Io { path: PathBuf, reason: String },
}

/// The single classification rule (Requirement 4.5).
pub fn classify(class_attr: Option<&str>, src: &str) -> PictureKind {
    let class_hit = class_attr
        .map(|c| c.split_whitespace().any(|t| t == "math-inline" || t == "math-block"))
        .unwrap_or(false);
    let path_hit = src.split('/').any(|c| c == "equation");
    if class_hit || path_hit {
        PictureKind::Formula
    } else {
        PictureKind::Figure
    }
}

/// How finely a chapter is cut into Sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Granularity {
    /// One Section per chapter (Iteration 1, the baseline).
    Chapter,
    /// Sub-sections of a chapter are Sections of their own.
    Fine,
}

/// Reads the books in the given order and returns all Sections, ids 0..n.
pub fn ingest(extracted: &Path, books: &[Book]) -> Result<Vec<Section>, IngestError> {
    ingest_with(extracted, books, Granularity::Chapter)
}

pub fn ingest_with(extracted: &Path, books: &[Book], g: Granularity) -> Result<Vec<Section>, IngestError> {
    let mut all = Vec::new();
    for book in books {
        let dir = extracted.join(book.dir);
        if !dir.is_dir() {
            return Err(IngestError::MissingBook(dir));
        }
        ingest_book(extracted, book, g, &mut all)?;
    }
    for (i, s) in all.iter_mut().enumerate() {
        s.id = i;
    }
    Ok(all)
}

fn io_err(path: &Path, e: impl std::fmt::Display) -> IngestError {
    IngestError::Io { path: path.to_path_buf(), reason: e.to_string() }
}

struct SpineItem {
    href: String,
}

fn spine_items(opf_path: &Path) -> Result<Vec<SpineItem>, IngestError> {
    let text = std::fs::read_to_string(opf_path).map_err(|e| io_err(opf_path, e))?;
    let doc = roxmltree::Document::parse(&text)
        .map_err(|e| IngestError::Parse { file: opf_path.to_path_buf(), reason: e.to_string() })?;
    let mut manifest = std::collections::HashMap::new();
    for n in doc.descendants().filter(|n| n.has_tag_name("item")) {
        if let (Some(id), Some(href)) = (n.attribute("id"), n.attribute("href")) {
            manifest.insert(id.to_string(), (href.to_string(), n.attribute("media-type").unwrap_or("").to_string()));
        }
    }
    let mut out = Vec::new();
    for n in doc.descendants().filter(|n| n.has_tag_name("itemref")) {
        let Some(id) = n.attribute("idref") else { continue };
        let Some((href, media)) = manifest.get(id) else { continue };
        let low = href.to_ascii_lowercase();
        let skip = id == "nav"
            || id.starts_with("fm")
            || id == "imageAttrib"
            || low.contains("frontmatter")
            || low.contains("front-matter")
            || low.contains("attrib")
            || low.contains("nav")
            || !(media == "application/xhtml+xml" || media == "text/html");
        if !skip {
            out.push(SpineItem { href: href.clone() });
        }
    }
    Ok(out)
}

fn ingest_book(extracted: &Path, book: &Book, g: Granularity, out: &mut Vec<Section>) -> Result<(), IngestError> {
    let ops = extracted.join(book.dir).join("OPS");
    let mut opfs: Vec<PathBuf> = std::fs::read_dir(&ops)
        .map_err(|e| io_err(&ops, e))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x == "opf").unwrap_or(false))
        .collect();
    opfs.sort();
    let opf = opfs.into_iter().next().ok_or_else(|| IngestError::Parse {
        file: ops.clone(),
        reason: "no .opf file".into(),
    })?;
    for item in spine_items(&opf)? {
        let file = ops.join(&item.href);
        let html = std::fs::read_to_string(&file).map_err(|e| io_err(&file, e))?;
        let rel_in_book = Path::new("OPS").join(&item.href);
        ingest_file(extracted, book, g, &rel_in_book, &html, out)?;
    }
    Ok(())
}

/// Builder state while walking one file.
struct Walk<'a> {
    extracted: &'a Path,
    book: &'a Book,
    fine: bool,
    file_rel: &'a Path,
    file_stem: String,
    sections: Vec<Section>,
    /// Current Section: blocks so far.
    blocks: Vec<String>,
    pictures: Vec<PictureRef>,
    title: Option<String>,
    cur: String,
    /// True once this file's first chapter div has been entered.
    chapter_open: bool,
    error: Option<IngestError>,
}

impl Walk<'_> {
    fn flush_block(&mut self) {
        let collapsed = self.cur.split_whitespace().collect::<Vec<_>>().join(" ");
        self.cur.clear();
        if !collapsed.is_empty() {
            self.blocks.push(collapsed);
        }
    }

    fn finish_section(&mut self) {
        self.flush_block();
        if self.blocks.is_empty() && self.pictures.is_empty() {
            self.title = None;
            return;
        }
        let text = self.blocks.join("\n\n");
        let words = text
            .split_whitespace()
            .filter(|t| t.chars().any(|c| c != MARKER))
            .count();
        let heading = self.title.take().filter(|t| !t.is_empty());
        let stem_title = heading.is_none();
        let title = heading.unwrap_or_else(|| self.file_stem.clone());
        self.sections.push(Section {
            id: 0,
            book: self.book.name.to_string(),
            title,
            stem_title,
            text,
            words,
            pictures: std::mem::take(&mut self.pictures),
        });
        self.blocks.clear();
    }

    /// A chapter div: `<div class="section">` with an `h1` child element.
    fn is_chapter(el: ElementRef<'_>) -> bool {
        el.value().name() == "div"
            && el.value().attr("class").map(|c| c.split_whitespace().any(|t| t == "section")).unwrap_or(false)
            && el.children().filter_map(ElementRef::wrap).any(|c| c.value().name() == "h1")
    }

    fn resolve(&self, src: &str) -> Option<(String, PathBuf)> {
        if src.is_empty() || src.starts_with("data:") || src.contains("://") {
            return None;
        }
        let src = src.split(['#', '?']).next().unwrap_or(src);
        let base = self.file_rel.parent().unwrap_or(Path::new(""));
        let mut parts: Vec<String> = Vec::new();
        for c in base.join(src).components() {
            match c {
                Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
                Component::ParentDir => {
                    parts.pop();
                }
                _ => {}
            }
        }
        let rel = parts.join("/");
        Some((format!("{}/{}", self.book.dir, rel), self.extracted.join(self.book.dir).join(rel)))
    }

    fn element(&mut self, el: ElementRef<'_>) {
        if self.error.is_some() {
            return;
        }
        let name = el.value().name();
        match name {
            "head" | "script" | "style" | "nav" => {}
            "img" => {
                let Some(src) = el.value().attr("src") else { return };
                let Some((key, path)) = self.resolve(src) else { return };
                let kind = classify(el.value().attr("class"), src);
                let block = kind == PictureKind::Figure
                    || el.value().attr("class").map(|c| c.split_whitespace().any(|t| t == "math-block")).unwrap_or(false);
                if !path.is_file() {
                    let section = self.title.clone().unwrap_or_else(|| self.file_stem.clone());
                    self.error = Some(IngestError::MissingPicture { section, path });
                    return;
                }
                self.cur.push(MARKER);
                self.pictures.push(PictureRef { key, path, kind, block });
            }
            "div" if Self::is_chapter(el) => {
                if self.chapter_open {
                    self.finish_section();
                }
                self.chapter_open = true;
                self.flush_block();
                if self.fine {
                    self.fine_children(el);
                } else {
                    self.children(el);
                }
                self.flush_block();
            }
            "h1" | "h2" | "h3" if name != "h3" || self.fine => {
                self.flush_block();
                let before = self.blocks.len();
                self.children(el);
                self.flush_block();
                if self.title.is_none() && self.blocks.len() > before {
                    let t = self.blocks.last().cloned().unwrap_or_default();
                    let t: String = t.chars().filter(|c| *c != MARKER).collect();
                    let t = t.trim();
                    if !t.is_empty() {
                        self.title = Some(t.to_string());
                    }
                }
            }
            "p" | "div" | "li" | "tr" | "h3" | "h4" | "h5" | "h6" | "table" | "ul" | "ol" | "figure" | "br"
            | "section" | "blockquote" | "pre" | "dl" | "dt" | "dd" | "caption" | "figcaption" => {
                self.flush_block();
                self.children(el);
                self.flush_block();
            }
            _ => self.children(el),
        }
    }

    fn is_sub_section(el: ElementRef<'_>) -> bool {
        el.value().name() == "div"
            && el.value().attr("class").is_some_and(|c| c.split_whitespace().any(|t| t == "section"))
    }

    /// Fine_Split of a chapter container: with two or more direct `div.section`
    /// children each is a Section, and the runs between them are Sections too.
    fn fine_children(&mut self, container: ElementRef<'_>) {
        let subs = container.children().filter_map(ElementRef::wrap).filter(|e| Self::is_sub_section(*e)).count();
        if subs < 2 {
            self.children(container);
            return;
        }
        for child in container.children() {
            if let Some(e) = ElementRef::wrap(child) {
                if Self::is_sub_section(e) {
                    self.finish_section();
                    self.flush_block();
                    self.children(e);
                    self.finish_section();
                } else {
                    self.element(e);
                }
            } else if let Some(t) = child.value().as_text() {
                self.cur.push_str(t);
            }
        }
        self.finish_section();
    }

    fn children(&mut self, el: ElementRef<'_>) {
        for child in el.children() {
            if let Some(e) = ElementRef::wrap(child) {
                self.element(e);
            } else if let Some(t) = child.value().as_text() {
                self.cur.push_str(t);
            }
        }
    }
}

/// HTML elements that never have content; a `/>` on them means nothing.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];

/// The books are XHTML: `<a .../>` or `<h1/>` is an empty element. An HTML
/// parser reads it as an open tag, which can swallow the rest of the page
/// (an open `<a>` is re-opened inside every later block). Rewrite each
/// self-closing non-void tag as `<x ...></x>` before parsing.
pub fn expand_self_closing(html: &str) -> String {
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len() + 1024);
    let mut last = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' || i + 1 >= b.len() || !b[i + 1].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let name_end = (i + 1..b.len()).find(|&j| !(b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':')).unwrap_or(b.len());
        // find the closing '>' outside quotes
        let mut j = name_end;
        let mut quote = 0u8;
        while j < b.len() {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        if j >= b.len() {
            break;
        }
        let name = &html[i + 1..name_end];
        if b[j - 1] == b'/' && !VOID.contains(&name.to_ascii_lowercase().as_str()) {
            out.push_str(&html[last..j - 1]);
            out.push_str("></");
            out.push_str(name);
            out.push('>');
            last = j + 1;
        }
        i = j + 1;
    }
    out.push_str(&html[last..]);
    out
}

fn ingest_file(
    extracted: &Path,
    book: &Book,
    g: Granularity,
    file_rel: &Path,
    html: &str,
    out: &mut Vec<Section>,
) -> Result<(), IngestError> {
    let doc = Html::parse_document(&expand_self_closing(html));
    let stem = file_rel
        .file_name()
        .and_then(|f| f.to_str())
        .and_then(|f| f.split('.').next())
        .unwrap_or("file")
        .to_string();
    let mut w = Walk {
        extracted,
        book,
        fine: g == Granularity::Fine,
        file_rel,
        file_stem: stem,
        sections: Vec::new(),
        blocks: Vec::new(),
        pictures: Vec::new(),
        title: None,
        cur: String::new(),
        chapter_open: false,
        error: None,
    };
    let has_chapter = doc.root_element().descendants().filter_map(ElementRef::wrap).any(Walk::is_chapter);
    let body = doc.root_element().descendants().filter_map(ElementRef::wrap).find(|e| e.value().name() == "body");
    match body {
        Some(body) if w.fine && !has_chapter => w.fine_children(body),
        _ => w.element(doc.root_element()),
    }
    if let Some(e) = w.error.take() {
        return Err(e);
    }
    w.finish_section();
    out.append(&mut w.sections);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::fs;

    fn write(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    const OPF: &str = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest>
<item id="nav" href="xhtml/b/b.nav.xhtml" media-type="application/xhtml+xml"/>
<item id="fm1" href="xhtml/b/front-matter/c.html" media-type="application/xhtml+xml"/>
<item id="ID-0" href="xhtml/b/frontmatter.xhtml" media-type="application/xhtml+xml"/>
<item id="ID-1" href="xhtml/b/one.xhtml" media-type="application/xhtml+xml"/>
<item id="ID-2" href="xhtml/b/two.html" media-type="application/xhtml+xml"/>
<item id="ID-3" href="xhtml/b/pic.png" media-type="image/png"/>
<item id="imageAttrib" href="xhtml/b/attribs.html" media-type="application/xhtml+xml"/>
</manifest><spine>
<itemref idref="nav"/><itemref idref="fm1"/><itemref idref="ID-0"/><itemref idref="ID-1"/>
<itemref idref="ID-2"/><itemref idref="ID-3"/><itemref idref="imageAttrib"/>
</spine></package>"#;

    const ONE: &str = r#"<html><head><title>x</title><script>var a=1;</script></head><body>
<p>Intro text before any chapter.</p>
<div class="section"><h1></h1><h1>First  chapter</h1>
<p>Alpha beta <img class="math-inline" src="equation/e1.png"/> gamma.</p>
<div class="figure"><img src="images/f1.jpg" alt="x"/></div>
<h2>A heading inside</h2>
<p>Delta</p>
<div class="section"><h2>Sub section</h2><p>Sub text</p></div>
</div>
<div class="section"><h1>Second chapter</h1>
<p>Epsilon <img src="images/f1.jpg"/> zeta.</p></div>
</body></html>"#;

    /// No chapter div: one Section, however many headings.
    const TWO: &str = r#"<html><body><h2>Chapter</h2><p>Only text.</p><h1>Not a split</h1><img src="../b/images/f2.jpg"/></body></html>"#;

    fn fixture() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let ops = t.path().join("BookA/OPS");
        write(&ops.join("pkg.opf"), OPF);
        write(&ops.join("xhtml/b/one.xhtml"), ONE);
        write(&ops.join("xhtml/b/two.html"), TWO);
        write(&ops.join("xhtml/b/frontmatter.xhtml"), "<html><body><p>FRONT</p></body></html>");
        write(&ops.join("xhtml/b/attribs.html"), "<html><body><p>ATTRIB</p></body></html>");
        write(&ops.join("xhtml/b/equation/e1.png"), "x");
        write(&ops.join("xhtml/b/images/f1.jpg"), "x");
        write(&ops.join("xhtml/b/images/f2.jpg"), "x");
        t
    }

    const BOOK: Book = Book { name: "A", dir: "BookA" };

    #[test]
    fn splits_sections_in_spine_order() {
        let t = fixture();
        let s = ingest(t.path(), &[BOOK]).unwrap();
        let titles: Vec<&str> = s.iter().map(|x| x.title.as_str()).collect();
        // Two chapter divs in one.xhtml (intro joins the first); two.html has none.
        assert_eq!(titles, vec!["First chapter", "Second chapter", "Chapter"]);
        assert_eq!(s.iter().map(|x| x.id).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert!(s.iter().all(|x| !x.text.contains("FRONT") && !x.text.contains("ATTRIB") && !x.text.contains("var a")));
        assert_eq!(s[2].text, "Chapter\n\nOnly text.\n\nNot a split\n\n\u{FFFC}");
    }

    #[test]
    fn markers_pictures_and_counts() {
        let t = fixture();
        let s = ingest(t.path(), &[BOOK]).unwrap();
        let first = &s[0];
        let want = "Intro text before any chapter.\n\nFirst chapter\n\nAlpha beta {m} gamma.\n\n{m}\n\nA heading inside\n\nDelta\n\nSub section\n\nSub text";
        assert_eq!(first.text, want.replace("{m}", &MARKER.to_string()));
        assert_eq!(first.text.matches(MARKER).count(), first.pictures.len());
        assert_eq!(first.pictures[0].kind, PictureKind::Formula);
        assert_eq!(first.pictures[1].kind, PictureKind::Figure);
        assert!(first.pictures[1].block);
        assert_eq!(first.pictures[0].key, "BookA/OPS/xhtml/b/equation/e1.png");
        // words: 5 intro + 2 title + 3 + 3 + 1 + 2 + 2 = 18
        assert_eq!(first.words, 18);
        // relative path with ../ resolves
        assert_eq!(s[2].pictures[0].key, "BookA/OPS/xhtml/b/images/f2.jpg");
        // same picture used twice has the same key
        assert_eq!(s[1].pictures[0].key, first.pictures[1].key);
    }

    #[test]
    fn same_input_gives_same_sections() {
        // Feature: baseline-pipeline, Property 16 (ingest part)
        let t = fixture();
        assert_eq!(ingest(t.path(), &[BOOK]).unwrap(), ingest(t.path(), &[BOOK]).unwrap());
    }

    #[test]
    fn books_are_concatenated_in_list_order() {
        let t = fixture();
        fs::create_dir_all(t.path().join("BookB")).unwrap();
        fs_copy_dir(&t.path().join("BookA"), &t.path().join("BookB"));
        let b = Book { name: "B", dir: "BookB" };
        let s = ingest(t.path(), &[b, BOOK]).unwrap();
        assert_eq!(s.len(), 6);
        assert!(s[..3].iter().all(|x| x.book == "B") && s[3..].iter().all(|x| x.book == "A"));
        assert_eq!(s[5].id, 5);
    }

    fn fs_copy_dir(from: &Path, to: &Path) {
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let dest = to.join(e.file_name());
            if e.path().is_dir() {
                fs::create_dir_all(&dest).unwrap();
                fs_copy_dir(&e.path(), &dest);
            } else {
                fs::copy(e.path(), dest).unwrap();
            }
        }
    }

    #[test]
    fn missing_book_names_the_directory() {
        let t = tempfile::tempdir().unwrap();
        let e = ingest(t.path(), &[BOOK]).unwrap_err();
        assert!(matches!(&e, IngestError::MissingBook(p) if p.ends_with("BookA")), "{e}");
        assert!(e.to_string().contains("BookA"));
    }

    #[test]
    fn missing_picture_names_section_and_path() {
        let t = fixture();
        fs::remove_file(t.path().join("BookA/OPS/xhtml/b/images/f2.jpg")).unwrap();
        let e = ingest(t.path(), &[BOOK]).unwrap_err();
        let msg = e.to_string();
        assert!(msg.contains("Chapter") && msg.contains("f2.jpg"), "{msg}");
    }

    #[test]
    fn img_without_src_is_ignored() {
        let t = fixture();
        write(&t.path().join("BookA/OPS/xhtml/b/two.html"), "<html><body><h2>T</h2><p>a<img alt='z'/>b</p></body></html>");
        let s = ingest(t.path(), &[BOOK]).unwrap();
        assert_eq!(s.last().unwrap().text, "T\n\nab");
    }

    proptest! {
        // Feature: baseline-pipeline, Property 7: Picture classification is exclusive and follows the rule
        #[test]
        fn classification_follows_rule(
            class in proptest::option::of("[a-z -]{0,20}"),
            dirs in prop::collection::vec("[a-z]{1,6}", 0..3),
            with_eq in any::<bool>(),
            with_class in any::<bool>(),
        ) {
            let mut parts = dirs.clone();
            if with_eq { parts.push("equation".into()); }
            parts.push("x.png".into());
            let src = parts.join("/");
            let class = class.map(|c| if with_class { format!("{c} math-inline") } else { c });
            let expect_formula = with_eq
                || class.as_deref().map(|c| c.split_whitespace().any(|t| t == "math-inline" || t == "math-block")).unwrap_or(false);
            let got = classify(class.as_deref(), &src);
            prop_assert_eq!(got == PictureKind::Formula, expect_formula);
        }
    }

    #[test]
    fn classify_examples() {
        assert_eq!(classify(Some("math-block"), "a.png"), PictureKind::Formula);
        assert_eq!(classify(None, "equation/a.png"), PictureKind::Formula);
        assert_eq!(classify(None, "tikzpicture/a.png"), PictureKind::Figure);
        assert_eq!(classify(Some("math-inlinex"), "images/a.png"), PictureKind::Figure);
    }

    #[test]
    fn self_closing_tags_are_empty_elements() {
        assert_eq!(expand_self_closing(r#"<a href="x/y"/><p/><img src="a"/><h1 class="t"/>"#),
            r#"<a href="x/y"></a><p></p><img src="a"/><h1 class="t"></h1>"#);
        assert_eq!(expand_self_closing(r#"<p title="a/>b">x</p>"#), r#"<p title="a/>b">x</p>"#);
        let t = fixture();
        // an unclosed-looking <a/> must not wrap the next chapter's h1
        let html = r#"<html><body><div class="section"><h1>One</h1><p><a href="u"/>x</p></div>
<div class="section"><h1>Two</h1><p>y</p></div></body></html>"#;
        write(&t.path().join("BookA/OPS/xhtml/b/two.html"), html);
        let s = ingest(t.path(), &[BOOK]).unwrap();
        assert_eq!(s.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), vec!["First chapter", "Second chapter", "One", "Two"]);
    }

    #[test]
    fn chapter_div_needs_an_h1_child() {
        let t = fixture();
        let html = r#"<html><body><div class="section"><h2>Only h2</h2><p>a</p></div>
<div class="section"><div><h1>Nested h1</h1></div><p>b</p></div></body></html>"#;
        write(&t.path().join("BookA/OPS/xhtml/b/two.html"), html);
        let s = ingest(t.path(), &[BOOK]).unwrap();
        assert_eq!(s.len(), 3, "two.html stays one Section");
        assert_eq!(s[2].title, "Only h2");
    }

    fn fine_fixture(one: &str) -> tempfile::TempDir {
        let t = fixture();
        write(&t.path().join("BookA/OPS/xhtml/b/one.xhtml"), one);
        write(&t.path().join("BookA/OPS/xhtml/b/two.html"), "<html><body></body></html>");
        t
    }

    fn fine(t: &tempfile::TempDir) -> Vec<Section> {
        ingest_with(t.path(), &[BOOK], Granularity::Fine).unwrap()
    }

    #[test]
    fn ingest_fine_three_sub_sections_with_text_between() {
        let html = r#"<html><body><div class="section"><h1>Chap</h1><p>Intro <img src="images/f1.jpg"/> text.</p>
<div class="section"><h2>Sub A</h2><p>Alpha</p></div><p>Between one</p>
<div class="section"><h3>Sub B</h3><p>Beta</p></div>
<div class="section"><p>Sub C has no heading</p></div><p>After last</p></div></body></html>"#;
        let t = fine_fixture(html);
        let s = fine(&t);
        let m = MARKER;
        let got: Vec<(&str, String)> = s.iter().map(|x| (x.title.as_str(), x.text.clone())).collect();
        assert_eq!(got, vec![
            ("Chap", format!("Chap\n\nIntro {m} text.")),
            ("Sub A", "Sub A\n\nAlpha".to_string()),
            ("one", "Between one".to_string()),
            ("Sub B", "Sub B\n\nBeta".to_string()),
            ("one", "Sub C has no heading".to_string()),
            ("one", "After last".to_string()),
        ]);
        assert_eq!(s[0].pictures.len(), 1);
        assert!(s[1..].iter().all(|x| x.pictures.is_empty()));
        assert_eq!(s.iter().map(|x| x.id).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
        // Chapter granularity: one Section, with the old title rule (h3 is not a title)
        let c = ingest(t.path(), &[BOOK]).unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].title, "Chap");
        let joined: Vec<&str> = s.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(joined.join("\n\n"), c[0].text);
    }

    #[test]
    fn ingest_fine_one_or_no_sub_section_stays_whole() {
        let one = r#"<html><body><div class="section"><h1>Chap</h1><p>a</p><div class="section"><h2>Only</h2><p>b</p></div></div></body></html>"#;
        let t = fine_fixture(one);
        assert_eq!(fine(&t).len(), 1);
        let none = r#"<html><body><div class="section"><h1>Chap</h1><p>a</p></div></body></html>"#;
        let t = fine_fixture(none);
        assert_eq!(fine(&t).len(), 1);
    }

    #[test]
    fn ingest_fine_without_chapter_div_splits_the_body() {
        let html = r#"<html><body><p>Lead</p><div class="section"><h2>One</h2><p>a</p></div>
<div class="section"><h2>Two</h2><p>b</p></div></body></html>"#;
        let t = fine_fixture(html);
        let s = fine(&t);
        assert_eq!(s.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), vec!["one", "One", "Two"]);
        assert_eq!(ingest(t.path(), &[BOOK]).unwrap().len(), 1);
    }

    #[test]
    fn ingest_fine_h3_is_a_title_only_under_fine() {
        let html = r#"<html><body><div class="section"><h3>Three</h3><p>x</p></div><div class="section"><p>y</p></div></body></html>"#;
        let t = fine_fixture(html);
        assert_eq!(fine(&t)[0].title, "Three");
        assert_eq!(ingest(t.path(), &[BOOK]).unwrap()[0].title, "one");
    }

    #[test]
    fn ingest_chapter_output_does_not_change() {
        let t = fixture();
        assert_eq!(ingest(t.path(), &[BOOK]).unwrap(), ingest_with(t.path(), &[BOOK], Granularity::Chapter).unwrap());
        // the pre-existing fixture has one sub-section per chapter: Fine keeps it whole
        let f = ingest_with(t.path(), &[BOOK], Granularity::Fine).unwrap();
        assert_eq!(f.iter().map(|x| x.text.clone()).collect::<Vec<_>>(), ingest(t.path(), &[BOOK]).unwrap().iter().map(|x| x.text.clone()).collect::<Vec<_>>());
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]

        // Feature: self-opening-disk, Property 6: Fine_Split loses nothing
        #[test]
        fn ingest_fine_loses_nothing(
            subs in prop::collection::vec(("[a-z]{1,6}", any::<bool>()), 0..5),
            gaps in prop::collection::vec(prop::option::of(("[a-z]{1,6}", any::<bool>())), 6),
        ) {
            let pic = |with: bool| if with { r#"<img src="images/f1.jpg"/>"# } else { "" };
            let gap = |i: usize| gaps[i].as_ref().map(|(t, p)| format!("<p>g{t}{}</p>", pic(*p))).unwrap_or_default();
            let mut body = format!("<h1>Chap</h1>{}", gap(0));
            for (i, (t, p)) in subs.iter().enumerate() {
                body += &format!(r#"<div class="section"><h2>Sub {i}</h2><p>s{t}{}</p></div>{}"#, pic(*p), gap(i + 1));
            }
            let html = format!(r#"<html><body><div class="section">{body}</div></body></html>"#);
            let t = fine_fixture(&html);
            let chapter = ingest(t.path(), &[BOOK]).unwrap();
            let f = fine(&t);
            prop_assert_eq!(chapter.len(), 1);
            let joined: Vec<&str> = f.iter().map(|x| x.text.as_str()).collect();
            prop_assert_eq!(joined.join("\n\n"), chapter[0].text.clone());
            let keys = |v: &[Section]| v.iter().flat_map(|x| x.pictures.iter().map(|p| p.key.clone())).collect::<Vec<_>>();
            prop_assert_eq!(keys(&f), keys(&chapter));
            prop_assert!(f.iter().all(|x| x.text.matches(MARKER).count() == x.pictures.len()));
            if subs.len() < 2 {
                prop_assert_eq!(f.len(), 1);
            }
            prop_assert_eq!(f.iter().map(|x| x.words).sum::<usize>(), chapter[0].words);
        }
    }

    /// Real data, task 4.3: Fine_Section counts and the join check. `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ingest_real_fine_counts() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        for (disk, chapters) in [(DiskKind::Science, 55), (DiskKind::Maths, 96)] {
            let books = benchmark_books(disk);
            let c = ingest(dir, &books).unwrap();
            let f = ingest_with(dir, &books, Granularity::Fine).unwrap();
            eprintln!("{disk:?}: {} chapters, {} Fine_Sections", c.len(), f.len());
            assert_eq!(c.len(), chapters);
            // every Fine_Section belongs to one chapter, in order: re-join greedily
            let (mut i, mut ok) = (0usize, true);
            for ch in &c {
                let mut parts = Vec::new();
                let mut text = String::new();
                while i < f.len() && text.len() < ch.text.len() {
                    parts.push(f[i].text.as_str());
                    text = parts.join("\n\n");
                    i += 1;
                }
                ok &= text == ch.text;
            }
            assert!(ok && i == f.len(), "joined Fine_Sections differ from the chapters");
            assert_eq!(f.iter().map(|x| x.words).sum::<usize>(), c.iter().map(|x| x.words).sum::<usize>());
            assert_eq!(f.iter().map(|x| x.pictures.len()).sum::<usize>(), c.iter().map(|x| x.pictures.len()).sum::<usize>());
        }
    }

    /// Task 4.0 survey, before the Fine_Split was written: per chapter container,
    /// the number of direct child `div.section`, and the predicted Fine totals.
    /// Prints only. Run with `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ingest_survey_fine_counts() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        let is_sub = |e: &ElementRef| {
            e.value().name() == "div" && e.value().attr("class").is_some_and(|c| c.split_whitespace().any(|t| t == "section"))
        };
        for disk in [DiskKind::Science, DiskKind::Maths] {
            let (mut chapters, mut kept_whole, mut subs_total, mut split, mut h1_subs) = (0usize, 0usize, 0usize, 0usize, 0usize);
            let mut hist = std::collections::BTreeMap::new();
            for book in benchmark_books(disk) {
                let ops = dir.join(book.dir).join("OPS");
                let mut opfs: Vec<PathBuf> = fs::read_dir(&ops).unwrap().filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x == "opf")).collect();
                opfs.sort();
                for item in spine_items(&opfs[0]).unwrap() {
                    let html = fs::read_to_string(ops.join(&item.href)).unwrap();
                    let doc = Html::parse_document(&expand_self_closing(&html));
                    let mut containers: Vec<ElementRef> = doc.root_element().descendants().filter_map(ElementRef::wrap)
                        .filter(|e| Walk::is_chapter(*e)).collect();
                    if containers.is_empty() {
                        containers.extend(doc.root_element().descendants().filter_map(ElementRef::wrap).find(|e| e.value().name() == "body"));
                    }
                    for c in containers {
                        let n = c.children().filter_map(ElementRef::wrap).filter(|e| is_sub(e)).count();
                        h1_subs += c.children().filter_map(ElementRef::wrap).filter(|e| is_sub(e) && Walk::is_chapter(*e)).count();
                        chapters += 1;
                        *hist.entry(n).or_insert(0usize) += 1;
                        if n >= 2 { split += 1; subs_total += n } else { kept_whole += 1 }
                        eprintln!("{disk:?} | {} | {} | {n} sub-sections", book.name, item.href);
                    }
                }
            }
            eprintln!("{disk:?}: {h1_subs} direct sub-sections have their own h1");
            eprintln!("{disk:?}: {chapters} containers, {kept_whole} stay whole (0 or 1 sub-section), {split} split into {subs_total} sub-sections");
            eprintln!("{disk:?}: predicted Fine_Sections {} to {} (sub-sections, plus the intro and the text between them when they hold text); histogram {hist:?}",
                kept_whole + subs_total, kept_whole + 2 * subs_total + split);
        }
    }

    /// Real data: one Section per chapter. Run with `-- --ignored`.
    #[test]
    #[ignore]
    fn real_section_counts() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        let science = ingest(dir, &benchmark_books(DiskKind::Science)).unwrap();
        let maths = ingest(dir, &benchmark_books(DiskKind::Maths)).unwrap();
        assert_eq!(science.len(), 55, "science Sections (Gr6, Gr5, Gr4)");
        assert_eq!(maths.len(), 96, "maths Sections (Gr10)");
    }

    /// Real data: needs `../data/extracted`. Run with `-- --ignored`.
    #[test]
    #[ignore]
    fn real_books_ingest() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"));
        for disk in [DiskKind::Science, DiskKind::Maths] {
            let s = ingest(dir, &benchmark_books(disk)).unwrap();
            let pics: usize = s.iter().map(|x| x.pictures.len()).sum();
            let words: usize = s.iter().map(|x| x.words).sum();
            let formulas: usize = s.iter().flat_map(|x| &x.pictures).filter(|p| p.kind == PictureKind::Formula).count();
            eprintln!("{disk:?}: {} sections, {words} words, {pics} pictures, {formulas} formulas", s.len());
            assert!(s.len() > 50 && words > 10_000);
            assert!(s.iter().all(|x| x.text.matches(MARKER).count() == x.pictures.len()));
        }
    }
}
