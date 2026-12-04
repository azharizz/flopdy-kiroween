mod bench;
mod container;
mod fat;
mod formula_cache;
mod img;
mod ingest;
mod latex;
mod page;
mod pack;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = bench::cli(&args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
