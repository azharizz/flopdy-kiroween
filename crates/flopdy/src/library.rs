//! Library and Request (post-office requirements 1.1 to 1.3).
//!
//! The Library numbers every Section of the four books from 1, in a fixed order, grouped by
//! book and chapter. `REQUEST.TXT` is plain text a teacher could write by hand:
//!
//! ```text
//! pick: 189-197,201
//! mode: full
//! have: 1-188
//! ```

#![allow(dead_code)]

use std::path::Path;

use crate::ingest::{ingest_with, Book, Granularity, IngestError, Section};

/// The four books, in the fixed Library order.
pub const BOOKS: [Book; 4] = [
    Book { name: "NS Grade 4", dir: "Gr4_NaturalSciences_Learner_Eng" },
    Book { name: "NS Grade 5", dir: "Gr5_NaturalSciences_Learner_Eng" },
    Book { name: "NS Grade 6", dir: "Gr6_NaturalSciences_Learner_Eng" },
    Book { name: "Maths Grade 10", dir: "Gr10_Mathematics_Learner_Eng" },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Text,
    Formulas,
    Full,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Text => "text",
            Mode::Formulas => "formulas",
            Mode::Full => "full",
        }
    }

    /// An unknown mode means `full`.
    pub fn parse(s: &str) -> Mode {
        match s.trim().to_ascii_lowercase().as_str() {
            "text" => Mode::Text,
            "formulas" => Mode::Formulas,
            _ => Mode::Full,
        }
    }
}

/// A set of Section numbers (1 and up) as sorted, merged, inclusive ranges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ranges(Vec<(usize, usize)>);

