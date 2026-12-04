//! Static checks of `reader/open.html` (self-opening-disk requirements 6.1, 6.2, 5.10).
//! The size is reported, not limited.

const OPEN: &str = include_str!("../../../reader/open.html");

#[test]
fn open_template_is_ascii_and_has_no_network_reference() {
    assert!(OPEN.is_ascii());
    assert!(!OPEN.contains("http://") && !OPEN.contains("https://"));
    for bad in ["<script src", "<link", "@import", "fetch(", "blob:", "XMLHttpRequest"] {
        assert!(!OPEN.contains(bad), "{bad}");
    }
    eprintln!("open_template: reader/open.html is {} bytes", OPEN.len());
}

#[test]
fn open_template_placeholders_and_markers() {
    assert_eq!(OPEN.matches("@KEY@").count(), 1);
    assert_eq!(OPEN.matches("@PAYLOAD@").count(), 1);
    assert!(OPEN.contains("P=`@PAYLOAD@`"));
    assert_eq!(OPEN.matches("/*@CARRIED*/").count(), 1);
    assert_eq!(OPEN.matches("/*@MATH*/").count(), 1);
    assert_eq!(OPEN.matches("/*@END*/").count(), 2);
    let meta = OPEN.find("<meta charset=windows-1252>").expect("charset declaration");
    assert!(meta < 1000);
    // the Carried_Block is the only place that names WebAssembly
    let a = OPEN.find("/*@CARRIED*/").unwrap();
    let b = a + OPEN[a..].find("/*@END*/").unwrap();
    let without = format!("{}{}", &OPEN[..a], &OPEN[b..]);
    assert!(OPEN[a..b].contains("WebAssembly"));
    assert!(!without.contains("WebAssembly"));
}

#[test]
fn open_template_shows_text_only_as_text_nodes() {
    // book text reaches the page through textContent and createTextNode; innerHTML is used
    // once, for the MathML string the Math_Renderer builds from the committed cache
    assert_eq!(OPEN.matches("innerHTML").count(), 2, "one MathML use and one feature test");
    assert!(OPEN.contains("createTextNode"));
}
