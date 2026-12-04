//! Latex_Check: accepts exactly the Latex_Subset that the page's Math_Renderer
//! draws (self-opening-disk requirement 10.4). Works on bytes, never slices a
//! `str`, never panics, depth limit 8.
//!
//! Grammar (informal, see design.md):
//! ```text
//! line  := item*
//! item  := atom ('^' arg | '_' arg)* | '&' | '\\'
//! atom  := letter | digit | one of  space , . ; + - = < ( ) [ ] | '
//!        | \frac group group | \sqrt ('[' item* ']')? group | \overline group | \dot group
//!        | \text '{' [^{}\]* '}' | \mathbb '{' [NZQR] '}' | \left( | \right)
//!        | \ldots \pi \approx \ne \therefore \, \{ \}
//! arg   := one atom without arguments | group
//! ```
//!
//! `check_wide` (Iteration 4, `3b` and `3c`, drawn by `reader/open3.html`) adds the notation of
//! the full Formula cache: the symbol commands of `WIDE_CMDS` (no arguments), the characters
//! `> : ? ! "`, the escapes `\; \  \%`, `\hat` and `\bar` (one group, like `\overline`), and
//! `\left` and `\right` with ( [ | `\{` and ) ] | `\}`. `check` stays the Iteration 2 subset.

#![allow(dead_code)]

pub const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatexError {
    Unsupported { at: usize, what: &'static str },
    Unbalanced { at: usize },
    TooDeep,
}

impl std::fmt::Display for LatexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LatexError::Unsupported { at, what } => write!(f, "{what} at byte {at}"),
            LatexError::Unbalanced { at } => write!(f, "unbalanced brace or bracket at byte {at}"),
            LatexError::TooDeep => write!(f, "nesting deeper than {MAX_DEPTH}"),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Stop {
    Top,
    Brace,
    Bracket,
}

struct P<'a> {
    wide: bool,
    b: &'a [u8],
    i: usize,
    depth: usize,
}

type R = Result<(), LatexError>;

const PLAIN: &[u8] = b" ,.;+-=<()[]|'";
const SIMPLE_CMDS: [&[u8]; 5] = [b"ldots", b"pi", b"approx", b"ne", b"therefore"];

fn plain(c: u8) -> bool {
    c.is_ascii_alphanumeric() || PLAIN.contains(&c)
}

/// Checks `src` against the Latex_Subset.
pub fn check(src: &[u8]) -> Result<(), LatexError> {
    P { wide: false, b: src, i: 0, depth: 0 }.items(Stop::Top)
}

/// The wider subset of Iteration 4 (see the module comment).
pub fn check_wide(src: &[u8]) -> Result<(), LatexError> {
    P { wide: true, b: src, i: 0, depth: 0 }.items(Stop::Top)
}

/// Commands without arguments that only `check_wide` accepts.
pub const WIDE_CMDS: [&str; 34] = [
    "circ", "times", "quad", "theta", "sin", "cos", "tan", "triangle", "le", "ge", "leq", "geq", "parallel", "cdot",
    "angle", "in", "div", "alpha", "beta", "lambda", "phi", "equiv", "pm", "infty", "cup", "cap", "perp", "sim",
    "cdots", "gamma", "delta", "mu", "sigma", "omega",
];
const WIDE_PLAIN: &[u8] = b">:?!\"";