impl Ranges {
    pub fn from_pairs(mut pairs: Vec<(usize, usize)>) -> Ranges {
        pairs.retain(|&(a, b)| a <= b && b >= 1);
        for p in &mut pairs {
            p.0 = p.0.max(1);
        }
        pairs.sort_unstable();
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (a, b) in pairs {
            match out.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        Ranges(out)
    }

    /// Reads `189-197,201`. A part that is not a number or a range, or that does not fit, is dropped;
    /// `9-5` means `5-9`. Never panics.
    pub fn parse(s: &str) -> Ranges {
        let num = |t: &str| t.trim().parse::<usize>().ok();
        let pairs = s
            .split(',')
            .filter_map(|part| match part.split_once('-') {
                Some((a, b)) => {
                    let (a, b) = (num(a)?, num(b)?);
                    Some((a.min(b), a.max(b)))
                }
                None => num(part).map(|n| (n, n)),
            })
            .collect();
        Ranges::from_pairs(pairs)
    }

    pub fn from_numbers(nums: impl IntoIterator<Item = usize>) -> Ranges {
        Ranges::from_pairs(nums.into_iter().map(|n| (n, n)).collect())
    }

    pub fn union(&self, other: &Ranges) -> Ranges {
        Ranges::from_pairs(self.0.iter().chain(&other.0).copied().collect())
    }

    pub fn contains(&self, n: usize) -> bool {
        self.0.iter().any(|&(a, b)| (a..=b).contains(&n))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The numbers in `1..=max`, ascending.
    pub fn within(&self, max: usize) -> Vec<usize> {
        self.0.iter().flat_map(|&(a, b)| a..=b.min(max)).collect()
    }

    /// `189-197,201`; empty set is the empty string.
    pub fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// A parsed `REQUEST.TXT`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub pick: Ranges,
    pub mode: Mode,
    pub have: Ranges,
}

impl Request {
    /// Keys are case-insensitive; repeated `pick` and `have` lines are joined, the last `mode`
    /// wins; any other line is ignored. Never panics.
    pub fn parse(text: &str) -> Request {
        let mut r = Request { pick: Ranges::default(), mode: Mode::Full, have: Ranges::default() };
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once(':') else { continue };
            match key.trim().to_ascii_lowercase().as_str() {
                "pick" => r.pick = r.pick.union(&Ranges::parse(value)),
                "have" => r.have = r.have.union(&Ranges::parse(value)),
                "mode" => r.mode = Mode::parse(value),
                _ => {}
            }
        }
        r
    }

    pub fn to_text(&self) -> String {
        format!("pick: {}\nmode: {}\nhave: {}\n", self.pick.to_text(), self.mode.as_str(), self.have.to_text())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibChapter {
    pub title: String,
    /// Section numbers of the chapter, 1-based, inclusive.
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone)]
pub struct LibBook {
    pub name: &'static str,
    pub dir: &'static str,
    pub chapters: Vec<LibChapter>,
}

#[derive(Debug, Clone)]
pub struct Library {
    pub books: Vec<LibBook>,
    /// Section number n is `sections[n - 1]`. Titles are final (untitled ones are named by their
    /// first words); the text is the ingested text, untouched.
    pub sections: Vec<Section>,
}

/// The title of a Section: its heading, or, when it has none, its first six words.
pub fn display_title(s: &Section) -> String {
    if !s.stem_title {
        return s.title.clone();
    }
    first_words(&s.text, 6).unwrap_or_else(|| s.title.clone())
}

fn first_words(text: &str, n: usize) -> Option<String> {
    let clean = text.replace('\u{FFFC}', " ");
    let words: Vec<&str> = clean.split_whitespace().take(n + 1).collect();
    if words.is_empty() {
        return None;
    }
    Some(if words.len() > n { format!("{}\u{2026}", words[..n].join(" ")) } else { words.join(" ") })
}

/// Cuts `fine` Section lengths into the chapters of lengths `chapter`. A chapter is the Fine
/// Sections joined with a blank line, so its length is their lengths plus 2 per join. Returns
/// `(first, end)` index pairs; the last chapter takes what is left over.
pub fn group_lengths(chapter: &[usize], fine: &[usize]) -> Vec<(usize, usize)> {
    let (mut out, mut j) = (Vec::new(), 0usize);
    for (c, &want) in chapter.iter().enumerate() {
        let start = j;
        let mut acc = 0usize;
        while j < fine.len() {
            acc += fine[j] + if j > start { 2 } else { 0 };
            j += 1;
            if acc >= want {
                break;
            }
        }
        if c + 1 == chapter.len() {
            j = fine.len();
        }
        out.push((start, j));
    }
    out
}

impl Library {
    pub fn load(extracted: &Path) -> Result<Library, IngestError> {
        let (mut books, mut sections) = (Vec::new(), Vec::new());
        for book in BOOKS {
            let chapters = ingest_with(extracted, &[book], Granularity::Chapter)?;
            let mut fine = ingest_with(extracted, &[book], Granularity::Fine)?;
            let spans = group_lengths(
                &chapters.iter().map(|c| c.text.len()).collect::<Vec<_>>(),
                &fine.iter().map(|f| f.text.len()).collect::<Vec<_>>(),
            );
            let base = sections.len();
            let libch = chapters
                .iter()
                .zip(&spans)
                .filter(|(_, (a, b))| b > a)
                .map(|(c, &(a, b))| LibChapter { title: display_title(c), from: base + a + 1, to: base + b })
                .collect();
            for f in &mut fine {
                f.title = display_title(f);
                f.stem_title = false;
            }
            sections.extend(fine);
            books.push(LibBook { name: book.name, dir: book.dir, chapters: libch });
        }
        Ok(Library { books, sections })
    }

    pub fn len(&self) -> usize {
        self.sections.len()
    }

    pub fn section(&self, n: usize) -> Option<&Section> {
        n.checked_sub(1).and_then(|i| self.sections.get(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn arb_ranges() -> impl Strategy<Value = Ranges> {
        prop::collection::vec((0usize..400, 0usize..30), 0..8)
            .prop_map(|v| Ranges::from_pairs(v.into_iter().map(|(a, d)| (a, a + d)).collect()))
    }

    fn arb_request() -> impl Strategy<Value = Request> {
        (arb_ranges(), arb_ranges(), 0u8..3).prop_map(|(pick, have, m)| Request {
            pick,
            have,
            mode: [Mode::Text, Mode::Formulas, Mode::Full][m as usize],
        })
    }

    proptest! {
        // Feature: post-office, Property 1: ranges and requests round-trip
        #[test]
        fn library_ranges_round_trip(r in arb_ranges()) {
            prop_assert_eq!(Ranges::parse(&r.to_text()), r.clone());
            // contains agrees with the expanded numbers
            let all = r.within(usize::MAX / 2 + 1);
            prop_assert!(all.iter().all(|&n| r.contains(n)));
            prop_assert!(!r.contains(0));
        }

        // Feature: post-office, Property 1: ranges and requests round-trip
        #[test]
        fn library_request_round_trip(q in arb_request()) {
            prop_assert_eq!(Request::parse(&q.to_text()), q);
        }

        // Feature: post-office, Property 2: the parser never panics
        #[test]
        fn library_parser_never_panics(s in "\\PC*", bytes in prop::collection::vec(any::<u8>(), 0..200)) {
            let _ = Request::parse(&s);
            let _ = Ranges::parse(&s);
            let _ = Request::parse(&String::from_utf8_lossy(&bytes));
        }

        #[test]
        fn library_ranges_merge_and_stay_sorted(r in arb_ranges()) {
            let v = &r.0;
            prop_assert!(v.windows(2).all(|w| w[0].1 + 1 < w[1].0));
            prop_assert!(v.iter().all(|&(a, b)| 1 <= a && a <= b));
        }
    }

    #[test]
    fn library_request_examples() {
        let q = Request::parse("\u{feff}Pick: 189-197, 201\r\nMODE: Formulas\nhave: 1-188\nfavourite colour: red\n# note\nhave: 300\n");
        assert_eq!(q.pick.to_text(), "189-197,201");
        assert_eq!(q.have.to_text(), "1-188,300");
        assert_eq!(q.mode, Mode::Formulas);
        assert_eq!(Request::parse("mode: banana\npick: 1").mode, Mode::Full);
        assert_eq!(Request::parse("pick: 9-5,x,3-,-4,99999999999999999999999").pick.to_text(), "5-9");
        assert!(Request::parse("hello\n\n").pick.is_empty());
        assert_eq!(Ranges::parse("1,2,3,5").to_text(), "1-3,5");
        assert_eq!(Ranges::parse("0-3").to_text(), "1-3");
        assert_eq!(Ranges::parse("10-12").within(11), vec![10, 11]);
    }

    #[test]
    fn library_chapters_group_fine_sections_by_length() {
        // chapter 0 = fine 0+1 (10 + 2 + 20), chapter 1 = fine 2 (5), chapter 2 = fine 3+4 (leftover goes last)
        assert_eq!(group_lengths(&[32, 5, 9], &[10, 20, 5, 4, 3]), vec![(0, 2), (2, 3), (3, 5)]);
        assert_eq!(group_lengths(&[], &[1, 2]), vec![]);
        assert_eq!(group_lengths(&[7], &[7]), vec![(0, 1)]);
    }

    #[test]
    fn library_untitled_sections_are_named_by_their_first_words() {
        let mut s = Section {
            id: 0,
            book: "b".into(),
            title: "10-statistics-06".into(),
            stem_title: true,
            text: "\u{FFFC} Some words in a  row and more\n\nlater".into(),
            words: 9,
            pictures: vec![],
        };
        assert_eq!(display_title(&s), "Some words in a row and\u{2026}");
        s.text = "\u{FFFC}".into();
        assert_eq!(display_title(&s), "10-statistics-06");
        s.stem_title = false;
        s.title = "1.1 Heading".into();
        assert_eq!(display_title(&s), "1.1 Heading");
    }

    /// Real data: the Library of the four books. `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn library_real_books() {
        let lib = Library::load(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../data/extracted"))).unwrap();
        for b in &lib.books {
            eprintln!("{}: {} chapters, Sections {}-{}", b.name, b.chapters.len(), b.chapters[0].from, b.chapters.last().unwrap().to);
        }
        eprintln!("{} Sections", lib.len());
        let mut next = 1;
        for b in &lib.books {
            for c in &b.chapters {
                assert_eq!(c.from, next, "{}", c.title);
                next = c.to + 1;
            }
        }
        assert_eq!(next, lib.len() + 1, "every Section is in a chapter");
    }
}
