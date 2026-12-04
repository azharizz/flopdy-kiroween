//! Formula cache file: one line per Formula picture, `name TAB latex`.
//!
//! The baseline Packer never imports this module (Requirement 7.19).

#![allow(dead_code)]

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormulaCache {
    /// (picture name, LaTeX), in file order.
    pub entries: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormulaCacheError {
    #[error("line {line}: no TAB between picture name and LaTeX")]
    MissingTab { line: usize },
    #[error("line {line}: empty picture name")]
    EmptyName { line: usize },
    #[error("picture {name:?} appears on line {first} and line {second}")]
    Duplicate { name: String, first: usize, second: usize },
}

/// Parses the file text. Lines end with LF. A line splits at its first TAB.
pub fn parse(text: &str) -> Result<FormulaCache, FormulaCacheError> {
    let mut entries = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (i, line) in text.split_terminator('\n').enumerate() {
        let n = i + 1;
        let (name, latex) = line.split_once('\t').ok_or(FormulaCacheError::MissingTab { line: n })?;
        if name.is_empty() {
            return Err(FormulaCacheError::EmptyName { line: n });
        }
        if let Some(&first) = seen.get(name) {
            return Err(FormulaCacheError::Duplicate { name: name.to_string(), first, second: n });
        }
        seen.insert(name, n);
        entries.push((name.to_string(), latex.to_string()));
    }
    Ok(FormulaCache { entries })
}

/// Prints the cache; every non-empty file ends with LF.
pub fn print(cache: &FormulaCache) -> String {
    let mut s = String::new();
    for (name, latex) in &cache.entries {
        s.push_str(name);
        s.push('\t');
        s.push_str(latex);
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn entries() -> impl Strategy<Value = Vec<(String, String)>> {
        prop::collection::vec(("[A-Za-z0-9_./-]{1,12}", "[^\n]{0,30}"), 0..20).prop_map(|v| {
            let mut seen = std::collections::HashSet::new();
            v.into_iter().filter(|(n, _)| seen.insert(n.clone())).collect()
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        // Feature: baseline-pipeline, Property 10: Formula cache round trip
        #[test]
        fn parse_print_round_trip(e in entries()) {
            let c = FormulaCache { entries: e };
            let text = print(&c);
            let back = parse(&text).unwrap();
            prop_assert_eq!(&back, &c);
            prop_assert_eq!(print(&back), text);
        }

        // Feature: baseline-pipeline, Property 11: Formula cache errors carry line numbers
        #[test]
        fn missing_tab_reports_line(e in entries(), at in 0usize..21) {
            let mut lines: Vec<String> = print(&FormulaCache { entries: e }).lines().map(String::from).collect();
            let at = at.min(lines.len());
            lines.insert(at, "no tab here".into());
            let text = lines.join("\n") + "\n";
            prop_assert_eq!(parse(&text), Err(FormulaCacheError::MissingTab { line: at + 1 }));
        }

        // Feature: baseline-pipeline, Property 11: empty name
        #[test]
        fn empty_name_reports_line(e in entries(), at in 0usize..21) {
            let mut lines: Vec<String> = print(&FormulaCache { entries: e }).lines().map(String::from).collect();
            let at = at.min(lines.len());
            lines.insert(at, "\tx^2".into());
            let text = lines.join("\n") + "\n";
            prop_assert_eq!(parse(&text), Err(FormulaCacheError::EmptyName { line: at + 1 }));
        }
    }

    #[test]
    fn duplicate_reports_both_lines() {
        let e = parse("a.png\tx\nb.png\ty\na.png\tz\n").unwrap_err();
        assert_eq!(e, FormulaCacheError::Duplicate { name: "a.png".into(), first: 1, second: 3 });
    }

    #[test]
    fn empty_line_and_extra_tabs() {
        assert_eq!(parse("a\tb\n\n").unwrap_err(), FormulaCacheError::MissingTab { line: 2 });
        let c = parse("a\tb\tc\n").unwrap();
        assert_eq!(c.entries, vec![("a".into(), "b\tc".into())]);
        assert_eq!(parse("").unwrap(), FormulaCache::default());
    }

    #[test]
    fn committed_file_parses() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../formulas/gr10-maths.tsv")).unwrap();
        let c = parse(&text).unwrap();
        assert_eq!(print(&c), text);
    }
}