impl P<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn bad(&self, what: &'static str) -> LatexError {
        LatexError::Unsupported { at: self.i, what }
    }

    fn enter(&mut self) -> R {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(LatexError::TooDeep);
        }
        Ok(())
    }

    fn items(&mut self, stop: Stop) -> R {
        loop {
            match self.peek() {
                None => {
                    return if stop == Stop::Top { Ok(()) } else { Err(LatexError::Unbalanced { at: self.i }) };
                }
                Some(b'}') => {
                    return if stop == Stop::Brace { Ok(()) } else { Err(LatexError::Unbalanced { at: self.i }) };
                }
                Some(b']') if stop == Stop::Bracket => return Ok(()),
                Some(b'&') => self.i += 1,
                Some(b'\\') if self.b.get(self.i + 1) == Some(&b'\\') => self.i += 2,
                Some(_) => {
                    // wide: a script may stand alone, as in `^{\circ}`
                    if !(self.wide && matches!(self.peek(), Some(b'^') | Some(b'_'))) {
                        self.atom(true)?;
                    }
                    while matches!(self.peek(), Some(b'^') | Some(b'_')) {
                        self.i += 1;
                        self.arg()?;
                    }
                }
            }
        }
    }

    fn group(&mut self) -> R {
        if self.peek() != Some(b'{') {
            return Err(self.bad("expected {"));
        }
        self.i += 1;
        self.enter()?;
        self.items(Stop::Brace)?;
        self.i += 1; // the closing brace, checked by items
        self.depth -= 1;
        Ok(())
    }

    fn arg(&mut self) -> R {
        match self.peek() {
            Some(b'{') => self.group(),
            Some(_) => self.atom(false),
            None => Err(self.bad("missing argument")),
        }
    }

    /// One atom. `full` allows commands with arguments.
    fn atom(&mut self, full: bool) -> R {
        let c = self.peek().ok_or_else(|| self.bad("unexpected end"))?;
        if plain(c) || (self.wide && WIDE_PLAIN.contains(&c)) {
            self.i += 1;
            return Ok(());
        }
        if c != b'\\' {
            return Err(self.bad("character outside the subset"));
        }
        self.i += 1;
        match self.peek() {
            Some(b',') | Some(b'{') | Some(b'}') => {
                self.i += 1;
                return Ok(());
            }
            Some(b';') | Some(b' ') | Some(b'%') if self.wide => {
                self.i += 1;
                return Ok(());
            }
            _ => {}
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let name = &self.b[start..self.i];
        if SIMPLE_CMDS.contains(&name) || (self.wide && WIDE_CMDS.iter().any(|c| c.as_bytes() == name)) {
            return Ok(());
        }
        if !full
            && matches!(name, b"frac" | b"sqrt" | b"overline" | b"dot" | b"text" | b"mathbb" | b"left" | b"right")
            || !full && self.wide && matches!(name, b"hat" | b"bar")
        {
            return Err(self.bad("command with arguments after ^ or _"));
        }
        match name {
            b"frac" => {
                self.group()?;
                self.group()
            }
            b"sqrt" => {
                if self.peek() == Some(b'[') {
                    self.i += 1;
                    self.enter()?;
                    self.items(Stop::Bracket)?;
                    self.i += 1;
                    self.depth -= 1;
                }
                self.group()
            }
            b"overline" | b"dot" => self.group(),
            b"hat" | b"bar" if self.wide => self.group(),
            b"text" => {
                if self.peek() != Some(b'{') {
                    return Err(self.bad("expected { after \\text"));
                }
                self.i += 1;
                while let Some(c) = self.peek() {
                    match c {
                        b'}' => {
                            self.i += 1;
                            return Ok(());
                        }
                        b'{' | b'\\' => return Err(self.bad("{ or \\ inside \\text")),
                        _ => self.i += 1,
                    }
                }
                Err(LatexError::Unbalanced { at: self.i })
            }
            b"mathbb" => {
                let ok = self.b.get(self.i) == Some(&b'{')
                    && self.b.get(self.i + 1).is_some_and(|c| b"NZQR".contains(c))
                    && self.b.get(self.i + 2) == Some(&b'}');
                if !ok {
                    return Err(self.bad("\\mathbb takes {N}, {Z}, {Q} or {R}"));
                }
                self.i += 3;
                Ok(())
            }
            b"left" if self.wide => self.delimiter(b"([|"),
            b"right" if self.wide => self.delimiter(b")]|"),
            b"left" => self.expect(b'(', "\\left must be followed by ("),
            b"right" => self.expect(b')', "\\right must be followed by )"),
            _ => {
                self.i = start;
                Err(self.bad("command outside the subset"))
            }
        }
    }

    /// A delimiter after `\left` or `\right` (wide): one of `set`, or `\{` / `\}`.
    fn delimiter(&mut self, set: &[u8]) -> R {
        match self.peek() {
            Some(c) if set.contains(&c) => self.i += 1,
            Some(b'\\') if matches!(self.b.get(self.i + 1), Some(b'{') | Some(b'}')) => self.i += 2,
            _ => return Err(self.bad("bad delimiter after \\left or \\right")),
        }
        Ok(())
    }

    fn expect(&mut self, c: u8, what: &'static str) -> R {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.bad(what))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ok(s: &str) -> bool {
        check(s.as_bytes()).is_ok()
    }

    #[test]
    fn latex_each_command_is_accepted() {
        for s in [
            "a+b=c", "x^2", "x_1", "x_1^2", "x^{10}", r"\frac{1}{2}", r"\sqrt{x}", r"\sqrt[3]{8}",
            r"\overline{3}", r"\dot{1}", r"\text{ cm}", r"\mathbb{N}", r"\mathbb{Z}", r"\mathbb{Q}",
            r"\mathbb{R}", r"\left(x\right)", r"1; 2; \ldots", r"\pi", r"\approx", r"\ne",
            r"\therefore", r"a\,b", r"\{1; 2\}", r"a & b \\ c & d", "a<b", "|x|", "f'(x)", "[1, 2)",
            "", r"x^\pi",
        ] {
            assert!(ok(s), "{s}");
        }
    }

    #[test]
    fn latex_rejected_cases_name_a_position() {
        for s in [
            r"\alpha", r"\frac{1}{2", r"\frac{1}", "}", "{", r"\text{a\b}", r"\text{a{b}}",
            r"\mathbb{X}", r"\left[", r"\right(", "^2", "x^", r"x^\frac{1}{2}", "#", "é", r"\sqrt[3{8}",
            r"\sqrt[3]", "x^{", "{a}",
        ] {
            let e = check(s.as_bytes());
            assert!(e.is_err(), "{s}");
            if let Err(LatexError::Unsupported { at, .. } | LatexError::Unbalanced { at }) = e {
                assert!(at <= s.len(), "{s}");
            }
        }
    }

    #[test]
    fn latex_nesting_limit() {
        let deep = |n: usize| format!("{}x{}", r"\overline{".repeat(n), "}".repeat(n));
        assert!(ok(&deep(8)));
        assert_eq!(check(deep(9).as_bytes()), Err(LatexError::TooDeep));
    }

    #[test]
    fn latex_corpus_verdicts() {
        for (n, line) in include_str!("../tests/fixtures/latex_cases.tsv").lines().enumerate() {
            let (verdict, tex) = line.split_once('\t').unwrap_or_else(|| panic!("line {}", n + 1));
            assert_eq!(ok(tex), verdict == "ok", "line {}: {tex}", n + 1);
        }
    }

    #[test]
    fn latex_whole_cache_is_accepted() {
        let cache = crate::formula_cache::parse(include_str!("../../../formulas/gr10-maths.tsv")).unwrap();
                let bad: Vec<_> = cache.entries.iter().filter(|(_, t)| check_wide(t.as_bytes()).is_err()).collect();
        assert!(cache.entries.len() > 250);
        assert!(bad.is_empty(), "{} rejected: {:?}", bad.len(), &bad[..bad.len().min(40)]);
    }

    #[test]
    fn latex_wide_notation_examples() {
        let wide = |s: &str| check_wide(s.as_bytes()).is_ok();
        for s in [r"4 \text{ and } 5", "k > 4", r"\hat{A} = 30^\circ", r"\sin\theta \le 1", r"\left[ x \right)", r"\left\{ x \right\}", "^{\\circ}", r"5\%", r"a\;b", r"\triangle ABC \parallel \bar{x}"] {
            assert!(wide(s), "{s}");
        }
        for s in [r"\left< x \right>", r"\unknown", r"\hat", "x^", r"\left"] {
            assert!(!wide(s), "{s}");
        }
        // the narrow subset is not widened
        assert!(!ok("k > 4") && !ok(r"\circ"));
    }

    /// Every cache line the wide check accepts is drawn by open3.html (Node).
    #[test]
    fn latex_wide_cache_is_drawn_by_open3() {
        let cache = crate::formula_cache::parse(include_str!("../../../formulas/gr10-maths.tsv")).unwrap();
        let mut lines: Vec<&str> = cache.entries.iter().map(|(_, t)| t.as_str()).filter(|t| check_wide(t.as_bytes()).is_ok()).collect();
        lines.extend(include_str!("../tests/fixtures/latex_cases.tsv").lines().filter_map(|l| l.strip_prefix("ok\t")).filter(|t| check_wide(t.as_bytes()).is_ok()));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("math3-lines.txt");
        std::fs::write(&f, lines.join("\n")).unwrap();
        crate::page::run_node(&[concat!(env!("CARGO_MANIFEST_DIR"), "/tests/math3_check.js"), f.to_str().unwrap()]);
    }

    fn item() -> impl Strategy<Value = String> {
        let leaf = prop_oneof![
            "[a-zA-Z0-9 ,.;+=<()|'-]{1,4}",
            Just(r"\pi ".to_string()),
            Just(r"\ldots ".to_string()),
            Just(r"\,".to_string()),
            Just(r"\{".to_string()),
            Just(r"\mathbb{R}".to_string()),
            Just(r"\text{ km}".to_string()),
            Just("&".to_string()),
            Just(r"\\".to_string()),
        ];
        leaf.prop_recursive(3, 24, 3, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone()).prop_map(|(a, b)| format!(r"\frac{{{a}}}{{{b}}}")),
                inner.clone().prop_map(|a| format!(r"\sqrt{{{a}}}")),
                (inner.clone(), inner.clone()).prop_map(|(a, b)| format!(r"\sqrt[{a}]{{{b}}}")),
                inner.clone().prop_map(|a| format!(r"\overline{{{a}}}")),
                inner.clone().prop_map(|a| format!(r"\dot{{{a}}}")),
                inner.clone().prop_map(|a| format!(r"x^{{{a}}}")),
                inner.clone().prop_map(|a| format!(r"x_{{{a}}}^2")),
                (inner.clone(), inner).prop_map(|(a, b)| format!("{a}{b}")),
            ]
        })
    }

    proptest! {
        // Feature: self-opening-disk, Property 9: Latex_Check and Math_Renderer agree
        #[test]
        fn latex_generated_strings_are_accepted(s in item()) {
            prop_assert!(check(s.as_bytes()).is_ok(), "{}", s);
        }

        // Feature: self-opening-disk, Property 9: Latex_Check and Math_Renderer agree
        #[test]
        fn latex_mutations_and_garbage_never_panic(s in item(), at in 0usize..40, c in any::<u8>(),
                                                   junk in prop::collection::vec(any::<u8>(), 0..60)) {
            let mut b = s.into_bytes();
            if !b.is_empty() {
                let k = at % b.len();
                b[k] = c;
            }
            let _ = check(&b);
            let _ = check(&junk);
        }
    }
}
