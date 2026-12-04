//! `cargo run --example cm -- <file>`: encode, decode, print sizes and ratio.
//! Exit status 0 only if the decoded bytes equal the original.
use std::process::exit;

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: cm <file>");
        exit(2);
    };
    let data = std::fs::read(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        exit(2);
    });
    let enc = flopdy_codec::encode(&data);
    let ok = matches!(flopdy_codec::decode(&enc), Ok(d) if d == data);
    let ratio = if data.is_empty() { 0.0 } else { enc.len() as f64 / data.len() as f64 };
    println!("original {} bytes, compressed {} bytes, ratio {:.4}", data.len(), enc.len(), ratio);
    if !ok {
        eprintln!("round trip FAILED");
        exit(1);
    }
}
