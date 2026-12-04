//! `cargo run --example enc -- <file>`: print the compressed size in bytes.
fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: enc <file>");
        std::process::exit(2);
    };
    let data = std::fs::read(&path).expect("cannot read file");
    println!("{}", flopdy_codec::encode(&data).len());
}
