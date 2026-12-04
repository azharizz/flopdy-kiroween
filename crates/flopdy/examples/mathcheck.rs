//! `cargo run -p flopdy --release --example mathcheck -- <cache.tsv> <out.html>`
//!
//! Writes one HTML page that shows, for every line of the Formula cache, its
//! number, its LaTeX, the verdict of the Rust Latex_Check and the rendering by
//! the page's Math_Renderer (the code between the Math_Block markers of
//! `reader/open.html`), so that a person can check the readings by eye.
//!
//! `flopdy` is a binary crate, so the example includes `latex.rs` by path. The
//! Latex_Check is in `flopdy`, not in the Codec crate, so that the Decoder_Wasm
//! does not carry it.

#[path = "../src/latex.rs"]
mod latex;

const OPEN: &str = include_str!("../../../reader/open.html");

fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A JSON string that is safe inside a `<script>` element.
fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '<' => o.push_str("\\u003c"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: mathcheck <cache.tsv> <out.html>");
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&args[0]).unwrap_or_else(|e| {
        eprintln!("mathcheck: cannot read {}: {e}", args[0]);
        std::process::exit(1);
    });
    let a = OPEN.find("/*@MATH*/").expect("Math_Block start") + "/*@MATH*/".len();
    let b = a + OPEN[a..].find("/*@END*/").expect("Math_Block end");
    let math_block = &OPEN[a..b];

    let mut rows = String::new();
    let mut data = String::from("[");
    let (mut ok, mut bad) = (0, 0);
    for (n, line) in text.lines().enumerate() {
        let Some((name, tex)) = line.split_once('\t') else { continue };
        let verdict = match latex::check(tex.as_bytes()) {
            Ok(()) => {
                ok += 1;
                "accepted".to_string()
            }
            Err(e) => {
                bad += 1;
                format!("REJECTED: {e}")
            }
        };
        rows.push_str(&format!(
            "<tr><td>{}</td><td title=\"{}\"><code>{}</code></td><td>{}</td><td id=\"r{n}\"></td></tr>\n",
            n + 1,
            html(name),
            html(tex),
            html(&verdict)
        ));
        data.push_str(&format!("{},", json(tex)));
    }
    data.push(']');
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>mathcheck</title>\n\
<style>body{{font:16px system-ui}}td,th{{border:1px solid #bbb;padding:4px 8px;vertical-align:middle}}table{{border-collapse:collapse}}code{{font-size:13px}}</style>\n\
<h1>Formula cache: {ok} accepted, {bad} rejected</h1>\n\
<p>Check each rendering against the LaTeX on its left.</p>\n\
<table><tr><th>#</th><th>LaTeX</th><th>Latex_Check</th><th>Math_Renderer</th></tr>\n{rows}</table>\n\
<script>\n{math_block}\nconst D={data};\nD.forEach((t,i)=>{{const c=document.getElementById('r'+i);try{{c.innerHTML=mathml(t,false)}}catch(e){{c.textContent='cannot render: '+e.message}}}});\n</script>\n"
    );
    if let Err(e) = std::fs::write(&args[1], page) {
        eprintln!("mathcheck: cannot write {}: {e}", args[1]);
        std::process::exit(1);
    }
    println!("mathcheck: {ok} accepted, {bad} rejected, page written to {}", args[1]);
}
